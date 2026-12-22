// jello_listen (docs/design.md#the-agent-harness): renders the song on a
// second engine with no speakers, measures the render (src/measures.rs),
// and can save it as a WAV in Music/Jello/Renders. What plays live is never
// touched: the second engine gets a copy of the song's sound, chords and
// loop, and of the keys' layout at the current octave.
//
// It renders one of five things:
//   - "loop": the loop once through, from its start.
//   - "section": one section, as the song plays it.
//   - "song": every section, in the order they play.
//   - "chords": the song's chords, each for as long as it was held.
//   - "phrase": a phrase the agent is thinking of playing, written as for
//     jello_play.
// The chords and a phrase can play over the loop, with "with_loop": true.
// After that the loop pauses, everything lets go, and the render goes on
// until the sound has died away, to measure how long notes ring on. A
// section and the song are rendered by arrange.rs, as Render WAV does.
//
// The loop, a section and the song can be heard with only some tracks, or
// measured track by track, to find what is too loud, too dark or missing.

use std::fs;
use std::path::Path;
use std::time::Instant;

use serde_json::{Value, json};

use crate::arrange;
use crate::compose::Composer;
use crate::engine::{BEATS_PER_BAR, CHANNELS, Engine, SONG_MAX_CHORDS};
use crate::key_map::{KeyAction, KeyMap, LAPTOP_VELOCITY};
use crate::loudness::{integrated_lufs, true_peak_db};
use crate::measures::{SILENCE_LEVEL, json_of, measure_under, peak_of, silences};
use crate::phrases::{self, Phrase};
use crate::presets::name_problem;
use crate::song_file::Song;
use crate::song_session::{open_loop_of, song_now};
use crate::tools::{Studio, optional_flag_argument, optional_text_argument, text_argument};
use crate::wav::write_wav;

// The longest stretch rendered before everything lets go.
const RENDER_LONGEST_MS: u64 = 60_000;

// How many frames the second engine renders at a time, about what the
// speakers ask for.
const RENDER_CHUNK: usize = 512;

// After the end, the render goes on in steps this long until one is silent,
// for at most RING_LONGEST_MS.
const RING_STEP_MS: u64 = 50;
const RING_LONGEST_MS: u64 = 10_000;

// A finished render.
struct Render {
    samples: Vec<f32>,
    sample_rate: u32,
    // How many frames play before everything lets go. The rest is the
    // sound ringing on.
    played_frames: usize,
    // How long the chords or the loop last, if they had to be cut at
    // RENDER_LONGEST_MS.
    cut_from_ms: Option<u64>,
    // How long sound went on after the end, and whether it still had not
    // died away after RING_LONGEST_MS.
    rings_on_ms: u64,
    still_ringing: bool,
    // Where each section starts and how long it lasts, in frames. Empty for
    // the loop, the chords and a phrase.
    places: Vec<(u64, u64)>,
}

// What jello_listen can render.
pub const WHATS: [&str; 5] = ["loop", "section", "song", "chords", "phrase"];

// How a render is measured along the way.
pub const MEASURED_BY: [&str; 3] = ["beat", "bar", "whole"];

// A render longer than this is measured bar by bar unless asked otherwise,
// so the answer stays short enough to read.
const MOST_BEATS_MEASURED: usize = 32;

// The most bars measured one by one.
const MOST_BARS_MEASURED: usize = 128;

// The tool as MCP's tools/list describes it.
pub fn description(presses: Value) -> Value {
    json!({
        "name": "jello_listen",
        "description": "Renders silently on a second engine and measures the render, without \
            touching what plays live. This is how you hear: listen after making or mixing something, \
            and fix what the numbers show. what: loop (the layers playing, once through), section \
            (number section, as the song plays it), song (every section in order, up to 10 minutes), \
            chords (the song's chords, each as long as it was held) or phrase (presses and unit as for \
            jello_play, one you are thinking of playing; the wave and looper keys do nothing here). \
            with_loop: true plays the loop under the chords or the phrase. tracks: only these tracks, \
            like [1, 3], for loop, section and song. by_track: true measures each track alone as well, \
            to balance them: a track with null lufs is silent. measure_by: beat, bar or whole; by \
            default beats, or bars when it is long. Answers with loudness_db (RMS), peak_db, \
            limiter_reached (a peak at the song's master limiter ceiling, where it holds the sound \
            down), brightness_hz (the spectral centroid), lows, mids and highs percent of the power \
            (below 250 Hz, to 4000 Hz, above), width_percent (0 the same on both sides, 50 one side \
            only, 100 opposite) and balance_db (positive when the left is louder), for the whole render \
            and along it, and for each section of a song; silences of 0.2 s or more, in beats from 1; \
            lufs, the integrated loudness as streaming services measure it (about -14 for a released \
            song); true_peak_db, the loudest point between samples too (keep it under -1); and \
            rings_on_ms, how long sound goes on after the end. It plays the song's mix. The loop, chords \
            and a phrase are cut at 60 s. save_as also saves it, ringing included, as a WAV in \
            Music/Jello/Renders under a new name: with what song, that is the finished song.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "what": {"type": "string", "enum": WHATS},
                "section": {"type": "integer"},
                "tracks": {"type": "array", "items": {"type": "integer"}},
                "by_track": {"type": "boolean"},
                "measure_by": {"type": "string", "enum": MEASURED_BY},
                "with_loop": {"type": "boolean"},
                "unit": {"type": "string", "enum": ["beats", "ms"]},
                "presses": presses,
                "save_as": {"type": "string"},
            },
            "required": ["what"],
        },
        "annotations": {"readOnlyHint": true},
    })
}

