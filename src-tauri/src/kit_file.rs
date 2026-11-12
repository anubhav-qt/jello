// A drum kit's own notes (docs/design.md#drum-families): kit.toml, beside
// the kit's recordings in its instrument folder, says what the folder's
// files can't. Each pad's label, the drum it really is in this kit ("gong"
// on the china pad), each pad's choke group, and who made the recordings
// under what license:
//
//   credit = "Versilian Studios, Sam Gossner"
//   license = "CC0 1.0"
//
//   [labels]
//   kick = "bass drum"
//   china = "gong"
//
//   [groups]
//   "closed hat" = 1
//   "open hat" = 1
//
// Every part may be left out: a pad with no label is called by its own
// name, and a pad with no group keeps the group a new song gives it. A
// label too long, empty or with odd characters, a group out of range, and
// a pad name that isn't one are passed over. Song files still call the
// pads by their own names, so a groove plays on any kit.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use toml::{Table, Value};

use crate::drums::{DRUM_MOST_GROUP, DRUM_PAD_COUNT, Drums, PAD_NAMES, pad_named};
use crate::instruments;

pub const FILE_NAME: &str = "kit.toml";

const CREDIT: &str = "credit";
const LICENSE: &str = "license";
const LABELS: &str = "labels";
const GROUPS: &str = "groups";

// The longest label, in characters: it has to fit on a key.
pub const MOST_LABEL_CHARS: usize = 24;

// The longest credit or license kept, in characters.
const MOST_CREDIT_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct KitFile {
    // In pad order.
    pub labels: [String; DRUM_PAD_COUNT],
    pub groups: [u32; DRUM_PAD_COUNT],
    pub credit: Option<String>,
    pub license: Option<String>,
}

impl KitFile {
    // A kit with no kit.toml: every pad called by its own name, in the
    // groups of a new song.
    pub fn plain() -> KitFile {
        let new_song = Drums::new();
        let mut groups = [0; DRUM_PAD_COUNT];
        for (pad, settings) in new_song.pads.iter().enumerate() {
            groups[pad] = settings.group;
        }
        KitFile {
            labels: PAD_NAMES.map(String::from),
            groups,
            credit: None,
            license: None,
        }
    }

    // The pad `name` calls: a pad's own name ("china"), or else its label
    // in this kit ("gong"), ignoring case and the spaces around it. None
    // for neither.
    pub fn pad_called(&self, name: &str) -> Option<usize> {
        if let Some(pad) = pad_named(name) {
            return Some(pad);
        }
        let wanted = name.trim().to_lowercase();
        for (pad, label) in self.labels.iter().enumerate() {
            if label.to_lowercase() == wanted {
                return Some(pad);
            }
        }
        None
    }

    // The file's text, as `read` reads it back. Only labels that differ
    // from their pad's name and groups that differ from a new song's are
    // written.
    pub fn text(&self) -> String {
        let plain = KitFile::plain();
        let mut file = Table::new();
        if let Some(credit) = &self.credit {
            file.insert(String::from(CREDIT), Value::String(credit.clone()));
        }
        if let Some(license) = &self.license {
            file.insert(String::from(LICENSE), Value::String(license.clone()));
        }
        let mut labels = Table::new();
        let mut groups = Table::new();
        for pad in 0..DRUM_PAD_COUNT {
            let name = String::from(PAD_NAMES[pad]);
            if self.labels[pad] != plain.labels[pad] {
                labels.insert(name.clone(), Value::String(self.labels[pad].clone()));
            }
            if self.groups[pad] != plain.groups[pad] {
                groups.insert(name, Value::Integer(i64::from(self.groups[pad])));
            }
        }
        if !labels.is_empty() {
            file.insert(String::from(LABELS), Value::Table(labels));
        }
        if !groups.is_empty() {
            file.insert(String::from(GROUPS), Value::Table(groups));
        }
        file.to_string()
    }
}

