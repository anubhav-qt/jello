// Flavors (docs/design.md#sketch): the Sketch tab's quick effects, each one
// of Mix's own effects at settings that give it its character. They switch
// on and off on a track, several at once, and are plain Mix effects
// afterwards, free to change in Compose. A flavor counts as on while the
// track has an effect of its kind at its settings; changed in Compose, it
// is that effect and no longer the flavor.

use serde::Serialize;

use crate::effects::Written;
use crate::engine::{EFFECT_SLOTS, EffectKind, Engine};
use crate::mix::{Mix, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Flavor {
    Room,
    Hall,
    Echo,
    Warm,
    Punch,
    Wide,
}

// Every flavor, in the order the Sketch tab shows them.
pub const FLAVORS: [Flavor; 6] = [Flavor::Room, Flavor::Hall, Flavor::Echo, Flavor::Warm, Flavor::Punch, Flavor::Wide];

// How close a value must be to a flavor's to count as it: a little over
// the rounding of the engine's numbers.
const SAME_WITHIN: f32 = 0.001;

impl Flavor {
    // The word the page uses for it.
    pub fn word(self) -> &'static str {
        match self {
            Flavor::Room => "room",
            Flavor::Hall => "hall",
            Flavor::Echo => "echo",
            Flavor::Warm => "warm",
            Flavor::Punch => "punch",
            Flavor::Wide => "wide",
        }
    }

    pub fn of_word(word: &str) -> Option<Flavor> {
        for flavor in FLAVORS {
            if flavor.word() == word {
                return Some(flavor);
            }
        }
        None
    }

    // Its effect, and the values that differ from that effect's start, as
    // the Mix panel writes them (percents from 0 to 100).
    fn effect(self) -> (EffectKind, Vec<(&'static str, Written)>) {
        match self {
            // A small, short room.
            Flavor::Room => (
                EffectKind::Reverb,
                vec![
                    ("size", Written::Number(30.0)),
                    ("decay_s", Written::Number(0.8)),
                    ("mix", Written::Number(20.0)),
                ],
            ),
            // A big, long hall a little behind the sound.
            Flavor::Hall => (
                EffectKind::Reverb,
                vec![
                    ("size", Written::Number(85.0)),
                    ("decay_s", Written::Number(3.5)),
                    ("pre_delay_ms", Written::Number(20.0)),
                    ("mix", Written::Number(30.0)),
                ],
            ),
            // Repeats half a beat apart, on the song's tempo.
            Flavor::Echo => (
                EffectKind::Delay,
                vec![
                    ("on_beat", Written::Switch(true)),
                    ("left_beats", Written::Number(0.5)),
                    ("right_beats", Written::Number(0.5)),
                    ("feedback", Written::Number(30.0)),
                    ("mix", Written::Number(25.0)),
                ],
            ),
            // Tape saturation with its highs softened.
            Flavor::Warm => (
                EffectKind::Saturation,
                vec![
                    ("drive_db", Written::Number(6.0)),
                    ("curve", Written::Word(String::from("tape"))),
                    ("tone", Written::Number(-0.4)),
                ],
            ),
            // A compressor that lets the start of each note through.
            Flavor::Punch => (
                EffectKind::Compressor,
                vec![
                    ("threshold_db", Written::Number(-18.0)),
                    ("ratio", Written::Number(4.0)),
                    ("attack_ms", Written::Number(20.0)),
                    ("release_ms", Written::Number(120.0)),
                    ("makeup_db", Written::Number(4.0)),
                ],
            ),
            // A chorus spread across left and right.
            Flavor::Wide => (
                EffectKind::Chorus,
                vec![
                    ("depth", Written::Number(30.0)),
                    ("spread", Written::Number(100.0)),
                    ("mix", Written::Number(40.0)),
                ],
            ),
        }
    }
}

// The slot of `track`'s chain that holds `flavor`, if one does.
fn slot_of(mix: &Mix, track: usize, flavor: Flavor) -> Option<usize> {
    let place = Place::Track(track);
    let (kind, settings) = flavor.effect();
    for slot in 0..EFFECT_SLOTS {
        let Ok(effect) = mix.slot(place, slot) else {
            continue;
        };
        if effect.kind != kind {
            continue;
        }
        let mut same = true;
        for (word, written) in &settings {
            let Ok(wanted) = mix.checked_effect_value(place, slot, word, written) else {
                same = false;
                break;
            };
            let index = value_index(kind, word);
            if (effect.values[index] - wanted).abs() > SAME_WITHIN {
                same = false;
            }
        }
        if same {
            return Some(slot);
        }
    }
    None
}

// Where the value called `word` is among the values of an effect of `kind`
// on a track.
fn value_index(kind: EffectKind, word: &str) -> usize {
    let values = crate::effects::values_of(kind, false);
    values.iter().position(|value| value.word == word).unwrap()
}

// The flavors `track` has on, in the order of FLAVORS.
pub fn flavors_on(mix: &Mix, track: usize) -> Vec<Flavor> {
    let mut on = Vec::new();
    for flavor in FLAVORS {
        if slot_of(mix, track, flavor).is_some() {
            on.push(flavor);
        }
    }
    on
}

// Switches `flavor` on `track` on, in its first empty slot, or off, taking
// its effect out. Does nothing if it already is. Fails with every slot full.
pub fn set_flavor(mix: &mut Mix, engine: &mut Engine, track: usize, flavor: Flavor, on: bool) -> Result<(), String> {
    let place = Place::Track(track);
    if mix.chain(place).is_none() {
        return Err(format!("there is no track {}", track + 1));
    }
    let found = slot_of(mix, track, flavor);
    if !on {
        if let Some(slot) = found {
            mix.place_effect(engine, place, slot, EffectKind::None)?;
        }
        return Ok(());
    }
    if found.is_some() {
        return Ok(());
    }

    let chain = mix.chain(place).unwrap();
    let Some(empty) = chain.iter().position(|slot| slot.is_none()) else {
        return Err(format!("the track's {EFFECT_SLOTS} effect slots are full: take one out in Compose's Mix"));
    };
    let (kind, settings) = flavor.effect();
    mix.place_effect(engine, place, empty, kind)?;
    for (word, written) in &settings {
        mix.set_effect_value(engine, place, empty, word, written)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::for_render().unwrap()
    }

    #[test]
    fn a_flavor_goes_on_in_the_first_empty_slot_and_comes_off_again() {
        let mut engine = engine();
        let mut mix = Mix::new(2);
        mix.place_effect(&mut engine, Place::Track(1), 0, EffectKind::Eq).unwrap();

        set_flavor(&mut mix, &mut engine, 1, Flavor::Hall, true).unwrap();
        assert_eq!(mix.slot(Place::Track(1), 1).unwrap().kind, EffectKind::Reverb);
        assert_eq!(flavors_on(&mix, 1), vec![Flavor::Hall]);
        assert_eq!(flavors_on(&mix, 0), Vec::new());

        set_flavor(&mut mix, &mut engine, 1, Flavor::Hall, false).unwrap();
        assert!(mix.slot(Place::Track(1), 1).is_err());
        assert_eq!(mix.slot(Place::Track(1), 0).unwrap().kind, EffectKind::Eq);
        assert_eq!(flavors_on(&mix, 1), Vec::new());
    }

    #[test]
    fn every_flavor_stacks_and_each_is_told_apart() {
        let mut engine = engine();
        let mut mix = Mix::new(1);
        for flavor in FLAVORS {
            set_flavor(&mut mix, &mut engine, 0, flavor, true).unwrap();
        }
        assert_eq!(flavors_on(&mix, 0), FLAVORS.to_vec());
        set_flavor(&mut mix, &mut engine, 0, Flavor::Room, false).unwrap();
        let mut left = FLAVORS.to_vec();
        left.remove(0);
        assert_eq!(flavors_on(&mix, 0), left);
    }

    #[test]
    fn switching_twice_changes_nothing_more() {
        let mut engine = engine();
        let mut mix = Mix::new(1);
        set_flavor(&mut mix, &mut engine, 0, Flavor::Echo, true).unwrap();
        set_flavor(&mut mix, &mut engine, 0, Flavor::Echo, true).unwrap();
        assert!(mix.slot(Place::Track(0), 1).is_err());
        set_flavor(&mut mix, &mut engine, 0, Flavor::Warm, false).unwrap();
        assert_eq!(flavors_on(&mix, 0), vec![Flavor::Echo]);
    }

    #[test]
    fn a_changed_flavor_is_just_its_effect() {
        let mut engine = engine();
        let mut mix = Mix::new(1);
        set_flavor(&mut mix, &mut engine, 0, Flavor::Room, true).unwrap();
        mix.set_effect_value(&mut engine, Place::Track(0), 0, "mix", &Written::Number(70.0)).unwrap();
        assert_eq!(flavors_on(&mix, 0), Vec::new());
        // Off leaves the changed effect alone.
        set_flavor(&mut mix, &mut engine, 0, Flavor::Room, false).unwrap();
        assert_eq!(mix.slot(Place::Track(0), 0).unwrap().kind, EffectKind::Reverb);
    }

    #[test]
    fn a_full_chain_or_a_missing_track_refuses() {
        let mut engine = engine();
        let mut mix = Mix::new(1);
        for slot in 0..EFFECT_SLOTS {
            mix.place_effect(&mut engine, Place::Track(0), slot, EffectKind::Gate).unwrap();
        }
        assert!(set_flavor(&mut mix, &mut engine, 0, Flavor::Wide, true).is_err());
        assert!(set_flavor(&mut mix, &mut engine, 0, Flavor::Wide, false).is_ok());
        assert!(set_flavor(&mut mix, &mut engine, 3, Flavor::Wide, true).is_err());
    }

    #[test]
    fn every_flavor_has_a_word_that_reads_back() {
        for flavor in FLAVORS {
            assert_eq!(Flavor::of_word(flavor.word()), Some(flavor));
        }
        assert_eq!(Flavor::of_word("Room"), None);
        assert_eq!(Flavor::of_word(""), None);
    }
}