// jello_listen with `arguments`: renders, measures, and saves the WAV if
// asked. Answers with the measures.
pub fn listen(studio: &Studio, arguments: &Value) -> Result<Value, String> {
    let what = text_argument(arguments, "what")?;
    if !WHATS.contains(&what.as_str()) {
        return Err(format!("jello_listen renders {}, not {what}", WHATS.join(", ")));
    }
    let measure_by = optional_text_argument(arguments, "measure_by")?;
    if let Some(asked) = &measure_by {
        if !MEASURED_BY.contains(&asked.as_str()) {
            return Err(format!("measure_by is one of {}, not {asked}", MEASURED_BY.join(", ")));
        }
    }
    let with_loop = optional_flag_argument(arguments, "with_loop")?;
    let by_track = optional_flag_argument(arguments, "by_track")?;
    let mut wav_path = None;
    if let Some(name) = optional_text_argument(arguments, "save_as")? {
        wav_path = Some(wav_path_for(studio, &name)?);
    }

    let (mut song, key_map, phrase) = copies_of(studio, &what, arguments)?;
    let takes_folder = studio.open_song.lock().unwrap().vocals_folder();
    let plays_layers = what == "loop" || what == "section" || what == "song";
    if by_track && !plays_layers {
        return Err(format!("by_track measures the loop, a section or the song, not {what}"));
    }
    let tracks = tracks_argument(arguments, &song)?;
    if let Some(tracks) = &tracks {
        if !plays_layers {
            return Err(format!("tracks picks what the loop, a section or the song plays, not {what}"));
        }
        song = with_only(&song, tracks);
    }
    if what == "section" {
        song.arrangement = vec![section_argument(arguments, &song)?];
    }

    let render_of = |song: &Song| {
        if what == "section" || what == "song" {
            return render_sections(song, takes_folder.as_deref());
        }
        render(song, key_map.clone(), &what, with_loop, phrase.as_ref())
    };
    let render = render_of(&song)?;
    let mut answer = answer_of(&render, tempo_of(&song, &what), song.mix.limiter.ceiling_db, measure_by.as_deref());
    answer["rendered"] = json!(what);
    if what == "chords" || what == "phrase" {
        answer["with_loop"] = json!(with_loop);
    }
    if what == "song" {
        answer["sections"] = json!(sections_measured(&render, &song));
    }
    if by_track {
        let mut measured = Vec::new();
        for track in tracks.unwrap_or_else(|| (0..song.tracks.len()).collect()) {
            let alone = render_of(&with_only(&song, &[track]))?;
            measured.push(track_measured(&alone, &song, track));
        }
        answer["tracks"] = json!(measured);
    }
    if let Some(path) = wav_path {
        write_wav(&path, &render.samples, render.sample_rate)?;
        answer["saved"] = json!(path.display().to_string());
    }
    Ok(answer)
}

// The tracks `arguments` name, from 0, or None for all of them.
fn tracks_argument(arguments: &Value, song: &Song) -> Result<Option<Vec<usize>>, String> {
    if arguments["tracks"].is_null() {
        return Ok(None);
    }
    let count = song.tracks.len();
    let wrong = format!("tracks is a list of tracks from 1 to {count}, like [1]");
    let Some(listed) = arguments["tracks"].as_array() else {
        return Err(wrong);
    };
    let mut tracks = Vec::new();
    for number in listed {
        match number.as_u64() {
            Some(number) if number >= 1 && number <= count as u64 => tracks.push(number as usize - 1),
            _ => return Err(wrong),
        }
    }
    if tracks.is_empty() {
        return Err(wrong);
    }
    Ok(Some(tracks))
}

// The place, from 0, of the section `arguments` number from 1.
fn section_argument(arguments: &Value, song: &Song) -> Result<usize, String> {
    let count = song.sections.len();
    if count == 0 {
        return Err(String::from("the song has no sections yet: jello_arrange makes them"));
    }
    match arguments["section"].as_u64() {
        Some(number) if number >= 1 && number <= count as u64 => Ok(number as usize - 1),
        _ => Err(format!("section is needed, from 1 to {count}")),
    }
}

// `song` with every track but `tracks` silent, so its layers, sections and
// mix keep their numbers.
fn with_only(song: &Song, tracks: &[usize]) -> Song {
    let mut copy = song.clone();
    if let Some(looped) = &mut copy.looped {
        for layer in &mut looped.layers {
            if !tracks.contains(&layer.track) {
                layer.playing = false;
            }
        }
    }
    for section in &mut copy.sections {
        section.layers.retain(|used| tracks.contains(&used.track));
    }
    if let Some(vocal) = &copy.vocal {
        if !tracks.contains(&vocal.track) {
            copy.vocal = None;
        }
    }
    copy
}

