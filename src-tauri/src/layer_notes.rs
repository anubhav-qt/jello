// jello_notes (docs/design.md#the-composer-to-release-grade): the agent
// writes a loop layer's notes directly, at exact times and at any pitch,
// not only the notes the keys reach. The agent's melody options use it too.
//
// A layer's notes are in beats from its start:
//
//   {"bars": 2, "notes": [
//       {"note": "E4", "start": 0, "hold": 0.5},
//       {"chord": "Am", "start": 4, "hold": 4}]}
//
// With no loop yet, the layer becomes the loop. With "layer", that layer's
// notes are replaced; without it, a new layer is added on top.

use serde_json::{Map, Value};

use crate::engine::{BEATS_PER_BAR, Engine, FULL_VOLUME, LoopLayer, LoopNote, LooperState, MAX_LAYERS, drum_note};
use crate::key_map::LAPTOP_VELOCITY;
use crate::kit_file::KitFile;
use crate::song_file::{beats_of, note_name, note_of_name, samples_of};
use crate::theory::voiced_chord;

// The most bars a layer lasts, and the most notes it holds.
pub const LAYER_MOST_BARS: u32 = 64;
pub const LAYER_MOST_NOTES: usize = 2048;

// The octave a chord's root is in unless it says another, and the highest
// it can say.
const CHORD_OCTAVE: u8 = 3;
const MOST_OCTAVE: u64 = 8;

// A note to write: its pitch, from 0 to 127, or a drum pad's note, and when it starts and ends,
// in beats from the layer's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WrittenNote {
    pub note: u8,
    pub start: f64,
    pub end: f64,
}

// The notes `arguments` list under "notes", each a note like "E4" or a
// chord like "Am" (its three notes, from C3 up), with a start and a hold in
// beats. A drum is named by its pad ("china").
pub fn notes_of(arguments: &Value) -> Result<Vec<WrittenNote>, String> {
    notes_on_kit(arguments, &KitFile::plain())
}

// The notes `arguments` list, as notes_of reads them, with a drum named by
// its pad or by its label in `kit` ("gong"). Each is an object, or the
// shorter ["E4", 0, 1]: a note, or a list of them, its start and its hold.
pub fn notes_on_kit(arguments: &Value, kit: &KitFile) -> Result<Vec<WrittenNote>, String> {
    let Some(listed) = arguments.get("notes").and_then(Value::as_array) else {
        return Err(String::from("notes is needed: a list like [[\"E4\", 0, 1], [\"G4\", 1, 0.5]]"));
    };
    if listed.is_empty() {
        return Err(String::from("notes is empty, so there is nothing to write"));
    }
    let mut notes = Vec::new();
    for (index, listed_note) in listed.iter().enumerate() {
        let place = format!("note {}", index + 1);
        if let Some(short) = listed_note.as_array() {
            read_short(&mut notes, short, &place, kit)?;
        } else if let Some(fields) = listed_note.as_object() {
            read_fields(&mut notes, fields, &place, kit)?;
        } else {
            return Err(format!("{place} is a list like [\"E4\", 0, 1]: a note, its start and its hold"));
        }
    }
    if notes.len() > LAYER_MOST_NOTES {
        return Err(format!("a layer holds at most {LAYER_MOST_NOTES} notes, not {}", notes.len()));
    }
    Ok(notes)
}

// A note written short: ["E4", 0, 1], or [["C4", "E4"], 0, 1] for several
// at once.
fn read_short(notes: &mut Vec<WrittenNote>, short: &[Value], place: &str, kit: &KitFile) -> Result<(), String> {
    if short.len() != 3 {
        return Err(format!("{place} is [note, start, hold], like [\"E4\", 0, 1]"));
    }
    let mut fields = Map::new();
    fields.insert(String::from("start"), short[1].clone());
    fields.insert(String::from("hold"), short[2].clone());
    let mut names = vec![short[0].clone()];
    if let Some(several) = short[0].as_array() {
        names = several.clone();
    }
    for name in names {
        fields.insert(String::from("note"), name);
        read_fields(notes, &fields, place, kit)?;
    }
    Ok(())
}

