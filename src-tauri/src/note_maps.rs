// Note maps (docs/design.md#note-maps): the instruments Jello knows how to
// put together from free recordings. Each is an SFZ file in
// src-tauri/note-maps, built into the app, saying which recording plays
// which note, how it is tuned, how loud it is and where it loops. The
// recordings themselves are never built in: the lines at its top say where
// each one is, how big it is, whose and on what terms.
//
//   // name Wurlitzer EP200
//   // role keys
//   // license CC BY 3.0
//   // credit Greg Sullivan, mapped by kinwie
//   // from https://raw.githubusercontent.com/.../
//   // release 250
//   // fetch 41230 Wurlitzer EP200/Samples/A1-1.flac
//
// Recordings that only come packed together have archive lines instead of a
// from line, "// archive 6042972 https://.../organ.tar.xz", and their paths
// are the ones inside those.
//
// An attack line, "// attack 25", brings each note in that softly. A drum
// kit has a line for each pad it calls by another name, like
// "// label clap = flam", and no release.

use std::sync::OnceLock;

use crate::engine::LOUDNESS_SHORTEST_MS;
use crate::roles::Role;

// Builds in the text of the note map called `$name`.
macro_rules! note_map {
    ($name:literal) => {
        include_str!(concat!("../note-maps/", $name, ".sfz"))
    };
}

const TEXTS: [&str; 53] = [
    note_map!("steinway"),
    note_map!("kawai"),
    note_map!("knight"),
    note_map!("rhodes"),
    note_map!("pianet"),
    note_map!("fm-piano"),
    note_map!("fm-bells"),
    note_map!("harpsichord"),
    note_map!("percussive-organ"),
    note_map!("church-organ"),
    note_map!("soft-organ"),
    note_map!("renaissance-organ"),
    note_map!("flatwound-bass"),
    note_map!("muted-bass"),
    note_map!("black-bass"),
    note_map!("blue-bass"),
    note_map!("upright-bass"),
    note_map!("strings"),
    note_map!("strings-tremolo"),
    note_map!("strings-short"),
    note_map!("strings-plucked"),
    note_map!("choir-ah"),
    note_map!("choir-oo"),
    note_map!("brass"),
    note_map!("brass-short"),
    note_map!("french-horn"),
    note_map!("trumpet"),
    note_map!("trumpet-muted"),
    note_map!("trombone"),
    note_map!("tuba"),
    note_map!("soprano-sax"),
    note_map!("baritone-sax"),
    note_map!("saxello"),
    note_map!("harmonica"),
    note_map!("soprano-recorder"),
    note_map!("alto-recorder"),
    note_map!("bass-recorder"),
    note_map!("concert-flute"),
    note_map!("glockenspiel"),
    note_map!("tubular-bells"),
    note_map!("marimba"),
    note_map!("xylophone"),
    note_map!("balafon"),
    note_map!("harp"),
    note_map!("psaltery-plucked"),
    note_map!("dan-tranh"),
    note_map!("kalimba"),
    note_map!("sitar"),
    note_map!("strumstick"),
    note_map!("vintage-kit"),
    note_map!("dry-kit"),
    note_map!("room-kit"),
    note_map!("rock-kit"),
];

// One instrument Jello can put together.
#[derive(Debug, PartialEq)]
pub struct NoteMap {
    pub name: &'static str,
    pub role: Role,
    pub license: &'static str,
    pub credit: &'static str,
    // The address every recording's path comes after, empty for recordings
    // that come in archives.
    pub from: &'static str,
    pub archives: Vec<MapArchive>,
    // How long a note takes to come in, the shortest there is unless the map
    // says, and to fade once its key comes up.
    pub attack_ms: u32,
    pub release_ms: u32,
    // A drum kit's pads with a name of their own: the pad, then the name.
    pub labels: Vec<(&'static str, &'static str)>,
    pub recordings: Vec<MapRecording>,
    // The whole SFZ file.
    pub text: &'static str,
}

// One archive a note map's recordings come in: how big it is, and where.
#[derive(Debug, PartialEq)]
pub struct MapArchive {
    pub bytes: u64,
    pub url: &'static str,
}

// One recording a note map plays: how big it is, and where after `from` or
// in the archives.
#[derive(Debug, PartialEq)]
pub struct MapRecording {
    pub bytes: u64,
    pub path: &'static str,
}

impl MapRecording {
    // The name the map plays it by: the last part of its path.
    pub fn file_name(&self) -> &'static str {
        match self.path.rsplit_once('/') {
            Some((_, name)) => name,
            None => self.path,
        }
    }
}

// Every note map.
pub fn all() -> &'static [NoteMap] {
    static MAPS: OnceLock<Vec<NoteMap>> = OnceLock::new();
    MAPS.get_or_init(|| TEXTS.iter().map(|text| read(text)).collect())
}

