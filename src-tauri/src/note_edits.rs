// What jello_notes can do to notes before they are written
// (docs/design.md#finer-notes): draw them on a grid, repeat them, pick some
// of them, and move, shorten, straighten, swing or loosen them. It only
// works on lists of notes; layer_notes.rs reads and writes the loop's.

use serde_json::Value;

use crate::kit_file::KitFile;
use crate::layer_notes::{LAYER_MOST_NOTES, WrittenNote, pitch_called};
use crate::scales::Scale;

// Notes above this are drums and the vibrato, glide and pedal keys, which
// have no pitch to move.
const HIGHEST_PITCH: u8 = 127;

// A swing of 50 is straight, 67 a triplet feel, 75 the furthest.
const STRAIGHT: f64 = 50.0;
const FURTHEST_SWING: f64 = 75.0;
const SWING_GRID: f64 = 0.5;

// The furthest notes are loosened, in ms.
const MOST_LOOSE_MS: f64 = 100.0;

// The shortest hold an edit leaves a note, in beats.
const SHORTEST_HOLD: f64 = 0.01;

// The smallest step of a grid, in beats: a 128th note.
const SMALLEST_STEP: f64 = 0.03125;

// Two beats closer than this are the same one.
const SAME_BEAT: f64 = 1e-6;

// The notes the lines of a grid draw, like
//
//   {"step": 0.25, "lines": {"kick": "x...x...", "C2": "x--.x-.."}}
//
// where each letter lasts one step: x plays, - holds on, . rests, and
// spaces and | only make it easier to read. A line repeats until the layer's
// `beats` are full, or plays once with None.
pub fn drawn(grid: &Value, beats: Option<f64>, kit: &KitFile) -> Result<Vec<WrittenNote>, String> {
    let Some(step) = grid["step"].as_f64() else {
        return Err(String::from("grid needs its step in beats, like 0.25 for sixteenths"));
    };
    if step < SMALLEST_STEP {
        return Err(format!("a grid's step is at least {SMALLEST_STEP} beats, not {step}"));
    }
    let Some(lines) = grid["lines"].as_object() else {
        return Err(String::from("grid needs lines, like {\"kick\": \"x...x...\", \"C2\": \"x--.x-..\"}"));
    };
    let mut notes = Vec::new();
    for (name, line) in lines {
        let pitch = pitch_called(name, kit).map_err(|why| format!("grid line {name}: {why}"))?;
        let Some(line) = line.as_str() else {
            return Err(format!("grid line {name} is text, like \"x...x...\""));
        };
        let steps = steps_of(name, line)?;
        let mut count = steps.len();
        if let Some(beats) = beats {
            count = (beats / step - SAME_BEAT).ceil() as usize;
        }
        draw_line(&mut notes, pitch, &steps, count, step);
        if notes.len() > LAYER_MOST_NOTES {
            return Err(format!("a layer holds at most {LAYER_MOST_NOTES} notes, and this grid draws more"));
        }
    }
    if let Some(beats) = beats {
        cut_at(&mut notes, beats);
    }
    Ok(notes)
}

// A grid line's letters, without the ones that are only for reading.
fn steps_of(name: &str, line: &str) -> Result<Vec<char>, String> {
    let mut steps = Vec::new();
    for letter in line.chars() {
        match letter {
            'x' | 'X' => steps.push('x'),
            '-' | '.' => steps.push(letter),
            ' ' | '|' => {}
            _ => return Err(format!("grid line {name} has {letter}: x plays, - holds on and . rests")),
        }
    }
    if steps.is_empty() {
        return Err(format!("grid line {name} is empty"));
    }
    Ok(steps)
}

fn draw_line(notes: &mut Vec<WrittenNote>, pitch: u8, steps: &[char], count: usize, step: f64) {
    // Where the note sounding now is in `notes`, for - to hold it on.
    let mut sounding = None;
    for index in 0..count {
        let start = index as f64 * step;
        match steps[index % steps.len()] {
            'x' => {
                sounding = Some(notes.len());
                notes.push(WrittenNote {
                    note: pitch,
                    start,
                    end: start + step,
                });
            }
            '-' => {
                if let Some(place) = sounding {
                    let held: &mut WrittenNote = &mut notes[place];
                    held.end = start + step;
                }
            }
            _ => sounding = None,
        }
    }
}