// A note or chord written as an object. A chord's `strum` is how many beats
// each of its notes starts after the one below it.
fn read_fields(
    notes: &mut Vec<WrittenNote>,
    fields: &Map<String, Value>,
    place: &str,
    kit: &KitFile,
) -> Result<(), String> {
    let start = beats_in(fields, "start", place)?;
    let hold = beats_in(fields, "hold", place)?;
    if hold <= 0.0 {
        return Err(format!("{place}'s hold is more than 0, not {hold}"));
    }
    let mut strum = 0.0;
    if fields.contains_key("strum") {
        strum = beats_in(fields, "strum", place)?;
    }
    for (index, pitch) in pitches_of(fields, place, kit)?.into_iter().enumerate() {
        let late = strum * index as f64;
        if late >= hold {
            return Err(format!("{place}'s strum is too slow for its hold: its last notes would start after it ends"));
        }
        notes.push(WrittenNote {
            note: pitch,
            start: start + late,
            end: start + hold,
        });
    }
    Ok(())
}

// The pitches a note or chord field names, a drum by its pad or its label
// in `kit`.
fn pitches_of(fields: &Map<String, Value>, place: &str, kit: &KitFile) -> Result<Vec<u8>, String> {
    if let Some(name) = fields.get("note") {
        let name = name.as_str().unwrap_or_default();
        match pitch_called(name, kit) {
            Ok(pitch) => return Ok(vec![pitch]),
            Err(why) => return Err(format!("{place}: {why}")),
        }
    }
    if let Some(name) = fields.get("chord") {
        let name = name.as_str().unwrap_or_default();
        let octave = small_count_in(fields, "octave", CHORD_OCTAVE, place)?;
        let inversion = small_count_in(fields, "inversion", 0, place)?;
        return match voiced_chord(name, octave, inversion) {
            Ok(pitches) => Ok(pitches),
            Err(why) => Err(format!("{place}: {why}")),
        };
    }
    Err(format!("{place} names a note or a chord"))
}

// The pitch `name` gives: a note like "C4", a drum's pad or its label in
// `kit`, or the vibrato, glide or pedal key.
pub fn pitch_called(name: &str, kit: &KitFile) -> Result<u8, String> {
    if let Some(note) = note_of_name(name) {
        return Ok(note);
    }
    match kit.pad_called(name) {
        Some(pad) => Ok(drum_note(pad)),
        None => Err(format!("{name} is not a note, like \"C4\" or \"F#3\", or a drum, like \"kick\"")),
    }
}

fn small_count_in(fields: &Map<String, Value>, name: &str, usual: u8, place: &str) -> Result<u8, String> {
    let Some(value) = fields.get(name) else {
        return Ok(usual);
    };
    match value.as_u64() {
        Some(count) if count <= MOST_OCTAVE => Ok(count as u8),
        _ => Err(format!("{place}'s {name} is a whole number from 0 to {MOST_OCTAVE}")),
    }
}

fn beats_in(fields: &Map<String, Value>, name: &str, place: &str) -> Result<f64, String> {
    let Some(beats) = fields.get(name).and_then(Value::as_f64) else {
        return Err(format!("{place} needs its {name}, in beats"));
    };
    if beats < 0.0 {
        return Err(format!("{place}'s {name} is 0 or more, not {beats}"));
    }
    Ok(beats)
}

// One of a track's layers, as read back.
pub struct ReadLayer {
    // From 1.
    pub layer: u32,
    pub bars: u32,
    pub volume: u32,
    pub playing: bool,
    pub notes: Vec<WrittenNote>,
}

// The picked track's layers in `engine`'s loop, oldest first.
pub fn read_layers(engine: &mut Engine) -> Vec<ReadLayer> {
    let mut read = Vec::new();
    let Some((common, layers)) = engine.loop_to_keep() else {
        return read;
    };
    let track = engine.track();
    let tempo = engine.tempo();
    let sample_rate = engine.sample_rate();
    for layer in layers {
        if layer.track != track {
            continue;
        }
        let mut bars = layer.bars;
        if bars == 0 {
            bars = common;
        }
        let layer_beats = f64::from(bars * BEATS_PER_BAR);
        let mut notes = Vec::new();
        for note in &layer.notes {
            let start = beats_of(note.start, tempo, sample_rate);
            // A layer made shorter keeps its later notes, which don't play.
            if start >= layer_beats {
                continue;
            }
            let mut end = layer_beats;
            if let Some(ended) = note.end {
                end = beats_of(ended, tempo, sample_rate).min(layer_beats);
            }
            notes.push(WrittenNote {
                note: note.note,
                start,
                end,
            });
        }
        read.push(ReadLayer {
            layer: read.len() as u32 + 1,
            bars,
            volume: layer.volume,
            playing: layer.playing,
            notes,
        });
    }
    read
}

