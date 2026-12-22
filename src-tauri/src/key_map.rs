// The laptop keyboard: what each key does, and which notes each key held down
// started (docs/adr/0009-how-notes-become-sound.md).
//
// Keys are named by their place on the keyboard, the way the webview's
// `event.code` names them ("KeyQ", "Digit2", "Slash"), not by the letter
// printed on them. So every keyboard layout plays the same spots.

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;

use crate::drums::{DRUM_FIRST_NOTE, PAD_NAMES, pad_named};
use crate::flute::{BREATH_KEY, FINGER_COUNT, FINGER_KEYS, FluteHands, FluteMove, HIGH_KEYS, OPEN_STEP};
use crate::guitar::{
    MUTED_VELOCITY, STRING_COUNT, STRING_KEYS, STRUM_DOWN_KEY, STRUM_UP_KEY, StrumWay, shape_keys, strum_order,
};
use crate::harmony::{Chord, chord_name, chord_of_notes};
#[cfg(test)]
use crate::harmony::Quality;
use crate::key_mapping::KeyMapping;
use crate::scales::Scale;
use crate::song_file::note_name;

// Laptop keys can't feel how hard they are hit, so every note they play uses
// this velocity (1 to 127).
pub const LAPTOP_VELOCITY: u8 = 100;

// Which notes the keys play comes from a mapping (src/key_mapping.rs). The
// tests keep the old fixed layout as a known set of keys to play: the left
// hand plays chords and the right hand plays the melody.
#[cfg(test)]
const CHORDS: [(&str, Chord); 24] = [
    // Each letter key from A to G plays the major chord with its name, so a
    // chord chart like "C G F" is played by typing it. In touch typing, all
    // seven are left-hand keys.
    ("KeyC", major(48)), // C3 E3 G3
    ("KeyD", major(50)), // D
    ("KeyE", major(52)), // E
    ("KeyF", major(53)), // F
    ("KeyG", major(55)), // G
    ("KeyA", major(57)), // A
    ("KeyB", major(59)), // B
    // Each one's minor chord sits next to it: one key to the left, or one
    // key up where the key to the left already plays a chord.
    ("KeyX", minor(48)), // Cm, C3 Eb3 G3
    ("KeyS", minor(50)), // Dm
    ("KeyW", minor(52)), // Em
    ("KeyR", minor(53)), // Fm
    ("KeyT", minor(55)), // Gm
    ("KeyQ", minor(57)), // Am
    ("KeyV", minor(59)), // Bm
    // The major chords on the piano's five black keys sit on the number
    // row, low to high, the way the black keys sit above the white keys.
    ("Digit1", major(49)), // C#
    ("Digit2", major(51)), // Eb
    ("Digit3", major(54)), // F#
    ("Digit4", major(56)), // Ab
    ("Digit5", major(58)), // Bb
    // Their minor chords go around the left edge, low to high: from ` in the
    // top left corner down to Space, under the thumb. F#m sits on left
    // Control, since left Shift holds the vibrato key
    // (docs/adr/0032-the-vibrato-key.md).
    ("Backquote", minor(49)),   // C#m
    ("Tab", minor(51)),         // Ebm
    ("ControlLeft", minor(54)), // F#m
    ("KeyZ", minor(56)),        // G#m
    ("Space", minor(58)),       // Bbm
];

#[cfg(test)]
const fn major(root: u8) -> Chord {
    Chord {
        root,
        quality: Quality::Major,
    }
}

#[cfg(test)]
const fn minor(root: u8) -> Chord {
    Chord {
        root,
        quality: Quality::Minor,
    }
}

// The right hand's melody, one note per key. Each finger plays a column of
// four keys, from the bottom row up to the number row, each a half step
// above the one below it, and the next finger's column carries on from
// there. So an octave is always the same row, three fingers over: M is
// middle C and / is the C above it. The keys play G#3 to G5. Listed finger
// by finger, bottom row first.
#[cfg(test)]
const MELODY_NOTES: [(&str, u8); 24] = [
    // Index reaching in.
    ("KeyN", 56),   // G#3
    ("KeyH", 57),   // A3
    ("KeyY", 58),   // A#3
    ("Digit6", 59), // B3
    // Index.
    ("KeyM", 60),   // C4, middle C
    ("KeyJ", 61),   // C#4
    ("KeyU", 62),   // D4
    ("Digit7", 63), // D#4
    // Middle.
    ("Comma", 64),  // E4
    ("KeyK", 65),   // F4
    ("KeyI", 66),   // F#4
    ("Digit8", 67), // G4
    // Ring.
    ("Period", 68), // G#4
    ("KeyL", 69),   // A4
    ("KeyO", 70),   // A#4
    ("Digit9", 71), // B4
    // Pinky.
    ("Slash", 72),     // C5
    ("Semicolon", 73), // C#5
    ("KeyP", 74),      // D5
    ("Digit0", 75),    // D#5
    ("Quote", 76),
    ("BracketLeft", 77),
    ("BracketRight", 78),
    ("Backslash", 79),
];

// F12 changes the wave; backslash now plays a melody note.
const WAVE_KEY: &str = "F12";

// The key held for vibrato, or whatever the song's routing list connects
// the vibrato key to (docs/adr/0032-the-vibrato-key.md): left Shift, under
// the left pinky.
const VIBRATO_KEY: &str = "ShiftLeft";

// The key held to glide: while it is held, each melody note slides in from
// the last one (docs/adr/0036-glide.md). Left Option on Mac, right Alt on Windows.
#[cfg(not(target_os = "windows"))]
pub(crate) const GLIDE_KEY: &str = "AltLeft";
#[cfg(target_os = "windows")]
pub(crate) const GLIDE_KEY: &str = "AltRight";

// The sustain pedal, held under the thumbs
// (docs/adr/0048-the-grand-piano.md). In drum mode Space hits the kick instead.
const PEDAL_KEY: &str = "Space";

// The key that switches drum mode on and off (docs/design.md#sampler):
// right Option on Mac, Caps Lock on Windows, where right Alt glides and many
// laptops have no right Control.
#[cfg(not(target_os = "windows"))]
pub(crate) const DRUM_MODE_KEY: &str = "AltRight";
#[cfg(target_os = "windows")]
pub(crate) const DRUM_MODE_KEY: &str = "CapsLock";

// In drum mode Tab picks the song's next drums track, so each drum family
// (rock, taiko, big drums and so on, docs/design.md#drum-families) is a
// press away on the same keys.
const NEXT_DRUMS_KEY: &str = "Tab";

// In drum mode the number row, the letters and Space hit drums, by pad
// name. Each drum played fast has two keys under each hand, so four fingers
// can roll it: the index and middle fingers play the ride, closed hat,
// snare and kick (and the thumbs Space), and the ring and little fingers
// the toms, high to low down the rows. The index fingers' inner keys hit
// one drum each per hand next to the fast one in their row, and the outer
// number keys and ' the cymbals and pedal hat. The keys that run the beat,
// the looper and the sound keep working.
const DRUM_KEYS: [(&str, &str); 42] = [
    // The number row.
    ("Digit1", "crash"),
    ("Digit2", "china"),
    ("Digit3", "ride"),
    ("Digit4", "ride"),
    ("Digit5", "ride bell"),
    ("Digit6", "ride bell"),
    ("Digit7", "ride"),
    ("Digit8", "ride"),
    ("Digit9", "tambourine"),
    ("Digit0", "crash 2"),
    // The top row.
    ("KeyQ", "high tom"),
    ("KeyW", "high tom"),
    ("KeyE", "closed hat"),
    ("KeyR", "closed hat"),
    ("KeyT", "open hat"),
    ("KeyY", "open hat"),
    ("KeyU", "closed hat"),
    ("KeyI", "closed hat"),
    ("KeyO", "high tom"),
    ("KeyP", "high tom"),
    // The home row.
    ("KeyA", "mid tom"),
    ("KeyS", "mid tom"),
    ("KeyD", "snare"),
    ("KeyF", "snare"),
    ("KeyG", "rim"),
    ("KeyH", "rim"),
    ("KeyJ", "snare"),
    ("KeyK", "snare"),
    ("KeyL", "mid tom"),
    ("Semicolon", "mid tom"),
    ("Quote", "pedal hat"),
    // The bottom row and Space.
    ("KeyZ", "low tom"),
    ("KeyX", "low tom"),
    ("KeyC", "kick"),
    ("KeyV", "kick"),
    ("KeyB", "clap"),
    ("KeyN", "clap"),
    ("KeyM", "kick"),
    ("Comma", "kick"),
    ("Period", "low tom"),
    ("Slash", "low tom"),
    ("Space", "kick"),
];

// The keys that run the beat and the looper
// (docs/adr/0021-a-looper-on-a-beat.md). Right Shift counts in, records and
// closes the loop, then starts and stops layers, and Esc removes a layer
// (docs/adr/0026-layers.md). - and = slow the beat down and speed it up.
const LOOPER_KEY: &str = "ShiftRight";
const CLEAR_KEY: &str = "Escape";
const SLOWER_KEY: &str = "Minus";
const FASTER_KEY: &str = "Equal";

// While Esc waits, the number row's 1 to 8 pick which layer goes instead of
// the newest (docs/adr/0026-layers.md).
const LAYER_KEYS: [(&str, u32); 8] = [
    ("Digit1", 1),
    ("Digit2", 2),
    ("Digit3", 3),
    ("Digit4", 4),
    ("Digit5", 5),
    ("Digit6", 6),
    ("Digit7", 7),
    ("Digit8", 8),
];

// The layer `key` picks while Esc waits, or None for a key that picks none.
pub fn layer_number_of(key: &str) -> Option<u32> {
    for (layer_key, number) in LAYER_KEYS {
        if layer_key == key {
            return Some(number);
        }
    }
    None
}

// What a key in the layout is for.
#[derive(Clone, Debug, PartialEq)]
enum KeyRole {
    // Plays these notes: one, or any set, lowest first.
    Notes(Vec<u8>),
    // Holds the vibrato key.
    Vibrato,
    // Holds the glide key.
    Glide,
    // Holds the sustain pedal.
    Pedal,
    // Hits this drum pad, from 0.
    Drum(usize),
    // Jumps to the drums track and back.
    DrumMode,
    // Picks the song's next drums track.
    NextDrums,
    // A guitar's string, thickest first (src/guitar.rs).
    GuitarString(usize),
    // Holds a guitar shape: the mapping says what it plays.
    GuitarShape,
    // Strums every string the shape plays, one after another.
    Strum(StrumWay),
    // Lays a palm on a guitar's strings: stops them, and until it comes up
    // each one only sounds while its key is held.
    Damp,
    // A flute's breath (src/flute.rs).
    Breath,
    // A finger on a flute: its step, and whether it is the key above, an
    // octave up.
    FluteFinger { step: usize, high: bool },
    // Moves new notes on to the next wave.
    Wave,
    // Runs the looper.
    Looper,
    // Removes a layer of the loop.
    RemoveLayer,
    // Slows the beat down.
    Slower,
    // Speeds the beat up.
    Faster,
}

// What pressing a key does.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyAction {
    // Plays this note until the key is let go.
    PlayNote(u8),
    // Plays these notes together until the key is let go.
    PlayNotes(Vec<u8>),
    // Holds the vibrato key until the key is let go.
    HoldVibratoKey,
    // Holds the glide key until the key is let go.
    HoldGlideKey,
    // Holds the sustain pedal until the key is let go.
    HoldPedal,
    // Hits this drum pad, from 0. The hit plays out whole however long the
    // key is held, but the looper keeps how long it was.
    HitDrum(usize),
    // Plucks a guitar string, which plays `note` at `velocity` and rings on
    // after the key comes up. `after` is the note it stops ringing to play it.
    Pluck { after: Option<u8>, note: u8, velocity: u8 },
    // Plucks these strings in order, each `gap_ms` after the one before.
    Strum { plucks: Vec<Pluck>, gap_ms: u32 },
    // Stops these notes, for a palm on a guitar's strings.
    StopNotes(Vec<u8>),
    // A guitar's left hand moved.
    ChangeStrings(StringChanges),
    // A flute blows or slurs.
    Flute(FluteMove),
    // Jumps to the drums track used last, or back to the track it came
    // from (docs/design.md#tracks-and-sections). Drum mode follows.
    JumpToDrums,
    // Picks the song's next drums track, from a drums track, wrapping
    // round (docs/design.md#drum-families).
    NextDrums,
    // Moves new notes on to the next wave.
    SwitchWave,
    // Counts in, records or closes the loop, or starts or stops a layer,
    // depending on what the looper is doing.
    PressLooper,
    // Removes the newest layer of the loop, or the one whose number comes
    // next (docs/adr/0026-layers.md).
    RemoveLayer,
    // Slows the beat down.
    SlowDown,
    // Speeds the beat up.
    SpeedUp,
}

// One string plucked: it plays `note` at `velocity`, and stops ringing
// `after` to play it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pluck {
    pub after: Option<u8>,
    pub note: u8,
    pub velocity: u8,
}