// The tempo a render's beats are counted at: its first section's, or the
// song's.
fn tempo_of(song: &Song, what: &str) -> u32 {
    if what == "section" || what == "song" {
        if let Some(place) = song.arrangement.first() {
            return song.sections[*place].tempo;
        }
    }
    song.tempo
}

// Renders `song`'s sections in order.
fn render_sections(song: &Song, takes_folder: Option<&Path>) -> Result<Render, String> {
    let rendered = arrange::render_places(song, takes_folder)?;
    let mut played_frames = 0;
    for (start, length) in &rendered.places {
        played_frames = (start + length) as usize;
    }
    let total = rendered.samples.len() / CHANNELS;
    let tail = &rendered.samples[played_frames.min(total) * CHANNELS..];
    // How far into the tail the last sound is.
    let mut last_sound = 0;
    for (index, sample) in tail.iter().enumerate() {
        if sample.abs() >= SILENCE_LEVEL {
            last_sound = index / CHANNELS + 1;
        }
    }
    let rings_on_ms = last_sound as u64 * 1000 / u64::from(rendered.sample_rate);
    let still_ringing = last_sound == tail.len() / CHANNELS && last_sound > 0;
    Ok(Render {
        samples: rendered.samples,
        sample_rate: rendered.sample_rate,
        played_frames,
        cut_from_ms: None,
        rings_on_ms,
        still_ringing,
        places: rendered.places,
    })
}

// Each place of a song's render, by its section, with its measures.
fn sections_measured(render: &Render, song: &Song) -> Vec<Value> {
    let mut measured = Vec::new();
    for (place, (start, length)) in render.places.iter().enumerate() {
        let section = song.arrangement[place];
        let from = *start as usize * CHANNELS;
        let to = (start + length) as usize * CHANNELS;
        let samples = &render.samples[from..to];
        let mut row = json_of(&measure_under(samples, render.sample_rate, song.mix.limiter.ceiling_db));
        row["place"] = json!(place + 1);
        row["section"] = json!(section + 1);
        row["name"] = json!(song.sections[section].name);
        row["starts_at_s"] = json!(tenths_of(*start as f64 / f64::from(render.sample_rate)));
        row["lufs"] = rounded_lufs(integrated_lufs(samples, render.sample_rate));
        measured.push(row);
    }
    measured
}

// Track `track`, from 0, measured alone.
fn track_measured(render: &Render, song: &Song, track: usize) -> Value {
    let played = &render.samples[..render.played_frames * CHANNELS];
    let mut row = json_of(&measure_under(played, render.sample_rate, song.mix.limiter.ceiling_db));
    row["track"] = json!(track + 1);
    row["lufs"] = rounded_lufs(integrated_lufs(played, render.sample_rate));
    row
}

// Where the render saved as `name` goes, after checking the name. Refuses
// a name a render already has, so no render is saved over.
fn wav_path_for(studio: &Studio, name: &str) -> Result<std::path::PathBuf, String> {
    if let Some(problem) = name_problem(name) {
        return Err(format!("save_as can't be \"{name}\": {problem}"));
    }
    let open = studio.open_song.lock().unwrap();
    let folder = open.folders()?.renders;
    drop(open);

    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let path = folder.join(format!("{}.wav", name.trim()));
    if path.exists() {
        return Err(format!("a render called \"{}\" is saved already: pick another name", name.trim()));
    }
    Ok(path)
}

// What the render needs from the studio, copied so nothing stays locked
// while it renders: the song as it is now, the keys' layout with no key
// held, and the phrase if one is asked for, read at the song's tempo.
fn copies_of(studio: &Studio, what: &str, arguments: &Value) -> Result<(Song, KeyMap, Option<Phrase>), String> {
    let key_map = studio.key_map.lock().unwrap();
    let composer = studio.composer.lock().unwrap();
    let mut engine = studio.engine.lock().unwrap();
    let song = song_now(&composer, &mut engine);

    let mut phrase = None;
    if what == "phrase" {
        let read = phrases::phrase_of(arguments, &key_map, composer.tempo())?;
        phrase = Some(read);
    }
    let mut keys = key_map.clone();
    keys.release_all();
    Ok((song, keys, phrase))
}