// `notes` again every `every` beats until `beats` are full.
pub fn repeated(notes: &[WrittenNote], every: f64, beats: f64) -> Result<Vec<WrittenNote>, String> {
    if every < SMALLEST_STEP {
        return Err(format!("repeat_every is a length in beats, not {every}"));
    }
    let mut all = Vec::new();
    let mut offset = 0.0;
    while offset < beats - SAME_BEAT {
        for note in notes {
            all.push(WrittenNote {
                note: note.note,
                start: note.start + offset,
                end: note.end + offset,
            });
        }
        if all.len() > LAYER_MOST_NOTES {
            return Err(format!("a layer holds at most {LAYER_MOST_NOTES} notes, and repeating makes more"));
        }
        offset += every;
    }
    cut_at(&mut all, beats);
    Ok(all)
}

// Drops the notes starting after `beats`, and ends the rest by then.
fn cut_at(notes: &mut Vec<WrittenNote>, beats: f64) {
    notes.retain(|note| note.start < beats - SAME_BEAT);
    for note in notes {
        note.end = note.end.min(beats);
    }
}

// Which of a layer's notes an edit is about: the ones starting from beat
// `from` up to beat `to`, and of the pitches `only` names. Left out, all.
#[derive(Debug, Default, PartialEq)]
pub struct Picked {
    from: Option<f64>,
    to: Option<f64>,
    only: Vec<u8>,
}

impl Picked {
    pub fn of(arguments: &Value, kit: &KitFile) -> Result<Picked, String> {
        let from = number(arguments, "from")?;
        let to = number(arguments, "to")?;
        if let (Some(from), Some(to)) = (from, to) {
            if to <= from {
                return Err(format!("to is a beat after from: {to} is not after {from}"));
            }
        }
        let mut only = Vec::new();
        if !arguments["only"].is_null() {
            let Some(names) = arguments["only"].as_array() else {
                return Err(String::from("only is a list of notes or drums, like [\"kick\", \"C4\"]"));
            };
            for name in names {
                only.push(pitch_called(name.as_str().unwrap_or_default(), kit)?);
            }
        }
        Ok(Picked { from, to, only })
    }

    pub fn takes(&self, note: &WrittenNote) -> bool {
        if let Some(from) = self.from {
            if note.start < from - SAME_BEAT {
                return false;
            }
        }
        if let Some(to) = self.to {
            if note.start >= to - SAME_BEAT {
                return false;
            }
        }
        self.only.is_empty() || self.only.contains(&note.note)
    }
}

// How an edit reshapes notes, in the order it is done.
#[derive(Debug, Default, PartialEq)]
pub struct Shape {
    half_steps: i32,
    scale_steps: i32,
    // The grid starts are pulled to, in beats, and how far, 0 to 1.
    quantize: Option<f64>,
    strength: f64,
    swing: Option<f64>,
    swing_grid: f64,
    shift: f64,
    humanize_ms: f64,
    hold: Option<f64>,
    hold_times: Option<f64>,
}

impl Shape {
    // The names of the arguments that shape notes.
    pub const NAMES: [&'static str; 10] = [
        "half_steps",
        "scale_steps",
        "quantize",
        "strength",
        "swing",
        "swing_grid",
        "shift",
        "humanize_ms",
        "hold",
        "hold_times",
    ];

    pub fn of(arguments: &Value) -> Result<Shape, String> {
        let half_steps = whole(arguments, "half_steps", 48)?;
        let scale_steps = whole(arguments, "scale_steps", 28)?;
        let quantize = above_zero(arguments, "quantize")?;
        let strength = within(arguments, "strength", 0.0, 100.0)?.unwrap_or(100.0) / 100.0;
        let swing = within(arguments, "swing", STRAIGHT, FURTHEST_SWING)?;
        let swing_grid = above_zero(arguments, "swing_grid")?.unwrap_or(SWING_GRID);
        let shift = number(arguments, "shift")?.unwrap_or(0.0);
        let humanize_ms = within(arguments, "humanize_ms", 0.0, MOST_LOOSE_MS)?.unwrap_or(0.0);
        let hold = above_zero(arguments, "hold")?;
        let hold_times = above_zero(arguments, "hold_times")?;
        Ok(Shape {
            half_steps,
            scale_steps,
            quantize,
            strength,
            swing,
            swing_grid,
            shift,
            humanize_ms,
            hold,
            hold_times,
        })
    }

    // True if `arguments` ask for any reshaping.
    pub fn is_asked(arguments: &Value) -> bool {
        for name in Shape::NAMES {
            if !arguments[name].is_null() {
                return true;
            }
        }
        false
    }

