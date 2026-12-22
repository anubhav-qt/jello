// How every sound Jello offers feels, like warm or bright: the groups the
// Instruments page shows them in (docs/design.md#instruments-page). A
// sound's place comes from what it is and from measuring its clip: how sharp
// it is to the ear and how fast it fades. A sound not named here is the
// player's own.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Feel {
    Deep,
    Warm,
    Dreamy,
    Breathy,
    Bold,
    Bright,
    Plucky,
    Sparkly,
    // Drum kits, and only those.
    Punchy,
    Yours,
}

impl Feel {
    // Its word, as the page and the agent have it.
    pub fn word(self) -> &'static str {
        match self {
            Feel::Deep => "deep",
            Feel::Warm => "warm",
            Feel::Dreamy => "dreamy",
            Feel::Breathy => "breathy",
            Feel::Bold => "bold",
            Feel::Bright => "bright",
            Feel::Plucky => "plucky",
            Feel::Sparkly => "sparkly",
            Feel::Punchy => "punchy",
            Feel::Yours => "yours",
        }
    }
}

// Every feel, in the order the page shows them: from dark to bright, then
// the drums, then the player's own.
pub const ORDER: [Feel; 10] = [
    Feel::Deep,
    Feel::Warm,
    Feel::Dreamy,
    Feel::Breathy,
    Feel::Bold,
    Feel::Bright,
    Feel::Plucky,
    Feel::Sparkly,
    Feel::Punchy,
    Feel::Yours,
];

const SOUNDS: [(Feel, &[&str]); 9] = [
    (
        Feel::Deep,
        &["Black Bass", "Blue Bass", "Flatwound Bass", "Muted Bass", "Pink Floyd Bass", "Upright Bass"],
    ),
    (
        Feel::Warm,
        &[
            "French Horn",
            "Kawai Grand",
            "Knight Upright Piano",
            "Marimba",
            "Percussive Organ",
            "Pianet T",
            "Rhodes Mark I",
            "Soft Organ",
            "Tame Impala Keys",
        ],
    ),
    (
        Feel::Dreamy,
        &[
            "Cello Bowed",
            "Choir Ah",
            "Choir Oo",
            "FM Bell Piano",
            "Harp",
            "Pink Floyd Organ",
            "Strings",
            "Strings Tremolo",
        ],
    ),
    (
        Feel::Breathy,
        &[
            "Alto Recorder",
            "Baritone Sax",
            "Bass Recorder",
            "Concert Flute",
            "Harmonica",
            "Renaissance Organ",
            "Saxello",
            "Soprano Recorder",
            "Soprano Sax",
        ],
    ),
    (
        Feel::Bold,
        &[
            "Brass",
            "Brass Short",
            "Church Organ",
            "Electric Crunch",
            "Electric Lead",
            "Electric Metal",
            "Trombone",
            "Trumpet",
            "Trumpet Muted",
            "Tuba",
        ],
    ),
    (
        Feel::Bright,
        &["Electric Clean", "FM Piano", "Harpsichord", "Steinway Grand", "YOASOBI Grand", "YOASOBI Keys"],
    ),
    (
        Feel::Plucky,
        &[
            "Acoustic Guitar",
            "Cello Plucked",
            "Dan Tranh",
            "Psaltery Plucked",
            "Sitar",
            "Strings Plucked",
            "Strings Short",
            "Strumstick",
        ],
    ),
    (Feel::Sparkly, &["Balafon", "Glockenspiel", "Kalimba", "Tubular Bells", "Xylophone"]),
    (
        Feel::Punchy,
        &[
            "AVL Black Pearl",
            "Big Drums",
            "Dry 60s Kit",
            "Electronic Drums",
            "Hand Drums",
            "Rock Kit",
            "Room Kit",
            "Taiko Drums",
            "Vintage Kit",
        ],
    ),
];

// How the sound called `name` feels.
pub fn feel_of(name: &str) -> Feel {
    for (feel, names) in SOUNDS {
        if names.contains(&name) {
            return feel;
        }
    }
    Feel::Yours
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::guitar;
    use crate::presets::{self, test_folder};
    use crate::sound_packs;
    use crate::starters;

    #[test]
    fn every_sound_jello_offers_has_a_feel() {
        for starter in starters::all() {
            assert_ne!(feel_of(starter.name), Feel::Yours, "{}", starter.name);
            assert_eq!(starter.drums, feel_of(starter.name) == Feel::Punchy, "{}", starter.name);
        }

        // The presets it comes with, each saved as if all instruments were there.
        let sounds = test_folder("feels");
        let instruments = test_folder("feels-instruments");
        for starter in starters::all() {
            std::fs::create_dir_all(instruments.join(starter.name)).unwrap();
        }
        guitar::save_presets(&sounds).unwrap();
        sound_packs::save_presets(&sounds, &instruments).unwrap();
        let saved = presets::list(&sounds, None);
        assert!(!saved.is_empty());
        for preset in saved {
            assert_ne!(feel_of(&preset.name), Feel::Yours, "{}", preset.name);
        }
        assert_eq!(feel_of("Prism Drift"), Feel::Yours);
    }

    #[test]
    fn no_sound_has_two_feels() {
        let mut named = Vec::new();
        for (_, names) in SOUNDS {
            for name in names {
                assert!(!named.contains(name), "{name} comes twice");
                named.push(*name);
            }
        }
    }

    #[test]
    fn the_order_has_every_feel_once_with_the_player_s_own_last() {
        for (feel, _) in SOUNDS {
            assert_eq!(ORDER.iter().filter(|each| **each == feel).count(), 1);
        }
        assert_eq!(ORDER.len(), SOUNDS.len() + 1);
        assert_eq!(ORDER.last(), Some(&Feel::Yours));
    }
}
