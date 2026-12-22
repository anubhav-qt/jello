// The keyboard flute (docs/adr/0052-the-keyboard-flute.md): Space is the
// breath, and A S D F G H J K L ; are fingers on the flute, each a step up
// the song's scale. Q to P play the key under each an octave up, like blowing
// harder. A note key alone makes no sound; blowing plays the newest one held,
// and a key pressed while blowing slurs. Blowing with no key held plays the
// open note, the step above ;.
//
// Like the rest of a song's keys (src/key_mapping.rs), nothing stays fixed:
// each scale has a default, and a song can change any step.

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::guitar::core_notes;
use crate::key_map::LAPTOP_VELOCITY;
use crate::scales::Scale;

// The breath.
pub const BREATH_KEY: &str = "Space";

// The fingers, lowest first, and the keys above them an octave up.
pub const FINGER_KEYS: [&str; FINGER_COUNT] = [
    "KeyA",
    "KeyS",
    "KeyD",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyJ",
    "KeyK",
    "KeyL",
    "Semicolon",
];
pub const HIGH_KEYS: [&str; FINGER_COUNT] = [
    "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP",
];
pub const FINGER_COUNT: usize = 10;

// The steps a flute plays: one for each finger, then the open note.
pub const STEP_COUNT: usize = FINGER_COUNT + 1;
pub const OPEN_STEP: usize = FINGER_COUNT;

// How long blowing with no key held waits before the open note sounds, so a
// quick finger change, or Space pressed a hair before a key, never blips
// through it.
pub const OPEN_WAIT: Duration = Duration::from_millis(40);

// The open note is blown softer, so it comes out thin and airy, like a real
// flute's open C sharp. The note's velocity is how firmly it is blown.
pub const OPEN_VELOCITY: u8 = 80;

// The note a flute's lowest finger plays by default: its scale's home note in
// octave 4, from middle C up, about where a real flute starts.
const MIDDLE_C: u8 = 60;

// The notes each step plays, before the octave and key shift, or None for a
// step that plays nothing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FluteMapping {
    pub steps: [Option<u8>; STEP_COUNT],
}

impl Default for FluteMapping {
    fn default() -> Self {
        FluteMapping { steps: [None; STEP_COUNT] }
    }
}

impl FluteMapping {
    // `scale`'s flute: from its home note in octave 4, one scale step a key,
    // and the open note the step after the last.
    pub fn default_for(scale: Scale) -> FluteMapping {
        let notes = core_notes(scale);
        let home = MIDDLE_C + scale.tonic;
        let mut mapping = FluteMapping::default();
        let mut step = 0;
        for note in notes {
            if note < home {
                continue;
            }
            if step == STEP_COUNT {
                break;
            }
            mapping.steps[step] = Some(note);
            step += 1;
        }
        mapping
    }

    pub fn is_empty(&self) -> bool {
        self.steps.iter().all(Option::is_none)
    }

    // Whether every note, and the octave above it, stays from 0 to 127,
    // moved by `shift`.
    pub fn fits_when_shifted(&self, shift: i16) -> bool {
        for note in self.steps.iter().flatten() {
            let lowest = i16::from(*note) + shift;
            let highest = lowest + 12;
            if lowest < 0 || highest > 127 {
                return false;
            }
        }
        true
    }
}

// What the flute does to the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FluteMove {
    // Tongues a fresh note, blown as firmly as `velocity`.
    Blow { note: u8, velocity: u8 },
    // The breath goes on and only the note changes.
    Slur { from: u8, to: u8 },
}

// What the player's hands are doing on the flute: whether they blow, the
// note keys held, oldest first, each with the note it fingers, the note
// sounding, and when the open note is due, while it waits.
#[derive(Clone, Debug, Default)]
pub struct FluteHands {
    blowing: bool,
    fingers: Vec<(String, u8)>,
    sounding: Option<u8>,
    open_due: Option<Instant>,
}

impl FluteHands {
    // The note the newest key held fingers, if any.
    fn fingered(&self) -> Option<u8> {
        let (_, note) = self.fingers.last()?;
        Some(*note)
    }

    // Space went down at `now`: the newest key held is blown, or with none,
    // the open note after its wait.
    pub fn blow(&mut self, now: Instant) -> Option<FluteMove> {
        self.blowing = true;
        let Some(note) = self.fingered() else {
            self.open_due = Some(now + OPEN_WAIT);
            return None;
        };
        self.sounding = Some(note);
        Some(FluteMove::Blow { note, velocity: LAPTOP_VELOCITY })
    }