// Every kit file read so far, by instrument name. The keys ask for the
// picked kit's labels at each press, so each is read once and kept.
fn shelf() -> &'static Mutex<HashMap<String, KitFile>> {
    static SHELF: OnceLock<Mutex<HashMap<String, KitFile>>> = OnceLock::new();
    SHELF.get_or_init(|| Mutex::new(HashMap::new()))
}

// The kit file of instrument `name` in the Instruments folder, or a plain
// one for no name or one with none.
pub fn of_kit(name: Option<&str>) -> KitFile {
    let Some(name) = name else {
        return KitFile::plain();
    };
    if let Some(found) = shelf().lock().unwrap().get(name) {
        return found.clone();
    }
    let Some(folder) = instruments::folder_of(name) else {
        return KitFile::plain();
    };
    let kit = read(&folder);
    shelf().lock().unwrap().insert(String::from(name), kit.clone());
    kit
}

// Forgets every kit file read, so the next ask reads it again: the kit
// pickers do this as they open, and a starter kit once it is fetched.
pub fn forget_all() {
    shelf().lock().unwrap().clear();
}

// The kit.toml of the kit in `folder`, or a plain one if it has none or
// it can't be read.
pub fn read(folder: &Path) -> KitFile {
    let Ok(text) = fs::read_to_string(folder.join(FILE_NAME)) else {
        return KitFile::plain();
    };
    from_text(&text)
}

// A kit file from its text. Text that isn't TOML gives a plain kit.
pub fn from_text(text: &str) -> KitFile {
    let mut kit = KitFile::plain();
    let Ok(file) = text.parse::<Table>() else {
        return kit;
    };
    kit.credit = plain_text_in(&file, CREDIT, MOST_CREDIT_CHARS);
    kit.license = plain_text_in(&file, LICENSE, MOST_CREDIT_CHARS);

    if let Some(Value::Table(labels)) = file.get(LABELS) {
        for (name, value) in labels {
            let Some(pad) = pad_named(name) else {
                continue;
            };
            if let Some(label) = plain_label(value) {
                kit.labels[pad] = label;
            }
        }
    }
    if let Some(Value::Table(groups)) = file.get(GROUPS) {
        for (name, value) in groups {
            let Some(pad) = pad_named(name) else {
                continue;
            };
            let Value::Integer(group) = value else {
                continue;
            };
            if *group < 0 || *group > i64::from(DRUM_MOST_GROUP) {
                continue;
            }
            kit.groups[pad] = *group as u32;
        }
    }
    kit
}

// The text under `key`, trimmed, if it is text of at most `most`
// characters with no control characters and not empty.
fn plain_text_in(file: &Table, key: &str, most: usize) -> Option<String> {
    let Some(Value::String(text)) = file.get(key) else {
        return None;
    };
    shown_text(text, most)
}

fn plain_label(value: &Value) -> Option<String> {
    let Value::String(label) = value else {
        return None;
    };
    shown_text(label, MOST_LABEL_CHARS)
}