// What a guitar's left hand does to the strings ringing. Each (from, to) in
// `moves` carries on from what is left of `from`, and needs doing in order.
// `stops` are notes that can't carry on, since `to` already sounds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StringChanges {
    pub stops: Vec<u8>,
    pub moves: Vec<(u8, u8)>,
}

// Whether a string ringing `note` stays on it.
fn strings_stay_on(before: &[Option<u8>; STRING_COUNT], wanted: &[Option<u8>; STRING_COUNT], note: u8) -> bool {
    for string in 0..STRING_COUNT {
        if before[string] == Some(note) && wanted[string] == Some(note) {
            return true;
        }
    }
    false
}

// Where a move from `note` goes, if there is one.
fn moved_from(moves: &[(u8, u8)], note: u8) -> Option<u8> {
    for (from, to) in moves {
        if *from == note {
            return Some(*to);
        }
    }
    None
}

// Whether a voice sounds `note` once the strings have changed: a string stays
// on it, or a move already goes there.
fn is_sounding_after(
    before: &[Option<u8>; STRING_COUNT],
    wanted: &[Option<u8>; STRING_COUNT],
    moves: &[(u8, u8)],
    note: u8,
) -> bool {
    if strings_stay_on(before, wanted, note) {
        return true;
    }
    for (_, to) in moves {
        if *to == note {
            return true;
        }
    }
    false
}

// Puts moves in an order where none lands on a note still to move away. Moves
// left over only swap notes round among themselves, so the same notes sound
// without them.
fn in_safe_order(mut moves: Vec<(u8, u8)>) -> Vec<(u8, u8)> {
    let mut ordered = Vec::new();
    loop {
        let mut free = None;
        for (place, (_, to)) in moves.iter().enumerate() {
            if moved_from(&moves, *to).is_none() {
                free = Some(place);
                break;
            }
        }
        let Some(place) = free else {
            return ordered;
        };
        ordered.push(moves.remove(place));
    }
}

// Cloned only for jello_listen's renders (src/listening.rs).
#[derive(Clone)]
pub struct KeyMap {
    octave: i8,
    // Half steps the keys move while a section with a key shift is
    // practiced (src/practice_run.rs), 0 otherwise. Drums never move.
    key_shift: i8,
    // What each key does. A key that isn't in here does nothing.
    layout: HashMap<String, KeyRole>,
    // What each key does in drum mode, and whether it is on.
    drum_layout: HashMap<String, KeyRole>,
    drum_mode: bool,
    // What each key does on a guitar's track, and whether the picked one is.
    guitar_layout: HashMap<String, KeyRole>,
    guitar_mode: bool,
    // The shape keys held, oldest first: the newest is the one that plays.
    held_shapes: Vec<String>,
    // The note each string is ringing, if any, and whether a palm is on them.
    ringing: [Option<u8>; STRING_COUNT],
    damped: bool,
    // What letting go of the last shape key did to the strings, until taken.
    // A flute's finger coming up keeps its slur here too.
    released_changes: StringChanges,
    // What each key does on a flute's track, whether the picked one is, and
    // what the hands are doing on it.
    flute_layout: HashMap<String, KeyRole>,
    flute_mode: bool,
    flute_hands: FluteHands,
    // The keys held down right now, each with the notes it started.
    held: HashMap<String, Vec<u8>>,
    // The mapping the keys play, at no octave or key shift.
    mapping: KeyMapping,
    // Which mapping to follow. On the Play tab, the last scale's default;
    // anywhere else, the song's. An optimized mapping being tried comes first.
    on_play_tab: bool,
    play_scale: Option<Scale>,
    trying: Option<KeyMapping>,
    // The song's mapping when the try began. Any change to it ends the try.
    trying_over: KeyMapping,
    // For tests that play a known layout whatever the song's mapping is.
    #[cfg(test)]
    fixed: bool,
}

// A chord as the UI draws it on its key.
#[derive(Serialize)]
pub struct ChordForUi {
    // Its name the way chord charts write it, like "Bb" or "F#m".
    name: String,
    // Its notes, lowest first.
    pub(crate) notes: Vec<u8>,
}

// What each key in the layout does, for the UI to draw on the keys.
#[derive(Serialize)]
pub struct LayoutForUi {
    pub octave: i8,
    // Whether one more octave up, or down, still fits.
    octave_up_fits: bool,
    octave_down_fits: bool,
    // The name of the scale the Play tab's keys follow, or None.
    play_scale: Option<String>,
    // Whether the Play tab's keys are showing, so the page knows to ask for
    // a scale there.
    on_play_tab: bool,
    // The keys an optimizer leaves alone.
    locked: Vec<String>,
    // Whether an optimized mapping is being tried, unsaved.
    trying: bool,
    // Each key that plays one note, with its note: "KeyM" plays 60.
    notes: HashMap<String, u8>,
    // Each key that plays a chord, with its chord: "KeyX" plays Cm.
    chords: HashMap<String, ChordForUi>,
    // The keys that move new notes on to the next wave.
    wave_keys: Vec<String>,
    // The keys that hold the vibrato key.
    vibrato_keys: Vec<String>,
    // The keys that hold the glide key.
    glide_keys: Vec<String>,
    // The keys that hold the sustain pedal.
    pedal_keys: Vec<String>,
    // The keys that run the beat and the looper, each with what it does:
    // "looper", "clear", "slower" or "faster".
    beat_keys: HashMap<String, &'static str>,
    // Whether drum mode is on, the key that switches it, and in drum mode,
    // each key that hits a drum with the drum's name.
    drum_mode: bool,
    drum_mode_keys: Vec<String>,
    drums: HashMap<String, &'static str>,
    // In drum mode, the keys that pick the next drums track. What the kit
    // calls each pad is in the sound's drums (src/kit_file.rs).
    next_drums_keys: Vec<String>,
    // Whether the keys play a guitar, and in guitar mode, its strings and its
    // shape keys. Their notes and names are in `notes` and `chords`.
    guitar_mode: bool,
    // The keys that lay a palm on the strings.
    damp_keys: Vec<String>,
    // The keys that strum, each with its way: "down" or "up".
    strum_keys: HashMap<String, &'static str>,
    guitar_strings: Vec<&'static str>,
    guitar_shapes: Vec<&'static str>,
    // Whether the keys play a flute, its breath keys, and the open note
    // blowing with no finger plays. Its fingers' notes are in `notes`.
    flute_mode: bool,
    breath_keys: Vec<String>,
    open_note: Option<u8>,
}

impl KeyMap {
    // No notes on any key until a scale is picked, and no keys held.
    pub fn new() -> KeyMap {
        let mut layout = HashMap::new();
        layout.insert(String::from(WAVE_KEY), KeyRole::Wave);
        layout.insert(String::from(VIBRATO_KEY), KeyRole::Vibrato);
        layout.insert(String::from(GLIDE_KEY), KeyRole::Glide);
        layout.insert(String::from(PEDAL_KEY), KeyRole::Pedal);
        layout.insert(String::from(LOOPER_KEY), KeyRole::Looper);
        layout.insert(String::from(CLEAR_KEY), KeyRole::RemoveLayer);
        layout.insert(String::from(SLOWER_KEY), KeyRole::Slower);
        layout.insert(String::from(FASTER_KEY), KeyRole::Faster);
        layout.insert(String::from(DRUM_MODE_KEY), KeyRole::DrumMode);

        // Drum mode keeps every key that is not a note or a chord.
        let mut drum_layout = layout.clone();
        for (key, name) in DRUM_KEYS {
            if let Some(pad) = pad_named(name) {
                drum_layout.insert(String::from(key), KeyRole::Drum(pad));
            }
        }
        drum_layout.insert(String::from(NEXT_DRUMS_KEY), KeyRole::NextDrums);

        // A guitar keeps them too, with a palm in the pedal's place.
        let mut guitar_layout = layout.clone();
        guitar_layout.insert(String::from(PEDAL_KEY), KeyRole::Damp);
        guitar_layout.insert(String::from(STRUM_DOWN_KEY), KeyRole::Strum(StrumWay::Down));
        guitar_layout.insert(String::from(STRUM_UP_KEY), KeyRole::Strum(StrumWay::Up));
        for (string, key) in STRING_KEYS.iter().enumerate() {
            guitar_layout.insert(String::from(*key), KeyRole::GuitarString(string));
        }
        for key in shape_keys() {
            guitar_layout.insert(String::from(key), KeyRole::GuitarShape);
        }

        // A flute keeps them too, with the breath in the pedal's place.
        let mut flute_layout = layout.clone();
        flute_layout.insert(String::from(BREATH_KEY), KeyRole::Breath);
        for step in 0..FINGER_COUNT {
            let finger = KeyRole::FluteFinger { step, high: false };
            flute_layout.insert(String::from(FINGER_KEYS[step]), finger);
            let high = KeyRole::FluteFinger { step, high: true };
            flute_layout.insert(String::from(HIGH_KEYS[step]), high);
        }

        KeyMap {
            octave: 0,
            key_shift: 0,
            layout,
            drum_layout,
            drum_mode: false,
            guitar_layout,
            guitar_mode: false,
            held_shapes: Vec::new(),
            ringing: [None; STRING_COUNT],
            damped: false,
            released_changes: StringChanges::default(),
            flute_layout,
            flute_mode: false,
            flute_hands: FluteHands::default(),
            held: HashMap::new(),
            mapping: KeyMapping::default(),
            on_play_tab: false,
            play_scale: None,
            trying: None,
            trying_over: KeyMapping::default(),
            #[cfg(test)]
            fixed: false,
        }
    }

    // The old fixed layout, for tests that only need keys that play.
    #[cfg(test)]
    pub fn with_test_layout() -> KeyMap {
        let mut key_map = KeyMap::new();
        let mut mapping = KeyMapping::default();
        for (key, chord) in CHORDS {
            mapping.keys.insert(String::from(key), chord.notes().to_vec());
        }
        for (key, note) in MELODY_NOTES {
            mapping.keys.insert(String::from(key), vec![note]);
        }
        key_map.use_mapping(mapping);
        key_map.fixed = true;
        key_map
    }

    // Plays `mapping` from now on, at the same octave and key shift if every
    // note stays in range; if not, the octave shift goes, then the key shift. Held keys keep the notes they started,
    // so they keep sounding until they are let go.
    fn use_mapping(&mut self, mapping: KeyMapping) {
        self.layout.retain(|_, role| !matches!(role, KeyRole::Notes(_)));
        if !fits_when_shifted(&mapping, self.shift()) {
            self.octave = 0;
        }
        if !fits_when_shifted(&mapping, self.shift()) {
            self.key_shift = 0;
        }
        let shift = self.shift();
        for (key, notes) in &mapping.keys {
            let mut shifted = Vec::new();
            for note in notes {
                shifted.push((i16::from(*note) + shift) as u8);
            }
            self.layout.insert(key.clone(), KeyRole::Notes(shifted));
        }
        self.mapping = mapping;
    }

    // Follows `song`, the song's mapping now, unless the Play tab or a
    // mapping being tried comes first. Does nothing if the keys already play
    // the right one.
    pub fn follow(&mut self, song: &KeyMapping) {
        #[cfg(test)]
        if self.fixed {
            return;
        }
        if self.trying.is_some() && *song != self.trying_over {
            if self.trying_over.is_empty() {
                self.trying_over = song.clone();
            } else {
                self.trying = None;
            }
        }
        let wanted = self.wanted(song);
        if wanted != self.mapping {
            self.use_mapping(wanted);
        }
    }

    fn wanted(&self, song: &KeyMapping) -> KeyMapping {
        if let Some(trying) = &self.trying {
            return trying.clone();
        }
        if !self.on_play_tab {
            return song.clone();
        }
        // The Play tab has its own scale but strums at the song's speed.
        let mut mapping = KeyMapping::default();
        if let Some(scale) = self.play_scale {
            mapping = KeyMapping::default_for(scale);
        }
        mapping.guitar.strum_ms = song.guitar.strum_ms;
        mapping
    }

    // Whether the Play tab's keys come first, for the page to say.
    pub fn set_on_play_tab(&mut self, on: bool) {
        self.on_play_tab = on;
    }

    pub fn set_play_scale(&mut self, scale: Option<Scale>) {
        self.play_scale = scale;
    }

    // Plays `mapping`, unsaved, until None ends it.
    pub fn set_trying(&mut self, mapping: Option<KeyMapping>) {
        self.trying = mapping;
        self.trying_over = KeyMapping::default();
    }

    // Move the whole layout, preserving each held key's original notes.
    // Refuse a shift as a whole if it would leave the supported note range.
    pub fn shift_octave(&mut self, steps: i8) {
        if !self.octave_fits(steps) {
            return;
        }
        self.octave = self.octave.saturating_add(steps);
        let mapping = self.mapping.clone();
        self.use_mapping(mapping);
    }

