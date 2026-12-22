// jello_notes (docs/design.md#finer-notes): reads a loop layer's notes back,
// writes them, and changes only the ones that need it, so an agent can work
// on music the way a player edits it instead of writing whole layers again.
//
// The notes themselves are read and written by layer_notes.rs, and reshaped
// by note_edits.rs.

use serde_json::{Value, json};

use crate::compose::Composer;
use crate::engine::{BEATS_PER_BAR, Engine, TRACK_COUNT};
use crate::kit_file::{self, KitFile};
use crate::layer_notes::{self, LAYER_MOST_BARS, ReadLayer, WrittenNote};
use crate::note_edits::{Picked, Shape, drawn, number, repeated};
use crate::scales::Scale;
use crate::song_file::note_name;
use crate::tools::{
    Studio, ToolAnswer, optional_count_argument, optional_text_argument, pick_again, pick_named_track,
};

// The actions jello_notes takes.
const ACTIONS: [&str; 6] = ["write", "read", "add", "remove", "change", "copy"];

// The most notes one read answers with. The rest is read from where it
// stopped.
const MOST_READ: usize = 400;

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_notes",
        "description": "Writes, reads and edits a loop layer's notes, at exact times and any pitch, not \
            only what the keys reach. track: the layer's track, from 1, by default the picked one. \
            layer: that track's layer, from 1. Beats count from 0 at the layer's start, 4 a bar. \
            write (the default): replaces layer's notes, or without layer puts a new layer on top (8 a \
            track). Give notes, a grid, or both. notes: [[\"E4\", start, hold], [[\"C4\", \"E4\"], start, \
            hold]] in beats, or {chord, start, hold} with octave (of the root, 3 at first), inversion and \
            strum (beats between its notes): any chord jello_theory knows, and \"C/E\" for a bass note. \
            grid: {step, lines}, the quickest way to write drums, basslines and arpeggios: {\"step\": \
            0.25, \"lines\": {\"kick\": \"x...x...\", \"C2\": \"x--.x-..\"}}, one letter a step: x plays, - \
            holds on, . rests; each line repeats until the layer is full. A drum is named by its pad or \
            label (\"kick\", \"closed hat\"). \"vibrato key\", \"glide key\" and \"pedal\" are notes too: \
            holding one works like holding that key. repeat_every: repeats notes every so many beats until \
            bars are full. bars: 1 to 64, by default what the notes need, or a replaced layer's own. \
            volume: percent. \
            read: the notes of layer, or with no layer what layers the track has. \
            add: puts notes or a grid into layer, keeping what is there. \
            change: reshapes layer's notes. remove: takes notes out. copy: copies layer to to_track (or \
            the same track) as a new layer, or into to_layer. These three work on the notes picked by \
            from and to (beats; to is not included) and only (a list like [\"kick\", \"C4\"]); all of \
            them if left out. \
            Shaping, for change, copy, write and add: half_steps; scale_steps (along the song's scale: 2 \
            is a third up); quantize (a grid in beats) with strength percent; swing (50 straight, 67 \
            triplets, to 75) on swing_grid beats, 0.5 at first; shift (beats); humanize_ms (0 to 100); hold \
            (beats) or hold_times (0.5 halves). Every note is struck as hard: put accents on a layer of \
            their own and set its volume. Answers with the layers, and outside_scale: notes the song's \
            scale doesn't have. Refused while the looper records.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ACTIONS},
                "track": {"type": "integer"},
                "layer": {"type": "integer"},
                "bars": {"type": "integer"},
                "volume": {"type": "integer"},
                "notes": {"type": "array", "items": {"type": ["array", "object"], "items": {}}},
                "grid": {
                    "type": "object",
                    "properties": {
                        "step": {"type": "number"},
                        "lines": {"type": "object"},
                    },
                    "required": ["step", "lines"],
                },
                "repeat_every": {"type": "number"},
                "from": {"type": "number"},
                "to": {"type": "number"},
                "only": {"type": "array", "items": {"type": "string"}},
                "to_track": {"type": "integer"},
                "to_layer": {"type": "integer"},
                "half_steps": {"type": "integer"},
                "scale_steps": {"type": "integer"},
                "quantize": {"type": "number"},
                "strength": {"type": "number"},
                "swing": {"type": "number"},
                "swing_grid": {"type": "number"},
                "shift": {"type": "number"},
                "humanize_ms": {"type": "number"},
                "hold": {"type": "number"},
                "hold_times": {"type": "number"},
            },
        },
    })
}