// The bars `notes` need, from 1: enough to hold the last one's end.
pub fn bars_for(notes: &[WrittenNote]) -> u32 {
    let mut last_end: f64 = 0.0;
    for note in notes {
        last_end = last_end.max(note.end);
    }
    let bars = (last_end / f64::from(BEATS_PER_BAR)).ceil() as u32;
    bars.max(1)
}

// What writing did, for the panel: which layer, and its line.
#[derive(Debug, PartialEq)]
pub struct Written {
    pub layer: u32,
    pub line: String,
}

// Writes `notes` into `engine`'s loop on its picked track: replacing that
// track's layer `layer`'s notes (from 1), or as a new layer on top with
// None. The layer lasts `bars`, or
// with None the bars it had, or for a new layer the bars its notes need.
// With no loop yet, the layer becomes the loop. A loop that was playing
// keeps playing. Refused while the looper records, changing nothing.
pub fn write_layer(
    engine: &mut Engine,
    layer: Option<u32>,
    bars: Option<u32>,
    volume: Option<u32>,
    notes: &[WrittenNote],
) -> Result<Written, String> {
    let status = engine.looper_status();
    let recording = matches!(
        status.state,
        LooperState::CountingIn | LooperState::Recording | LooperState::Layering
    );
    if recording {
        return Err(String::from("the looper is recording: wait until it has finished"));
    }
    let was_playing = status.state == LooperState::Looping;

    let (common, mut layers) = match engine.loop_to_keep() {
        Some(kept) => kept,
        None => (0, Vec::new()),
    };
    // Where the picked track's layers sit among the loop's, oldest first.
    let track = engine.track();
    let mut places = Vec::new();
    for (place, kept) in layers.iter().enumerate() {
        if kept.track == track {
            places.push(place);
        }
    }
    if let Some(number) = layer {
        if number == 0 || number as usize > places.len() {
            return Err(format!("there is no layer {number}: track {} has {}", track + 1, places.len()));
        }
    } else if places.len() >= MAX_LAYERS {
        return Err(format!("a track holds at most {MAX_LAYERS} layers: replace one with layer"));
    }

    let mut layer_bars = bars_for(notes);
    if let Some(number) = layer {
        let had = layers[places[number as usize - 1]].bars;
        if had == 0 {
            layer_bars = common;
        } else {
            layer_bars = had;
        }
    }
    if let Some(asked) = bars {
        layer_bars = asked;
    }
    if !(1..=LAYER_MOST_BARS).contains(&layer_bars) {
        return Err(format!("a layer lasts 1 to {LAYER_MOST_BARS} bars, not {layer_bars}"));
    }
    let layer_beats = f64::from(layer_bars * BEATS_PER_BAR);
    for note in notes {
        if note.end > layer_beats + 1e-9 {
            return Err(format!(
                "{} ends on beat {}, after the layer's {layer_bars} bars ({layer_beats} beats)",
                note_name(note.note),
                note.end
            ));
        }
    }
    if let Some(percent) = volume {
        if percent > FULL_VOLUME {
            return Err(format!("a layer's volume is 0 to {FULL_VOLUME} percent, not {percent}"));
        }
    }

    let tempo = engine.tempo();
    let sample_rate = engine.sample_rate();
    let mut loop_notes = Vec::new();
    for note in notes {
        loop_notes.push(LoopNote {
            note: note.note,
            start: samples_of(note.start, tempo, sample_rate),
            end: Some(samples_of(note.end, tempo, sample_rate)),
        });
    }
    loop_notes.sort_by_key(|note| note.start);

    let mut loop_bars = common;
    if layers.is_empty() {
        loop_bars = layer_bars;
    }
    // A layer as long as the loop inherits its length.
    let mut kept_bars = layer_bars;
    if layer_bars == loop_bars {
        kept_bars = 0;
    }

    let number;
    if let Some(asked) = layer {
        let replaced = &mut layers[places[asked as usize - 1]];
        replaced.notes = loop_notes;
        replaced.bars = kept_bars;
        if let Some(percent) = volume {
            replaced.volume = percent;
        }
        number = asked;
    } else {
        let mut percent = FULL_VOLUME;
        if let Some(asked) = volume {
            percent = asked;
        }
        layers.push(LoopLayer {
            bars: kept_bars,
            notes: loop_notes,
            volume: percent,
            playing: true,
            recording: false,
            track,
        });
        number = places.len() as u32 + 1;
    }
    // Layers that inherit the loop's length keep it, so another layer's new
    // length never stretches them.
    for kept in &mut layers {
        if kept.bars == 0 && loop_bars != 0 {
            kept.bars = loop_bars;
        }
        if kept.bars == loop_bars {
            kept.bars = 0;
        }
    }

    engine.open_loop(tempo, loop_bars, &layers, LAPTOP_VELOCITY)?;
    if was_playing {
        engine.play_loop();
    }

    let mut line = format!("Layer {number}: wrote {} notes over {layer_bars} bars", notes.len());
    if layer.is_none() {
        line = format!("New layer {number}: {} notes over {layer_bars} bars", notes.len());
    }
    Ok(Written { layer: number, line })
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    fn engine() -> Engine {
        Engine::new().unwrap()
    }

    #[test]
    fn notes_and_chords_are_read_in_beats() {
        let notes = notes_of(&json!({"notes": [
            {"note": "E4", "start": 0, "hold": 0.5},
            {"chord": "Am", "start": 4, "hold": 4},
        ]}))
        .unwrap();
        assert_eq!(notes.len(), 4);
        assert_eq!(notes[0], WrittenNote { note: 64, start: 0.0, end: 0.5 });
        // A minor from A3: A3 C4 E4.
        assert_eq!(notes[1].note, 57);
        assert_eq!(notes[2].note, 60);
        assert_eq!(notes[3].note, 64);
        assert_eq!(notes[3].end, 8.0);
        assert_eq!(bars_for(&notes), 2);
    }

    #[test]
    fn notes_are_written_short_and_chords_are_voiced() {
        let notes = notes_of(&json!({"notes": [
            ["E4", 0, 0.5],
            [["C4", "E4"], 1, 1],
            {"chord": "Am7", "start": 2, "hold": 1, "octave": 2, "inversion": 1},
            {"chord": "C/E", "start": 3, "hold": 1, "strum": 0.1},
        ]}))
        .unwrap();
        let mut pitches = Vec::new();
        for note in &notes {
            pitches.push(note.note);
        }
        // Am7 from A2 with its A on top: C3 E3 G3 A3. C over E: E2 C3 E3 G3.
        assert_eq!(pitches, vec![64, 60, 64, 48, 52, 55, 57, 40, 48, 52, 55]);
        assert!((notes[10].start - 3.3).abs() < 1e-9);
        assert_eq!(notes[10].end, 4.0);
        for (wrong, why) in [
            (json!([["C4", 0]]), "note 1 is [note, start, hold]"),
            (json!([[["C4", "H4"], 0, 1]]), "note 1: H4 is not a note"),
            (json!([{"chord": "Am", "start": 0, "hold": 1, "inversion": 3}]), "note 1: Am has inversions 0 to 2"),
            (json!([{"chord": "Am", "start": 0, "hold": 1, "octave": 9}]), "note 1's octave is a whole number"),
            (json!([{"chord": "C/H", "start": 0, "hold": 1}]), "note 1: C/H: H is not a bass note"),
            (json!([{"chord": "\u{e9}m", "start": 0, "hold": 1}]), "note 1: \u{e9}m is not a chord"),
            (json!([{"chord": "Am", "start": 0, "hold": 1, "strum": 0.5}]), "note 1's strum is too slow"),
        ] {
            let refused = notes_of(&json!({"notes": wrong})).unwrap_err();
            assert!(refused.starts_with(why), "{refused}");
        }
    }

    #[test]
    fn wrong_notes_are_refused_with_why() {
        let cases = [
            (json!({}), "notes is needed"),
            (json!({"notes": []}), "notes is empty"),
            (json!({"notes": [{"note": "H4", "start": 0, "hold": 1}]}), "H4 is not a note"),
            (json!({"notes": [{"chord": "Zm", "start": 0, "hold": 1}]}), "Zm is not a chord"),
            (json!({"notes": [{"note": "C4", "start": -1, "hold": 1}]}), "start is 0 or more"),
            (json!({"notes": [{"note": "C4", "start": 0, "hold": 0}]}), "hold is more than 0"),
            (json!({"notes": [{"start": 0, "hold": 1}]}), "names a note or a chord"),
        ];
        for (arguments, why) in cases {
            let error = notes_of(&arguments).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        let many: Vec<Value> = (0..LAYER_MOST_NOTES + 1)
            .map(|index| json!({"note": "C4", "start": index as f64 * 0.1, "hold": 0.1}))
            .collect();
        let error = notes_of(&json!({ "notes": many })).unwrap_err();
        assert!(error.contains("at most 2048 notes"), "{error}");
    }

    #[test]
    fn the_first_layer_becomes_the_loop_and_a_second_goes_on_top() {
        let mut engine = engine();
        let melody = notes_of(&json!({"notes": [
            {"note": "C4", "start": 0, "hold": 1},
            {"note": "G4", "start": 7, "hold": 1},
        ]}))
        .unwrap();
        let written = write_layer(&mut engine, None, None, None, &melody).unwrap();
        assert_eq!(written.layer, 1);
        assert_eq!(written.line, "New layer 1: 2 notes over 2 bars");
        let (bars, layers) = engine.loop_to_keep().unwrap();
        assert_eq!(bars, 2);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].notes.len(), 2);
        assert_eq!(layers[0].notes[1].note, 67);

        // A bass of 4 bars on top: the 2-bar layer keeps its 2 bars.
        let bass = notes_of(&json!({"notes": [{"note": "C2", "start": 12, "hold": 4}]})).unwrap();
        let written = write_layer(&mut engine, None, Some(4), Some(60), &bass).unwrap();
        assert_eq!(written.line, "New layer 2: 1 notes over 4 bars");
        let (_, layers) = engine.loop_to_keep().unwrap();
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[1].volume, 60);
        assert_eq!(layers[1].notes[0].note, 36);
    }

    // The jungle song of 2026-11-12: a 4-bar drum layer became 16, then 80
    // bars long as longer layers came, and then nothing could be written.
    #[test]
    fn a_longer_layer_never_stretches_the_ones_there() {
        let mut engine = engine();
        let one = notes_of(&json!({"notes": [{"note": "C4", "start": 0, "hold": 1}]})).unwrap();
        let mut lengths = Vec::new();
        for bars in [4, 4, 16, 20, 8] {
            write_layer(&mut engine, None, Some(bars), None, &one).unwrap();
            // The engine takes the loop in, as it does while it plays.
            engine.render(256);
            lengths.push(bars);
            assert_eq!(lengths_kept(&mut engine), lengths);
        }
        // The cycle is 80 bars by now, and every layer can still be written.
        write_layer(&mut engine, Some(1), None, None, &one).unwrap();
        engine.render(256);
        assert_eq!(lengths_kept(&mut engine), lengths);
    }

    // How many bars each layer lasts, oldest first.
    fn lengths_kept(engine: &mut Engine) -> Vec<u32> {
        let (common, layers) = engine.loop_to_keep().unwrap();
        let mut lengths = Vec::new();
        for layer in layers {
            if layer.bars == 0 {
                lengths.push(common);
            } else {
                lengths.push(layer.bars);
            }
        }
        lengths
    }

    #[test]
    fn a_layer_named_is_replaced_and_keeps_its_bars() {
        let mut engine = engine();
        let first = notes_of(&json!({"notes": [{"note": "C4", "start": 0, "hold": 8}]})).unwrap();
        write_layer(&mut engine, None, None, None, &first).unwrap();
        let second = notes_of(&json!({"notes": [{"note": "D4", "start": 1, "hold": 1}]})).unwrap();
        let written = write_layer(&mut engine, Some(1), None, None, &second).unwrap();
        assert_eq!(written.line, "Layer 1: wrote 1 notes over 2 bars");
        let (bars, layers) = engine.loop_to_keep().unwrap();
        assert_eq!(bars, 2);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].notes[0].note, 62);
    }

    #[test]
    fn writing_is_refused_with_why_and_changes_nothing() {
        let mut engine = engine();
        let notes = notes_of(&json!({"notes": [{"note": "C4", "start": 0, "hold": 9}]})).unwrap();
        let error = write_layer(&mut engine, None, Some(2), None, &notes).unwrap_err();
        assert!(error.contains("after the layer's 2 bars"), "{error}");
        let error = write_layer(&mut engine, Some(1), None, None, &notes).unwrap_err();
        assert!(error.contains("there is no layer 1"), "{error}");
        let error = write_layer(&mut engine, None, Some(65), None, &notes).unwrap_err();
        assert!(error.contains("1 to 64 bars"), "{error}");
        let error = write_layer(&mut engine, None, None, Some(101), &notes).unwrap_err();
        assert!(error.contains("0 to 100 percent"), "{error}");
        assert!(engine.loop_to_keep().is_none());

        let one = notes_of(&json!({"notes": [{"note": "C4", "start": 0, "hold": 1}]})).unwrap();
        for _ in 0..MAX_LAYERS {
            write_layer(&mut engine, None, None, None, &one).unwrap();
        }
        let error = write_layer(&mut engine, None, None, None, &one).unwrap_err();
        assert!(error.contains("at most 8 layers"), "{error}");
    }
}