    // Whether shifting `steps` more octaves stays from -4 to 4 and keeps
    // every note in the supported range.
    pub fn octave_fits(&self, steps: i8) -> bool {
        let next = self.octave.saturating_add(steps);
        if !(-4..=4).contains(&next) {
            return false;
        }
        let shift = i16::from(next) * 12 + i16::from(self.key_shift);
        fits_when_shifted(&self.mapping, shift)
    }

    // How many octaves the keys are shifted, from -4 to 4.
    pub fn octave(&self) -> i8 {
        self.octave
    }

    // Moves the keys `half_steps`, for a section's key shift while it is
    // practiced; 0 puts them back. If the notes would leave the range, the
    // octave shift goes first, then this one.
    pub fn set_key_shift(&mut self, half_steps: i8) {
        self.key_shift = half_steps;
        let mapping = self.mapping.clone();
        self.use_mapping(mapping);
    }

    pub fn key_shift(&self) -> i8 {
        self.key_shift
    }

    // How far every note the keys play moves: the octave and the key shift.
    fn shift(&self) -> i16 {
        i16::from(self.octave) * 12 + i16::from(self.key_shift)
    }

    // What each key does right now: in drum mode, the drum layout.
    fn roles(&self) -> &HashMap<String, KeyRole> {
        if self.drum_mode {
            &self.drum_layout
        } else if self.guitar_mode {
            &self.guitar_layout
        } else if self.flute_mode {
            &self.flute_layout
        } else {
            &self.layout
        }
    }

    // Turns drum mode on or off: on, the letters hit drums. It follows the
    // picked track, on for a drums track.
    pub fn set_drum_mode(&mut self, on: bool) {
        self.drum_mode = on;
    }

    // Turns guitar mode on or off: on, the keys play the mapping's guitar. It
    // follows the picked track, on for one that plays a string. Strings already
    // ringing ring away by themselves.
    pub fn set_guitar_mode(&mut self, on: bool) {
        if on != self.guitar_mode {
            self.held_shapes.clear();
            self.ringing = [None; STRING_COUNT];
            self.damped = false;
        }
        self.guitar_mode = on;
    }

    // Turns flute mode on or off: on, the keys play the mapping's flute. It
    // follows the picked track, on for one that plays a flute. A note still
    // blown is handed to the breath key, so letting go of it stops the note.
    pub fn set_flute_mode(&mut self, on: bool) {
        if on != self.flute_mode {
            if let Some(note) = self.flute_hands.stop_blowing() {
                if let Some(notes) = self.held.get_mut(BREATH_KEY) {
                    notes.push(note);
                }
            }
            self.flute_hands.clear();
        }
        self.flute_mode = on;
    }

    // The note a flute's `step` plays now, an octave up for a `high` key.
    fn flute_note(&self, step: usize, high: bool) -> Option<u8> {
        let note = self.mapping.flute.steps[step]?;
        let mut shifted = i16::from(note) + self.shift();
        if high {
            shifted += 12;
        }
        if !(0..=127).contains(&shifted) {
            return None;
        }
        Some(shifted as u8)
    }

    // The open note the flute plays with no key held, now.
    fn open_note(&self) -> Option<u8> {
        self.flute_note(OPEN_STEP, false)
    }

    // The flute's open note, once its wait is up by `now` (asked every few
    // ms by a thread in lib.rs).
    pub fn take_due_flute(&mut self, now: Instant) -> Option<FluteMove> {
        if !self.flute_mode {
            return None;
        }
        let open = self.open_note();
        self.flute_hands.take_due(now, open)
    }

    // The note string `string` plays now, with the newest shape held or open.
    fn guitar_note(&self, string: usize) -> Option<u8> {
        let mut played = self.mapping.guitar.open[string];
        if let Some(key) = self.held_shapes.last() {
            if let Some(shape) = self.mapping.guitar.shapes.get(key) {
                played = shape.strings[string];
            }
        }
        let note = played?;
        Some((i16::from(note) + self.shift()) as u8)
    }

    // Whether any string plays a note now.
    fn some_string_plays(&self) -> bool {
        for string in 0..STRING_COUNT {
            if self.guitar_note(string).is_some() {
                return true;
            }
        }
        false
    }

    // Whether a string other than `string` is ringing `note`: they share a
    // voice, so it can't stop yet.
    fn another_string_rings(&self, string: usize, note: u8) -> bool {
        for (other, ringing) in self.ringing.iter().enumerate() {
            if other != string && *ringing == Some(note) {
                return true;
            }
        }
        false
    }

    // The left hand moved, so a ringing string the new shape gives another note
    // carries on there with what is left of it. One on the same note, or one
    // the shape leaves silent, rings on untouched.
    fn change_strings(&mut self) -> StringChanges {
        let before = self.ringing;
        let mut wanted = before;
        for string in 0..STRING_COUNT {
            if before[string].is_some() {
                if let Some(note) = self.guitar_note(string) {
                    wanted[string] = Some(note);
                }
            }
        }

        let mut changes = StringChanges::default();
        for string in 0..STRING_COUNT {
            let (Some(from), Some(to)) = (before[string], wanted[string]) else {
                continue;
            };
            if from == to {
                continue;
            }
            self.ringing[string] = Some(to);

            // Strings on one note share a voice, which only one can take. A
            // string left without it joins what sounds already.
            let voice_stays = strings_stay_on(&before, &wanted, from);
            let voice_gone = changes.stops.contains(&from) || moved_from(&changes.moves, from).is_some();
            if voice_stays || voice_gone {
                if !is_sounding_after(&before, &wanted, &changes.moves, to) {
                    self.ringing[string] = None;
                }
                continue;
            }
            if is_sounding_after(&before, &wanted, &changes.moves, to) {
                changes.stops.push(from);
            } else {
                changes.moves.push((from, to));
            }
        }
        changes.moves = in_safe_order(changes.moves);
        changes
    }

    // What letting go of a shape did to the strings, once.
    pub fn take_released_changes(&mut self) -> StringChanges {
        std::mem::take(&mut self.released_changes)
    }

    // Plucks string `string`, or None if the shape leaves it silent. Muted
    // by a palm, it rings no more once its key comes up.
    fn pluck_string(&mut self, string: usize) -> Option<Pluck> {
        let note = self.guitar_note(string)?;
        let mut after = None;
        if let Some(ringing) = self.ringing[string] {
            if ringing != note && !self.another_string_rings(string, ringing) {
                after = Some(ringing);
            }
        }
        let mut velocity = LAPTOP_VELOCITY;
        if self.damped {
            velocity = MUTED_VELOCITY;
            self.ringing[string] = None;
        } else {
            self.ringing[string] = Some(note);
        }
        Some(Pluck { after, note, velocity })
    }

    fn pluck(&mut self, key: &str, string: usize) -> Option<KeyAction> {
        let pluck = self.pluck_string(string)?;
        // Muted, it ends with its key.
        let mut ends_with_key = Vec::new();
        if self.damped {
            ends_with_key.push(pluck.note);
        }
        self.held.insert(String::from(key), ends_with_key);
        Some(KeyAction::Pluck {
            after: pluck.after,
            note: pluck.note,
            velocity: pluck.velocity,
        })
    }

    // Plucks every string that plays, in the order `way` passes them. Muted
    // ones end with the key.
    fn strum(&mut self, key: &str, way: StrumWay) -> Option<KeyAction> {
        let mut plucks = Vec::new();
        let mut ends_with_key = Vec::new();
        for string in strum_order(way) {
            let Some(pluck) = self.pluck_string(string) else {
                continue;
            };
            if self.damped && !ends_with_key.contains(&pluck.note) {
                ends_with_key.push(pluck.note);
            }
            plucks.push(pluck);
        }
        if plucks.is_empty() {
            return None;
        }
        self.held.insert(String::from(key), ends_with_key);
        let gap_ms = self.mapping.guitar.strum_ms;
        Some(KeyAction::Strum { plucks, gap_ms })
    }

    #[cfg(test)]
    pub fn drum_mode(&self) -> bool {
        self.drum_mode
    }

    // Whether `key` does anything at all.
    pub fn knows(&self, key: &str) -> bool {
        self.roles().contains_key(key)
    }

    // What pressing `key` should do, or None for nothing.
    pub fn press(&mut self, key: &str) -> Option<KeyAction> {
        // A held key is already playing its notes. Doing nothing means one key
        // can never start them twice.
        if self.held.contains_key(key) {
            return None;
        }

        // A key that isn't in the layout does nothing.
        let role = match self.roles().get(key) {
            Some(role) => role.clone(),
            None => return None,
        };

        // Remember the notes, so letting go of the key stops these ones. If
        // another held key is already playing one of them, the engine plays
        // it again on the voice it already has, so the note sounds once.
        match role {
            KeyRole::Notes(notes) => {
                self.held.insert(String::from(key), notes.clone());
                if notes.len() == 1 {
                    return Some(KeyAction::PlayNote(notes[0]));
                }
                Some(KeyAction::PlayNotes(notes))
            }
            // Held with no notes, so letting go of it is known.
            KeyRole::Vibrato => {
                self.held.insert(String::from(key), Vec::new());
                Some(KeyAction::HoldVibratoKey)
            }
            // The same for the glide key.
            KeyRole::Glide => {
                self.held.insert(String::from(key), Vec::new());
                Some(KeyAction::HoldGlideKey)
            }
            // The same for the pedal.
            KeyRole::Pedal => {
                self.held.insert(String::from(key), Vec::new());
                Some(KeyAction::HoldPedal)
            }
            // Held with its pad's note, so letting go of it ends the note
            // the looper records.
            KeyRole::Drum(pad) => {
                let note = DRUM_FIRST_NOTE + pad as u8;
                self.held.insert(String::from(key), vec![note]);
                Some(KeyAction::HitDrum(pad))
            }
            KeyRole::GuitarString(string) => self.pluck(key, string),
            KeyRole::Strum(way) => self.strum(key, way),
            KeyRole::GuitarShape => {
                self.held.insert(String::from(key), Vec::new());
                self.held_shapes.push(String::from(key));
                Some(KeyAction::ChangeStrings(self.change_strings()))
            }
            KeyRole::Damp => {
                self.held.insert(String::from(key), Vec::new());
                self.damped = true;
                let mut stops = Vec::new();
                for ringing in self.ringing.iter().flatten() {
                    if !stops.contains(ringing) {
                        stops.push(*ringing);
                    }
                }
                self.ringing = [None; STRING_COUNT];
                Some(KeyAction::StopNotes(stops))
            }
            KeyRole::Breath => {
                self.held.insert(String::from(key), Vec::new());
                let moved = self.flute_hands.blow(Instant::now())?;
                Some(KeyAction::Flute(moved))
            }
            KeyRole::FluteFinger { step, high } => {
                self.held.insert(String::from(key), Vec::new());
                let note = self.flute_note(step, high)?;
                let moved = self.flute_hands.finger(key, note)?;
                Some(KeyAction::Flute(moved))
            }
            KeyRole::DrumMode => Some(KeyAction::JumpToDrums),
            KeyRole::NextDrums => Some(KeyAction::NextDrums),
            KeyRole::Wave => Some(KeyAction::SwitchWave),
            KeyRole::Looper => Some(KeyAction::PressLooper),
            KeyRole::RemoveLayer => Some(KeyAction::RemoveLayer),
            KeyRole::Slower => Some(KeyAction::SlowDown),
            KeyRole::Faster => Some(KeyAction::SpeedUp),
        }
    }

    // The notes to stop when `key` is let go: the ones it started, even if the
    // layout has changed since, so no note gets stuck. A note another held key
    // is still playing is left out: the A chord and H both play A3, so A3
    // keeps sounding until both are let go. Empty if the key started no notes.
    pub fn release(&mut self, key: &str) -> Vec<u8> {
        let started = match self.held.remove(key) {
            Some(notes) => notes,
            None => return Vec::new(),
        };

        if self.flute_mode {
            return self.let_go_on_flute(key, started);
        }
        let mut to_stop = Vec::new();
        if key == PEDAL_KEY {
            self.damped = false;
        }
        let shapes_before = self.held_shapes.len();
        self.held_shapes.retain(|held| held != key);
        // With no shape left, the strings ring on until the next key says
        // otherwise, so changing chords never passes through the open strings.
        if self.held_shapes.len() != shapes_before && !self.held_shapes.is_empty() {
            let changes = self.change_strings();
            to_stop = changes.stops.clone();
            self.released_changes = StringChanges {
                stops: Vec::new(),
                moves: changes.moves,
            };
        }
        for note in started {
            if !self.is_note_held(note) {
                to_stop.push(note);
            }
        }
        to_stop
    }