// jello_notes: does `arguments`' action on the track they name.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let action = optional_text_argument(arguments, "action")?.unwrap_or_else(|| String::from("write"));
    let mut composer = studio.composer.lock().unwrap();
    let mut engine = studio.engine.lock().unwrap();
    let picked = pick_named_track(&mut composer, &mut engine, arguments)?;
    let answer = match action.as_str() {
        "write" => write(&composer, &mut engine, arguments),
        "read" => read(&composer, &mut engine, arguments),
        "add" => add(&composer, &mut engine, arguments),
        "remove" => remove(&composer, &mut engine, arguments),
        "change" => change(&composer, &mut engine, arguments),
        "copy" => copy(&mut composer, &mut engine, arguments),
        _ => Err(format!("jello_notes has no action {action}: it has {}", ACTIONS.join(", "))),
    };
    pick_again(&mut composer, &mut engine, picked);
    answer
}

// The picked track's kit, whose labels name its drums.
fn kit_of(composer: &Composer) -> KitFile {
    kit_file::of_kit(composer.drums().kit.as_deref())
}

fn beats_in_bars(bars: u32) -> f64 {
    f64::from(bars * BEATS_PER_BAR)
}

fn write(composer: &Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    let layer = optional_count_argument(arguments, "layer")?;
    let mut bars = bars_argument(arguments)?;
    let volume = optional_count_argument(arguments, "volume")?;
    if bars.is_none() && layer.is_some() {
        bars = Some(layer_argument(engine, arguments)?.bars);
    }
    let kit = kit_of(composer);
    let mut notes = notes_asked(arguments, bars, &kit)?;
    let lasts = bars.unwrap_or_else(|| layer_notes::bars_for(&notes));
    shape(&mut notes, arguments, lasts, composer, engine)?;
    let written = layer_notes::write_layer(engine, layer, Some(lasts), volume, &notes)?;
    Ok(written_answer(composer, engine, written.line, written.layer, &notes))
}

// The notes `arguments` give in notes, a grid, or both, filling `bars` when
// they repeat.
fn notes_asked(arguments: &Value, bars: Option<u32>, kit: &KitFile) -> Result<Vec<WrittenNote>, String> {
    if arguments["notes"].is_null() && arguments["grid"].is_null() {
        return Err(String::from(
            "notes or a grid is needed, like \"notes\": [[\"E4\", 0, 1]] or \"grid\": {\"step\": 0.25, \"lines\": {\"kick\": \"x...x...\"}}",
        ));
    }
    let mut notes = Vec::new();
    if !arguments["notes"].is_null() {
        notes = layer_notes::notes_on_kit(arguments, kit)?;
    }
    if let Some(every) = number(arguments, "repeat_every")? {
        let Some(bars) = bars else {
            return Err(String::from("repeat_every needs bars, to know when the layer is full"));
        };
        notes = repeated(&notes, every, beats_in_bars(bars))?;
    }
    if !arguments["grid"].is_null() {
        notes.extend(drawn(&arguments["grid"], bars.map(beats_in_bars), kit)?);
    }
    if notes.is_empty() {
        return Err(String::from("the grid only has rests, so there is nothing to write"));
    }
    Ok(notes)
}

// Reshapes `notes` as `arguments` ask, in a layer of `bars` bars.
fn shape(
    notes: &mut [WrittenNote],
    arguments: &Value,
    bars: u32,
    composer: &Composer,
    engine: &Engine,
) -> Result<(), String> {
    if !Shape::is_asked(arguments) {
        return Ok(());
    }
    Shape::of(arguments)?.apply(notes, beats_in_bars(bars), engine.tempo(), composer.scale())
}

fn bars_argument(arguments: &Value) -> Result<Option<u32>, String> {
    let bars = optional_count_argument(arguments, "bars")?;
    if let Some(bars) = bars {
        if !(1..=LAYER_MOST_BARS).contains(&bars) {
            return Err(format!("a layer lasts 1 to {LAYER_MOST_BARS} bars, not {bars}"));
        }
    }
    Ok(bars)
}

// The layer `arguments` name on the picked track, with its notes.
fn layer_argument(engine: &mut Engine, arguments: &Value) -> Result<ReadLayer, String> {
    let track = engine.track() + 1;
    let layers = layer_notes::read_layers(engine);
    let count = layers.len();
    let Some(asked) = optional_count_argument(arguments, "layer")? else {
        return Err(format!("layer is needed: track {track} has {count}"));
    };
    for layer in layers {
        if layer.layer == asked {
            return Ok(layer);
        }
    }
    Err(format!("there is no layer {asked}: track {track} has {count}"))
}

