// Sound packs: presets Jello comes with, a few sounds in the spirit of one
// artist each (keys, lead, bass, guitar and so on). Every sound is a plain
// text file in src-tauri/sounds, written as src-tauri/src/sound_file.rs
// says, and built into the app. They are only places to start from: once
// loaded, every value is the song's own to change (docs/adr/0037-presets.md).
//
// A preset holds one track's sound, so echoes and reverb stay in Mix.

use std::fs;
use std::path::Path;

use crate::presets;

// One sound of a pack: the preset's name and its file's text.
struct PackSound {
    name: &'static str,
    text: &'static str,
}

// Builds in the file of the sound called `$name`.
macro_rules! pack_sound {
    ($name:literal) => {
        PackSound {
            name: $name,
            text: include_str!(concat!("../sounds/", $name, ".sound")),
        }
    };
}

const SOUNDS: [PackSound; 15] = [
    pack_sound!("YOASOBI Keys"),
    pack_sound!("YOASOBI Lead"),
    pack_sound!("YOASOBI Pluck"),
    pack_sound!("YOASOBI Bass"),
    pack_sound!("YOASOBI Guitar"),
    pack_sound!("Pink Floyd Organ"),
    pack_sound!("Pink Floyd Strings"),
    pack_sound!("Pink Floyd Lead"),
    pack_sound!("Pink Floyd Bass"),
    pack_sound!("Pink Floyd Guitar"),
    pack_sound!("Arctic Monkeys Guitar"),
    pack_sound!("Arctic Monkeys Riff"),
    pack_sound!("Arctic Monkeys Bass"),
    pack_sound!("Arctic Monkeys Organ"),
    pack_sound!("Arctic Monkeys Keys"),
];

// Saves every pack sound in `folder`, made if it is missing, unless the
// player already has a preset called that, in upper or lower case: theirs
// is never replaced.
pub fn save_presets(folder: &Path) -> Result<(), String> {
    if let Err(error) = fs::create_dir_all(folder) {
        return Err(error.to_string());
    }
    let mut taken = Vec::new();
    for preset in presets::list(folder, None) {
        taken.push(preset.name.to_lowercase());
    }
    for sound in &SOUNDS {
        if taken.contains(&sound.name.to_lowercase()) {
            continue;
        }
        let path = folder.join(format!("{}.sound", sound.name));
        if let Err(error) = fs::write(path, sound.text) {
            return Err(error.to_string());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::engine::{Engine, Kind};
    use crate::modulation::Source;
    use crate::presets::test_folder;
    use crate::sound_file::sound_of;
    use crate::sound_profile::SoundProfile;

    #[test]
    fn every_pack_sound_has_a_name_a_preset_can_have() {
        for sound in &SOUNDS {
            assert_eq!(presets::name_problem(sound.name), None, "{}", sound.name);
        }
    }

    #[test]
    fn no_two_pack_sounds_share_a_name() {
        let mut names = Vec::new();
        for sound in &SOUNDS {
            let name = sound.name.to_lowercase();
            assert!(!names.contains(&name), "{} comes twice", sound.name);
            names.push(name);
        }
    }

    #[test]
    fn every_pack_sound_reads_and_is_not_a_new_song_s_sound() {
        let new_song = SoundProfile::new();
        for sound in &SOUNDS {
            let read = sound_of(sound.text, &new_song).unwrap();
            assert_ne!(read, new_song.sound(), "{} changes nothing", sound.name);
        }
    }

    // A value outside its range would be changed by the engine, so the
    // sound heard would not be the one written in the file.
    #[test]
    fn every_value_in_every_pack_sound_is_within_its_range() {
        for sound in &SOUNDS {
            let read = sound_of(sound.text, &SoundProfile::new()).unwrap();
            let mut engine = Engine::new().unwrap();
            let mut profile = SoundProfile::new();
            profile.take_sound(&mut engine, &read);
            assert_eq!(profile.sound(), read, "{}", sound.name);
        }
    }

    // Left Shift is the vibrato key on every sound.
    #[test]
    fn every_pack_sound_keeps_the_vibrato_key() {
        for sound in &SOUNDS {
            let read = sound_of(sound.text, &SoundProfile::new()).unwrap();
            assert_eq!(read.connections[0].source, Source::Lfo(0), "{}", sound.name);
            assert_eq!(read.connections[0].scaled_by, Source::VibratoKey, "{}", sound.name);
        }
    }

    // A connection with a misspelled source or target is left out when
    // read, so every one written must come back.
    #[test]
    fn every_connection_written_is_read() {
        for sound in &SOUNDS {
            let written = sound.text.matches("[[connections]]").count();
            let read = sound_of(sound.text, &SoundProfile::new()).unwrap();
            let mut used = 0;
            for connection in &read.connections {
                if connection.source != Source::None {
                    used += 1;
                }
            }
            assert_eq!(used, written, "{}", sound.name);
        }
    }

    #[test]
    fn the_guitars_are_strings_through_an_amp() {
        for sound in &SOUNDS {
            let is_guitar = sound.name.ends_with("Guitar") || sound.name.ends_with("Riff");
            if !is_guitar {
                continue;
            }
            let read = sound_of(sound.text, &SoundProfile::new()).unwrap();
            assert_eq!(read.oscillators[0].kind, Kind::String, "{}", sound.name);
            assert!(read.amp.on, "{}", sound.name);
        }
    }

    #[test]
    fn saving_lists_every_pack_sound_as_readable() {
        let folder = test_folder("packs-saved");
        save_presets(&folder).unwrap();
        let listed = presets::list(&folder, None);
        assert_eq!(listed.len(), SOUNDS.len());
        for preset in listed {
            assert!(preset.readable, "{}", preset.name);
        }
    }

    #[test]
    fn a_preset_the_player_already_has_is_never_replaced() {
        let folder = test_folder("packs-kept");
        fs::create_dir_all(&folder).unwrap();
        // Theirs differs only in upper and lower case: on a Mac it is the
        // same file.
        let theirs = folder.join("yoasobi keys.sound");
        fs::write(&theirs, "glide_ms = 77\n").unwrap();

        save_presets(&folder).unwrap();
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "glide_ms = 77\n");
        assert_eq!(presets::list(&folder, None).len(), SOUNDS.len());
    }
}