    // A key came up on a flute. The breath stops the note sounding. A finger
    // lifted slurs back, kept for take_released_changes like a guitar's.
    // Notes the key `started` before the flute came in stop as anywhere else.
    fn let_go_on_flute(&mut self, key: &str, started: Vec<u8>) -> Vec<u8> {
        let mut stops = Vec::new();
        for note in started {
            if !self.is_note_held(note) {
                stops.push(note);
            }
        }
        if key == BREATH_KEY {
            if let Some(note) = self.flute_hands.stop_blowing() {
                if !stops.contains(&note) {
                    stops.push(note);
                }
            }
            return stops;
        }
        let lifted = self.flute_hands.lift(key, Instant::now());
        if let Some(FluteMove::Slur { from, to }) = lifted {
            self.released_changes = StringChanges {
                stops: Vec::new(),
                moves: vec![(from, to)],
            };
        }
        stops
    }

    // Whether `key` is held down holding the vibrato key, so letting go of
    // it lets go of the vibrato key. Ask before `release`.
    pub fn holds_vibrato_key(&self, key: &str) -> bool {
        if !self.held.contains_key(key) {
            return false;
        }
        self.roles().get(key) == Some(&KeyRole::Vibrato)
    }

    // Whether `key` is held down holding the glide key, so letting go of it
    // lets go of the glide key. Ask before `release`.
    pub fn holds_glide_key(&self, key: &str) -> bool {
        if !self.held.contains_key(key) {
            return false;
        }
        self.roles().get(key) == Some(&KeyRole::Glide)
    }

    // Whether `key` is held down holding the sustain pedal, so letting go of
    // it lets go of the pedal. Ask before `release`.
    pub fn holds_pedal(&self, key: &str) -> bool {
        if !self.held.contains_key(key) {
            return false;
        }
        self.roles().get(key) == Some(&KeyRole::Pedal)
    }

    // Whether any held key is playing `note`.
    fn is_note_held(&self, note: u8) -> bool {
        for held_notes in self.held.values() {
            if held_notes.contains(&note) {
                return true;
            }
        }
        false
    }

    // Forgets every held key, for when every note is let go at once.
    pub fn release_all(&mut self) {
        self.held.clear();
        self.held_shapes.clear();
        self.ringing = [None; STRING_COUNT];
        self.damped = false;
        self.flute_hands.clear();
    }

    // Each key that plays a major or a minor chord, in any voicing, with
    // that chord.
    pub fn chord_keys(&self) -> HashMap<String, Chord> {
        let mut chord_keys = HashMap::new();
        for (key, role) in &self.layout {
            let KeyRole::Notes(notes) = role else {
                continue;
            };
            if notes.len() < 2 {
                continue;
            }
            if let Some(chord) = chord_of_notes(notes) {
                chord_keys.insert(key.clone(), chord);
            }
        }
        chord_keys
    }

    // Each key that hits a drum in drum mode, with the pad it hits.
    pub fn drum_keys(&self) -> HashMap<String, usize> {
        let mut drum_keys = HashMap::new();
        for (key, role) in &self.drum_layout {
            if let KeyRole::Drum(pad) = role {
                drum_keys.insert(key.clone(), *pad);
            }
        }
        drum_keys
    }

    // The shape keys that hold a shape on the mapping's guitar, in order
    // down the rows, as guitar::shape_keys gives them.
    pub fn guitar_shape_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for key in shape_keys() {
            if self.mapping.guitar.shapes.contains_key(key) {
                keys.push(String::from(key));
            }
        }
        keys
    }

    // Each melody key, with the note it plays.
    pub fn note_keys(&self) -> HashMap<String, u8> {
        let mut note_keys = HashMap::new();
        for (key, role) in &self.layout {
            let KeyRole::Notes(notes) = role else {
                continue;
            };
            if notes.len() == 1 {
                note_keys.insert(key.clone(), notes[0]);
            }
        }
        note_keys
    }

    // The keys that play exactly `notes` now, in order by name.
    pub fn keys_playing(&self, notes: &[u8]) -> Vec<String> {
        let mut keys = Vec::new();
        for (key, role) in &self.layout {
            if let KeyRole::Notes(played) = role {
                if played == notes {
                    keys.push(key.clone());
                }
            }
        }
        keys.sort();
        keys
    }

    // The keys that play `chord`, in any octave or voicing, in order by name,
    // those playing it from its root first.
    pub fn keys_for_chord(&self, chord: Chord) -> Vec<String> {
        let mut from_root = Vec::new();
        let mut others = Vec::new();
        for (key, played) in self.chord_keys() {
            if played.pitch() != chord.pitch() || played.quality != chord.quality {
                continue;
            }
            let lowest = self.notes_of(&key).first().copied();
            if lowest == Some(played.root) {
                from_root.push(key);
            } else {
                others.push(key);
            }
        }
        from_root.sort();
        others.sort();
        from_root.extend(others);
        from_root
    }

    // The notes `key` plays now. Empty for a key that plays none.
    pub fn notes_of(&self, key: &str) -> Vec<u8> {
        match self.layout.get(key) {
            Some(KeyRole::Notes(notes)) => notes.clone(),
            _ => Vec::new(),
        }
    }

    // What every key in the layout does right now, for the UI to draw.
    pub fn layout_for_ui(&self) -> LayoutForUi {
        let mut notes = HashMap::new();
        let mut chords = HashMap::new();
        let mut wave_keys = Vec::new();
        let mut vibrato_keys = Vec::new();
        let mut glide_keys = Vec::new();
        let mut pedal_keys = Vec::new();
        let mut beat_keys = HashMap::new();
        let mut drum_mode_keys = Vec::new();
        let mut drums = HashMap::new();
        let mut next_drums_keys = Vec::new();
        let mut damp_keys = Vec::new();
        let mut strum_keys = HashMap::new();
        let mut breath_keys = Vec::new();
        for (key, role) in self.roles() {
            match role {
                KeyRole::Notes(played) => {
                    if played.len() == 1 {
                        notes.insert(key.clone(), played[0]);
                    } else {
                        chords.insert(key.clone(), chord_for_ui(played));
                    }
                }
                KeyRole::Vibrato => {
                    vibrato_keys.push(key.clone());
                }
                KeyRole::Glide => {
                    glide_keys.push(key.clone());
                }
                KeyRole::Pedal => {
                    pedal_keys.push(key.clone());
                }
                KeyRole::Drum(pad) => {
                    drums.insert(key.clone(), PAD_NAMES[*pad]);
                }
                KeyRole::GuitarString(string) => {
                    if let Some(note) = self.guitar_note(*string) {
                        notes.insert(key.clone(), note);
                    }
                }
                KeyRole::GuitarShape => {
                    if let Some(shape) = self.mapping.guitar.shapes.get(key) {
                        chords.insert(key.clone(), self.shape_for_ui(&shape.name, &shape.strings));
                    }
                }
                KeyRole::Damp => {
                    damp_keys.push(key.clone());
                }
                KeyRole::Breath => {
                    breath_keys.push(key.clone());
                }
                KeyRole::FluteFinger { step, high } => {
                    if let Some(note) = self.flute_note(*step, *high) {
                        notes.insert(key.clone(), note);
                    }
                }
                // Like the strings, a strum key shows only if it plays.
                KeyRole::Strum(way) => {
                    if self.some_string_plays() {
                        strum_keys.insert(key.clone(), strum_word(*way));
                    }
                }
                KeyRole::DrumMode => {
                    drum_mode_keys.push(key.clone());
                }
                KeyRole::NextDrums => {
                    next_drums_keys.push(key.clone());
                }
                KeyRole::Wave => {
                    wave_keys.push(key.clone());
                }
                KeyRole::Looper => {
                    beat_keys.insert(key.clone(), "looper");
                }
                KeyRole::RemoveLayer => {
                    beat_keys.insert(key.clone(), "clear");
                }
                KeyRole::Slower => {
                    beat_keys.insert(key.clone(), "slower");
                }
                KeyRole::Faster => {
                    beat_keys.insert(key.clone(), "faster");
                }
            }
        }

        // The layout keeps its keys in no order, so sort them to give the
        // same answer every time.
        wave_keys.sort();
        vibrato_keys.sort();
        glide_keys.sort();
        pedal_keys.sort();

        let mut play_scale = None;
        if let Some(scale) = self.play_scale {
            play_scale = Some(scale.name());
        }
        LayoutForUi {
            octave: self.octave,
            octave_up_fits: self.octave_fits(1),
            octave_down_fits: self.octave_fits(-1),
            play_scale,
            on_play_tab: self.on_play_tab,
            locked: self.mapping.locked.iter().cloned().collect(),
            trying: self.trying.is_some(),
            notes,
            chords,
            wave_keys,
            vibrato_keys,
            glide_keys,
            pedal_keys,
            beat_keys,
            drum_mode: self.drum_mode,
            drum_mode_keys,
            drums,
            next_drums_keys,
            guitar_mode: self.guitar_mode,
            damp_keys,
            strum_keys,
            guitar_strings: guitar_list(self.guitar_mode, STRING_KEYS.to_vec()),
            guitar_shapes: guitar_list(self.guitar_mode, shape_keys()),
            flute_mode: self.flute_mode,
            breath_keys,
            open_note: self.flute_open_note_for_ui(),
        }
    }

    // The open note, only in flute mode.
    fn flute_open_note_for_ui(&self) -> Option<u8> {
        if !self.flute_mode {
            return None;
        }
        self.open_note()
    }

    // A shape as the UI draws it on its key: its name and its notes, lowest
    // first, at the octave and key shift.
    fn shape_for_ui(&self, name: &str, strings: &[Option<u8>; STRING_COUNT]) -> ChordForUi {
        let mut notes = Vec::new();
        for note in strings.iter().flatten() {
            notes.push((i16::from(*note) + self.shift()) as u8);
        }
        notes.sort();
        ChordForUi {
            name: String::from(name),
            notes,
        }
    }
}

// A strum's way as the UI names it.
fn strum_word(way: StrumWay) -> &'static str {
    match way {
        StrumWay::Down => "down",
        StrumWay::Up => "up",
    }
}