fn read(composer: &Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    let track = engine.track() + 1;
    if arguments["layer"].is_null() {
        let mut layers = Vec::new();
        for layer in layer_notes::read_layers(engine) {
            layers.push(layer_json(track, &layer, composer.scale()));
        }
        return Ok(ToolAnswer::of(json!({"track": track, "layers": layers}), Vec::new()));
    }
    let layer = layer_argument(engine, arguments)?;
    let picked = Picked::of(arguments, &kit_of(composer))?;
    let mut state = layer_json(track, &layer, composer.scale());
    let mut listed = Vec::new();
    for note in &layer.notes {
        if !picked.takes(note) {
            continue;
        }
        if listed.len() == MOST_READ {
            state["more"] = json!(format!("read on with from {}", rounded(note.start)));
            break;
        }
        listed.push(json!([note_name(note.note), rounded(note.start), rounded(note.end - note.start)]));
    }
    state["listed"] = json!(listed);
    Ok(ToolAnswer::of(state, Vec::new()))
}

// A layer without its notes: how long, how loud, how many notes and between
// which pitches.
fn layer_json(track: usize, layer: &ReadLayer, scale: Option<Scale>) -> Value {
    let mut state = json!({
        "track": track,
        "layer": layer.layer,
        "bars": layer.bars,
        "volume": layer.volume,
        "playing": layer.playing,
        "notes": layer.notes.len(),
    });
    let mut pitches = Vec::new();
    for note in &layer.notes {
        if note.note <= 127 {
            pitches.push(note.note);
        }
    }
    if let (Some(lowest), Some(highest)) = (pitches.iter().min(), pitches.iter().max()) {
        state["lowest"] = json!(note_name(*lowest));
        state["highest"] = json!(note_name(*highest));
    }
    tell_outside_scale(&mut state, &layer.notes, scale);
    state
}

// Says which pitches of `notes` the song's scale doesn't have, if any.
fn tell_outside_scale(state: &mut Value, notes: &[WrittenNote], scale: Option<Scale>) {
    let Some(scale) = scale else {
        return;
    };
    let mut outside = Vec::new();
    for note in notes {
        if note.note > 127 || scale.holds_in_core(note.note) {
            continue;
        }
        let name = note_name(note.note);
        if !outside.contains(&name) {
            outside.push(name);
        }
    }
    if !outside.is_empty() {
        state["outside_scale"] = json!({"scale": scale.name(), "notes": outside});
    }
}

// Beats to a ten-thousandth, finer than anyone hears.
fn rounded(beats: f64) -> f64 {
    (beats * 10_000.0).round() / 10_000.0
}

fn add(composer: &Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    let layer = layer_argument(engine, arguments)?;
    let mut added = notes_asked(arguments, Some(layer.bars), &kit_of(composer))?;
    shape(&mut added, arguments, layer.bars, composer, engine)?;
    let count = added.len();
    let mut notes = layer.notes;
    notes.extend(added);
    let line = format!("Layer {}: added {count} notes", layer.layer);
    write_back(composer, engine, layer.layer, layer.bars, &notes, line)
}

fn remove(composer: &Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    let layer = layer_argument(engine, arguments)?;
    let picked = Picked::of(arguments, &kit_of(composer))?;
    let mut kept = Vec::new();
    for note in &layer.notes {
        if !picked.takes(note) {
            kept.push(*note);
        }
    }
    let gone = layer.notes.len() - kept.len();
    if gone == 0 {
        return Err(String::from("no note of that layer is picked by from, to and only"));
    }
    if kept.is_empty() {
        return Err(String::from("that takes every note out: jello_looper's remove_layer removes the layer"));
    }
    let line = format!("Layer {}: took {gone} notes out", layer.layer);
    write_back(composer, engine, layer.layer, layer.bars, &kept, line)
}

fn change(composer: &Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    if !Shape::is_asked(arguments) {
        return Err(format!("change needs what to change: one of {}", Shape::NAMES.join(", ")));
    }
    let layer = layer_argument(engine, arguments)?;
    let picked = Picked::of(arguments, &kit_of(composer))?;
    let mut kept = Vec::new();
    let mut changed = Vec::new();
    for note in &layer.notes {
        if picked.takes(note) {
            changed.push(*note);
        } else {
            kept.push(*note);
        }
    }
    if changed.is_empty() {
        return Err(String::from("no note of that layer is picked by from, to and only"));
    }
    shape(&mut changed, arguments, layer.bars, composer, engine)?;
    let line = format!("Layer {}: changed {} notes", layer.layer, changed.len());
    kept.extend(changed);
    write_back(composer, engine, layer.layer, layer.bars, &kept, line)
}

