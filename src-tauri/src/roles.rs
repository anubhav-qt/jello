// Roles (docs/design.md#sketch): what part of a band a sound plays, so the
// Sketch tab can list its sounds in groups (Keys, Organs and pads, Leads,
// Bass, Guitar, Drums) and play each a phrase that suits it.
//
// A preset file may say its role on a line of its own, `role = "bass"`.
// One that says none is guessed from the words in its name, and is Keys
// when no word fits. A drum kit in the Instruments folder is Drums; any
// other instrument a preset already plays is left out, since the preset
// shows it, and the rest are Keys.

use std::fs;
use std::path::Path;

use serde::Serialize;
use toml::Table;

use crate::instruments;
use crate::kit_file;
use crate::presets;
use crate::sound_file::sound_of;
use crate::sound_profile::SoundProfile;
use crate::starters;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Keys,
    Pads,
    Leads,
    Bass,
    Guitar,
    Drums,
}

// The name a role line uses for each role a preset can have. Drums are
// kits, never presets.
const PRESET_ROLES: [(Role, &str); 5] = [
    (Role::Keys, "keys"),
    (Role::Pads, "pads"),
    (Role::Leads, "leads"),
    (Role::Bass, "bass"),
    (Role::Guitar, "guitar"),
];

// The words in a preset's name that tell its role, tried in this order, so
// "Electric Lead" is a guitar and "Pink Floyd Strings" a pad.
const NAME_WORDS: [(Role, &[&str]); 5] = [
    (Role::Guitar, &["guitar", "electric", "acoustic"]),
    (Role::Bass, &["bass"]),
    (Role::Pads, &["organ", "pad", "strings", "choir", "drone"]),
    (Role::Leads, &["lead", "solo", "pluck"]),
    (Role::Keys, &["keys", "piano", "rhodes", "epiano"]),
];

// The name of the line a preset file says its role on.
const ROLE_LINE: &str = "role";

impl Role {
    // The word a role line uses for this role.
    pub fn word(self) -> &'static str {
        for (role, word) in PRESET_ROLES {
            if role == self {
                return word;
            }
        }
        "drums"
    }

    // The role `word` names, or None.
    pub fn called(word: &str) -> Option<Role> {
        if word == Role::Drums.word() {
            return Some(Role::Drums);
        }
        for (role, role_word) in PRESET_ROLES {
            if word == role_word {
                return Some(role);
            }
        }
        None
    }
}

// One sound the Sketch tab lists.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SketchSound {
    pub name: String,
    pub role: Role,
    // True for an instrument, false for a preset.
    pub instrument: bool,
}

// The role the text of preset file `text` says on its role line, if it has
// a role line naming one.
pub fn written_role(text: &str) -> Option<Role> {
    let Ok(table) = text.parse::<Table>() else {
        return None;
    };
    let word = table.get(ROLE_LINE)?.as_str()?;
    let word = word.trim().to_lowercase();
    for (role, role_word) in PRESET_ROLES {
        if word == role_word {
            return Some(role);
        }
    }
    None
}

// The role a preset called `name` gets from its name: the first role one of
// its words tells, or Keys. A word counts with or without an "s" on the
// end.
pub fn guessed_role(name: &str) -> Role {
    let lower = name.to_lowercase();
    let mut words = Vec::new();
    for word in lower.split(|letter: char| !letter.is_alphanumeric()) {
        if !word.is_empty() {
            words.push(word);
        }
    }
    for (role, role_words) in NAME_WORDS {
        for word in &words {
            let singular = word.strip_suffix('s').unwrap_or(word);
            let matches = role_words.contains(word) || role_words.contains(&singular);
            if matches {
                return role;
            }
        }
    }
    Role::Keys
}

// The role of preset `name` whose file reads `text`.
pub fn preset_role(name: &str, text: &str) -> Role {
    match written_role(text) {
        Some(role) => role,
        None => guessed_role(name),
    }
}

// `text`, a sound file Jello just wrote, with a role line for `role` after
// its first line, the heading. The role line comes before any [heading],
// so it stays outside every group.
pub fn with_role_line(text: &str, role: Role) -> String {
    let line = format!("{ROLE_LINE} = \"{}\"\n", role.word());
    match text.split_once('\n') {
        Some((heading, rest)) => format!("{heading}\n{line}{rest}"),
        None => format!("{text}\n{line}"),
    }
}

// Whether the instrument in `folder`, called `name`, is a drum kit: it has a
// kit.toml, or it is a drums starter.
fn is_kit(folder: &Path, name: &str) -> bool {
    if folder.join(kit_file::FILE_NAME).is_file() {
        return true;
    }
    for starter in starters::all() {
        if starter.drums && starter.name == name {
            return true;
        }
    }
    false
}