// Renders `what` from `song` on a new engine with no speakers.
fn render(song: &Song, mut keys: KeyMap, what: &str, with_loop: bool, phrase: Option<&Phrase>) -> Result<Render, String> {
    let plays_loop = what == "loop" || with_loop;
    let mut copy = song.clone();
    if plays_loop {
        if song.looped.is_none() {
            return Err(String::from("the song has no loop yet"));
        }
    } else {
        copy.looped = None;
    }
    if what == "chords" && song.chords.is_empty() {
        return Err(String::from("the song has no chords yet"));
    }

    // The loop opens first: it sets the tempo the song plays at.
    let now = Instant::now();
    let mut engine = Engine::for_render()?;
    let sample_rate = engine.sample_rate();
    open_loop_of(&mut engine, &copy)?;
    let mut composer = Composer::opened(&mut engine, &copy, now);
    engine.settle_volumes();
    if plays_loop {
        engine.play_loop();
    }

    let mut length = match what {
        "loop" => loop_frames(&copy, sample_rate),
        "chords" => chord_frames(&copy, sample_rate),
        _ => frames_of(phrase_length(phrase), sample_rate),
    };
    let longest = frames_of(RENDER_LONGEST_MS, sample_rate);
    let mut cut_from_ms = None;
    if length > longest {
        cut_from_ms = Some(length as u64 * 1000 / u64::from(sample_rate));
        length = longest;
    }

    let mut samples = Vec::new();
    if what == "chords" {
        composer.play_song(&mut engine, now)?;
    }
    engine.trim_lookahead();
    if let Some(phrase) = phrase {
        for event in &phrase.events {
            render_until(&mut engine, &mut samples, frames_of(event.at_ms, sample_rate));
            if event.down {
                press(&mut keys, &mut engine, &event.key);
            } else {
                release(&mut keys, &mut engine, &event.key);
            }
        }
    }
    render_until(&mut engine, &mut samples, length);

    if plays_loop {
        engine.pause_loop();
    }
    engine.stop_song();
    let (rings_on_ms, still_ringing) = ring_out(&mut engine, &mut samples, sample_rate);

    Ok(Render {
        samples,
        sample_rate,
        played_frames: length,
        cut_from_ms,
        rings_on_ms,
        still_ringing,
        places: Vec::new(),
    })
}

// How many frames `ms` milliseconds last.
fn frames_of(ms: u64, sample_rate: u32) -> usize {
    let frames = ms * u64::from(sample_rate) / 1000;
    frames as usize
}

// How many frames the loop lasts, worked out as the engine does.
fn loop_frames(song: &Song, sample_rate: u32) -> usize {
    let Some(looped) = &song.looped else {
        return 0;
    };
    let samples_per_minute = u64::from(sample_rate) * 60;
    let beats = u64::from(looped.bars) * u64::from(BEATS_PER_BAR);
    let frames = beats * samples_per_minute / u64::from(song.tempo);
    frames as usize
}

// How many frames the song's chords last, each as long as it was held, as
// the engine plays them.
fn chord_frames(song: &Song, sample_rate: u32) -> usize {
    let mut frames = 0;
    for held in song.chords.iter().take(SONG_MAX_CHORDS) {
        frames += frames_of(held.held_ms, sample_rate);
    }
    frames
}

fn phrase_length(phrase: Option<&Phrase>) -> u64 {
    match phrase {
        Some(phrase) => phrase.length_ms,
        None => 0,
    }
}

// Renders onto `samples` until they hold `frames` frames.
fn render_until(engine: &mut Engine, samples: &mut Vec<f32>, frames: usize) {
    loop {
        let rendered = samples.len() / CHANNELS;
        if rendered >= frames {
            return;
        }
        let chunk = (frames - rendered).min(RENDER_CHUNK);
        samples.extend(engine.render(chunk));
    }
}

// Renders on in steps of RING_STEP_MS until one is silent. Returns how long
// the sound rang on, and whether it still rang after RING_LONGEST_MS.
fn ring_out(engine: &mut Engine, samples: &mut Vec<f32>, sample_rate: u32) -> (u64, bool) {
    let step = frames_of(RING_STEP_MS, sample_rate);
    let mut rings_on_ms = 0;
    loop {
        let chunk = engine.render(step);
        let silent = peak_of(&chunk) < SILENCE_LEVEL;
        samples.extend(chunk);
        if silent {
            return (rings_on_ms, false);
        }
        rings_on_ms += RING_STEP_MS;
        if rings_on_ms >= RING_LONGEST_MS {
            return (rings_on_ms, true);
        }
    }
}

// A phrase's key going down on the render's copy of the keys. Notes and
// chords play, and the vibrato and glide keys hold. The wave, looper and
// tempo keys do nothing in a render.
fn press(keys: &mut KeyMap, engine: &mut Engine, key: &str) {
    let Some(action) = keys.press(key) else {
        return;
    };
    match action {
        KeyAction::PlayNote(note) => {
            engine.note_on(note, LAPTOP_VELOCITY);
        }
        KeyAction::PlayNotes(notes) => {
            for note in notes {
                engine.note_on(note, LAPTOP_VELOCITY);
            }
        }
        KeyAction::HoldVibratoKey => {
            engine.set_vibrato_key(true);
        }
        KeyAction::HoldGlideKey => {
            engine.set_glide_key(true);
        }
        KeyAction::HoldPedal => {
            engine.set_pedal_key(true);
        }
        _ => {}
    }
}

// A phrase's key coming up on the render's copy of the keys, letting go of
// what it holds.
fn release(keys: &mut KeyMap, engine: &mut Engine, key: &str) {
    let lets_go_of_vibrato_key = keys.holds_vibrato_key(key);
    let lets_go_of_glide_key = keys.holds_glide_key(key);
    let lets_go_of_pedal = keys.holds_pedal(key);
    let notes = keys.release(key);
    if lets_go_of_vibrato_key {
        engine.set_vibrato_key(false);
    }
    if lets_go_of_glide_key {
        engine.set_glide_key(false);
    }
    if lets_go_of_pedal {
        engine.set_pedal_key(false);
    }
    for note in notes {
        engine.note_off(note);
    }
}

