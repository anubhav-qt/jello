// The phrase a sound plays when the Sketch tab's sound column is clicked
// (docs/design.md#sketch): about a bar, in the keys' scale and octave, one
// that suits its role. Keys play three chords, pads two long ones, leads a
// quick run up and down, bass root, root, fifth and octave from the lowest
// home note, a guitar strums its first shape twice, and drums play a bar of
// kick, hat and snare.
//
// Every press names a key the keys play right now, so the phrase is heard
// and lit just as the player's own presses are (src/phrases.rs).

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::drums::pad_named;
use crate::guitar::STRUM_DOWN_KEY;
use crate::key_map::KeyMap;
use crate::roles::Role;
use crate::scales::Scale;

// How long a short press is held, in beats: a little under its beat, so
// the next press starts clean.
const SHORT_HOLD: f64 = 0.45;
const BEAT_HOLD: f64 = 0.9;
const PAD_HOLD: f64 = 1.9;
const DRUM_HOLD: f64 = 0.1;

// How far the steps of each phrase go from the home note, counted in the
// scale's notes.
const LEAD_STEPS: [usize; 9] = [0, 1, 2, 3, 4, 3, 2, 1, 0];
const KEYS_CHORDS: [usize; 3] = [0, 3, 4];
const PAD_CHORDS: [usize; 2] = [0, 3];

// The bass's notes, in half steps above home: root, root, fifth, octave.
const BASS_HALF_STEPS: [u8; 4] = [0, 0, 7, 12];

// A chord's notes, counted from its own lowest: every other note of the
// scale.
const CHORD_STEPS: [usize; 3] = [0, 2, 4];

// One press: the key, when it goes down and how long it is held, in beats.
struct Press {
    key: String,
    start: f64,
    hold: f64,
}

// One key the keys play a single note on, and its note.
struct NoteKey {
    note: u8,
    key: String,
}

// The phrase `role` plays on `key_map`'s keys, in beats, as
// phrases::phrase_of takes it, in `scale` if one is picked. None when the
// keys play nothing it needs: no notes without a scale, no shapes on a
// guitar, no kick on a kit.
pub fn phrase_for(role: Role, key_map: &KeyMap, scale: Option<Scale>) -> Option<Value> {
    let presses = match role {
        Role::Drums => drum_presses(key_map)?,
        Role::Guitar => guitar_presses(key_map)?,
        Role::Leads => lead_presses(key_map, scale)?,
        Role::Bass => bass_presses(key_map, scale)?,
        Role::Keys => chord_presses(key_map, scale, &KEYS_CHORDS, 1.5, 1.4)?,
        Role::Pads => chord_presses(key_map, scale, &PAD_CHORDS, 2.0, PAD_HOLD)?,
    };
    let mut written = Vec::new();
    for press in presses {
        written.push(json!({"key": press.key, "start": press.start, "hold": press.hold}));
    }
    Some(json!({"unit": "beats", "presses": written}))
}

// The keys' single notes from low to high, one key each (the first by name
// when several play the same note), only those in `scale`'s core if it
// has any on the keys, and where home is among them: the lowest on the
// scale's tonic, or the lowest note. None when no key plays a single note.
fn scale_keys(key_map: &KeyMap, scale: Option<Scale>) -> Option<(Vec<NoteKey>, usize)> {
    let mut by_note: HashMap<u8, String> = HashMap::new();
    for (key, note) in key_map.note_keys() {
        let keep = match by_note.get(&note) {
            Some(kept) => key < *kept,
            None => true,
        };
        if keep {
            by_note.insert(note, key);
        }
    }
    let mut notes: Vec<u8> = by_note.keys().copied().collect();
    notes.sort();
    if let Some(scale) = scale {
        let in_scale: Vec<u8> = notes.iter().copied().filter(|note| scale.holds_in_core(*note)).collect();
        if !in_scale.is_empty() {
            notes = in_scale;
        }
    }
    if notes.is_empty() {
        return None;
    }

    let mut tonic = None;
    if let Some(scale) = scale {
        tonic = Some(scale.tonic);
    }
    let home = home_of(&notes, tonic);
    let mut keys = Vec::new();
    for note in notes {
        let key = by_note[&note].clone();
        keys.push(NoteKey { note, key });
    }
    Some((keys, home))
}