    // Reshapes `notes`, in a layer of `beats` beats at `tempo`, in `scale`.
    pub fn apply(&self, notes: &mut [WrittenNote], beats: f64, tempo: u32, scale: Option<Scale>) -> Result<(), String> {
        for (index, note) in notes.iter_mut().enumerate() {
            note.note = self.moved_pitch(note.note, scale)?;
            let mut hold = note.end - note.start;
            if let Some(grid) = self.quantize {
                let nearest = (note.start / grid).round() * grid;
                note.start += (nearest - note.start) * self.strength;
                note.end = note.start + hold;
            }
            if let Some(swing) = self.swing {
                note.start = swung(note.start, swing, self.swing_grid);
                note.end = swung(note.end, swing, self.swing_grid);
                hold = note.end - note.start;
            }
            if self.shift != 0.0 {
                let is_past_end = note.start + self.shift >= beats - SAME_BEAT;
                let is_before_start = note.end + self.shift <= SAME_BEAT;
                if is_past_end || is_before_start {
                    return Err(String::from(
                        "that shift moves a note out of the layer: shift less, or make the layer longer first",
                    ));
                }
            }
            let loose_beats = self.humanize_ms / 60_000.0 * f64::from(tempo);
            note.start += self.shift + loose_beats * scatter(index);
            if let Some(times) = self.hold_times {
                hold *= times;
            }
            if let Some(asked) = self.hold {
                hold = asked;
            }
            note.start = note.start.clamp(0.0, (beats - SHORTEST_HOLD).max(0.0));
            note.end = (note.start + hold.max(SHORTEST_HOLD)).min(beats);
        }
        Ok(())
    }

    fn moved_pitch(&self, pitch: u8, scale: Option<Scale>) -> Result<u8, String> {
        if pitch > HIGHEST_PITCH {
            return Ok(pitch);
        }
        let mut moved = i32::from(pitch) + self.half_steps;
        if self.scale_steps != 0 {
            let Some(scale) = scale else {
                return Err(String::from("scale_steps moves along the song's scale: pick one with jello_keys first"));
            };
            moved = along_scale(moved, self.scale_steps, scale);
        }
        if moved < 0 || moved > i32::from(HIGHEST_PITCH) {
            return Err(String::from("that moves a note off the end of the keyboard: move it less"));
        }
        Ok(moved as u8)
    }
}

// The note `steps` notes of `scale` above `pitch`, or below for fewer than
// 0.
fn along_scale(pitch: i32, steps: i32, scale: Scale) -> i32 {
    let mut moved = pitch;
    let mut left = steps.abs();
    while left > 0 {
        moved += steps.signum();
        if scale.is_step(moved.rem_euclid(12) as u8) {
            left -= 1;
        }
    }
    moved
}

// Where `beat` falls swung: the first half of each pair of `grid` steps
// lasts `swing` percent of the pair, and the second half the rest.
fn swung(beat: f64, swing: f64, grid: f64) -> f64 {
    let pair = grid * 2.0;
    let mut pairs = (beat / pair).floor();
    let mut inside = beat - pairs * pair;
    // A beat a hair before the next pair is that pair's first.
    if pair - inside < SAME_BEAT {
        pairs += 1.0;
        inside = 0.0;
    }
    let first = swing / STRAIGHT;
    let second = 2.0 - first;
    if inside <= grid {
        return pairs * pair + inside * first;
    }
    pairs * pair + grid * first + (inside - grid) * second
}