// The measures of `render`, for the whole of it and along it at `tempo`:
// `measure_by` beats, bars or neither, by default beats, or bars when there
// are too many. With its silences and how long it rang on.
fn answer_of(render: &Render, tempo: u32, ceiling_db: f32, measure_by: Option<&str>) -> Value {
    let played = &render.samples[..render.played_frames * CHANNELS];
    let beat_frames = f64::from(render.sample_rate) * 60.0 / f64::from(tempo);
    let beat_count = (render.played_frames as f64 / beat_frames).ceil() as usize;

    let mut step = "beat";
    if beat_count > MOST_BEATS_MEASURED {
        step = "bar";
    }
    if let Some(asked) = measure_by {
        step = asked;
    }
    let bar_frames = beat_frames * f64::from(BEATS_PER_BAR);
    let mut along = Vec::new();
    if step == "beat" {
        along = measured_along(render, beat_frames, "beat", ceiling_db);
    } else if step == "bar" && (render.played_frames as f64 / bar_frames) as usize <= MOST_BARS_MEASURED {
        along = measured_along(render, bar_frames, "bar", ceiling_db);
    }

    let mut silent = Vec::new();
    for (from, to) in silences(played, render.sample_rate) {
        silent.push(json!({
            "from_beat": beat_at(from, beat_frames),
            "to_beat": beat_at(to, beat_frames),
        }));
    }

    let seconds = render.played_frames as f64 / f64::from(render.sample_rate);
    let mut answer = json!({
        "seconds": tenths_of(seconds),
        "tempo": tempo,
        "whole": json_of(&measure_under(played, render.sample_rate, ceiling_db)),
        "lufs": rounded_lufs(integrated_lufs(played, render.sample_rate)),
        "true_peak_db": rounded_lufs(true_peak_db(played)),
        "silences": silent,
        "rings_on_ms": render.rings_on_ms,
        "still_ringing": render.still_ringing,
    });
    if !along.is_empty() {
        answer[format!("{step}s")] = json!(along);
    }
    if let Some(full_ms) = render.cut_from_ms {
        let full = full_ms as f64 / 1000.0;
        answer["cut"] = json!(format!("it lasts {full:.1} s, so only the first 60 s were rendered"));
    }
    answer
}

// The measures of each stretch of `render` lasting `frames`, numbered from 1
// under `name`.
fn measured_along(render: &Render, frames: f64, name: &str, ceiling_db: f32) -> Vec<Value> {
    let mut rows = Vec::new();
    loop {
        let start = (rows.len() as f64 * frames).round() as usize;
        if start >= render.played_frames {
            return rows;
        }
        let end = (((rows.len() + 1) as f64 * frames).round() as usize).min(render.played_frames);
        let samples = &render.samples[start * CHANNELS..end * CHANNELS];
        let mut row = json_of(&measure_under(samples, render.sample_rate, ceiling_db));
        row[name] = json!(rows.len() + 1);
        rows.push(row);
    }
}

fn tenths_of(number: f64) -> f64 {
    (number * 10.0).round() / 10.0
}

// A loudness to a tenth, or null for None.
fn rounded_lufs(number: Option<f64>) -> Value {
    match number {
        Some(number) => json!(tenths_of(number)),
        None => Value::Null,
    }
}