    // Space came up: the note sounding, to stop.
    pub fn stop_blowing(&mut self) -> Option<u8> {
        self.blowing = false;
        self.open_due = None;
        self.sounding.take()
    }

    // Note key `key` went down, fingering `note`. While blowing, the sound
    // goes to it: a slur from what sounds, or blown if nothing does yet.
    pub fn finger(&mut self, key: &str, note: u8) -> Option<FluteMove> {
        self.fingers.retain(|(held, _)| held != key);
        self.fingers.push((String::from(key), note));
        if !self.blowing {
            return None;
        }
        self.open_due = None;
        self.go_to(note, LAPTOP_VELOCITY)
    }

    // Note key `key` came up at `now`. While blowing, the sound goes back to
    // the newest key still held, or with none, to the open note after its
    // wait. Until then, the note sounding carries on.
    pub fn lift(&mut self, key: &str, now: Instant) -> Option<FluteMove> {
        let before = self.fingers.len();
        self.fingers.retain(|(held, _)| held != key);
        if self.fingers.len() == before || !self.blowing {
            return None;
        }
        let Some(note) = self.fingered() else {
            self.open_due = Some(now + OPEN_WAIT);
            return None;
        };
        self.go_to(note, LAPTOP_VELOCITY)
    }

    // The open note, `open`, once its wait is up by `now`.
    pub fn take_due(&mut self, now: Instant, open: Option<u8>) -> Option<FluteMove> {
        let due = self.open_due?;
        if due > now {
            return None;
        }
        self.open_due = None;
        let open = open?;
        self.go_to(open, OPEN_VELOCITY)
    }

    // Moves the sound to `note`: a slur from what sounds, nothing if it
    // already sounds, or blown at `velocity` if nothing does.
    fn go_to(&mut self, note: u8, velocity: u8) -> Option<FluteMove> {
        let before = self.sounding.replace(note);
        let Some(from) = before else {
            return Some(FluteMove::Blow { note, velocity });
        };
        if from == note {
            return None;
        }
        Some(FluteMove::Slur { from, to: note })
    }

    // Whether the open note is waiting to sound.
    pub fn open_waits(&self) -> bool {
        self.open_due.is_some()
    }

    // Forgets everything, for when every note is let go at once.
    pub fn clear(&mut self) {
        *self = FluteHands::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scales::{SCALE_KINDS, ScaleKind};

    const C_MAJOR: Scale = Scale {
        tonic: 0,
        kind: ScaleKind::Major,
    };

    fn later(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_scale_s_flute_climbs_it_from_its_home_note_in_octave_4() {
        let mapping = FluteMapping::default_for(C_MAJOR);
        let wanted = [60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77];
        for (step, note) in wanted.iter().enumerate() {
            assert_eq!(mapping.steps[step], Some(*note), "step {step}");
        }
        let a_minor = FluteMapping::default_for(Scale {
            tonic: 9,
            kind: ScaleKind::Minor,
        });
        assert_eq!(a_minor.steps[0], Some(69));
        // A minor climbs A B C D E F G G# A B C: its core holds both sevenths.
        assert_eq!(a_minor.steps[OPEN_STEP], Some(84));
    }

    #[test]
    fn every_scale_fills_every_step_climbing() {
        for kind in SCALE_KINDS {
            for tonic in 0..12 {
                let mapping = FluteMapping::default_for(Scale { tonic, kind });
                for step in 1..STEP_COUNT {
                    let below = mapping.steps[step - 1].unwrap();
                    let here = mapping.steps[step].unwrap();
                    assert!(here > below, "{kind:?} {tonic} step {step}");
                }
                assert!(mapping.fits_when_shifted(0));
            }
        }
    }

    #[test]
    fn no_scale_plays_nothing() {
        assert!(FluteMapping::default().is_empty());
        assert!(!FluteMapping::default_for(C_MAJOR).is_empty());
    }

    #[test]
    fn a_shift_fits_only_while_every_note_and_its_octave_stay_in_range() {
        let mapping = FluteMapping::default_for(C_MAJOR);
        assert!(mapping.fits_when_shifted(36));
        assert!(!mapping.fits_when_shifted(48));
        assert!(mapping.fits_when_shifted(-60));
        assert!(!mapping.fits_when_shifted(-61));
    }

    #[test]
    fn a_finger_alone_makes_no_sound() {
        let mut hands = FluteHands::default();
        assert_eq!(hands.finger("KeyA", 60), None);
        assert_eq!(hands.lift("KeyA", Instant::now()), None);
        assert_eq!(hands.stop_blowing(), None);
    }

    #[test]
    fn blowing_plays_the_newest_finger_held() {
        let mut hands = FluteHands::default();
        hands.finger("KeyA", 60);
        hands.finger("KeyD", 64);
        let blown = hands.blow(Instant::now());
        assert_eq!(blown, Some(FluteMove::Blow { note: 64, velocity: LAPTOP_VELOCITY }));
        assert_eq!(hands.stop_blowing(), Some(64));
    }

    #[test]
    fn a_finger_while_blowing_slurs_and_lifting_it_slurs_back() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.finger("KeyA", 60);
        hands.blow(now);
        assert_eq!(hands.finger("KeyS", 62), Some(FluteMove::Slur { from: 60, to: 62 }));
        assert_eq!(hands.lift("KeyS", now), Some(FluteMove::Slur { from: 62, to: 60 }));
        // Lifting a key held under the newest changes nothing.
        hands.finger("KeyD", 64);
        assert_eq!(hands.lift("KeyA", now), None);
        assert_eq!(hands.stop_blowing(), Some(64));
    }

    #[test]
    fn blowing_with_no_finger_waits_before_the_open_note() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        assert_eq!(hands.blow(now), None);
        assert_eq!(hands.take_due(later(now, 39), Some(77)), None);
        let open = hands.take_due(later(now, 40), Some(77));
        assert_eq!(open, Some(FluteMove::Blow { note: 77, velocity: OPEN_VELOCITY }));
        assert_eq!(hands.take_due(later(now, 80), Some(77)), None);
        assert_eq!(hands.stop_blowing(), Some(77));
    }