fn guitar_list(on: bool, keys: Vec<&'static str>) -> Vec<&'static str> {
    if on {
        return keys;
    }
    Vec::new()
}

// Whether every note of `mapping` stays from 0 to 127, moved by `shift`.
fn fits_when_shifted(mapping: &KeyMapping, shift: i16) -> bool {
    if !mapping.guitar.fits_when_shifted(shift) {
        return false;
    }
    if !mapping.flute.fits_when_shifted(shift) {
        return false;
    }
    for notes in mapping.keys.values() {
        for note in notes {
            let moved = i16::from(*note) + shift;
            if !(0..=127).contains(&moved) {
                return false;
            }
        }
    }
    true
}

// With no song key to follow, chords get the names chord charts use most. A
// voicing not on its root says its lowest note, and notes that spell no major
// or minor chord are named one by one.
fn chord_for_ui(notes: &[u8]) -> ChordForUi {
    ChordForUi {
        name: name_of_notes(notes),
        notes: notes.to_vec(),
    }
}

pub fn name_of_notes(notes: &[u8]) -> String {
    let Some(chord) = chord_of_notes(notes) else {
        let mut names = Vec::new();
        for note in notes {
            names.push(note_name(*note));
        }
        return names.join(" ");
    };
    let name = chord_name(chord, None);
    if notes[0] % 12 == chord.pitch() {
        return name;
    }
    let bass = note_name(notes[0]);
    let bass = bass.trim_end_matches(|letter: char| letter.is_ascii_digit() || letter == '-');
    format!("{name}/{bass}")
}

// These tests only ask the key map what keys do. They make no sound.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::guitar::STRUM_START_MS;

    // The notes a press played, if it played a chord.
    fn chord_notes(action: Option<KeyAction>) -> Option<[u8; 3]> {
        match action {
            Some(KeyAction::PlayNotes(notes)) => notes.try_into().ok(),
            _ => None,
        }
    }

    // Presses each finger's keys, bottom row first, one finger after another,
    // and checks they play every note from `lowest` up, each one half step
    // above the last.
    fn assert_plays_in_order(fingers: &[[&str; 4]], lowest: u8) {
        let mut key_map = KeyMap::with_test_layout();
        let mut note = lowest;
        for finger in fingers {
            for key in finger {
                let action = key_map.press(key);
                assert_eq!(action, Some(KeyAction::PlayNote(note)), "key {key}");
                note += 1;
            }
        }
    }

    // Presses each key on a fresh key map, and checks it plays its chord's
    // notes, given as (key, notes).
    fn assert_chords(chords: &[(&str, [u8; 3])]) {
        for (key, notes) in chords {
            let mut key_map = KeyMap::with_test_layout();
            assert_eq!(chord_notes(key_map.press(key)), Some(*notes), "key {key}");
        }
    }

    #[test]
    fn the_right_hand_plays_g_sharp_3_to_d_sharp_5_finger_by_finger() {
        // G#3 is note 56.
        let fingers = [
            ["KeyN", "KeyH", "KeyY", "Digit6"],       // index reaching in
            ["KeyM", "KeyJ", "KeyU", "Digit7"],       // index
            ["Comma", "KeyK", "KeyI", "Digit8"],      // middle
            ["Period", "KeyL", "KeyO", "Digit9"],     // ring
            ["Slash", "Semicolon", "KeyP", "Digit0"], // pinky
        ];
        assert_plays_in_order(&fingers, 56);
    }

    #[test]
    fn each_letter_from_a_to_g_plays_its_major_chord() {
        // Each chord's root is in octave 3: C3 is note 48.
        assert_chords(&[
            ("KeyC", [48, 52, 55]), // C3 E3 G3
            ("KeyD", [50, 54, 57]), // D3 F#3 A3
            ("KeyE", [52, 56, 59]), // E3 G#3 B3
            ("KeyF", [53, 57, 60]), // F3 A3 C4
            ("KeyG", [55, 59, 62]), // G3 B3 D4
            ("KeyA", [57, 61, 64]), // A3 C#4 E4
            ("KeyB", [59, 63, 66]), // B3 D#4 F#4
        ]);
    }

    #[test]
    fn each_minor_chord_sits_next_to_its_major() {
        // The middle note is a half step lower than in the major chord.
        assert_chords(&[
            ("KeyX", [48, 51, 55]), // Cm: C3 Eb3 G3, left of C
            ("KeyS", [50, 53, 57]), // Dm: D3 F3 A3, left of D
            ("KeyW", [52, 55, 59]), // Em: E3 G3 B3, left of E
            ("KeyR", [53, 56, 60]), // Fm: F3 Ab3 C4, above F
            ("KeyT", [55, 58, 62]), // Gm: G3 Bb3 D4, above G
            ("KeyQ", [57, 60, 64]), // Am: A3 C4 E4, above A
            ("KeyV", [59, 62, 66]), // Bm: B3 D4 F#4, left of B
        ]);
    }

    #[test]
    fn the_number_row_plays_the_black_key_majors_low_to_high() {
        assert_chords(&[
            ("Digit1", [49, 53, 56]), // C#3 F3 G#3
            ("Digit2", [51, 55, 58]), // Eb3 G3 Bb3
            ("Digit3", [54, 58, 61]), // F#3 A#3 C#4
            ("Digit4", [56, 60, 63]), // Ab3 C4 Eb4
            ("Digit5", [58, 62, 65]), // Bb3 D4 F4
        ]);
    }

    #[test]
    fn the_left_edge_plays_the_black_key_minors_low_to_high() {
        assert_chords(&[
            ("Backquote", [49, 52, 56]), // C#m: C#3 E3 G#3
            ("Tab", [51, 54, 58]),         // Ebm: Eb3 Gb3 Bb3
            ("ControlLeft", [54, 57, 61]), // F#m: F#3 A3 C#4
            ("KeyZ", [56, 59, 63]),        // G#m: G#3 B3 D#4
            ("Space", [58, 61, 65]),       // Bbm: Bb3 Db4 F4
        ]);
    }

    #[test]
    fn all_24_chords_are_playable_each_on_one_key() {
        let chord_keys = KeyMap::with_test_layout().chord_keys();
        assert_eq!(chord_keys.len(), 24);

        // Every root from C3 to B3, once as a major chord and once as a
        // minor chord.
        for root in 48..60 {
            for quality in [Quality::Major, Quality::Minor] {
                let chord = Chord { root, quality };
                let mut keys = Vec::new();
                for (key, played) in &chord_keys {
                    if *played == chord {
                        keys.push(key.clone());
                    }
                }
                assert_eq!(keys.len(), 1, "{chord:?} is on {keys:?}");
            }
        }
    }

    #[test]
    fn holding_a_chord_key_changes_no_other_key() {
        // Space and left Control play chords of their own now, and left
        // Shift holds the vibrato key, so holding them leaves C a C chord
        // and M middle C.
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("Space");
        key_map.press("ControlLeft");
        key_map.press("ShiftLeft");
        assert_eq!(chord_notes(key_map.press("KeyC")), Some([48, 52, 55]));
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));
    }

    #[test]
    fn left_shift_holds_the_vibrato_key_until_it_is_let_go() {
        let mut key_map = KeyMap::with_test_layout();
        assert!(!key_map.holds_vibrato_key("ShiftLeft"));
        assert_eq!(key_map.press("ShiftLeft"), Some(KeyAction::HoldVibratoKey));
        assert!(key_map.holds_vibrato_key("ShiftLeft"));

        // Held, it is not held again, and it starts no notes to stop.
        assert_eq!(key_map.press("ShiftLeft"), None);
        assert_eq!(key_map.release("ShiftLeft"), Vec::<u8>::new());
        assert!(!key_map.holds_vibrato_key("ShiftLeft"));

        // No other key holds it, held or not.
        key_map.press("KeyC");
        assert!(!key_map.holds_vibrato_key("KeyC"));
        assert!(!key_map.holds_vibrato_key("ShiftRight"));
    }

    #[test]
    fn left_option_holds_the_glide_key_until_it_is_let_go() {
        let mut key_map = KeyMap::with_test_layout();
        assert!(!key_map.holds_glide_key(GLIDE_KEY));
        assert_eq!(key_map.press(GLIDE_KEY), Some(KeyAction::HoldGlideKey));
        assert!(key_map.holds_glide_key(GLIDE_KEY));

        // Held, it is not held again, and it starts no notes to stop.
        assert_eq!(key_map.press(GLIDE_KEY), None);
        assert_eq!(key_map.release(GLIDE_KEY), Vec::<u8>::new());
        assert!(!key_map.holds_glide_key(GLIDE_KEY));

        // No other key holds it, held or not: not right Option, and not the
        // vibrato key.
        key_map.press("ShiftLeft");
        assert!(!key_map.holds_glide_key("ShiftLeft"));
        assert!(!key_map.holds_vibrato_key(GLIDE_KEY));

    }

    #[test]
    fn f12_switches_the_wave() {
        let mut key_map = KeyMap::with_test_layout();
        assert_eq!(key_map.press("F12"), Some(KeyAction::SwitchWave));
    }

    #[test]
    fn right_shift_runs_the_looper_and_esc_removes_a_layer() {
        let mut key_map = KeyMap::with_test_layout();
        assert_eq!(key_map.press("ShiftRight"), Some(KeyAction::PressLooper));
        assert_eq!(key_map.press("Escape"), Some(KeyAction::RemoveLayer));
    }

    #[test]
    fn minus_and_equal_slow_the_beat_down_and_speed_it_up() {
        let mut key_map = KeyMap::with_test_layout();
        assert_eq!(key_map.press("Minus"), Some(KeyAction::SlowDown));
        assert_eq!(key_map.press("Equal"), Some(KeyAction::SpeedUp));
    }

    #[test]
    fn space_holds_the_pedal_until_it_is_let_go() {
        let mut key_map = KeyMap::new();
        assert!(!key_map.holds_pedal("Space"));
        assert_eq!(key_map.press("Space"), Some(KeyAction::HoldPedal));
        assert!(key_map.holds_pedal("Space"));
        // Held already, it does nothing more.
        assert_eq!(key_map.press("Space"), None);
        assert_eq!(key_map.release("Space"), Vec::<u8>::new());
        assert!(!key_map.holds_pedal("Space"));
        assert_eq!(key_map.layout_for_ui().pedal_keys, vec![String::from("Space")]);
        assert!(!key_map.holds_pedal("KeyA"));
    }

    #[test]
    fn in_drum_mode_space_hits_the_kick_and_a_scale_never_takes_it() {
        let mut key_map = KeyMap::new();
        key_map.set_drum_mode(true);
        assert!(key_map.layout_for_ui().pedal_keys.is_empty());
        assert!(matches!(key_map.press("Space"), Some(KeyAction::HitDrum(_))));
        assert!(!key_map.holds_pedal("Space"));
        key_map.release("Space");
        key_map.set_drum_mode(false);

        for scale in ["C major", "F# minor"] {
            let scale = Scale::of_name(scale).unwrap();
            key_map.use_mapping(KeyMapping::default_for(scale));
            assert_eq!(key_map.press("Space"), Some(KeyAction::HoldPedal));
            key_map.release("Space");
        }
        let mut mapping = KeyMapping::default();
        assert!(mapping.set_key("Space", &[60]).is_err());
    }

    #[test]
    fn keys_outside_the_layout_do_nothing() {
        // The keys past the right pinky, and the keys every tab keeps for
        // itself.
        let mut key_map = KeyMap::with_test_layout();
        let keys = [
            "CapsLock",
            "Enter",
            "Backspace",
            "ControlRight",
            "MetaLeft",
        ];
        for key in keys {
            // Caps Lock switches drum mode on Windows.
            if key == DRUM_MODE_KEY {
                continue;
            }
            assert_eq!(key_map.press(key), None, "key {key}");
        }

        // The layout holds the 24 chords, the 24 notes, the vibrato key, the
        // glide key, the wave key, the 4 beat and looper keys and the drum
        // mode key, and nothing else.
        assert_eq!(key_map.layout.len(), 56);
    }

    #[test]
    fn drum_mode_turns_the_letters_into_drums_and_back() {
        let mut key_map = KeyMap::with_test_layout();
        assert!(!key_map.drum_mode);
        // The drum mode key asks for the drums track, which turns it on.
        assert_eq!(key_map.press(DRUM_MODE_KEY), Some(KeyAction::JumpToDrums));
        key_map.release(DRUM_MODE_KEY);
        assert!(!key_map.drum_mode);
        key_map.set_drum_mode(true);
        assert!(key_map.drum_mode());

        // Space, the letters and the number row hit drums, held with the
        // pad's note so letting go ends it.
        assert_eq!(key_map.press("Space"), Some(KeyAction::HitDrum(0)));
        assert_eq!(key_map.release("Space"), vec![DRUM_FIRST_NOTE]);
        assert_eq!(key_map.press("KeyF"), Some(KeyAction::HitDrum(1)));
        assert_eq!(key_map.press("KeyE"), Some(KeyAction::HitDrum(4)));
        assert_eq!(key_map.press("KeyS"), Some(KeyAction::HitDrum(8)));
        assert_eq!(key_map.press("Digit1"), Some(KeyAction::HitDrum(10)));
        assert_eq!(key_map.press("Digit7"), Some(KeyAction::HitDrum(12)));
        assert_eq!(key_map.press("Quote"), Some(KeyAction::HitDrum(5)));

        // The beat, looper and sound keys still work, and the keys past the
        // little fingers hit nothing.
        assert_eq!(key_map.press("ShiftRight"), Some(KeyAction::PressLooper));
        assert_eq!(key_map.press("Minus"), Some(KeyAction::SlowDown));
        assert_eq!(key_map.press("ShiftLeft"), Some(KeyAction::HoldVibratoKey));
        assert_eq!(key_map.press("BracketLeft"), None);
        assert_eq!(key_map.press("Backquote"), None);
        // Tab picks the next drums track, one family to the next.
        assert_eq!(key_map.press("Tab"), Some(KeyAction::NextDrums));
        key_map.release("Tab");

        // The keys show each drum's name.
        let layout = key_map.layout_for_ui();
        assert!(layout.drum_mode);
        assert_eq!(layout.next_drums_keys, vec![String::from("Tab")]);
        assert_eq!(layout.drums.get("KeyJ"), Some(&"snare"));
        assert_eq!(layout.drums.get("Digit9"), Some(&"tambourine"));
        assert!(layout.notes.is_empty());
        assert!(layout.chords.is_empty());

        // Every pad is on a key.
        for name in PAD_NAMES {
            let on_a_key = layout.drums.values().any(|drum| *drum == name);
            assert!(on_a_key, "no key hits {name}");
        }

        // Off again, the keys play notes and chords again.
        assert_eq!(key_map.press(DRUM_MODE_KEY), Some(KeyAction::JumpToDrums));
        key_map.set_drum_mode(false);
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));
        assert!(key_map.layout_for_ui().drums.is_empty());
        assert!(key_map.layout_for_ui().next_drums_keys.is_empty());
        assert_ne!(key_map.press("Tab"), Some(KeyAction::NextDrums));
    }

    // The keys a touch typist's left hand plays, from the number row down.
    const LEFT_HAND: [&str; 20] = [
        "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyA",
        "KeyS", "KeyD", "KeyF", "KeyG", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB",
    ];

    // How many of the left hand's keys and of the right hand's hit `drum`.
    fn keys_per_hand(drums: &HashMap<String, &str>, drum: &str) -> (usize, usize) {
        let mut left = 0;
        let mut right = 0;
        for (key, name) in drums {
            if *name != drum || key == "Space" {
                continue;
            }
            if LEFT_HAND.contains(&key.as_str()) {
                left += 1;
            } else {
                right += 1;
            }
        }
        (left, right)
    }

    #[test]
    fn each_fast_drum_has_two_keys_under_each_hand() {
        let mut key_map = KeyMap::with_test_layout();
        key_map.set_drum_mode(true);
        let drums = key_map.layout_for_ui().drums;

        let fast = ["kick", "snare", "closed hat", "ride", "high tom", "mid tom", "low tom"];
        for drum in fast {
            assert_eq!(keys_per_hand(&drums, drum), (2, 2), "{drum}");
        }
        let one_each = ["open hat", "rim", "clap", "ride bell"];
        for drum in one_each {
            assert_eq!(keys_per_hand(&drums, drum), (1, 1), "{drum}");
        }

        // Each hand's two keys sit side by side in a row, under two fingers.
        let rolls = [
            ["KeyC", "KeyV", "KeyM", "Comma"],
            ["KeyD", "KeyF", "KeyJ", "KeyK"],
            ["KeyE", "KeyR", "KeyU", "KeyI"],
            ["Digit3", "Digit4", "Digit7", "Digit8"],
            ["KeyQ", "KeyW", "KeyO", "KeyP"],
            ["KeyA", "KeyS", "KeyL", "Semicolon"],
            ["KeyZ", "KeyX", "Period", "Slash"],
        ];
        for (keys, drum) in rolls.iter().zip(fast.iter()) {
            for key in keys {
                assert_eq!(drums.get(*key), Some(drum), "{key}");
            }
        }

        // The thumbs kick too.
        assert_eq!(drums.get("Space"), Some(&"kick"));
    }

    #[test]
    fn pressing_a_held_key_again_does_nothing() {
        let mut key_map = KeyMap::with_test_layout();
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));
        assert_eq!(key_map.press("KeyM"), None);

        // Once it's let go, it plays again.
        assert_eq!(key_map.release("KeyM"), vec![60]);
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));

        // The same goes for a chord.
        assert_eq!(chord_notes(key_map.press("KeyC")), Some([48, 52, 55]));
        assert_eq!(key_map.press("KeyC"), None);
        assert_eq!(key_map.release("KeyC"), vec![48, 52, 55]);
        assert_eq!(chord_notes(key_map.press("KeyC")), Some([48, 52, 55]));
    }

    #[test]
    fn letting_go_stops_the_notes_the_key_started() {
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("KeyM");
        key_map.press("KeyC");
        assert_eq!(key_map.release("KeyC"), vec![48, 52, 55]);
        assert_eq!(key_map.release("KeyM"), vec![60]);
    }

    #[test]
    fn a_note_a_chord_and_a_held_key_share_stops_when_both_are_let_go() {
        // The A chord (A3 C#4 E4) and H both play A3. The second press plays
        // it again.
        let mut key_map = KeyMap::with_test_layout();
        assert_eq!(chord_notes(key_map.press("KeyA")), Some([57, 61, 64]));
        assert_eq!(key_map.press("KeyH"), Some(KeyAction::PlayNote(57)));

        // Letting go of the chord stops its other notes, but A3 keeps
        // sounding for H, still held.
        assert_eq!(key_map.release("KeyA"), vec![61, 64]);
        assert_eq!(key_map.release("KeyH"), vec![57]);
    }

    #[test]
    fn a_note_two_held_chords_share_stops_when_both_are_let_go() {
        // The C chord (C3 E3 G3) and the E chord (E3 G#3 B3) both play E3.
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("KeyC");
        key_map.press("KeyE");

        // Letting go of E keeps E3 sounding for C, still held. E3 is C's
        // middle note, so every note of a held chord counts, not just its
        // root.
        assert_eq!(key_map.release("KeyE"), vec![56, 59]);
        assert_eq!(key_map.release("KeyC"), vec![48, 52, 55]);
    }

    #[test]
    fn a_chord_and_its_minor_share_notes_until_both_are_let_go() {
        // C (C3 E3 G3) and Cm (C3 Eb3 G3), on C and X side by side, both play
        // C3 and G3.
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("KeyC");
        key_map.press("KeyX");
        assert_eq!(key_map.release("KeyC"), vec![52]);
        assert_eq!(key_map.release("KeyX"), vec![48, 51, 55]);
    }

    #[test]
    fn letting_go_of_a_key_that_started_no_note_does_nothing() {
        let mut key_map = KeyMap::with_test_layout();
        let nothing: Vec<u8> = Vec::new();

        // Never pressed.
        assert_eq!(key_map.release("KeyM"), nothing);

        // Pressed, but it plays no note.
        key_map.press("F12");
        assert_eq!(key_map.release("F12"), nothing);
        key_map.press("ShiftRight");
        assert_eq!(key_map.release("ShiftRight"), nothing);

        // Let go of already.
        key_map.press("KeyM");
        key_map.release("KeyM");
        assert_eq!(key_map.release("KeyM"), nothing);
    }

    #[test]
    fn letting_go_stops_the_started_notes_even_after_the_layout_changes() {
        // Hold M, then move M to D4 while it's held. Letting go still stops
        // middle C, the note M started, so it can't get stuck.
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("KeyM");
        key_map.layout.insert(String::from("KeyM"), KeyRole::Notes(vec![62]));
        assert_eq!(key_map.release("KeyM"), vec![60]);

        // The next press plays the new note.
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(62)));

        // The same goes for a chord: hold C, then move C to the D chord.
        key_map.press("KeyC");
        key_map.layout.insert(String::from("KeyC"), KeyRole::Notes(major(50).notes().to_vec()));
        assert_eq!(key_map.release("KeyC"), vec![48, 52, 55]);
    }

    #[test]
    fn letting_go_of_everything_forgets_every_held_key() {
        let mut key_map = KeyMap::with_test_layout();
        key_map.press("KeyM");
        key_map.press("KeyC");
        key_map.press("Space");
        key_map.release_all();

        // Nothing is left to let go of, and the keys play again.
        let nothing: Vec<u8> = Vec::new();
        assert_eq!(key_map.release("KeyM"), nothing);
        assert_eq!(key_map.release("KeyC"), nothing);
        assert_eq!(key_map.release("Space"), nothing);
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));
        assert_eq!(chord_notes(key_map.press("KeyC")), Some([48, 52, 55]));
        assert_eq!(chord_notes(key_map.press("Space")), Some([58, 61, 65]));
    }

    #[test]
    fn the_chord_keys_list_what_each_press_plays() {
        // Compose shows guidance for each of these, so each must be what
        // the key really plays.
        let chord_keys = KeyMap::with_test_layout().chord_keys();
        for (key, chord) in chord_keys {
            let mut key_map = KeyMap::with_test_layout();
            assert_eq!(key_map.press(&key), Some(KeyAction::PlayNotes(chord.notes().to_vec())), "key {key}");
        }
    }

    #[test]
    fn the_note_keys_list_what_each_press_plays() {
        // Compose shows guidance for each of these too.
        let note_keys = KeyMap::with_test_layout().note_keys();
        assert_eq!(note_keys.len(), 24);
        for (key, note) in note_keys {
            let mut key_map = KeyMap::with_test_layout();
            assert_eq!(key_map.press(&key), Some(KeyAction::PlayNote(note)), "key {key}");
        }
    }

    #[test]
    fn the_ui_is_told_every_note_chord_wave_and_beat_key() {
        let key_map = KeyMap::with_test_layout();
        let layout = key_map.layout_for_ui();

        assert_eq!(layout.notes.len(), 24);
        for (key, note) in MELODY_NOTES {
            assert_eq!(layout.notes.get(key), Some(&note), "key {key}");
        }
        assert_eq!(layout.chords.len(), 24);
        for (key, chord) in CHORDS {
            assert_eq!(layout.chords[key].notes, chord.notes().to_vec(), "key {key}");
        }
        assert_eq!(layout.wave_keys, vec![String::from("F12")]);
        assert_eq!(layout.beat_keys.len(), 4);
        assert_eq!(layout.beat_keys["ShiftRight"], "looper");
        assert_eq!(layout.beat_keys["Escape"], "clear");
        assert_eq!(layout.beat_keys["Minus"], "slower");
        assert_eq!(layout.beat_keys["Equal"], "faster");
    }

    #[test]
    fn the_ui_is_told_each_chord_by_its_common_name() {
        let chords = KeyMap::with_test_layout().layout_for_ui().chords;
        let names = [
            ("KeyC", "C"),
            ("KeyX", "Cm"),
            ("KeyQ", "Am"),
            ("Digit1", "C#"),
            ("Digit2", "Eb"),
            ("Digit3", "F#"),
            ("Digit4", "Ab"),
            ("Digit5", "Bb"),
            ("Backquote", "C#m"),
            ("Tab", "Ebm"),
            ("ControlLeft", "F#m"),
            ("KeyZ", "G#m"),
            ("Space", "Bbm"),
        ];
        for (key, name) in names {
            assert_eq!(chords[key].name, name, "key {key}");
        }
    }

    #[test]
    fn the_ui_is_told_the_layout_as_it_is_now() {
        // Move M to D4, and the UI is told M plays D4.
        let mut key_map = KeyMap::with_test_layout();
        key_map.layout.insert(String::from("KeyM"), KeyRole::Notes(vec![62]));

        let layout = key_map.layout_for_ui();
        assert_eq!(layout.notes.get("KeyM"), Some(&62));
    }

    #[test]
    fn the_ui_reads_the_layout_by_these_names() {
        // The UI reads these names (KeyLayout in ui/keyboard.ts), so
        // renaming them here would leave keys blank.
        let key_map = KeyMap::with_test_layout();
        let json = serde_json::to_value(key_map.layout_for_ui()).unwrap();
        assert_eq!(json["notes"]["KeyM"], 60);
        assert_eq!(json["chords"]["KeyC"]["name"], "C");
        assert_eq!(json["chords"]["KeyC"]["notes"][0], 48);
        assert_eq!(json["chords"]["KeyC"]["notes"][2], 55);
        assert_eq!(json["chords"]["KeyX"]["name"], "Cm");
        assert_eq!(json["wave_keys"][0], "F12");
        assert_eq!(json["vibrato_keys"][0], "ShiftLeft");
        assert_eq!(json["glide_keys"][0], GLIDE_KEY);
        assert_eq!(json["beat_keys"]["ShiftRight"], "looper");
    }
    #[test]
    fn shifting_changes_all_future_notes_but_releases_original_pitches() {
        let mut map = KeyMap::with_test_layout();
        map.press("KeyM");
        map.press("KeyC");
        map.shift_octave(2);
        assert_eq!(map.layout_for_ui().notes["KeyM"], 84);
        assert_eq!(map.layout_for_ui().chords["KeyC"].notes, vec![72, 76, 79]);
        // C4 is shared with neither C3 chord note, so both releases keep their pitches.
        assert_eq!(map.release("KeyM"), vec![60]);
        assert_eq!(map.release("KeyC"), vec![48, 52, 55]);
        assert_eq!(map.press("KeyM"), Some(KeyAction::PlayNote(84)));
    }

    #[test]
    fn octave_limits_keep_the_complete_mapping_in_midi_range() {
        let mut map = KeyMap::with_test_layout();
        map.shift_octave(-4);
        assert_eq!(map.layout_for_ui().octave, -4);
        assert_eq!(map.layout_for_ui().chords["KeyC"].notes[0], 0);
        map.shift_octave(-1);
        assert_eq!(map.layout_for_ui().octave, -4);
        map.shift_octave(8);
        assert_eq!(map.layout_for_ui().notes["Backslash"], 127);
        map.shift_octave(1);
        assert_eq!(map.layout_for_ui().octave, 4);
    }

    #[test]
    fn with_no_scale_picked_no_key_plays_a_note() {
        let mut key_map = KeyMap::new();
        key_map.follow(&KeyMapping::default());
        assert_eq!(key_map.press("KeyM"), None);
        assert_eq!(key_map.press("KeyC"), None);
        assert_eq!(key_map.press("ShiftRight"), Some(KeyAction::PressLooper));
        assert!(key_map.note_keys().is_empty());
        assert!(key_map.chord_keys().is_empty());
    }

    fn c_major() -> KeyMapping {
        KeyMapping::default_for(Scale {
            tonic: 0,
            kind: crate::scales::ScaleKind::Major,
        })
    }

    #[test]
    fn the_keys_follow_the_songs_mapping() {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        assert_eq!(key_map.press("KeyJ"), Some(KeyAction::PlayNote(60)));
        key_map.release("KeyJ");
        assert_eq!(key_map.press("KeyF"), Some(KeyAction::PlayNotes(vec![48, 52, 55])));
    }

    #[test]
    fn a_key_can_play_any_set_of_notes() {
        let mut mapping = KeyMapping::default();
        mapping.set_key("KeyJ", &[60, 64, 67, 71]).unwrap();
        mapping.set_key("KeyK", &[60, 67]).unwrap();
        let mut key_map = KeyMap::new();
        key_map.follow(&mapping);
        assert_eq!(key_map.press("KeyJ"), Some(KeyAction::PlayNotes(vec![60, 64, 67, 71])));
        assert_eq!(key_map.release("KeyJ"), vec![60, 64, 67, 71]);

        let layout = key_map.layout_for_ui();
        assert_eq!(layout.chords["KeyJ"].name, "C");
        assert_eq!(layout.chords["KeyK"].name, "C4 G4");
        assert_eq!(key_map.chord_keys().len(), 1);
        assert!(key_map.note_keys().is_empty());
    }

    #[test]
    fn a_voicing_says_its_lowest_note() {
        assert_eq!(name_of_notes(&[52, 55, 60]), "C/E");
        assert_eq!(name_of_notes(&[48, 52, 55]), "C");
        assert_eq!(name_of_notes(&[55, 60, 64]), "C/G");
    }

    #[test]
    fn a_section_change_keeps_held_notes_sounding() {
        let mut other = KeyMapping::default();
        other.set_key("KeyJ", &[70]).unwrap();
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        assert_eq!(key_map.press("KeyJ"), Some(KeyAction::PlayNote(60)));
        key_map.follow(&other);
        // Still held, then it stops the note it started.
        assert_eq!(key_map.press("KeyJ"), None);
        assert_eq!(key_map.release("KeyJ"), vec![60]);
        assert_eq!(key_map.press("KeyJ"), Some(KeyAction::PlayNote(70)));
    }

    #[test]
    fn the_play_tab_follows_its_own_scale_and_trying_comes_first() {
        let mut key_map = KeyMap::new();
        let song = c_major();
        key_map.set_on_play_tab(true);
        key_map.follow(&song);
        assert!(key_map.note_keys().is_empty());

        let a_minor = Scale {
            tonic: 9,
            kind: crate::scales::ScaleKind::Minor,
        };
        key_map.set_play_scale(Some(a_minor));
        key_map.follow(&song);
        assert_eq!(key_map.note_keys()["KeyJ"], 57);

        key_map.set_on_play_tab(false);
        key_map.follow(&song);
        assert_eq!(key_map.note_keys()["KeyJ"], 60);

        let mut tried = KeyMapping::default();
        tried.set_key("KeyJ", &[72]).unwrap();
        key_map.set_trying(Some(tried));
        key_map.follow(&song);
        assert_eq!(key_map.note_keys()["KeyJ"], 72);
        assert!(key_map.layout_for_ui().trying);

        key_map.set_trying(None);
        key_map.follow(&song);
        assert_eq!(key_map.note_keys()["KeyJ"], 60);
    }

    #[test]
    fn any_change_to_the_songs_keys_ends_a_try() {
        let song = c_major();
        let mut key_map = KeyMap::new();
        key_map.follow(&song);
        let mut tried = KeyMapping::default();
        tried.set_key("KeyJ", &[72]).unwrap();
        key_map.set_trying(Some(tried));
        key_map.follow(&song);
        key_map.follow(&song);
        assert_eq!(key_map.note_keys()["KeyJ"], 72);

        // Another song opened, say.
        let mut other = song.clone();
        other.set_key("KeyJ", &[61]).unwrap();
        key_map.follow(&other);
        assert!(!key_map.layout_for_ui().trying);
        assert_eq!(key_map.note_keys()["KeyJ"], 61);
    }

    #[test]
    fn an_octave_shift_is_kept_across_mappings_and_refused_past_the_range() {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        key_map.shift_octave(1);
        assert_eq!(key_map.note_keys()["KeyJ"], 72);

        let mut high = KeyMapping::default();
        high.set_key("KeyJ", &[120]).unwrap();
        key_map.follow(&high);
        // 132 is past the top, so the shift goes.
        assert_eq!(key_map.octave(), 0);
        assert_eq!(key_map.note_keys()["KeyJ"], 120);
        key_map.shift_octave(1);
        assert_eq!(key_map.octave(), 0);
        assert!(!key_map.layout_for_ui().octave_up_fits);
        assert!(key_map.layout_for_ui().octave_down_fits);
    }

    #[test]
    fn a_key_shift_moves_the_keys_with_the_octave_and_goes_last_past_the_range() {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        key_map.set_key_shift(2);
        assert_eq!(key_map.note_keys()["KeyJ"], 62);
        key_map.shift_octave(1);
        assert_eq!(key_map.note_keys()["KeyJ"], 74);
        key_map.set_key_shift(0);
        assert_eq!(key_map.note_keys()["KeyJ"], 72);

        let mut high = KeyMapping::default();
        high.set_key("KeyJ", &[120]).unwrap();
        key_map.follow(&high);
        key_map.set_key_shift(7);
        assert_eq!(key_map.note_keys()["KeyJ"], 127);
        // 128 is past the top: the octave would go first, but there is none.
        key_map.set_key_shift(8);
        assert_eq!(key_map.key_shift(), 0);
        assert_eq!(key_map.note_keys()["KeyJ"], 120);

        // An octave up that the key shift pushes past the top is refused.
        let mut middle = KeyMapping::default();
        middle.set_key("KeyJ", &[100]).unwrap();
        key_map.follow(&middle);
        key_map.set_key_shift(5);
        key_map.shift_octave(1);
        assert_eq!(key_map.note_keys()["KeyJ"], 117);
        key_map.shift_octave(1);
        assert_eq!(key_map.octave(), 1);
        assert_eq!(key_map.note_keys()["KeyJ"], 117);
    }

    fn guitar_keys() -> KeyMap {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        key_map.set_guitar_mode(true);
        key_map
    }

    fn plucked(action: Option<KeyAction>) -> (Option<u8>, u8, u8) {
        match action {
            Some(KeyAction::Pluck { after, note, velocity }) => (after, note, velocity),
            other => panic!("not a pluck: {other:?}"),
        }
    }

    #[test]
    fn the_right_hand_plucks_six_strings_with_the_thinnest_on_the_right() {
        let mut key_map = guitar_keys();
        let notes = [40, 45, 50, 55, 59, 64];
        for (key, note) in STRING_KEYS.iter().zip(notes) {
            assert_eq!(plucked(key_map.press(key)), (None, note, LAPTOP_VELOCITY));
        }
        // Coming up, a string rings on.
        assert_eq!(key_map.release("KeyU"), Vec::<u8>::new());
        // Other right-hand keys play nothing.
        assert_eq!(key_map.press("KeyH"), None);
        assert_eq!(key_map.press("Digit7"), None);
    }

    fn strummed(action: Option<KeyAction>) -> (Vec<Pluck>, u32) {
        match action {
            Some(KeyAction::Strum { plucks, gap_ms }) => (plucks, gap_ms),
            other => panic!("not a strum: {other:?}"),
        }
    }

    fn notes_of_plucks(plucks: &[Pluck]) -> Vec<u8> {
        let mut notes = Vec::new();
        for pluck in plucks {
            notes.push(pluck.note);
        }
        notes
    }

    #[test]
    fn j_strums_down_and_k_strums_up_the_strings_the_shape_plays() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR"); // C: x 48 55 60 64 67
        let (plucks, gap_ms) = strummed(key_map.press("KeyJ"));
        assert_eq!(notes_of_plucks(&plucks), vec![48, 55, 60, 64, 67]);
        assert_eq!(gap_ms, STRUM_START_MS);
        for pluck in &plucks {
            assert_eq!(pluck.after, None);
            assert_eq!(pluck.velocity, LAPTOP_VELOCITY);
        }
        // Coming up, the strings ring on, and a held strum key strums once.
        assert_eq!(key_map.press("KeyJ"), None);
        assert_eq!(key_map.release("KeyJ"), Vec::<u8>::new());

        let (plucks, _) = strummed(key_map.press("KeyK"));
        assert_eq!(notes_of_plucks(&plucks), vec![67, 64, 60, 55, 48]);
    }

    #[test]
    fn a_strum_with_no_shape_plays_the_open_strings_and_stops_what_rang_before() {
        let mut key_map = guitar_keys();
        let (plucks, _) = strummed(key_map.press("KeyJ"));
        assert_eq!(notes_of_plucks(&plucks), vec![40, 45, 50, 55, 59, 64]);
        key_map.release("KeyJ");

        // A C moves the ringing strings there, and letting go of it moves
        // nothing, so the open strum stops each C note to play.
        key_map.press("KeyR");
        key_map.release("KeyR");
        let (plucks, _) = strummed(key_map.press("KeyK"));
        assert_eq!(plucks[0], Pluck { after: Some(67), note: 64, velocity: LAPTOP_VELOCITY });
    }

    #[test]
    fn a_palm_mutes_a_strum_until_its_key_comes_up() {
        let mut key_map = guitar_keys();
        key_map.press("Space");
        let (plucks, _) = strummed(key_map.press("KeyJ"));
        for pluck in &plucks {
            assert_eq!(pluck.velocity, MUTED_VELOCITY);
        }
        assert_eq!(key_map.release("KeyJ"), vec![40, 45, 50, 55, 59, 64]);
    }

    #[test]
    fn a_strum_takes_the_song_s_speed_and_a_shape_of_silence_strums_nothing() {
        let mut mapping = c_major();
        mapping.guitar.set_strum_ms(60).unwrap();
        mapping.guitar.set_shape("KeyQ", "none", [None; STRING_COUNT]).unwrap();
        let mut key_map = KeyMap::new();
        key_map.follow(&mapping);
        key_map.set_guitar_mode(true);
        assert_eq!(strummed(key_map.press("KeyJ")).1, 60);
        key_map.release("KeyJ");
        key_map.press("KeyQ");
        assert_eq!(key_map.press("KeyK"), None);
        assert_eq!(key_map.release("KeyK"), Vec::<u8>::new());
    }

    #[test]
    fn the_screen_shows_the_strum_keys_only_on_a_guitar() {
        let mut key_map = guitar_keys();
        let layout = key_map.layout_for_ui();
        assert_eq!(layout.strum_keys.get("KeyJ"), Some(&"down"));
        assert_eq!(layout.strum_keys.get("KeyK"), Some(&"up"));
        key_map.set_guitar_mode(false);
        assert!(key_map.layout_for_ui().strum_keys.is_empty());
        assert_eq!(key_map.press("KeyJ"), Some(KeyAction::PlayNote(60)));
    }

    #[test]
    fn the_play_tab_strums_at_the_song_s_speed() {
        let mut song = c_major();
        song.guitar.set_strum_ms(70).unwrap();
        let mut key_map = KeyMap::new();
        key_map.set_on_play_tab(true);
        key_map.set_play_scale(Some(Scale { tonic: 9, kind: crate::scales::ScaleKind::Minor }));
        key_map.follow(&song);
        key_map.set_guitar_mode(true);
        assert_eq!(strummed(key_map.press("KeyJ")).1, 70);
    }

    #[test]
    fn the_screen_shows_no_strum_keys_when_no_string_plays() {
        let mut key_map = KeyMap::new();
        key_map.follow(&KeyMapping::default());
        key_map.set_guitar_mode(true);
        assert!(key_map.layout_for_ui().strum_keys.is_empty());
    }

    #[test]
    fn a_left_key_gives_the_strings_its_shape_and_leaves_its_silent_ones_silent() {
        let mut key_map = guitar_keys();
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(StringChanges::default())));
        // C on the A string: its low E is silent.
        assert_eq!(key_map.press("KeyU"), None);
        assert_eq!(plucked(key_map.press("KeyI")).1, 48);
        key_map.release("KeyI");
        // It rings on until it is plucked again, now open.
        assert_eq!(key_map.release("KeyR"), Vec::<u8>::new());
        assert_eq!(plucked(key_map.press("KeyI")), (Some(48), 45, LAPTOP_VELOCITY));
    }

    #[test]
    fn a_string_plucked_again_on_its_note_has_nothing_to_stop() {
        let mut key_map = guitar_keys();
        assert_eq!(plucked(key_map.press("KeyU")).1, 40);
        key_map.release("KeyU");
        assert_eq!(plucked(key_map.press("KeyU")), (None, 40, LAPTOP_VELOCITY));
    }

    #[test]
    fn moving_the_left_hand_carries_on_only_the_strings_that_change() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR"); // C: x 48 55 60 64 67
        key_map.press("KeyO");
        key_map.press("KeyP");
        key_map.release("KeyO");
        key_map.release("KeyP");
        // G: 43 50 55 59 62 67, so 55 rings on and 60 moves to 59.
        let expected = StringChanges {
            stops: Vec::new(),
            moves: vec![(60, 59)],
        };
        assert_eq!(key_map.press("KeyE"), Some(KeyAction::ChangeStrings(expected)));
    }

    #[test]
    fn a_string_the_new_shape_leaves_silent_rings_on() {
        let mut key_map = guitar_keys();
        key_map.press("KeyU"); // open low E, 40
        key_map.release("KeyU");
        // C leaves the low E silent.
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(StringChanges::default())));
        assert_eq!(key_map.ringing[0], Some(40));
    }

    #[test]
    fn letting_go_of_the_last_shape_leaves_the_strings_ringing() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR");
        key_map.press("KeyO"); // 55
        key_map.press("KeyP"); // 60
        key_map.release("KeyO");
        key_map.release("KeyP");
        assert_eq!(key_map.release("KeyR"), Vec::<u8>::new());
        assert_eq!(key_map.take_released_changes(), StringChanges::default());
        assert_eq!(key_map.ringing[3], Some(60));

        // The next shape moves them from where they rang, not from open.
        let expected = StringChanges {
            stops: Vec::new(),
            moves: vec![(60, 59)],
        };
        assert_eq!(key_map.press("KeyE"), Some(KeyAction::ChangeStrings(expected)));
    }

    #[test]
    fn letting_go_of_a_newer_shape_moves_back_to_the_older() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR");
        key_map.press("KeyP"); // 60
        key_map.release("KeyP");
        key_map.press("KeyE"); // to 59
        assert_eq!(key_map.release("KeyE"), Vec::<u8>::new());
        let expected = StringChanges {
            stops: Vec::new(),
            moves: vec![(59, 60)],
        };
        assert_eq!(key_map.take_released_changes(), expected);
        assert_eq!(key_map.take_released_changes(), StringChanges::default());
    }

    fn ringing_keys(open: [u8; STRING_COUNT], shape: [u8; STRING_COUNT]) -> KeyMap {
        let mut mapping = c_major();
        mapping.guitar.open = open.map(Some);
        mapping.guitar.set_shape("KeyR", "test", shape.map(Some)).unwrap();
        let mut key_map = KeyMap::new();
        key_map.follow(&mapping);
        key_map.set_guitar_mode(true);
        for key in STRING_KEYS {
            key_map.press(key);
            key_map.release(key);
        }
        key_map
    }

    #[test]
    fn a_move_never_lands_on_a_note_still_to_move_away() {
        // Each string takes the next one's note, thin strings first.
        let mut key_map = ringing_keys([40, 45, 50, 55, 59, 64], [45, 50, 55, 59, 64, 69]);
        let expected = StringChanges {
            stops: Vec::new(),
            moves: vec![(64, 69), (59, 64), (55, 59), (50, 55), (45, 50), (40, 45)],
        };
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(expected)));
    }

    #[test]
    fn strings_swapping_notes_leave_the_same_notes_sounding() {
        let mut key_map = ringing_keys([40, 45, 50, 55, 59, 64], [45, 40, 50, 55, 59, 64]);
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(StringChanges::default())));
        assert_eq!(key_map.ringing[0], Some(45));
        assert_eq!(key_map.ringing[1], Some(40));
    }

    #[test]
    fn a_string_moving_to_a_note_already_sounding_joins_it() {
        let mut key_map = ringing_keys([40, 45, 50, 55, 59, 64], [45, 45, 50, 55, 59, 64]);
        let expected = StringChanges {
            stops: vec![40],
            moves: Vec::new(),
        };
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(expected)));
        assert_eq!(key_map.ringing[0], Some(45));
    }

    #[test]
    fn strings_sharing_a_voice_leave_it_with_the_one_that_stays() {
        let mut key_map = ringing_keys([50, 50, 50, 55, 59, 64], [50, 52, 50, 55, 59, 64]);
        // The note 52 has no voice of its own, so nothing moves.
        assert_eq!(key_map.press("KeyR"), Some(KeyAction::ChangeStrings(StringChanges::default())));
        assert_eq!(key_map.ringing[1], None);
    }

    #[test]
    fn a_string_plucked_on_another_note_says_which_it_leaves() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR");
        key_map.press("KeyP"); // 60
        key_map.release("KeyP");
        key_map.release("KeyR"); // Still ringing 60, and now open.
        let action = key_map.press("KeyP");
        let Some(KeyAction::Pluck { after, .. }) = action else {
            panic!("a pluck");
        };
        assert_eq!(after, Some(60));
    }

    #[test]
    fn two_strings_on_one_note_stop_together() {
        let mut mapping = c_major();
        mapping.guitar.open = [Some(50), Some(50), None, None, None, None];
        let mut key_map = KeyMap::new();
        key_map.follow(&mapping);
        key_map.set_guitar_mode(true);
        key_map.press("KeyU");
        key_map.press("KeyI");
        key_map.release("KeyU");
        key_map.release("KeyI");
        // One string moving leaves the other ringing that note.
        assert_eq!(key_map.press("Space"), Some(KeyAction::StopNotes(vec![50])));
    }

    #[test]
    fn a_palm_stops_the_strings_and_mutes_plucks_until_it_comes_up() {
        let mut key_map = guitar_keys();
        key_map.press("KeyU");
        key_map.press("KeyI");
        key_map.release("KeyU");
        key_map.release("KeyI");
        assert_eq!(key_map.press("Space"), Some(KeyAction::StopNotes(vec![40, 45])));
        assert!(!key_map.holds_pedal("Space"));
        assert_eq!(plucked(key_map.press("KeyU")), (None, 40, MUTED_VELOCITY));
        // Muted, it ends with its key.
        assert_eq!(key_map.release("KeyU"), vec![40]);
        key_map.release("Space");
        assert_eq!(plucked(key_map.press("KeyU")).2, LAPTOP_VELOCITY);
    }

    #[test]
    fn arrows_shift_a_guitar_s_octave_like_any_other_keys() {
        let mut key_map = guitar_keys();
        key_map.shift_octave(1);
        assert_eq!(plucked(key_map.press("KeyU")).1, 52);
        key_map.shift_octave(-2);
        key_map.release("KeyU");
        assert_eq!(plucked(key_map.press("KeyU")).1, 28);
        // A section's key shift moves the strings too.
        key_map.set_key_shift(2);
        key_map.release("KeyU");
        assert_eq!(plucked(key_map.press("KeyU")).1, 30);
    }

    #[test]
    fn a_section_s_guitar_takes_over_for_the_next_pluck() {
        let mut key_map = guitar_keys();
        let mut other = c_major();
        other.guitar.open[0] = Some(38);
        key_map.follow(&other);
        assert_eq!(plucked(key_map.press("KeyU")).1, 38);
    }

    #[test]
    fn the_ui_is_told_the_guitar_s_keys_and_the_shape_held() {
        let mut key_map = guitar_keys();
        let layout = key_map.layout_for_ui();
        assert!(layout.guitar_mode);
        assert_eq!(layout.guitar_strings.len(), 6);
        assert_eq!(layout.guitar_shapes.len(), 20);
        assert_eq!(layout.notes["KeyU"], 40);
        assert_eq!(layout.chords["KeyR"].name, "C");
        assert_eq!(layout.damp_keys, vec![String::from("Space")]);
        assert!(layout.pedal_keys.is_empty());
        key_map.press("KeyR");
        let layout = key_map.layout_for_ui();
        assert!(!layout.notes.contains_key("KeyU"));
        assert_eq!(layout.notes["KeyI"], 48);
    }

    #[test]
    fn with_no_scale_a_guitar_plays_nothing() {
        let mut key_map = KeyMap::new();
        key_map.set_guitar_mode(true);
        assert_eq!(key_map.press("KeyU"), None);
    }

    #[test]
    fn letting_go_of_everything_forgets_the_guitar_too() {
        let mut key_map = guitar_keys();
        key_map.press("KeyR");
        key_map.press("Space");
        key_map.release_all();
        assert_eq!(plucked(key_map.press("KeyU")), (None, 40, LAPTOP_VELOCITY));
    }

    #[test]
    fn the_keys_for_a_chord_put_the_one_on_its_root_first() {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        let chord = chord_of_notes(&[48, 52, 55]).unwrap();
        let keys = key_map.keys_for_chord(chord);
        assert_eq!(keys[0], "KeyF");
        assert!(keys.contains(&String::from("KeyB")));
        assert_eq!(key_map.keys_playing(&[52, 55, 60]), vec![String::from("KeyB")]);
    }

    fn flute_keys() -> KeyMap {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        key_map.set_flute_mode(true);
        key_map
    }

    fn blown(note: u8) -> Option<KeyAction> {
        Some(KeyAction::Flute(FluteMove::Blow {
            note,
            velocity: LAPTOP_VELOCITY,
        }))
    }

    fn slurred(from: u8, to: u8) -> Option<KeyAction> {
        Some(KeyAction::Flute(FluteMove::Slur { from, to }))
    }

    #[test]
    fn on_a_flute_space_blows_the_finger_held_and_letting_go_stops_it() {
        let mut key_map = flute_keys();
        assert_eq!(key_map.press("KeyA"), None);
        assert_eq!(key_map.press("Space"), blown(60));
        assert_eq!(key_map.release("Space"), vec![60]);
        assert_eq!(key_map.release("KeyA"), Vec::<u8>::new());
    }

    #[test]
    fn on_a_flute_a_finger_while_blowing_slurs_and_lifting_it_slurs_back() {
        let mut key_map = flute_keys();
        key_map.press("KeyA");
        key_map.press("Space");
        assert_eq!(key_map.press("Semicolon"), slurred(60, 76));
        assert_eq!(key_map.release("Semicolon"), Vec::<u8>::new());
        let changes = key_map.take_released_changes();
        assert_eq!(changes.moves, vec![(76, 60)]);
        assert!(changes.stops.is_empty());
        assert_eq!(key_map.release("Space"), vec![60]);
    }

    #[test]
    fn on_a_flute_the_top_row_plays_the_home_row_an_octave_up() {
        let mut key_map = flute_keys();
        key_map.press("Space");
        assert_eq!(key_map.press("KeyQ"), blown(72));
        assert_eq!(key_map.press("KeyP"), slurred(72, 88));
        assert_eq!(key_map.release("Space"), vec![88]);
    }

    #[test]
    fn on_a_flute_space_alone_plays_the_open_note_after_its_wait() {
        let mut key_map = flute_keys();
        assert_eq!(key_map.press("Space"), None);
        assert_eq!(key_map.take_due_flute(Instant::now()), None);
        let due = Instant::now() + crate::flute::OPEN_WAIT;
        let open = FluteMove::Blow {
            note: 77,
            velocity: crate::flute::OPEN_VELOCITY,
        };
        assert_eq!(key_map.take_due_flute(due), Some(open));
        assert_eq!(key_map.take_due_flute(due), None);
        assert_eq!(key_map.release("Space"), vec![77]);
    }

    #[test]
    fn the_open_note_waits_only_on_a_flute() {
        let mut key_map = flute_keys();
        key_map.press("Space");
        key_map.set_flute_mode(false);
        let later = Instant::now() + crate::flute::OPEN_WAIT;
        assert_eq!(key_map.take_due_flute(later), None);
    }

    #[test]
    fn a_flute_moves_with_the_octave_and_stops_where_its_top_would_leave_the_range() {
        let mut key_map = KeyMap::new();
        let mut mapping = KeyMapping::default();
        mapping.flute = c_major().flute;
        key_map.follow(&mapping);
        key_map.set_flute_mode(true);
        key_map.shift_octave(1);
        key_map.press("Space");
        assert_eq!(key_map.press("KeyA"), blown(72));
        key_map.release("KeyA");
        key_map.release("Space");
        // The open note's octave, 77 + 12, reaches 125 three octaves up.
        key_map.shift_octave(1);
        key_map.shift_octave(1);
        assert_eq!(key_map.octave(), 3);
        key_map.shift_octave(1);
        assert_eq!(key_map.octave(), 3);
    }

    #[test]
    fn a_note_blown_when_the_flute_goes_away_stops_with_the_breath() {
        let mut key_map = flute_keys();
        key_map.press("KeyD");
        key_map.press("Space");
        key_map.set_flute_mode(false);
        assert_eq!(key_map.release("Space"), vec![64]);
    }

    #[test]
    fn a_note_key_held_when_the_flute_comes_in_still_stops() {
        let mut key_map = KeyMap::new();
        key_map.follow(&c_major());
        let Some(KeyRole::Notes(notes)) = key_map.layout.get("KeyA").cloned() else {
            panic!("KeyA plays no notes in C major");
        };
        key_map.press("KeyA");
        key_map.set_flute_mode(true);
        assert_eq!(key_map.release("KeyA"), notes);
    }

    #[test]
    fn with_no_scale_a_flute_plays_nothing() {
        let mut key_map = KeyMap::new();
        key_map.set_flute_mode(true);
        assert_eq!(key_map.press("KeyA"), None);
        assert_eq!(key_map.press("Space"), None);
        let later = Instant::now() + crate::flute::OPEN_WAIT;
        assert_eq!(key_map.take_due_flute(later), None);
        assert_eq!(key_map.release("Space"), Vec::<u8>::new());
    }

    #[test]
    fn the_screen_shows_a_flute_s_notes_its_breath_and_its_open_note() {
        let mut key_map = flute_keys();
        let layout = key_map.layout_for_ui();
        assert!(layout.flute_mode);
        assert_eq!(layout.notes["KeyA"], 60);
        assert_eq!(layout.notes["Semicolon"], 76);
        assert_eq!(layout.notes["KeyQ"], 72);
        assert_eq!(layout.breath_keys, vec![String::from("Space")]);
        assert_eq!(layout.open_note, Some(77));

        key_map.set_flute_mode(false);
        let layout = key_map.layout_for_ui();
        assert!(!layout.flute_mode);
        assert!(layout.breath_keys.is_empty());
        assert_eq!(layout.open_note, None);
    }
}