// The note map `text` holds. Every text is built in, and a test reads them
// all, so a line it doesn't know is only passed over.
fn read(text: &'static str) -> NoteMap {
    let mut map = NoteMap {
        name: "",
        role: Role::Keys,
        license: "",
        credit: "",
        from: "",
        archives: Vec::new(),
        attack_ms: LOUDNESS_SHORTEST_MS,
        release_ms: 0,
        labels: Vec::new(),
        recordings: Vec::new(),
        text,
    };
    for line in text.lines() {
        let Some(said) = line.strip_prefix("// ") else {
            // The notes start: nothing more about the map as a whole.
            break;
        };
        let Some((word, value)) = said.split_once(' ') else {
            continue;
        };
        match word {
            "name" => map.name = value,
            "role" => map.role = Role::called(value).unwrap_or(Role::Keys),
            "license" => map.license = value,
            "credit" => map.credit = value,
            "from" => map.from = value,
            "archive" => {
                if let Some((bytes, url)) = sized(value) {
                    map.archives.push(MapArchive { bytes, url });
                }
            }
            "attack" => map.attack_ms = value.parse().unwrap_or(LOUDNESS_SHORTEST_MS),
            "release" => map.release_ms = value.parse().unwrap_or(0),
            "label" => map.labels.extend(value.split_once(" = ")),
            "fetch" => {
                if let Some((bytes, path)) = sized(value) {
                    map.recordings.push(MapRecording { bytes, path });
                }
            }
            _ => {}
        }
    }
    map
}

// The size and the path in a fetch or archive line: "41230 Samples/A1.flac".
fn sized(value: &'static str) -> Option<(u64, &'static str)> {
    let (bytes, path) = value.split_once(' ')?;
    Some((bytes.parse().ok()?, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::HashSet;

    use crate::drums::pad_named;
    use crate::kit_file;
    use crate::presets;

    const SMALL: &str = "// name Tiny Kit\n// role drums\n// license CC0 1.0\n// credit Me\n\
        // from https://a.net/x/\n// label clap = flam\n// odd\n// new thing\n// fetch 12 In Here/a b#1.flac\n\
        // fetch many c.flac\n\n// name Not This\n<region> sample=a b#1.flac key=36\n";

    #[test]
    fn the_lines_at_the_top_say_what_a_map_is() {
        let map = read(SMALL);
        assert_eq!(map.name, "Tiny Kit");
        assert_eq!(map.role, Role::Drums);
        assert_eq!(map.license, "CC0 1.0");
        assert_eq!(map.credit, "Me");
        assert_eq!(map.from, "https://a.net/x/");
        assert!(map.archives.is_empty());
        assert_eq!(map.release_ms, 0);
        assert_eq!(map.labels, vec![("clap", "flam")]);
        // The line whose size is no number is passed over.
        assert_eq!(map.recordings.len(), 1);
        assert_eq!(map.recordings[0].bytes, 12);
        assert_eq!(map.recordings[0].file_name(), "a b#1.flac");
        assert_eq!(MapRecording { bytes: 1, path: "a.wav" }.file_name(), "a.wav");

        assert_eq!(map.attack_ms, LOUDNESS_SHORTEST_MS);
        let slow = read("// attack 40\n// release 300\n");
        assert_eq!((slow.attack_ms, slow.release_ms), (40, 300));
        let packed = read("// archive 99 https://a.net/x.zip\n// archive 7 https://a.net/y.zip\n// fetch 12 in/a.wav\n");
        assert_eq!(packed.archives.len(), 2);
        assert_eq!((packed.archives[1].bytes, packed.archives[1].url), (7, "https://a.net/y.zip"));
    }

    // The value of `opcode` in SFZ line `line`, up to the next opcode.
    fn sample_in(line: &str) -> Option<&str> {
        let (_, after) = line.split_once("sample=")?;
        let next = after.find('=')?;
        let (sample, _) = after[..next].rsplit_once(' ')?;
        Some(sample)
    }

    #[test]
    fn every_map_says_everything_and_plays_exactly_what_it_fetches() {
        for map in all() {
            assert_eq!(presets::name_problem(map.name), None, "{}", map.name);
            let free = map.license.starts_with("CC0") || map.license == "Public domain";
            assert!(free || map.license.starts_with("CC BY "), "{}", map.name);
            assert!(!map.credit.is_empty(), "{}", map.name);
            if map.archives.is_empty() {
                assert!(map.from.starts_with("https://") && map.from.ends_with('/'), "{}", map.name);
            }
            for archive in &map.archives {
                assert!(archive.url.starts_with("https://") && archive.bytes > 0, "{}", map.name);
            }
            assert_eq!(map.role == Role::Drums, map.release_ms == 0, "{}", map.name);
            assert_eq!(map.text.matches("\n// fetch ").count(), map.recordings.len(), "{}", map.name);
            assert_eq!(map.text.matches("\n// label ").count(), map.labels.len(), "{}", map.name);
            for (pad, label) in &map.labels {
                assert!(pad_named(pad).is_some(), "{} {pad}", map.name);
                assert_eq!(kit_file::shown_text(label, kit_file::MOST_LABEL_CHARS).as_deref(), Some(*label));
            }

            let mut fetched = HashSet::new();
            for recording in &map.recordings {
                assert!(recording.bytes > 0);
                assert!(!recording.path.contains(['"', '\\', '\t']), "{}", recording.path);
                assert!(!recording.path.starts_with('/') && !recording.path.contains(".."), "{}", recording.path);
                assert!(fetched.insert(recording.file_name()), "{} twice in {}", recording.file_name(), map.name);
            }
            let mut played = HashSet::new();
            for line in map.text.lines().filter(|line| line.starts_with("<region>")) {
                played.insert(sample_in(line).unwrap());
            }
            assert_eq!(fetched, played, "{}", map.name);
        }
    }

    #[test]
    fn no_two_maps_share_a_name() {
        let mut names = HashSet::new();
        for map in all() {
            assert!(names.insert(map.name.to_lowercase()), "{} comes twice", map.name);
        }
    }
}