// Every sound the Sketch tab lists: each readable preset in `sounds`, then
// each instrument in `instruments_folder` (none if it is unknown) that is a
// kit or that no preset plays. Presets come in name order, then instruments
// in name order.
pub fn sketch_sounds(sounds: &Path, instruments_folder: Option<&Path>) -> Vec<SketchSound> {
    let mut listed = Vec::new();
    let mut played = Vec::new();
    for preset in presets::list(sounds, None) {
        if !preset.readable {
            continue;
        }
        let path = sounds.join(format!("{}.sound", preset.name));
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(sound) = sound_of(&text, &SoundProfile::new()) {
            for instrument in sound.instruments.into_iter().flatten() {
                played.push(instrument);
            }
        }
        listed.push(SketchSound {
            role: preset_role(&preset.name, &text),
            name: preset.name,
            instrument: false,
        });
    }

    let Some(folder) = instruments_folder else {
        return listed;
    };
    for name in instruments::names_in(folder) {
        let kit = is_kit(&folder.join(&name), &name);
        if !kit && played.contains(&name) {
            continue;
        }
        let mut role = Role::Keys;
        if kit {
            role = Role::Drums;
        }
        listed.push(SketchSound {
            name,
            role,
            instrument: true,
        });
    }
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::presets::test_folder;
    use crate::sound_file::text_of;

    #[test]
    fn a_role_line_names_the_role() {
        assert_eq!(written_role("role = \"bass\"\n"), Some(Role::Bass));
        assert_eq!(written_role("role = \" Pads \"\n"), Some(Role::Pads));
        assert_eq!(written_role("tuning_hz = 440\n"), None);
        assert_eq!(written_role("role = \"drums\"\n"), None);
        assert_eq!(written_role("role = \"tuba\"\n"), None);
        assert_eq!(written_role("role = 3\n"), None);
        assert_eq!(written_role("not toml ["), None);
        // A role inside a group is not the file's role.
        assert_eq!(written_role("[filter]\nrole = \"bass\"\n"), None);
    }

    #[test]
    fn names_tell_roles_in_order_and_keys_is_left() {
        assert_eq!(guessed_role("Electric Lead"), Role::Guitar);
        assert_eq!(guessed_role("Acoustic Guitar"), Role::Guitar);
        assert_eq!(guessed_role("Pink Floyd Bass"), Role::Bass);
        assert_eq!(guessed_role("Pink Floyd Strings"), Role::Pads);
        assert_eq!(guessed_role("Prism Drift - warm cosmic pad"), Role::Pads);
        assert_eq!(guessed_role("Arctic Monkeys Organ"), Role::Pads);
        assert_eq!(guessed_role("YOASOBI Lead"), Role::Leads);
        assert_eq!(guessed_role("Grand Piano"), Role::Keys);
        assert_eq!(guessed_role("Glass"), Role::Keys);
        assert_eq!(guessed_role(""), Role::Keys);
        // Whole words only: "bassoon" is not a bass, "Pads" is a pad.
        assert_eq!(guessed_role("Bassoon"), Role::Keys);
        assert_eq!(guessed_role("Night Pads"), Role::Pads);
        assert_eq!(guessed_role("BASS_low"), Role::Bass);
    }

    #[test]
    fn a_role_line_wins_over_the_name() {
        assert_eq!(preset_role("Bass thing", "role = \"leads\"\n"), Role::Leads);
        assert_eq!(preset_role("Bass thing", "role = \"tuba\"\n"), Role::Bass);
    }

    #[test]
    fn a_role_line_goes_after_the_heading_and_outside_every_group() {
        let text = text_of(&SoundProfile::new().sound());
        let with_role = with_role_line(&text, Role::Guitar);
        assert!(with_role.starts_with("# A Jello sound."));
        assert_eq!(written_role(&with_role), Some(Role::Guitar));
        let new_song = SoundProfile::new();
        assert_eq!(sound_of(&with_role, &new_song), sound_of(&text, &new_song));
        assert_eq!(written_role(&with_role_line("", Role::Bass)), Some(Role::Bass));
    }

    #[test]
    fn every_role_s_word_reads_back_as_that_role() {
        for (role, word) in PRESET_ROLES {
            assert_eq!(role.word(), word);
            assert_eq!(written_role(&format!("role = \"{word}\"")), Some(role));
        }
        assert_eq!(Role::Drums.word(), "drums");
        assert_eq!(Role::called("bass"), Some(Role::Bass));
        assert_eq!(Role::called("drums"), Some(Role::Drums));
        assert_eq!(Role::called("tuba"), None);
    }

    #[test]
    fn the_sketch_lists_presets_kits_and_instruments_no_preset_plays() {
        let sounds = test_folder("roles-sounds");
        let kits = test_folder("roles-instruments");
        let mut piano = SoundProfile::new().sound();
        piano.instruments[0] = Some(String::from("Played Piano"));
        presets::save(&sounds, "Grand Piano", &piano).unwrap();
        let bass = with_role_line(&text_of(&SoundProfile::new().sound()), Role::Bass);
        fs::write(sounds.join("Low thing.sound"), bass).unwrap();
        fs::write(sounds.join("Broken.sound"), "not toml [").unwrap();
        fs::create_dir_all(kits.join("Played Piano")).unwrap();
        fs::create_dir_all(kits.join("Harp")).unwrap();
        fs::create_dir_all(kits.join("Garage Kit")).unwrap();
        fs::write(kits.join("Garage Kit").join(kit_file::FILE_NAME), "").unwrap();
        fs::create_dir_all(kits.join("AVL Black Pearl")).unwrap();
        fs::create_dir_all(kits.join(".hidden")).unwrap();

        let listed = sketch_sounds(&sounds, Some(&kits));
        let mut seen = Vec::new();
        for sound in &listed {
            seen.push((sound.name.as_str(), sound.role, sound.instrument));
        }
        assert_eq!(
            seen,
            vec![
                ("Grand Piano", Role::Keys, false),
                ("Low thing", Role::Bass, false),
                ("AVL Black Pearl", Role::Drums, true),
                ("Garage Kit", Role::Drums, true),
                ("Harp", Role::Keys, true),
            ]
        );

        assert_eq!(sketch_sounds(&sounds, None).len(), 2);
        let missing = test_folder("roles-missing").join("gone");
        assert!(sketch_sounds(&missing, Some(&missing)).is_empty());
    }
}