// How note `index` is loosened, from -1 to 1. The same note is always
// loosened the same, so an edit done again gives the same music.
fn scatter(index: usize) -> f64 {
    let mut mixed = (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^= mixed >> 32;
    mixed = mixed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    mixed ^= mixed >> 32;
    (mixed % 2001) as f64 / 1000.0 - 1.0
}

// Argument `name` as a number, or None if it is left out.
pub fn number(arguments: &Value, name: &str) -> Result<Option<f64>, String> {
    if arguments[name].is_null() {
        return Ok(None);
    }
    match arguments[name].as_f64() {
        Some(number) => Ok(Some(number)),
        None => Err(format!("{name} is a number, not {}", arguments[name])),
    }
}

fn above_zero(arguments: &Value, name: &str) -> Result<Option<f64>, String> {
    let read = number(arguments, name)?;
    if let Some(number) = read {
        if number <= 0.0 {
            return Err(format!("{name} is more than 0, not {number}"));
        }
    }
    Ok(read)
}

fn within(arguments: &Value, name: &str, least: f64, most: f64) -> Result<Option<f64>, String> {
    let read = number(arguments, name)?;
    if let Some(number) = read {
        if number < least || number > most {
            return Err(format!("{name} is {least} to {most}, not {number}"));
        }
    }
    Ok(read)
}

fn whole(arguments: &Value, name: &str, most: i32) -> Result<i32, String> {
    let limit = f64::from(most);
    let number = within(arguments, name, -limit, limit)?.unwrap_or(0.0);
    if number.fract() != 0.0 {
        return Err(format!("{name} is a whole number, not {number}"));
    }
    Ok(number as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    use crate::drums::pad_named;
    use crate::engine::drum_note;

    fn note(note: u8, start: f64, end: f64) -> WrittenNote {
        WrittenNote { note, start, end }
    }

    fn shaped(arguments: Value, mut notes: Vec<WrittenNote>) -> Vec<WrittenNote> {
        let scale = Scale::of_name("A minor");
        Shape::of(&arguments).unwrap().apply(&mut notes, 8.0, 120, scale).unwrap();
        notes
    }

    #[test]
    fn a_grid_draws_hits_holds_and_rests_and_repeats_each_line() {
        let grid = json!({"step": 0.5, "lines": {"C2": "x-. x|", "E2": "x.."}});
        let once = drawn(&grid, None, &KitFile::plain()).unwrap();
        assert_eq!(once, vec![note(36, 0.0, 1.0), note(36, 1.5, 2.0), note(40, 0.0, 0.5)]);

        // Filled to 4 beats, the 4 steps come twice and the 3 steps drift.
        let filled = drawn(&grid, Some(4.0), &KitFile::plain()).unwrap();
        let mut starts = Vec::new();
        for drawn_note in &filled {
            starts.push((drawn_note.note, drawn_note.start));
        }
        assert_eq!(starts, vec![(36, 0.0), (36, 1.5), (36, 2.0), (36, 3.5), (40, 0.0), (40, 1.5), (40, 3.0)]);
    }

    #[test]
    fn a_wrong_grid_says_what_is_wrong() {
        let cases = [
            (json!({"lines": {"kick": "x"}}), "grid needs its step"),
            (json!({"step": 0, "lines": {"kick": "x"}}), "a grid's step is at least"),
            (json!({"step": 1}), "grid needs lines"),
            (json!({"step": 1, "lines": {"cowbell": "x"}}), "grid line cowbell: cowbell is not a note"),
            (json!({"step": 1, "lines": {"kick": "x.o."}}), "grid line kick has o"),
            (json!({"step": 1, "lines": {"kick": "| |"}}), "grid line kick is empty"),
            (json!({"step": 1, "lines": {"kick": 3}}), "grid line kick is text"),
        ];
        for (grid, why) in cases {
            let refused = drawn(&grid, None, &KitFile::plain()).unwrap_err();
            assert!(refused.starts_with(why), "{refused}");
        }
    }

    #[test]
    fn notes_repeat_until_the_layer_is_full_and_are_cut_at_its_end() {
        let all = repeated(&[note(60, 0.0, 1.0), note(62, 2.0, 5.0)], 3.0, 8.0).unwrap();
        assert_eq!(
            all,
            vec![
                note(60, 0.0, 1.0),
                note(62, 2.0, 5.0),
                note(60, 3.0, 4.0),
                note(62, 5.0, 8.0),
                note(60, 6.0, 7.0),
            ]
        );
        assert!(repeated(&[note(60, 0.0, 1.0)], 0.0, 8.0).is_err());
    }

    #[test]
    fn an_edit_picks_notes_by_beat_and_pitch() {
        let picked = Picked::of(&json!({"from": 1, "to": 2, "only": ["C4", "kick"]}), &KitFile::plain()).unwrap();
        assert!(picked.takes(&note(60, 1.0, 3.0)));
        assert!(!picked.takes(&note(60, 2.0, 3.0)));
        assert!(!picked.takes(&note(60, 0.5, 3.0)));
        assert!(!picked.takes(&note(61, 1.0, 3.0)));
        let kick = drum_note(pad_named("kick").unwrap());
        assert!(picked.takes(&note(kick, 1.5, 1.6)));
        assert!(Picked::of(&json!({"from": 2, "to": 2}), &KitFile::plain()).is_err());
    }

    #[test]
    fn pitches_move_by_half_steps_or_along_the_scale_and_drums_stay() {
        let kick = drum_note(0);
        let up = shaped(json!({"half_steps": 12}), vec![note(60, 0.0, 1.0), note(kick, 0.0, 1.0)]);
        assert_eq!((up[0].note, up[1].note), (72, kick));
        // A third above C and D in A minor: E and F.
        let third = shaped(json!({"scale_steps": 2}), vec![note(60, 0.0, 1.0), note(62, 0.0, 1.0)]);
        assert_eq!((third[0].note, third[1].note), (64, 65));
        // F and G too: A and B, past the G# a minor key's keys also have.
        let past = shaped(json!({"scale_steps": 2}), vec![note(65, 0.0, 1.0), note(67, 0.0, 1.0)]);
        assert_eq!((past[0].note, past[1].note), (69, 71));
        let down = shaped(json!({"scale_steps": -1}), vec![note(60, 0.0, 1.0)]);
        assert_eq!(down[0].note, 59);

        let shape = Shape::of(&json!({"half_steps": 12})).unwrap();
        assert!(shape.apply(&mut [note(120, 0.0, 1.0)], 8.0, 120, None).is_err());
        let shape = Shape::of(&json!({"scale_steps": 1})).unwrap();
        let why = shape.apply(&mut [note(60, 0.0, 1.0)], 8.0, 120, None).unwrap_err();
        assert!(why.contains("jello_keys"), "{why}");
    }

    #[test]
    fn starts_are_straightened_as_far_as_asked() {
        let late = vec![note(60, 1.1, 1.6)];
        let full = shaped(json!({"quantize": 0.5}), late.clone());
        assert!((full[0].start - 1.0).abs() < 1e-9);
        assert!((full[0].end - 1.5).abs() < 1e-9);
        let half = shaped(json!({"quantize": 0.5, "strength": 50}), late);
        assert!((half[0].start - 1.05).abs() < 1e-9);
    }

    #[test]
    fn swing_makes_the_off_beats_late_and_leaves_the_beats() {
        let eighths = vec![note(60, 0.0, 0.5), note(60, 0.5, 1.0), note(60, 1.0, 1.5)];
        let swung = shaped(json!({"swing": 60}), eighths.clone());
        let starts: Vec<f64> = swung.iter().map(|note| (note.start * 1000.0).round() / 1000.0).collect();
        assert_eq!(starts, vec![0.0, 0.6, 1.0]);
        assert!((swung[1].end - 1.0).abs() < 1e-9);
        assert_eq!(shaped(json!({"swing": 50}), eighths.clone()), eighths);
    }

    #[test]
    fn loosened_notes_stay_close_and_the_same_every_time() {
        let mut beats = Vec::new();
        for beat in 0..8 {
            beats.push(note(60, f64::from(beat), f64::from(beat) + 0.5));
        }
        let loose = shaped(json!({"humanize_ms": 20}), beats.clone());
        assert_eq!(loose, shaped(json!({"humanize_ms": 20}), beats.clone()));
        let mut moved = 0;
        for (before, after) in beats.iter().zip(&loose) {
            // 20 ms at 120 beats a minute is 0.04 of a beat.
            assert!((before.start - after.start).abs() <= 0.04 + 1e-9);
            if (before.start - after.start).abs() > 0.001 {
                moved += 1;
            }
        }
        assert!(moved >= 6, "only {moved} moved");
    }

    #[test]
    fn holds_change_and_nothing_leaves_the_layer() {
        let one = vec![note(60, 7.0, 8.0)];
        assert_eq!(shaped(json!({"hold": 0.25}), one.clone())[0].end, 7.25);
        assert_eq!(shaped(json!({"hold_times": 0.5}), one.clone())[0].end, 7.5);
        assert_eq!(shaped(json!({"hold": 4}), one.clone())[0].end, 8.0);
        // A hit played a little early on beat 1 stays on it.
        let early = shaped(json!({"shift": -0.05}), vec![note(60, 0.0, 1.0)]);
        assert_eq!((early[0].start, early[0].end), (0.0, 1.0));
    }

    // A note shifted past the end was squashed into its last moment.
    #[test]
    fn a_shift_that_loses_a_note_is_refused() {
        for shift in [1.0, 20.0, -8.0, -20.0] {
            let mut notes = vec![note(60, 7.0, 8.0)];
            let refused = Shape::of(&json!({"shift": shift})).unwrap().apply(&mut notes, 8.0, 120, None);
            assert!(refused.unwrap_err().starts_with("that shift moves a note out"), "{shift}");
        }
        let kept = shaped(json!({"shift": 0.5}), vec![note(60, 7.0, 8.0)]);
        assert_eq!((kept[0].start, kept[0].end), (7.5, 8.0));
    }

    #[test]
    fn numbers_out_of_range_are_refused() {
        for (arguments, why) in [
            (json!({"swing": 90}), "swing is 50 to 75, not 90"),
            (json!({"quantize": 0}), "quantize is more than 0, not 0"),
            (json!({"half_steps": 1.5}), "half_steps is a whole number, not 1.5"),
            (json!({"humanize_ms": 400}), "humanize_ms is 0 to 100, not 400"),
            (json!({"shift": "late"}), "shift is a number, not \"late\""),
        ] {
            assert_eq!(Shape::of(&arguments).unwrap_err(), why);
        }
    }
}