// Where the lowest of `notes` (low to high) on `tonic` is, or 0 for the
// lowest note when none is or there is no tonic.
fn home_of(notes: &[u8], tonic: Option<u8>) -> usize {
    let Some(tonic) = tonic else {
        return 0;
    };
    for (place, note) in notes.iter().enumerate() {
        if note % 12 == tonic % 12 {
            return place;
        }
    }
    0
}

// The key `steps` notes above `home`, or the highest key if the keys end
// before that.
fn key_at(keys: &[NoteKey], home: usize, steps: usize) -> String {
    let place = (home + steps).min(keys.len() - 1);
    keys[place].key.clone()
}

// The key whose note is nearest `note`, the lower one when two are as near.
fn nearest_key(keys: &[NoteKey], note: u8) -> String {
    let mut best = &keys[0];
    for key in keys {
        if key.note.abs_diff(note) < best.note.abs_diff(note) {
            best = key;
        }
    }
    best.key.clone()
}

// Up four notes of the scale from home and back, an eighth note each.
fn lead_presses(key_map: &KeyMap, scale: Option<Scale>) -> Option<Vec<Press>> {
    let (keys, home) = scale_keys(key_map, scale)?;
    let mut presses = Vec::new();
    for (place, step) in LEAD_STEPS.iter().enumerate() {
        presses.push(Press {
            key: key_at(&keys, home, *step),
            start: place as f64 * 0.5,
            hold: SHORT_HOLD,
        });
    }
    Some(presses)
}

// Root, root, fifth and octave from the lowest home note, a beat each,
// each on the key nearest the note when the keys lack it.
fn bass_presses(key_map: &KeyMap, scale: Option<Scale>) -> Option<Vec<Press>> {
    let (keys, home) = scale_keys(key_map, scale)?;
    let root = keys[home].note;
    let mut presses = Vec::new();
    for (place, half_steps) in BASS_HALF_STEPS.iter().enumerate() {
        presses.push(Press {
            key: nearest_key(&keys, root.saturating_add(*half_steps)),
            start: place as f64,
            hold: BEAT_HOLD,
        });
    }
    Some(presses)
}

// Three notes at once for each chord, its lowest `roots` notes above home,
// `apart` beats apart. A chord near the top of the keys loses notes the
// keys don't reach, rather than playing one twice.
fn chord_presses(key_map: &KeyMap, scale: Option<Scale>, roots: &[usize], apart: f64, hold: f64) -> Option<Vec<Press>> {
    let (keys, home) = scale_keys(key_map, scale)?;
    let mut presses = Vec::new();
    for (place, root) in roots.iter().enumerate() {
        for key in chord_keys(&keys, home + root) {
            presses.push(Press {
                key,
                start: place as f64 * apart,
                hold,
            });
        }
    }
    Some(presses)
}

// The keys of the chord whose lowest note is `root` notes up `keys`, each
// key once.
fn chord_keys(keys: &[NoteKey], root: usize) -> Vec<String> {
    let mut pressed: Vec<String> = Vec::new();
    for step in CHORD_STEPS {
        let key = key_at(keys, root, step);
        if !pressed.contains(&key) {
            pressed.push(key);
        }
    }
    pressed
}

// The guitar's first shape held for two beats, strummed down on each.
fn guitar_presses(key_map: &KeyMap) -> Option<Vec<Press>> {
    let shape = key_map.guitar_shape_keys().into_iter().next()?;
    let mut presses = vec![Press {
        key: shape,
        start: 0.0,
        hold: 2.0,
    }];
    // The shape goes down first, so the strum plays it.
    for start in [0.05, 1.05] {
        presses.push(Press {
            key: String::from(STRUM_DOWN_KEY),
            start,
            hold: SHORT_HOLD,
        });
    }
    Some(presses)
}