    #[test]
    fn a_finger_inside_the_wait_is_blown_with_no_open_note() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.blow(now);
        let blown = hands.finger("KeyF", 65);
        assert_eq!(blown, Some(FluteMove::Blow { note: 65, velocity: LAPTOP_VELOCITY }));
        assert_eq!(hands.take_due(later(now, 100), Some(77)), None);
    }

    #[test]
    fn a_quick_finger_change_never_passes_through_the_open_note() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.finger("KeyA", 60);
        hands.blow(now);
        // The last finger comes up: the note carries on while the open note
        // waits, and the next finger slurs straight on from it.
        assert_eq!(hands.lift("KeyA", now), None);
        assert!(hands.open_waits());
        assert_eq!(hands.finger("KeyG", 67), Some(FluteMove::Slur { from: 60, to: 67 }));
        assert!(!hands.open_waits());
        assert_eq!(hands.take_due(later(now, 100), Some(77)), None);
    }

    #[test]
    fn with_no_finger_left_the_note_slurs_to_the_open_note_once_its_wait_is_up() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.finger("KeyA", 60);
        hands.blow(now);
        hands.lift("KeyA", now);
        assert_eq!(hands.take_due(later(now, 40), Some(77)), Some(FluteMove::Slur { from: 60, to: 77 }));
        assert_eq!(hands.stop_blowing(), Some(77));
    }

    #[test]
    fn with_no_scale_the_open_note_plays_nothing() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.blow(now);
        assert_eq!(hands.take_due(later(now, 40), None), None);
        assert!(!hands.open_waits());
        assert_eq!(hands.stop_blowing(), None);
    }

    #[test]
    fn letting_go_of_the_breath_stops_the_wait_and_blowing_again_tongues() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.blow(now);
        hands.stop_blowing();
        assert_eq!(hands.take_due(later(now, 100), Some(77)), None);

        hands.finger("KeyA", 60);
        hands.blow(now);
        hands.stop_blowing();
        let again = hands.blow(now);
        assert_eq!(again, Some(FluteMove::Blow { note: 60, velocity: LAPTOP_VELOCITY }));
    }

    #[test]
    fn a_finger_on_the_note_already_sounding_changes_nothing() {
        let mut hands = FluteHands::default();
        let now = Instant::now();
        hands.finger("KeyA", 60);
        hands.blow(now);
        assert_eq!(hands.finger("KeyQ", 60), None);
        assert_eq!(hands.lift("KeyQ", now), None);
    }

    #[test]
    fn clearing_forgets_every_finger_and_the_breath() {
        let mut hands = FluteHands::default();
        hands.finger("KeyA", 60);
        hands.blow(Instant::now());
        hands.clear();
        assert_eq!(hands.stop_blowing(), None);
        assert_eq!(hands.blow(Instant::now()), None);
    }
}