fn copy(composer: &mut Composer, engine: &mut Engine, arguments: &Value) -> Result<ToolAnswer, String> {
    let from_track = engine.track() + 1;
    let layer = layer_argument(engine, arguments)?;
    let picked = Picked::of(arguments, &kit_of(composer))?;
    let mut copied = Vec::new();
    for note in &layer.notes {
        if picked.takes(note) {
            copied.push(*note);
        }
    }
    if copied.is_empty() {
        return Err(String::from("no note of that layer is picked by from, to and only"));
    }
    let bars = bars_argument(arguments)?.unwrap_or(layer.bars);
    if let Some(every) = number(arguments, "repeat_every")? {
        copied = repeated(&copied, every, beats_in_bars(bars))?;
    }
    shape(&mut copied, arguments, bars, composer, engine)?;

    let to_layer = optional_count_argument(arguments, "to_layer")?;
    let volume = optional_count_argument(arguments, "volume")?.or(Some(layer.volume));
    // The track copied to is picked while its layer is written.
    let before = pick_named_track(composer, engine, &json!({"track": arguments["to_track"]}))?;
    let to_track = engine.track() + 1;
    let written = layer_notes::write_layer(engine, to_layer, Some(bars), volume, &copied);
    let answer = written.map(|written| {
        let line = format!(
            "Copied {} notes from track {from_track}'s layer {} to track {to_track}'s layer {}",
            copied.len(),
            layer.layer,
            written.layer
        );
        written_answer(composer, engine, line, written.layer, &copied)
    });
    pick_again(composer, engine, before);
    answer
}

fn write_back(
    composer: &Composer,
    engine: &mut Engine,
    layer: u32,
    bars: u32,
    notes: &[WrittenNote],
    line: String,
) -> Result<ToolAnswer, String> {
    if notes.len() > layer_notes::LAYER_MOST_NOTES {
        let most = layer_notes::LAYER_MOST_NOTES;
        return Err(format!("a layer holds at most {most} notes, not {}", notes.len()));
    }
    layer_notes::write_layer(engine, Some(layer), Some(bars), None, notes)?;
    Ok(written_answer(composer, engine, line, layer, notes))
}

// What the agent reads after a change: the line, and the loop as it is now,
// which the engine's audio thread takes in a moment.
fn written_answer(
    composer: &Composer,
    engine: &mut Engine,
    line: String,
    layer: u32,
    notes: &[WrittenNote],
) -> ToolAnswer {
    let mut state = json!({
        "written": line,
        "track": engine.track() + 1,
        "layer": layer,
        "loop": loop_json(engine),
        "tempo": engine.tempo(),
    });
    tell_outside_scale(&mut state, notes, composer.scale());
    let has_kit = composer.drums().kit.is_some();
    if !has_kit && notes.iter().any(|note| note.note > 127) {
        state["silent"] = json!("this track has no kit, so its drums make no sound: pick one with jello_drums");
    }
    ToolAnswer::of(state, vec![line])
}