// A bar of eighth note hats, kicks on beats 1 and 3, snares on 2 and 4.
// Only a kick is needed: a kit's keys without hats or snares leave them out.
fn drum_presses(key_map: &KeyMap) -> Option<Vec<Press>> {
    let kick = drum_key(key_map, "kick")?;
    let snare = drum_key(key_map, "snare");
    let hat = drum_key(key_map, "closed hat");
    let mut presses = Vec::new();
    for beat in [0.0, 2.0] {
        presses.push(Press {
            key: kick.clone(),
            start: beat,
            hold: DRUM_HOLD,
        });
    }
    if let Some(snare) = snare {
        for beat in [1.0, 3.0] {
            presses.push(Press {
                key: snare.clone(),
                start: beat,
                hold: DRUM_HOLD,
            });
        }
    }
    if let Some(hat) = hat {
        for eighth in 0..8 {
            presses.push(Press {
                key: hat.clone(),
                start: f64::from(eighth) * 0.5,
                hold: DRUM_HOLD,
            });
        }
    }
    Some(presses)
}

// The first key, by name, that hits the pad called `pad`.
fn drum_key(key_map: &KeyMap, pad: &str) -> Option<String> {
    let pad = pad_named(pad)?;
    let mut found: Option<String> = None;
    for (key, hit) in key_map.drum_keys() {
        if hit != pad {
            continue;
        }
        let earlier = match &found {
            Some(kept) => key < *kept,
            None => true,
        };
        if earlier {
            found = Some(key);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::phrases::phrase_of;
    use crate::scales::ScaleKind;

    const C_MAJOR: Scale = Scale {
        tonic: 0,
        kind: ScaleKind::Major,
    };

    // The keys each press of `phrase` names, in order, and when each starts.
    fn presses_of(phrase: &Value) -> Vec<(String, f64)> {
        let mut presses = Vec::new();
        for press in phrase["presses"].as_array().unwrap() {
            let key = press["key"].as_str().unwrap().to_string();
            presses.push((key, press["start"].as_f64().unwrap()));
        }
        presses
    }

    // The notes the presses of `phrase` play, in order.
    fn notes_of(key_map: &KeyMap, phrase: &Value) -> Vec<u8> {
        let note_keys = key_map.note_keys();
        let mut notes = Vec::new();
        for (key, _) in presses_of(phrase) {
            notes.push(note_keys[&key]);
        }
        notes
    }

    #[test]
    fn every_role_s_phrase_plays_on_the_test_keys_for_about_two_seconds() {
        let mut key_map = KeyMap::with_test_layout();
        for role in [Role::Keys, Role::Pads, Role::Leads, Role::Bass] {
            let phrase = phrase_for(role, &key_map, Some(C_MAJOR)).unwrap();
            let read = phrase_of(&phrase, &key_map, 120).unwrap();
            assert!(read.length_ms >= 1900 && read.length_ms <= 2500, "{role:?} lasts {}", read.length_ms);
        }
        key_map.set_drum_mode(true);
        let drums = phrase_for(Role::Drums, &key_map, Some(C_MAJOR)).unwrap();
        let read = phrase_of(&drums, &key_map, 120).unwrap();
        assert!(read.length_ms >= 1700 && read.length_ms <= 2500, "drums last {}", read.length_ms);
    }

    #[test]
    fn notes_stay_in_the_scale() {
        let key_map = KeyMap::with_test_layout();
        for role in [Role::Keys, Role::Pads, Role::Leads, Role::Bass] {
            let phrase = phrase_for(role, &key_map, Some(C_MAJOR)).unwrap();
            for note in notes_of(&key_map, &phrase) {
                assert!(C_MAJOR.holds_in_core(note), "{role:?} plays {note}");
            }
        }
    }

    #[test]
    fn a_lead_runs_up_four_steps_and_back_from_home() {
        let key_map = KeyMap::with_test_layout();
        let notes = notes_of(&key_map, &phrase_for(Role::Leads, &key_map, Some(C_MAJOR)).unwrap());
        assert_eq!(notes.len(), LEAD_STEPS.len());
        assert_eq!(notes[0] % 12, 0);
        assert_eq!(notes[4], notes[0] + 7);
        assert_eq!(notes.first(), notes.last());
        for place in 1..5 {
            assert!(notes[place] > notes[place - 1]);
        }
        for place in 5..9 {
            assert!(notes[place] < notes[place - 1]);
        }
    }

    #[test]
    fn a_bass_plays_root_root_fifth_octave_from_the_lowest_home_note() {
        let key_map = KeyMap::with_test_layout();
        let notes = notes_of(&key_map, &phrase_for(Role::Bass, &key_map, Some(C_MAJOR)).unwrap());
        let lowest_c = *key_map.note_keys().values().filter(|note| *note % 12 == 0).min().unwrap();
        assert_eq!(notes, vec![lowest_c, lowest_c, lowest_c + 7, lowest_c + 12]);
    }

    #[test]
    fn keys_play_three_triads_and_pads_two() {
        let key_map = KeyMap::with_test_layout();
        let keys = phrase_for(Role::Keys, &key_map, Some(C_MAJOR)).unwrap();
        let starts: Vec<f64> = presses_of(&keys).iter().map(|(_, start)| *start).collect();
        assert_eq!(starts, vec![0.0, 0.0, 0.0, 1.5, 1.5, 1.5, 3.0, 3.0, 3.0]);
        let notes = notes_of(&key_map, &keys);
        // C E G, then F A C, then G B D.
        let mut letters = Vec::new();
        for note in notes {
            letters.push(note % 12);
        }
        assert_eq!(letters, vec![0, 4, 7, 5, 9, 0, 7, 11, 2]);
        let pads = presses_of(&phrase_for(Role::Pads, &key_map, Some(C_MAJOR)).unwrap());
        assert_eq!(pads.len(), 6);
        assert_eq!(pads[3].1, 2.0);
    }

    #[test]
    fn home_is_the_lowest_tonic_or_else_the_lowest_note() {
        assert_eq!(home_of(&[60, 62, 64, 72], Some(0)), 0);
        assert_eq!(home_of(&[59, 60, 62, 72], Some(0)), 1);
        assert_eq!(home_of(&[59, 60, 62], Some(1)), 0);
        assert_eq!(home_of(&[59, 60, 62], None), 0);
        assert_eq!(home_of(&[], Some(0)), 0);
    }

    #[test]
    fn a_missing_note_takes_the_nearest_key_and_the_lower_on_a_tie() {
        let keys = vec![
            NoteKey { note: 60, key: String::from("A") },
            NoteKey { note: 64, key: String::from("B") },
        ];
        assert_eq!(nearest_key(&keys, 61), "A");
        assert_eq!(nearest_key(&keys, 62), "A");
        assert_eq!(nearest_key(&keys, 63), "B");
        assert_eq!(nearest_key(&keys, 127), "B");
        assert_eq!(nearest_key(&keys, 0), "A");
    }

    #[test]
    fn a_near_top_chord_drops_notes_rather_than_doubling_them() {
        let key_map = KeyMap::with_test_layout();
        let (keys, _) = scale_keys(&key_map, Some(C_MAJOR)).unwrap();
        let top = keys.len() - 1;
        assert_eq!(chord_keys(&keys, 0).len(), 3);
        assert_eq!(chord_keys(&keys, top - 1), vec![keys[top - 1].key.clone(), keys[top].key.clone()]);
        assert_eq!(chord_keys(&keys, top), vec![keys[top].key.clone()]);
        assert_eq!(chord_keys(&keys, top + 5), vec![keys[top].key.clone()]);
    }

    #[test]
    fn keys_that_play_nothing_give_no_phrase() {
        let key_map = KeyMap::new();
        for role in [Role::Keys, Role::Pads, Role::Leads, Role::Bass, Role::Guitar] {
            assert!(phrase_for(role, &key_map, Some(C_MAJOR)).is_none(), "{role:?}");
        }
    }

    #[test]
    fn drums_play_kicks_on_one_and_three_snares_on_two_and_four_and_eighth_hats() {
        let mut key_map = KeyMap::with_test_layout();
        key_map.set_drum_mode(true);
        let presses = presses_of(&phrase_for(Role::Drums, &key_map, None).unwrap());
        assert_eq!(presses.len(), 12);
        let kick = drum_key(&key_map, "kick").unwrap();
        let snare = drum_key(&key_map, "snare").unwrap();
        let hat = drum_key(&key_map, "closed hat").unwrap();
        let starts_of = |wanted: &str| -> Vec<f64> {
            presses.iter().filter(|(key, _)| key == wanted).map(|(_, start)| *start).collect()
        };
        assert_eq!(starts_of(&kick), vec![0.0, 2.0]);
        assert_eq!(starts_of(&snare), vec![1.0, 3.0]);
        assert_eq!(starts_of(&hat).len(), 8);
        assert_eq!(drum_key(&key_map, "no such pad"), None);
    }
}