// Which beat frame `frame` falls on, counted from 1 at the start, to a
// hundredth.
fn beat_at(frame: usize, beat_frames: f64) -> f64 {
    let beat = 1.0 + frame as f64 / beat_frames;
    (beat * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::engine::{EffectKind, START_LIMITER};
    use crate::harmony::chord_of_name;
    use crate::mix::{Bus, Place, Slot};
    use crate::song_file::{BeatNote, HeldChord, SongLayer, SongLoop, SongTrack};
    use crate::sound_profile::SoundProfile;
    use crate::tools::testing::{TestStudio, json_text};

    // A song at 120 beats a minute, so a beat is half a second, with two
    // chords and a one-bar loop playing A4 on beats 1 and 3.
    fn song() -> Song {
        let mut chords = Vec::new();
        for (name, held_ms) in [("Am", 1000), ("C", 500)] {
            chords.push(HeldChord {
                chord: chord_of_name(name).unwrap(),
                held_ms,
                notes: None,
            });
        }
        let notes = vec![
            BeatNote {
                note: 69,
                start: 0.0,
                end: 0.5,
            },
            BeatNote {
                note: 69,
                start: 2.0,
                end: 2.5,
            },
        ];
        let mut song = Song::new(&SoundProfile::new());
        song.chords = chords;
        song.looped = Some(SongLoop {
            bars: 1,
            layers: vec![SongLayer {
                track: 0,
                bars: 0,
                volume: 100,
                playing: true,
                notes,
            }],
        });
        song
    }

    fn answer(what: &str, with_loop: bool, phrase: Option<&Phrase>) -> Value {
        let render = render(&song(), KeyMap::with_test_layout(), what, with_loop, phrase).unwrap();
        let mut answer = answer_of(&render, 120, START_LIMITER.ceiling_db, None);
        answer["frames"] = json!(render.samples.len() / CHANNELS);
        answer
    }

    fn loudness(beat: &Value) -> Option<f64> {
        beat["loudness_db"].as_f64()
    }

    #[test]
    fn the_loop_renders_once_through_and_is_silent_where_it_plays_nothing() {
        let answer = answer("loop", false, None);
        assert_eq!(answer["seconds"], json!(2.0));
        let beats = answer["beats"].as_array().unwrap();
        assert_eq!(beats.len(), 4);
        assert!(loudness(&beats[0]).unwrap() > -30.0);
        assert!(loudness(&beats[2]).unwrap() > -30.0);
        assert!(loudness(&beats[0]).unwrap() > loudness(&beats[1]).unwrap() + 10.0);

        let silences = answer["silences"].as_array().unwrap();
        assert!(!silences.is_empty());
        let last = silences.last().unwrap();
        assert!(last["from_beat"].as_f64().unwrap() > 3.5);
        assert_eq!(last["to_beat"], json!(5.0));
    }

    // A studio with a low note on track 1 and a high one on track 2, a
    // one-bar section with both and a two-bar one with only the high one.
    fn with_sections() -> TestStudio {
        let test = TestStudio::new();
        for (name, arguments) in [
            ("jello_notes", json!({"notes": [["A2", 0, 4]]})),
            ("jello_tracks", json!({"action": "make"})),
            ("jello_notes", json!({"notes": [["A5", 0, 4]]})),
            ("jello_arrange", json!({"action": "add", "name": "Both", "bars": 1, "layers": [[1, 1], [2, 1]]})),
            ("jello_arrange", json!({"action": "add", "name": "High", "bars": 2, "layers": [[2, 1]]})),
        ] {
            let answer = test.call(name, arguments);
            assert!(!answer.failed, "{}", answer.text);
        }
        test
    }

    fn heard(test: &TestStudio, arguments: Value) -> Value {
        let answer = test.call("jello_listen", arguments);
        assert!(!answer.failed, "{}", answer.text);
        json_text(&answer)
    }

    #[test]
    fn the_song_is_heard_whole_and_section_by_section() {
        let test = with_sections();
        let song = heard(&test, json!({"what": "song"}));
        // Three bars at 120 beats a minute.
        assert_eq!(song["seconds"], 6.0);
        assert_eq!(song["beats"].as_array().unwrap().len(), 12);
        let sections = song["sections"].as_array().unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[1]["name"], "High");
        assert_eq!(sections[1]["starts_at_s"], 2.0);
        assert!(sections[0]["lows_percent"].as_f64().unwrap() > 20.0);
        assert!(sections[1]["lows_percent"].as_f64().unwrap() < 5.0);

        let high = heard(&test, json!({"what": "section", "section": 2}));
        assert_eq!(high["seconds"], 4.0);
        assert!(high["whole"]["lows_percent"].as_f64().unwrap() < 5.0);
        assert!(high["sections"].is_null());
    }

    #[test]
    fn tracks_are_heard_alone_and_measured_one_by_one() {
        let test = with_sections();
        let low = heard(&test, json!({"what": "section", "section": 1, "tracks": [1]}));
        let high = heard(&test, json!({"what": "section", "section": 1, "tracks": [2]}));
        let low_hz = low["whole"]["brightness_hz"].as_f64().unwrap();
        let high_hz = high["whole"]["brightness_hz"].as_f64().unwrap();
        assert!(high_hz > low_hz * 2.0, "{low_hz} and {high_hz}");

        let each = heard(&test, json!({"what": "loop", "by_track": true}));
        let rows = each["tracks"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["track"], 2);
        assert!(rows[0]["lows_percent"].as_f64().unwrap() > rows[1]["lows_percent"].as_f64().unwrap());
        // Track 1 has no layer in the second section, so it is silent there.
        let silent = heard(&test, json!({"what": "section", "section": 2, "by_track": true}));
        assert_eq!(silent["tracks"][0]["lufs"], Value::Null);
        // Listening changes nothing.
        assert_eq!(test.engine.lock().unwrap().loop_to_keep().unwrap().1.len(), 2);
    }

    #[test]
    fn a_long_render_is_measured_by_bars_and_any_by_what_is_asked() {
        let test = with_sections();
        test.call("jello_arrange", json!({"action": "bars", "section": 2, "bars": 9}));
        let long = heard(&test, json!({"what": "section", "section": 2}));
        assert_eq!(long["bars"].as_array().unwrap().len(), 9);
        assert!(long["beats"].is_null());
        let beats = heard(&test, json!({"what": "section", "section": 2, "measure_by": "beat"}));
        assert_eq!(beats["beats"].as_array().unwrap().len(), 36);
        let whole = heard(&test, json!({"what": "section", "section": 2, "measure_by": "whole"}));
        assert!(whole["bars"].is_null());
        assert!(whole["beats"].is_null());
    }

    #[test]
    fn what_can_t_be_heard_is_refused_with_why() {
        let test = TestStudio::new();
        let none = test.call("jello_listen", json!({"what": "section", "section": 1}));
        assert!(none.text.starts_with("the song has no sections yet"), "{}", none.text);
        let test = with_sections();
        for (arguments, why) in [
            (json!({"what": "section"}), "section is needed, from 1 to 2"),
            (json!({"what": "section", "section": 3}), "section is needed, from 1 to 2"),
            (json!({"what": "loop", "tracks": [3]}), "tracks is a list of tracks from 1 to 2, like [1]"),
            (json!({"what": "loop", "tracks": []}), "tracks is a list of tracks from 1 to 2, like [1]"),
            (json!({"what": "chords", "tracks": [1]}), "tracks picks what the loop, a section or the song plays, not chords"),
            (json!({"what": "phrase", "by_track": true, "presses": []}), "a phrase has no presses"),
            (json!({"what": "loop", "measure_by": "hour"}), "measure_by is one of beat, bar, whole, not hour"),
        ] {
            let answer = test.call("jello_listen", arguments);
            assert!(answer.failed);
            if why != "a phrase has no presses" {
                assert_eq!(answer.text, why);
            }
        }
    }

    // How loud the loop's second beat is with a note late in that beat.
    fn second_beat_with_a_late_note() -> Option<f64> {
        let mut song = song();
        let mut looped = song.looped.take().unwrap();
        looped.layers[0].notes = vec![BeatNote {
            note: 69,
            start: 1.75,
            end: 1.95,
        }];
        song.looped = Some(looped);
        let render = render(&song, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let answer = answer_of(&render, 120, START_LIMITER.ceiling_db, None);
        loudness(&answer["beats"][1])
    }

    #[test]
    fn a_render_plays_the_loop_s_notes_where_they_were_played() {
        let late = second_beat_with_a_late_note().unwrap();
        assert!(late > -40.0, "the note sounded at {late}");
    }

    #[test]
    fn a_render_starts_on_its_first_sample() {
        // The limiter's lookahead is trimmed, so the loop's A4 on beat 1
        // sounds within the first 1 ms instead of after it.
        let render = render(&song(), KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let lookahead = CHANNELS * render.sample_rate as usize / 1000;
        let mut loudest: f32 = 0.0;
        for sample in &render.samples[..lookahead] {
            loudest = loudest.max(sample.abs());
        }
        assert!(loudest > 0.0);
    }

    #[test]
    fn the_chords_render_for_as_long_as_they_were_held_then_ring_out() {
        let answer = answer("chords", false, None);
        assert_eq!(answer["seconds"], json!(1.5));
        assert_eq!(answer["beats"].as_array().unwrap().len(), 3);
        assert!(answer["silences"].as_array().unwrap().is_empty());

        // A new song's notes fade out over 300 ms once let go.
        let rings_on = answer["rings_on_ms"].as_u64().unwrap();
        assert!(rings_on >= 250 && rings_on <= 400, "rang on {rings_on} ms");
        assert_eq!(answer["still_ringing"], json!(false));
        let frames = answer["frames"].as_u64().unwrap();
        assert!(frames > 72_000);
    }

    #[test]
    fn a_phrase_renders_on_the_copy_of_the_keys() {
        let keys = KeyMap::with_test_layout();
        let arguments = json!({"presses": [{"note": "C4", "start": 1, "hold": 1}]});
        let phrase = phrases::phrase_of(&arguments, &keys, 120).unwrap();
        let answer = answer("phrase", false, Some(&phrase));

        assert_eq!(answer["seconds"], json!(1.0));
        let beats = answer["beats"].as_array().unwrap();
        assert_eq!(loudness(&beats[0]), None);
        assert!(loudness(&beats[1]).unwrap() > -30.0);
        let rings_on = answer["rings_on_ms"].as_u64().unwrap();
        assert!(rings_on >= 250 && rings_on <= 400, "rang on {rings_on} ms");
    }

    #[test]
    fn a_render_s_copy_of_the_keys_holds_the_pedal_too() {
        let mut keys = KeyMap::new();
        let mut engine = Engine::new().unwrap();
        press(&mut keys, &mut engine, "Space");
        engine.note_on(69, 100);
        engine.render(4_800);
        engine.note_off(69);
        engine.render(48_000);
        assert!(engine.render(4_800).iter().any(|sample| *sample != 0.0), "the pedal let the note go");
        release(&mut keys, &mut engine, "Space");
        engine.render(48_000);
        assert!(engine.render(4_800).iter().all(|sample| *sample == 0.0), "the pedal stayed down");
    }

    #[test]
    fn a_phrase_can_play_over_the_loop() {
        let keys = KeyMap::with_test_layout();
        let arguments = json!({"presses": [{"note": "C4", "start": 1, "hold": 1}]});
        let phrase = phrases::phrase_of(&arguments, &keys, 120).unwrap();
        let answer = answer("phrase", true, Some(&phrase));

        let beats = answer["beats"].as_array().unwrap();
        assert!(loudness(&beats[0]).unwrap() > -30.0);
    }

    #[test]
    fn nothing_to_render_is_refused() {
        let mut empty = song();
        empty.looped = None;
        empty.chords.clear();
        let loop_refused = render(&empty, KeyMap::with_test_layout(), "loop", false, None);
        assert_eq!(loop_refused.err(), Some(String::from("the song has no loop yet")));
        let chords_refused = render(&empty, KeyMap::with_test_layout(), "chords", false, None);
        assert_eq!(chords_refused.err(), Some(String::from("the song has no chords yet")));
    }

    #[test]
    fn chords_longer_than_a_minute_are_cut() {
        let mut long = song();
        long.chords[0].held_ms = 61_000;
        long.looped = None;
        let render = render(&long, KeyMap::with_test_layout(), "chords", false, None).unwrap();
        let answer = answer_of(&render, 120, START_LIMITER.ceiling_db, None);
        assert_eq!(answer["seconds"], json!(60.0));
        assert_eq!(answer["cut"], json!("it lasts 61.5 s, so only the first 60 s were rendered"));
    }

    #[test]
    fn the_loop_renders_each_track_s_layers_at_its_volume() {
        let mut two_tracks = song();
        two_tracks.tracks.push(SongTrack::new(&SoundProfile::new()));
        two_tracks.looped.as_mut().unwrap().layers[0].track = 1;

        let at_full = render(&two_tracks, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let loud = answer_of(&at_full, 120, START_LIMITER.ceiling_db, None);
        assert!(loudness(&loud["beats"][0]).unwrap() > -30.0);

        two_tracks.tracks[1].volume = 0;
        let at_zero = render(&two_tracks, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let silent = answer_of(&at_zero, 120, START_LIMITER.ceiling_db, None);
        assert_eq!(loudness(&silent["beats"][0]), None);
    }

    #[test]
    fn the_song_s_mix_is_heard_and_measured_in_lufs_and_true_peak() {
        let plain = answer("loop", false, None);
        let plain_lufs = plain["lufs"].as_f64().unwrap();
        let true_peak = plain["true_peak_db"].as_f64().unwrap();
        let sample_peak = plain["whole"]["peak_db"].as_f64().unwrap();
        assert!(true_peak >= sample_peak - 0.1, "{true_peak} under {sample_peak}");

        // The master's EQ turns everything down by 12 dB.
        let mut quieter = song();
        let mut eq = Slot::new(EffectKind::Eq, Place::Master);
        let output = eq.values.len() - 1;
        eq.values[output] = -12.0;
        quieter.mix.master[0] = Some(eq);
        let rendered = render(&quieter, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let answer = answer_of(&rendered, 120, quieter.mix.limiter.ceiling_db, None);
        let lufs = answer["lufs"].as_f64().unwrap();
        assert!((plain_lufs - lufs - 12.0).abs() < 0.3, "{plain_lufs} then {lufs}");
    }

    #[test]
    fn a_send_to_a_bus_adds_the_track_again_through_it() {
        let mut sending = song();
        sending.mix.buses.push(Bus::new(None));
        let rendered = render(&sending, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let alone = answer_of(&rendered, 120, START_LIMITER.ceiling_db, None)["lufs"].as_f64().unwrap();
        sending.mix.tracks[0].sends[0] = 100;
        let rendered = render(&sending, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let doubled = answer_of(&rendered, 120, START_LIMITER.ceiling_db, None)["lufs"].as_f64().unwrap();
        // The same sound twice is 6 dB louder.
        assert!((doubled - alone - 6.0).abs() < 0.5, "{alone} then {doubled}");
    }

    #[test]
    fn the_limiter_is_reached_at_the_song_s_own_ceiling() {
        let mut held_down = song();
        held_down.mix.limiter.boost_db = 24.0;
        held_down.mix.limiter.ceiling_db = -6.0;
        let rendered = render(&held_down, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let answer = answer_of(&rendered, 120, held_down.mix.limiter.ceiling_db, None);
        assert_eq!(answer["whole"]["limiter_reached"], true);
        assert_eq!(answer["beats"][0]["limiter_reached"], true);
    }

    #[test]
    fn silence_has_no_lufs_or_true_peak() {
        let mut silent = song();
        silent.tracks[0].volume = 0;
        let rendered = render(&silent, KeyMap::with_test_layout(), "loop", false, None).unwrap();
        let answer = answer_of(&rendered, 120, START_LIMITER.ceiling_db, None);
        assert_eq!(answer["lufs"], Value::Null);
        assert_eq!(answer["true_peak_db"], Value::Null);
    }
}

// Export precisely one common cycle, ready to repeat without an added tail.
pub(crate) fn export_loop(song: &Song, path: &std::path::Path) -> Result<(), String> {
    let rendered = render(song, KeyMap::new(), "loop", false, None)?;
    if rendered.cut_from_ms.is_some() {
        return Err(String::from("export loops of at most 60 seconds"));
    }
    write_wav(path, &rendered.samples[..rendered.played_frames * CHANNELS], rendered.sample_rate)
}