// `text` trimmed, or None if that is empty, longer than `most` characters
// or has a control character, like a line break.
pub fn shown_text(text: &str, most: usize) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().count() > most {
        return None;
    }
    if trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(String::from(trimmed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(name: &str) -> usize {
        pad_named(name).unwrap()
    }

    #[test]
    fn a_kit_with_no_file_calls_its_pads_by_their_names() {
        let folder = crate::presets::test_folder("kit-file-none");
        fs::create_dir_all(&folder).unwrap();
        let kit = read(&folder);
        assert_eq!(kit, KitFile::plain());
        assert_eq!(kit.labels[pad("china")], "china");
        assert_eq!(kit.groups[pad("open hat")], 1);
        assert_eq!(kit.groups[pad("kick")], 0);
        assert_eq!(kit.credit, None);
    }

    #[test]
    fn labels_groups_and_credit_are_read() {
        let text = r#"
            credit = "Sam Gossner"
            license = "CC0 1.0"

            [labels]
            china = "gong"
            Closed_Hat = "muted frame"

            [groups]
            "open hat" = 0
            "ride" = 3
        "#;
        let kit = from_text(text);
        assert_eq!(kit.labels[pad("china")], "gong");
        assert_eq!(kit.labels[pad("closed hat")], "muted frame");
        assert_eq!(kit.labels[pad("kick")], "kick");
        assert_eq!(kit.groups[pad("open hat")], 0);
        assert_eq!(kit.groups[pad("ride")], 3);
        assert_eq!(kit.groups[pad("closed hat")], 1);
        assert_eq!(kit.credit.as_deref(), Some("Sam Gossner"));
        assert_eq!(kit.license.as_deref(), Some("CC0 1.0"));
    }

    #[test]
    fn wrong_values_are_passed_over_one_by_one() {
        let long = "x".repeat(MOST_LABEL_CHARS + 1);
        let text = format!(
            r#"
            credit = 5
            [labels]
            kick = "{long}"
            snare = "   "
            rim = "two\nlines"
            cowbell = "cowbell"
            clap = 7
            tambourine = "  shaker  "
            [groups]
            kick = 9
            snare = -1
            rim = "two"
            clap = 4
        "#
        );
        let kit = from_text(&text);
        assert_eq!(kit.labels[pad("kick")], "kick");
        assert_eq!(kit.labels[pad("snare")], "snare");
        assert_eq!(kit.labels[pad("rim")], "rim");
        assert_eq!(kit.labels[pad("clap")], "clap");
        assert_eq!(kit.labels[pad("tambourine")], "shaker");
        assert_eq!(kit.groups[pad("kick")], 0);
        assert_eq!(kit.groups[pad("snare")], 0);
        assert_eq!(kit.groups[pad("rim")], 0);
        assert_eq!(kit.groups[pad("clap")], 4);
        assert_eq!(kit.credit, None);
    }

    #[test]
    fn a_label_of_exactly_the_most_characters_is_kept() {
        let longest = "\u{e9}".repeat(MOST_LABEL_CHARS);
        let kit = from_text(&format!("[labels]\nkick = \"{longest}\"\n"));
        assert_eq!(kit.labels[pad("kick")], longest);
    }

    #[test]
    fn text_that_is_not_toml_gives_a_plain_kit() {
        assert_eq!(from_text("[labels\nkick = gong"), KitFile::plain());
        assert_eq!(from_text(""), KitFile::plain());
        assert_eq!(from_text("labels = 3"), KitFile::plain());
    }

    #[test]
    fn a_kit_s_text_reads_back_the_same() {
        let mut kit = KitFile::plain();
        kit.labels[pad("china")] = String::from("gong");
        kit.labels[pad("ride")] = String::from("high \"bongo\"");
        kit.groups[pad("open hat")] = 0;
        kit.groups[pad("crash")] = 2;
        kit.credit = Some(String::from("S. Christian Collins"));
        kit.license = Some(String::from("CC BY-SA 4.0"));
        let text = kit.text();
        assert_eq!(from_text(&text), kit);
        assert!(!text.contains("kick"));
    }

    #[test]
    fn a_pad_is_called_by_its_name_or_its_label() {
        let kit = from_text("[labels]\nchina = \"Gong\"\nkick = \"snare\"\n");
        assert_eq!(kit.pad_called("china"), Some(pad("china")));
        assert_eq!(kit.pad_called("  gong "), Some(pad("china")));
        assert_eq!(kit.pad_called("GONG"), Some(pad("china")));
        assert_eq!(kit.pad_called("closed_hat"), Some(pad("closed hat")));
        // A pad's own name wins over another pad's label.
        assert_eq!(kit.pad_called("snare"), Some(pad("snare")));
        assert_eq!(kit.pad_called("bongo"), None);
        assert_eq!(kit.pad_called(""), None);
    }

    #[test]
    fn a_plain_kit_s_text_is_empty() {
        assert_eq!(KitFile::plain().text().trim(), "");
    }
}