// Every track's layers, without their notes.
fn loop_json(engine: &mut Engine) -> Value {
    let Some((loop_bars, kept)) = engine.loop_to_keep() else {
        return json!({"bars": 0, "layers": []});
    };
    let mut layers = Vec::new();
    // Each track's layers count from 1.
    let mut counts = [0; TRACK_COUNT];
    for layer in &kept {
        let mut bars = layer.bars;
        if bars == 0 {
            bars = loop_bars;
        }
        counts[layer.track] += 1;
        layers.push(json!({
            "track": layer.track + 1,
            "layer": counts[layer.track],
            "bars": bars,
            "notes": layer.notes.len(),
            "volume": layer.volume,
            "playing": layer.playing,
        }));
    }
    json!({"bars": loop_bars, "layers": layers})
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::instruments::testing::{KIT, use_test_folder};
    use crate::tools::testing::{TestStudio, json_text};

    // A studio whose first track has a 2-bar layer: C4, D4 and G4.
    fn with_a_layer() -> TestStudio {
        let test = TestStudio::new();
        let notes = json!([["C4", 0, 1], ["D4", 1.5, 0.5], ["G4", 4, 2]]);
        let answer = test.call("jello_notes", json!({"bars": 2, "notes": notes}));
        assert!(!answer.failed, "{}", answer.text);
        test
    }

    fn listed(test: &TestStudio, arguments: Value) -> Value {
        let answer = test.call("jello_notes", arguments);
        assert!(!answer.failed, "{}", answer.text);
        json_text(&answer)["listed"].clone()
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let test = with_a_layer();
        let read = listed(&test, json!({"action": "read", "layer": 1}));
        assert_eq!(read, json!([["C4", 0.0, 1.0], ["D4", 1.5, 0.5], ["G4", 4.0, 2.0]]));
        // Part of it, by beat and pitch.
        let part = listed(&test, json!({"action": "read", "layer": 1, "from": 1, "to": 4}));
        assert_eq!(part, json!([["D4", 1.5, 0.5]]));

        // With no layer named, what layers there are.
        let layers = json_text(&test.call("jello_notes", json!({"action": "read"})));
        assert_eq!(layers["layers"][0]["bars"], 2);
        assert_eq!(layers["layers"][0]["notes"], 3);
        assert_eq!(layers["layers"][0]["lowest"], "C4");
        assert_eq!(layers["layers"][0]["highest"], "G4");
    }

    #[test]
    fn drums_written_without_a_kit_are_said_to_be_silent() {
        use_test_folder();
        let test = TestStudio::new();
        let beat = json!({"bars": 1, "grid": {"step": 1, "lines": {"kick": "x"}}});
        test.call("jello_tracks", json!({"action": "make", "drums": true}));
        let silent = json_text(&test.call("jello_notes", beat.clone()));
        assert!(silent["silent"].as_str().unwrap().starts_with("this track has no kit"));

        test.call("jello_drums", json!({"kit": KIT}));
        let heard = json_text(&test.call("jello_notes", beat));
        assert_eq!(heard["silent"], Value::Null);
        // Notes are heard without one.
        let notes = json!({"track": 1, "notes": [["C4", 0, 1]]});
        assert_eq!(json_text(&test.call("jello_notes", notes))["silent"], Value::Null);
    }

    #[test]
    fn a_long_layer_is_read_in_parts() {
        let test = TestStudio::new();
        let arguments = json!({"bars": 32, "grid": {"step": 0.25, "lines": {"C4": "x"}}});
        assert!(!test.call("jello_notes", arguments).failed);
        let first = json_text(&test.call("jello_notes", json!({"action": "read", "layer": 1})));
        assert_eq!(first["notes"], 512);
        assert_eq!(first["listed"].as_array().unwrap().len(), MOST_READ);
        assert_eq!(first["more"], "read on with from 100");
        let rest = listed(&test, json!({"action": "read", "layer": 1, "from": 100}));
        assert_eq!(rest.as_array().unwrap().len(), 112);
    }

    #[test]
    fn only_the_picked_notes_change() {
        let test = with_a_layer();
        let answer = test.call("jello_notes", json!({"action": "change", "layer": 1, "only": ["D4"], "half_steps": 1}));
        assert_eq!(answer.changes, vec![String::from("Layer 1: changed 1 notes")]);
        let read = listed(&test, json!({"action": "read", "layer": 1}));
        assert_eq!(read, json!([["C4", 0.0, 1.0], ["D#4", 1.5, 0.5], ["G4", 4.0, 2.0]]));

        let missed = test.call("jello_notes", json!({"action": "change", "layer": 1, "from": 7, "shift": 1}));
        assert!(missed.text.starts_with("no note of that layer is picked"), "{}", missed.text);
        let nothing = test.call("jello_notes", json!({"action": "change", "layer": 1}));
        assert!(nothing.text.starts_with("change needs what to change"), "{}", nothing.text);
    }

    #[test]
    fn notes_are_added_and_taken_out_and_the_rest_stays() {
        let test = with_a_layer();
        test.call("jello_notes", json!({"action": "add", "layer": 1, "notes": [["E4", 3, 1]]}));
        test.call("jello_notes", json!({"action": "remove", "layer": 1, "from": 0, "to": 1}));
        let read = listed(&test, json!({"action": "read", "layer": 1}));
        assert_eq!(read, json!([["D4", 1.5, 0.5], ["E4", 3.0, 1.0], ["G4", 4.0, 2.0]]));

        let all = test.call("jello_notes", json!({"action": "remove", "layer": 1}));
        assert!(all.text.contains("remove_layer"), "{}", all.text);
        assert_eq!(listed(&test, json!({"action": "read", "layer": 1})), read);
        // Past the layer's end is refused.
        let late = test.call("jello_notes", json!({"action": "add", "layer": 1, "notes": [["E4", 8, 1]]}));
        assert!(late.failed);
    }

    #[test]
    fn a_layer_is_copied_to_another_track_an_octave_up() {
        let test = with_a_layer();
        test.call("jello_tracks", json!({"action": "make"}));
        test.call("jello_tracks", json!({"action": "pick", "track": 1}));
        let answer = test.call(
            "jello_notes",
            json!({"action": "copy", "track": 1, "layer": 1, "to_track": 2, "half_steps": 12, "to": 2}),
        );
        assert!(!answer.failed, "{}", answer.text);
        assert_eq!(answer.changes[0], "Copied 2 notes from track 1's layer 1 to track 2's layer 1");
        assert_eq!(json_text(&answer)["track"], 2);
        let read = listed(&test, json!({"action": "read", "track": 2, "layer": 1}));
        assert_eq!(read, json!([["C5", 0.0, 1.0], ["D5", 1.5, 0.5]]));
        // The track picked before is still picked, and its layer untouched.
        assert_eq!(test.composer.lock().unwrap().tracks().picked(), 0);
        assert_eq!(listed(&test, json!({"action": "read", "layer": 1})).as_array().unwrap().len(), 3);

        let gone = test.call("jello_notes", json!({"action": "copy", "layer": 1, "to_track": 5}));
        assert!(gone.failed);
        assert_eq!(test.composer.lock().unwrap().tracks().picked(), 0);
    }

    #[test]
    fn a_riff_repeats_until_the_layer_is_full() {
        let test = TestStudio::new();
        let riff = json!({"bars": 2, "repeat_every": 4, "notes": [["A2", 0, 1], ["C3", 2, 1]]});
        assert!(!test.call("jello_notes", riff).failed);
        let read = listed(&test, json!({"action": "read", "layer": 1}));
        assert_eq!(read, json!([["A2", 0.0, 1.0], ["C3", 2.0, 1.0], ["A2", 4.0, 1.0], ["C3", 6.0, 1.0]]));
        let endless = test.call("jello_notes", json!({"repeat_every": 4, "notes": [["A2", 0, 1]]}));
        assert!(endless.text.starts_with("repeat_every needs bars"), "{}", endless.text);
    }

    #[test]
    fn notes_the_scale_does_not_have_are_told() {
        let test = TestStudio::new();
        assert!(!test.call("jello_keys", json!({"action": "scale", "scale": "A minor"})).failed);
        let answer = test.call("jello_notes", json!({"notes": [["A3", 0, 1], ["C#4", 1, 1], ["C#4", 2, 1]]}));
        assert_eq!(json_text(&answer)["outside_scale"], json!({"scale": "A minor", "notes": ["C#4"]}));
        let inside = test.call("jello_notes", json!({"notes": [["A3", 0, 1]]}));
        assert!(json_text(&inside)["outside_scale"].is_null());
    }

    #[test]
    fn wrong_calls_are_refused_and_change_nothing() {
        let test = with_a_layer();
        let before = listed(&test, json!({"action": "read", "layer": 1}));
        for (arguments, why) in [
            (json!({}), "notes or a grid is needed"),
            (json!({"action": "sing"}), "jello_notes has no action sing"),
            (json!({"action": "read", "layer": 4}), "there is no layer 4: track 1 has 1"),
            (json!({"action": "change", "half_steps": 1}), "layer is needed: track 1 has 1"),
            (json!({"notes": [["C4", 0]]}), "note 1 is [note, start, hold]"),
            (json!({"notes": ["C4"]}), "note 1 is a list like"),
            (json!({"bars": 65, "notes": [["C4", 0, 1]]}), "a layer lasts 1 to 64 bars, not 65"),
            (json!({"grid": {"step": 1, "lines": {"kick": "...."}}}), "the grid only has rests"),
            (json!({"layer": 1, "swing": 99, "notes": [["C4", 0, 1]]}), "swing is 50 to 75, not 99"),
        ] {
            let answer = test.call("jello_notes", arguments);
            assert!(answer.failed);
            assert!(answer.text.starts_with(why), "{}", answer.text);
        }
        assert_eq!(listed(&test, json!({"action": "read", "layer": 1})), before);
    }
}
