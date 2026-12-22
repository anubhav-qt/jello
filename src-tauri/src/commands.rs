// Named commands the UI can call (docs/adr/0003-every-action-is-a-command.md).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::arrange;
use crate::sections::{self, SectionEdit, SectionsView};
use crate::compose::{ComposeView, Composer};
use crate::engine::{
    Amp, BEATS_PER_BAR, Engine, Filter, FilterEnvelope, FilterType, GLIDE_KEY_NOTE, Kind, LoopLayer, LoopNote,
    FluteSound, LooperState, LooperStatus, LoudnessEnvelope, OSCILLATOR_COUNT, Oscillator, StringSound, TRACK_COUNT, Unison,
    PEDAL_KEY_NOTE, VIBRATO_KEY_NOTE, drum_note,
};
use crate::drums::{DRUM_PAD_COUNT, DrumPad, PAD_NAMES};
use crate::harmony::{Key, Mode};
use crate::instruments::{self, Status};
use crate::kit_file;
use crate::flute::FluteMove;
use crate::key_map::{KeyAction, KeyMap, LAPTOP_VELOCITY, LayoutForUi, Pluck, StringChanges, layer_number_of};
use crate::key_stats::KeyStats;
use crate::modulation::{
    CONNECTION_COUNT, Connection, LFO_COUNT, LFO_MOST_STEPS, Lfo, LfoShape, LfoSpeed, Source, Target,
    VibratoKeyTimes,
};
use crate::presets;
use crate::song_session::OpenSong;
use crate::sound_profile::SoundProfile;
use crate::tracks::Track;
use crate::sound_picks::{InstrumentGroup, instrument_groups};
use crate::starters::{Starters, starter_views};
use crate::wav::write_wav;

// The test file holds middle C at velocity 100 for 2 seconds, then lets go.
// It keeps going for 400 ms after that: the 300 ms fade-out plus a little
// silence, so it ends cleanly.

// What the screen shows about the sound: the oscillators new notes play, the
// song's tempo in beats per minute, what the looper is doing, the loudness
// envelope, where the filter is, unison's copies, the tuning, the LFOs, the
// routing list, the vibrato key's times and how long a glide takes.
// Everything but the looper comes from the song: its tempo and its sound
// profile.
#[derive(Serialize)]
pub struct SoundView {
    // All 3 oscillators, in order (docs/adr/0035-oscillators-with-kinds.md).
    oscillators: Vec<OscillatorView>,
    tempo: u32,
    looper: LooperView,
    loudness: LoudnessView,
    filter: FilterView,
    unison: UnisonView,
    amp: Amp,
    // A4's pitch in Hz, which every other note is tuned from.
    tuning_hz: f32,
    // All 8 LFOs and all 64 connections, in order, and the vibrato key's
    // times (docs/adr/0031-lfos-and-a-routing-list.md).
    lfos: Vec<LfoView>,
    connections: Vec<ConnectionView>,
    vibrato_key: VibratoKeyView,
    // How long each melody note played with the glide key held takes to
    // slide in, in ms (docs/adr/0036-glide.md).
    glide_ms: u32,
    // The preset the song sounds exactly like, whose tile is lit, or None
    // (null for the UI) (docs/adr/0037-presets.md).
    preset: Option<String>,
    // The picked track's drum kit and pads (docs/design.md#sampler).
    drums: DrumsView,
    // The song's tracks, in order, and the picked one, counted from 1
    // (docs/design.md#tracks-and-sections). The Sound panel shows the
    // picked one's sound, and the lane its layers.
    tracks: Vec<TrackView>,
    picked_track: usize,
    // Whether the song's sections play, and while they do, the notes the
    // picked track sounds now, as presses: the notes that started together,
    // lowest first. The keyboard lights their keys.
    sections_playing: bool,
    song_presses: Vec<Vec<u8>>,
}

// A track, as its tile in the track row shows it.
#[derive(Serialize)]
pub struct TrackView {
    name: String,
    // True for a drums track, with its kit, if one is picked.
    drums: bool,
    kit: Option<String>,
    // In percent, from 0 to 100.
    volume: u32,
}

fn track_views_of(composer: &Composer) -> Vec<TrackView> {
    let mut views = Vec::new();
    for (number, track) in composer.tracks().list().iter().enumerate() {
        let mut kit = None;
        if track.is_drums() {
            kit = track.drums().kit.clone();
        }
        views.push(TrackView {
            name: track.name(number + 1),
            drums: track.is_drums(),
            kit,
            volume: track.volume(),
        });
    }
    views
}

// Where an instrument is, as the screen shows it: "none" when none is
// picked, "ready", "loading", or "failed" with why.
#[derive(Serialize)]
pub struct InstrumentView {
    name: Option<String>,
    state: &'static str,
    problem: Option<String>,
}

pub(crate) fn instrument_view_of(name: Option<&str>, playing: bool) -> InstrumentView {
    let mut view = InstrumentView {
        name: name.map(String::from),
        state: "none",
        problem: None,
    };
    let Some(name) = name else {
        return view;
    };
    if playing {
        view.state = "ready";
        return view;
    }
    match instruments::status(name) {
        Status::Failed(why) => {
            view.state = "failed";
            view.problem = Some(why);
        }
        _ => {
            view.state = "loading";
        }
    }
    view
}

// The drums as the screen shows them: the kit's instrument and every pad,
// in pad order, by name.
#[derive(Serialize)]
pub struct DrumsView {
    kit: InstrumentView,
    pads: Vec<PadView>,
}

#[derive(Serialize)]
pub struct PadView {
    name: &'static str,
    // What the kit calls it (src/kit_file.rs): "gong" on the china pad.
    label: String,
    // In percent.
    level: u32,
    half_steps: i32,
    // In percent, from -100 (left) to 100 (right).
    pan: i32,
    // From 0 (none) to DRUM_MOST_GROUP.
    group: u32,
    // How hard it is hit, from 1 to 127.
    touch: u32,
}

fn drums_view_of(engine: &Engine, composer: &Composer) -> DrumsView {
    let (kit, playing) = engine.drum_kit();
    let kit_file = kit_file::of_kit(composer.drums().kit.as_deref());
    let mut pads = Vec::new();
    for (pad, settings) in composer.drums().pads.iter().enumerate() {
        pads.push(PadView {
            name: PAD_NAMES[pad],
            label: kit_file.labels[pad].clone(),
            level: settings.level,
            half_steps: settings.half_steps,
            pan: settings.pan,
            group: settings.group,
            touch: settings.touch,
        });
    }
    DrumsView {
        kit: instrument_view_of(kit, playing),
        pads,
    }
}

// One oscillator, as the screen shows it. Its kind is named: "sine",
// "triangle", "square", "saw", "noise" or "sample".
#[derive(Serialize)]
pub struct OscillatorView {
    kind: &'static str,
    // The instrument it plays as a sample.
    instrument: InstrumentView,
    // In percent.
    level: u32,
    octaves: i32,
    half_steps: i32,
    cents: i32,
    // How much of each cycle a square spends up, in percent
    // (docs/design.md#pulse-width).
    width: u32,
    // How hard a sample's keys are struck, from 1 to 127.
    touch: u32,
    // How a string kind sounds.
    string: StringSound,
    // How a flute kind sounds.
    flute: FluteSound,
}

fn oscillator_view_of(oscillator: &Oscillator, instrument: InstrumentView) -> OscillatorView {
    OscillatorView {
        kind: oscillator.kind.name(),
        instrument,
        level: oscillator.level,
        octaves: oscillator.octaves,
        half_steps: oscillator.half_steps,
        cents: oscillator.cents,
        width: oscillator.width,
        touch: oscillator.touch,
        string: oscillator.string,
        flute: oscillator.flute,
    }
}

// One LFO, as the screen shows it and sends it back to `set_lfo`. Its shape
// and speed are named: "sine", "saw up", "hz", "presses" and so on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LfoView {
    shape: String,
    // For the steps shape: how many steps play, and every step's height in
    // percent, from -100 to 100. It always lists LFO_MOST_STEPS of them.
    step_count: u32,
    steps: Vec<f32>,
    per_note: bool,
    speed: String,
    hz: f64,
    beats: f64,
    presses: u32,
    // In percent.
    start: u32,
    spread: u32,
    delay_ms: u32,
    fade_ms: u32,
    delay_beats: f64,
    fade_beats: f64,
    // In percent.
    smooth: u32,
    once: bool,
}

fn lfo_view_of(lfo: &Lfo) -> LfoView {
    LfoView {
        shape: String::from(lfo.shape.name()),
        step_count: lfo.step_count,
        steps: lfo.steps.to_vec(),
        per_note: lfo.per_note,
        speed: String::from(lfo.speed.name()),
        hz: lfo.hz,
        beats: lfo.beats,
        presses: lfo.presses,
        start: lfo.start,
        spread: lfo.spread,
        delay_ms: lfo.delay_ms,
        fade_ms: lfo.fade_ms,
        delay_beats: lfo.delay_beats,
        fade_beats: lfo.fade_beats,
        smooth: lfo.smooth,
        once: lfo.once,
    }
}

// The LFO `view` describes. Steps past LFO_MOST_STEPS are left out, and
// missing ones are 0. Fails on a shape or speed with no such name.
fn lfo_of_view(view: &LfoView) -> Result<Lfo, String> {
    let shape = match LfoShape::from_name(&view.shape) {
        Some(shape) => shape,
        None => return Err(format!("there is no LFO shape called {}", view.shape)),
    };
    let speed = match LfoSpeed::from_name(&view.speed) {
        Some(speed) => speed,
        None => return Err(format!("there is no LFO speed called {}", view.speed)),
    };
    let mut steps = [0.0; LFO_MOST_STEPS];
    for (step, height) in steps.iter_mut().zip(&view.steps) {
        *step = *height;
    }
    let lfo = Lfo {
        shape,
        step_count: view.step_count,
        steps,
        per_note: view.per_note,
        speed,
        hz: view.hz,
        beats: view.beats,
        presses: view.presses,
        start: view.start,
        spread: view.spread,
        delay_ms: view.delay_ms,
        fade_ms: view.fade_ms,
        delay_beats: view.delay_beats,
        fade_beats: view.fade_beats,
        smooth: view.smooth,
        once: view.once,
    };
    Ok(lfo)
}

// One connection of the routing list, as the screen shows it and sends it
// back to `set_connection`. Its sources and target are named, like "lfo 1",
// "vibrato key" or "cutoff", and an unused one's source is "none". Its
// amount is in the target's own unit, named in `unit`, which the screen need
// not send back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectionView {
    source: String,
    target: String,
    amount: f32,
    one_way: bool,
    snap: bool,
    scaled_by: String,
    #[serde(default)]
    unit: String,
}

fn connection_view_of(connection: &Connection) -> ConnectionView {
    ConnectionView {
        source: connection.source.name(),
        target: connection.target.name(),
        amount: connection.amount,
        one_way: connection.one_way,
        snap: connection.snap,
        scaled_by: connection.scaled_by.name(),
        unit: String::from(connection.target.unit().name()),
    }
}

// The connection `view` describes. Fails on a source or target with no such
// name.
fn connection_of_view(view: &ConnectionView) -> Result<Connection, String> {
    let source = source_named(&view.source)?;
    let scaled_by = source_named(&view.scaled_by)?;
    let target = match Target::from_name(&view.target) {
        Some(target) => target,
        None => return Err(format!("there is no target called {}", view.target)),
    };
    let connection = Connection {
        source,
        target,
        amount: view.amount,
        one_way: view.one_way,
        snap: view.snap,
        scaled_by,
    };
    Ok(connection)
}

fn source_named(name: &str) -> Result<Source, String> {
    match Source::from_name(name) {
        Some(source) => Ok(source),
        None => Err(format!("there is no source called {name}")),
    }
}

// How long the vibrato key takes to rise when held and fall when let go.
#[derive(Serialize)]
pub struct VibratoKeyView {
    rise_ms: u32,
    fall_ms: u32,
}

// The loudness envelope new notes start with.
#[derive(Serialize)]
pub struct LoudnessView {
    attack_ms: u32,
    decay_ms: u32,
    // In percent of the peak.
    sustain: u32,
    release_ms: u32,
}

fn loudness_view_of(sound_profile: &SoundProfile) -> LoudnessView {
    let envelope = sound_profile.loudness_envelope();
    LoudnessView {
        attack_ms: envelope.attack_ms,
        decay_ms: envelope.decay_ms,
        sustain: envelope.sustain,
        release_ms: envelope.release_ms,
    }
}

// The copies new notes are played by (docs/adr/0029-unison.md).
#[derive(Serialize)]
pub struct UnisonView {
    // From 1, which is off, to 7.
    copies: u32,
    // How far the highest copy is tuned above the note, in cents.
    detune_cents: u32,
    // How far apart they sit between the speakers, in percent.
    spread: u32,
}

fn unison_view_of(sound_profile: &SoundProfile) -> UnisonView {
    let unison = sound_profile.unison();
    UnisonView {
        copies: unison.copies,
        detune_cents: unison.detune_cents,
        spread: unison.spread,
    }
}

// Where the filter and its envelope are
// (docs/adr/0028-a-low-pass-filter.md, docs/design.md#filter-types).
#[derive(Serialize)]
pub struct FilterView {
    // "low-pass", "high-pass", "band-pass" or "notch".
    filter_type: &'static str,
    // Middle C's cutoff, in Hz. A low-pass at 20000, or a high-pass at 20,
    // is open: off.
    cutoff_hz: f32,
    // In percent.
    resonance: u32,
    // How far the filter envelope opens the cutoff, in octaves.
    amount: f32,
    attack_ms: u32,
    decay_ms: u32,
    // In percent of the amount.
    sustain: u32,
    release_ms: u32,
    // How much each new note's cutoff follows middle C's, in percent.
    key_tracking: u32,
}

fn filter_view_of(sound_profile: &SoundProfile) -> FilterView {
    let filter = sound_profile.filter();
    let envelope = sound_profile.filter_envelope();
    FilterView {
        filter_type: filter.filter_type.name(),
        cutoff_hz: filter.cutoff_hz,
        resonance: filter.resonance,
        amount: envelope.amount,
        attack_ms: envelope.attack_ms,
        decay_ms: envelope.decay_ms,
        sustain: envelope.sustain,
        release_ms: envelope.release_ms,
        key_tracking: sound_profile.key_tracking(),
    }
}

// What the looper is doing.
#[derive(Serialize)]
pub struct LooperView {
    // "idle", "counting in", "recording", "looping", "layering": playing
    // the loop and recording a layer over it, or "paused".
    state: &'static str,
    // While counting in, the beat (1 to 4). While recording, the bar being
    // recorded, from 1. While looping, layering or paused, how many bars
    // the loop lasts.
    number: u32,
    // True from the first press until the loop is cleared. The UI asks
    // again and again while it is, since the state changes on the beat.
    busy: bool,
    // How many beats into the count-in, the recording or the repeat playing
    // now, as of the engine's last chunk of sound. Each starts on beat 1 of
    // a bar. While looping or layering, it stays inside the loop. 0 when
    // idle.
    beats_in: f64,
    // The loop's layers while recording, looping or layering, oldest first,
    // for the lane under the keyboard: a box each
    // (docs/adr/0026-layers.md). Empty otherwise.
    layers: Vec<LayerView>,
    // While Esc waits for a layer's number, the layer it removes if none
    // comes: the newest, counted from 1. None (null for the UI) otherwise.
    removing: Option<u32>,
    // A message about the looper for the top bar, like "8 layers is the
    // most, Esc removes one". It comes in one answer only; None (null)
    // otherwise.
    message: Option<String>,
}

// One layer of the loop.
#[derive(Debug, PartialEq, Serialize)]
pub struct LayerView {
    bars: u32,
    // Its notes. While it is recorded, as played, in the order they
    // started. Once it plays, where each time around plays them, in the
    // order they start.
    notes: Vec<LoopNoteView>,
    // How loud it plays, in percent, from 0 to 100.
    volume: u32,
    // False while it is paused (docs/adr/0038-song-files.md).
    playing: bool,
    // True while it is being recorded.
    recording: bool,
}

// One note of the loop, in beats from the loop's start.
#[derive(Debug, PartialEq, Serialize)]
pub struct LoopNoteView {
    note: u8,
    start: f64,
    // None (null for the UI) while its key is still held.
    end: Option<f64>,
}

// What the screen shows about the sound at `now`, with the song in
// `composer`. Esc's half second may be up, so that comes first.
pub(crate) fn sound_view_of(engine: &mut Engine, composer: &Composer, now: Instant) -> SoundView {
    engine.finish_esc_wait(now);

    let sound_profile = composer.sound_profile();
    // The beat plays at the song's tempo. The loop's boxes are placed by the
    // beat's own, which is where the engine played the loop.
    let tempo = engine.tempo();
    let sample_rate = engine.sample_rate();
    let status = engine.looper_status();
    let busy = engine.is_looper_busy();
    let position = engine.looper_position();
    let mut layers = engine.loop_layers().to_vec();
    // The lane shows the picked track's layers.
    let picked = engine.track();
    layers.retain(|layer| layer.track == picked);
    // The vibrato and glide keys' presses are kept with a layer's notes, but
    // the lane leaves them out until its design says how to draw them.
    for layer in &mut layers {
        layer.notes.retain(|note| is_drawn_in_lane(note.note));
    }
    // Once a layer plays, the lane shows each note where the loop plays it.
    if has_loop(status.state) {
        for layer in &mut layers {
            if !layer.recording {
                layer.notes = engine.plan_loop(&layer.notes);
            }
        }
    }

    let mut looper = looper_view_of(status, busy, position, &layers, tempo, sample_rate);
    looper.removing = engine.esc_removes(now);
    looper.message = engine.take_looper_message();

    let mut oscillators = Vec::new();
    for (index, oscillator) in sound_profile.oscillators().iter().enumerate() {
        let (name, playing) = engine.instrument(index);
        let instrument = instrument_view_of(name, playing);
        oscillators.push(oscillator_view_of(oscillator, instrument));
    }
    let mut lfos = Vec::new();
    for lfo in sound_profile.lfos() {
        lfos.push(lfo_view_of(lfo));
    }
    let mut connections = Vec::new();
    for connection in sound_profile.connections() {
        connections.push(connection_view_of(connection));
    }
    let key_times = sound_profile.vibrato_key_times();

    SoundView {
        oscillators,
        tempo: composer.tempo(),
        looper,
        loudness: loudness_view_of(sound_profile),
        filter: filter_view_of(sound_profile),
        unison: unison_view_of(sound_profile),
        amp: sound_profile.amp(),
        tuning_hz: sound_profile.tuning_hz(),
        lfos,
        connections,
        vibrato_key: VibratoKeyView {
            rise_ms: key_times.rise_ms,
            fall_ms: key_times.fall_ms,
        },
        glide_ms: sound_profile.glide_time(),
        preset: composer.lit_preset().map(String::from),
        drums: drums_view_of(engine, composer),
        tracks: track_views_of(composer),
        picked_track: composer.tracks().picked() + 1,
        sections_playing: composer.arranging().is_some(),
        song_presses: arrange::picked_presses_now(composer, engine),
    }
}

// Whether the lane draws a loop note of pitch `note`: every real note, but
// not the presses of the vibrato key, the glide key or the pedal.
fn is_drawn_in_lane(note: u8) -> bool {
    if note == VIBRATO_KEY_NOTE {
        return false;
    }
    if note == GLIDE_KEY_NOTE {
        return false;
    }
    if note == PEDAL_KEY_NOTE {
        return false;
    }
    true
}

// True while the loop plays: looping, or recording a layer over it.
fn is_loop_playing(state: LooperState) -> bool {
    match state {
        LooperState::Looping => true,
        LooperState::Layering => true,
        _ => false,
    }
}

// True while there is a loop, playing or paused.
fn has_loop(state: LooperState) -> bool {
    if is_loop_playing(state) {
        return true;
    }
    state == LooperState::Paused
}

// What the screen shows about the looper. `position` is how many samples
// into the count-in, the recording or the repeat playing now it is. Esc and
// messages are left for the caller to fill in.
fn looper_view_of(
    status: LooperStatus,
    busy: bool,
    position: u64,
    layers: &[LoopLayer],
    tempo: u32,
    sample_rate: u32,
) -> LooperView {
    let mut beats_in = beats_of(position, tempo, sample_rate);

    // Rust reads the state and the place one after the other, so right as
    // the loop closes it can see "looping" with the recording's place, past
    // the loop's end. The loop closes on a bar line, so wrapping the place
    // into the loop finds the same spot in the bar.
    if is_loop_playing(status.state) {
        let loop_beats = f64::from(status.number * BEATS_PER_BAR);
        if loop_beats > 0.0 {
            beats_in %= loop_beats;
        }
    }

    // Before recording starts there is nothing to show yet.
    let shows_layers = match status.state {
        LooperState::Recording => true,
        LooperState::Looping => true,
        LooperState::Layering => true,
        LooperState::Paused => true,
        _ => false,
    };
    let mut layer_views = Vec::new();
    if shows_layers {
        for layer in layers {
            let view = LayerView {
                bars: layer.bars,
                notes: note_views_of(&layer.notes, tempo, sample_rate),
                volume: layer.volume,
                playing: layer.playing,
                recording: layer.recording,
            };
            layer_views.push(view);
        }
    }

    LooperView {
        state: status.state.name(),
        number: status.number,
        busy,
        beats_in,
        layers: layer_views,
        removing: None,
        message: None,
    }
}

// `notes`, in beats at `tempo`.
fn note_views_of(notes: &[LoopNote], tempo: u32, sample_rate: u32) -> Vec<LoopNoteView> {
    let mut views = Vec::new();
    for played in notes {
        let mut end = None;
        if let Some(end_sample) = played.end {
            end = Some(beats_of(end_sample, tempo, sample_rate));
        }
        views.push(LoopNoteView {
            note: played.note,
            start: beats_of(played.start, tempo, sample_rate),
            end,
        });
    }
    views
}

// How many beats `samples` samples last at `tempo` beats per minute.
fn beats_of(samples: u64, tempo: u32, sample_rate: u32) -> f64 {
    let samples_per_beat = f64::from(sample_rate) * 60.0 / f64::from(tempo);
    samples as f64 / samples_per_beat
}

// Plays `note` at `velocity` until `release_note` lets go of it. The first
// note opens the speakers, so it may start a little late.
#[tauri::command]
pub fn play_note(engine: State<'_, Mutex<Engine>>, note: u8, velocity: u8) -> Result<(), String> {
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    engine.note_on(note, velocity);
    Ok(())
}

// Lets go of `note`, so it fades out.
#[tauri::command]
pub fn release_note(engine: State<'_, Mutex<Engine>>, note: u8) {
    let mut engine = engine.lock().unwrap();
    // Before the speakers open, no note can be playing and nothing empties the
    // engine's mailbox. Sending anyway would let messages pile up there until
    // it is full, and then the first real note would be dropped.
    if engine.is_audio_running() {
        engine.note_off(note);
    }
}

// Lets go of every note and forgets every held key, for when the window loses
// focus and a held key's release would never arrive.
#[tauri::command]
pub fn release_all_notes(
    engine: State<'_, Mutex<Engine>>,
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
) {
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();

    all_keys_up(&mut key_map, &mut composer, now);

    // Same reason as in `release_note`.
    if engine.is_audio_running() {
        engine.all_notes_off();
    }
}

// Moves the first oscillator of the song's notes played from now on to the
// next kind (sine, triangle, square, saw, noise, then sine again), and
// returns what the screen shows about the sound. Notes already playing keep
// theirs. Like `play_note`, it opens the speakers first: before they open,
// nothing empties the engine's mailbox, so switches would pile up there.
//
// The commands that answer with the sound lock Compose before the engine,
// since the song holds its tempo and sound profile.
#[tauri::command]
pub fn switch_kind(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().switch_first_kind(&mut engine);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets the song's oscillator `index`, from 0 to 2
// (docs/adr/0035-oscillators-with-kinds.md), for notes played from now on:
// its kind, "sine", "triangle", "square", "saw" or "noise", its level in
// percent, how far it is tuned from the note in octaves, half steps and
// cents, and how much of each cycle a square spends up, in percent
// (docs/design.md#pulse-width). Values outside their ranges are brought
// within them. The sound
// panel's Oscillators page sends it, naming the arguments in camelCase, like
// `halfSteps`. Returns what the screen shows about the sound. Fails on an
// index past the oscillators or a kind with no such name. Like
// `switch_kind`, it opens the speakers first.
#[tauri::command]
pub fn set_oscillator(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    index: usize,
    kind: String,
    level: u32,
    octaves: i32,
    half_steps: i32,
    cents: i32,
    width: u32,
    touch: u32,
    string: StringSound,
    flute: FluteSound,
) -> Result<SoundView, String> {
    let now = Instant::now();
    if index >= OSCILLATOR_COUNT {
        return Err(format!("there is no oscillator {}", index + 1));
    }
    let oscillator = Oscillator {
        kind: kind_named(&kind)?,
        level,
        octaves,
        half_steps,
        cents,
        width,
        touch,
        string,
        flute,
    };

    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_oscillator(&mut engine, index, oscillator);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Makes the song's oscillator `index`, from 0 to 2, play instrument
// `name` from the Instruments folder when its kind is the sample, or
// nothing for None (docs/design.md#sampler). The Notes page's instrument
// picker sends it. An instrument not read yet loads in the background and
// plays once it is ready. Returns what the screen shows about the sound.
#[tauri::command]
pub fn set_instrument(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    index: usize,
    name: Option<String>,
) -> Result<SoundView, String> {
    let now = Instant::now();
    if index >= OSCILLATOR_COUNT {
        return Err(format!("there is no oscillator {}", index + 1));
    }
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_instrument(&mut engine, index, name.as_deref());
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Makes the picked drums track's kit instrument `name`, or nothing for
// None. The Drums page sends it, and fails on an instrument track. Returns
// what the screen shows about the sound.
#[tauri::command]
pub fn set_drum_kit(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    name: Option<String>,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.set_drum_kit(&mut engine, name.as_deref())?;
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Adds a drums track playing kit `kit`, in the kit's choke groups, and
// picks it: each drum family gets its own track, a Tab apart in drum mode
// (docs/design.md#drum-families). The Drums page's New track sends it.
// Fails with 9 tracks already, or for a kit the Instruments folder hasn't.
#[tauri::command]
pub fn add_drums_track(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    kit: String,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    add_drums_track_on(&mut composer, &mut engine, &kit)?;
    follow_picked_track(&mut key_map, &composer);
    Ok(sound_view_of(&mut engine, &composer, now))
}

pub(crate) fn add_drums_track_on(composer: &mut Composer, engine: &mut Engine, kit: &str) -> Result<usize, String> {
    if !instruments::list().iter().any(|name| name == kit) {
        return Err(format!("there is no instrument called {kit}"));
    }
    let groups = kit_file::of_kit(Some(kit)).groups;
    let Some(made) = composer.tracks_mut().add(engine, Track::new_drums_playing(kit, &groups)) else {
        return Err(format!("{TRACK_COUNT} tracks is the most, so none can be made for {kit}"));
    };
    composer.tracks_mut().pick(engine, made);
    Ok(made + 1)
}

// Sets how the song's pad `pad`, from 0, sounds from the next hit on: its
// level and pan in percent, its tuning in half steps and its choke group.
// Values outside their ranges are brought within them. The Drums page
// sends it, naming the arguments in camelCase, like `halfSteps`. Fails on
// a pad past the last.
#[tauri::command]
pub fn set_drum_pad(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    pad: usize,
    level: u32,
    half_steps: i32,
    pan: i32,
    group: u32,
    touch: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    if pad >= DRUM_PAD_COUNT {
        return Err(format!("there is no pad {}", pad + 1));
    }
    let settings = DrumPad {
        level,
        half_steps,
        pan,
        group,
        touch,
    };
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    composer.set_drum_pad(&mut engine, pad, settings);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// What the instrument pickers show, by feel: the instruments in the
// Instruments folder and the starters Jello can fetch, for the Drums page
// (`drums`) or for an oscillator.
#[tauri::command]
pub fn list_instruments(starters: State<'_, Mutex<Starters>>, drums: bool) -> Vec<InstrumentGroup> {
    // Opening a picker reads each kit's labels again, so a kit.toml the
    // player changed shows.
    kit_file::forget_all();
    let folder = instruments::folder();
    let views = starter_views(folder.as_deref(), &starters.lock().unwrap());
    instrument_groups(&instruments::list(), &views, drums)
}

// Opens the Instruments folder in Finder or Explorer, making it first, so
// the player can drop instruments in.
#[tauri::command]
pub fn open_instruments_folder() -> Result<(), String> {
    let Some(folder) = instruments::folder() else {
        return Err(String::from("the Instruments folder can't be found"));
    };
    fs::create_dir_all(&folder).map_err(|error| format!("the Instruments folder couldn't be made: {error}"))?;
    open_in_file_browser(&folder)
}

// Shows `folder` in Finder on macOS or Explorer on Windows.
fn open_in_file_browser(folder: &Path) -> Result<(), String> {
    let mut program = "open";
    if cfg!(target_os = "windows") {
        program = "explorer";
    }
    let opened = std::process::Command::new(program).arg(folder).spawn();
    match opened {
        Ok(_) => Ok(()),
        Err(error) => Err(format!("the folder couldn't be opened: {error}")),
    }
}

fn kind_named(name: &str) -> Result<Kind, String> {
    match Kind::from_name(name) {
        Some(kind) => Ok(kind),
        None => Err(format!("there is no kind called {name}")),
    }
}

// Sets layer `layer`'s volume, counted from 1, to `volume` percent, from 0
// to 100 (docs/adr/0026-layers.md), and returns what the screen shows about
// the sound. The layer's notes already sounding change too. A layer's volume
// knob does this. Like `switch_kind`, it opens the speakers first.
#[tauri::command]
pub fn set_layer_volume(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    layer: u32,
    volume: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    engine.set_layer_volume(layer, volume)?;
    Ok(sound_view_of(&mut engine, &composer, now))
}

// The lane's play and pause for the whole loop
// (docs/adr/0038-song-files.md): pausing stops every layer's notes, and
// playing starts the loop again from beat 1. Each returns what the screen
// shows about the sound. Like `switch_kind`, they open the speakers first.
#[tauri::command]
pub fn pause_loop(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    engine.pause_loop();
    Ok(sound_view_of(&mut engine, &composer, now))
}

#[tauri::command]
pub fn play_loop(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    engine.play_loop();
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Pauses layer `layer`, counted from 1, or plays it again, and returns
// what the screen shows about the sound. The button under each layer's
// knob does this.
#[tauri::command]
pub fn set_layer_playing(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    layer: u32,
    playing: bool,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    engine.set_layer_playing(layer, playing)?;
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Moves the song's filter: its type to `filter_type`, "low-pass",
// "high-pass", "band-pass" or "notch" (docs/design.md#filter-types), middle
// C's cutoff to `cutoff_hz`, and the resonance to `resonance` percent
// (docs/adr/0028-a-low-pass-filter.md). Values outside their ranges are
// brought within them. Every note hears it, even those already sounding.
// Returns what the screen shows about the sound. The sound panel's Filter
// page sends it, naming the arguments in camelCase, like `cutoffHz`. Fails
// on a type with no such name. Like `switch_kind`, it opens the speakers
// first.
#[tauri::command]
pub fn set_filter(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    filter_type: String,
    cutoff_hz: f32,
    resonance: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let filter_type = filter_type_named(&filter_type)?;
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    let filter = Filter {
        filter_type,
        cutoff_hz,
        resonance,
    };
    composer.sound_profile_mut().set_filter(&mut engine, filter);
    Ok(sound_view_of(&mut engine, &composer, now))
}

fn filter_type_named(name: &str) -> Result<FilterType, String> {
    match FilterType::from_name(name) {
        Some(filter_type) => Ok(filter_type),
        None => Err(format!("there is no filter type called {name}")),
    }
}

// Sets the song's filter envelope for notes started from now on: how far it
// opens the cutoff, in octaves, its stages in ms, and its sustain in percent
// of the amount. Values outside their ranges are brought within them.
// Returns what the screen shows about the sound. Like `set_filter`, it opens
// the speakers first.
#[tauri::command]
pub fn set_filter_envelope(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    amount: f32,
    attack_ms: u32,
    decay_ms: u32,
    sustain: u32,
    release_ms: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    let envelope = FilterEnvelope {
        amount,
        attack_ms,
        decay_ms,
        sustain,
        release_ms,
    };
    composer.sound_profile_mut().set_filter_envelope(&mut engine, envelope);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets the song's unison for notes started from now on
// (docs/adr/0029-unison.md): how many copies play each note, how far apart
// they are tuned in cents, and how far apart they sit between the speakers
// in percent. Values outside their ranges are brought within them. Returns
// what the screen shows about the sound. The sound's dev panel in Compose
// sends it, as `detuneCents`. Like `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_unison(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    copies: u32,
    detune_cents: u32,
    spread: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    let unison = Unison {
        copies,
        detune_cents,
        spread,
    };
    composer.sound_profile_mut().set_unison(&mut engine, unison);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets the amp its notes play through (docs/design.md#guitar), at once. Values
// outside their ranges are brought within them. Returns what the screen shows
// about the sound.
#[tauri::command]
pub fn set_amp(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    amp: Amp,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_amp(&mut engine, amp);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets the song's loudness envelope for notes started from now on: how long
// its attack, decay and release take in ms, from 1 to 10000, and its
// sustain in percent of the peak. Values outside their ranges are brought
// within them. Returns what the screen shows about the sound. The sound's
// dev panel in Compose sends it, as `attackMs`, `decayMs` and `releaseMs`.
// Like `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_loudness_envelope(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    attack_ms: u32,
    decay_ms: u32,
    sustain: u32,
    release_ms: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    let envelope = LoudnessEnvelope {
        attack_ms,
        decay_ms,
        sustain,
        release_ms,
    };
    composer.sound_profile_mut().set_loudness_envelope(&mut engine, envelope);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets how much the cutoff of the song's notes started from now on follows
// middle C's, in percent: at 100 every note is equally bright, at 0 higher
// notes sound darker. Above 100 counts as 100. Returns what the screen shows
// about the sound. The sound's dev panel in Compose sends it, as
// `keyTracking`. Like `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_key_tracking(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    key_tracking: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_key_tracking(&mut engine, key_tracking);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Tunes the song's notes started from now on from A4 at `a4_hz`, from 415 to
// 466, brought within that range. Returns what the screen shows about the
// sound. The sound's dev panel in Compose sends it, as `a4Hz`. Like
// `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_tuning(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    a4_hz: f32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_tuning(&mut engine, a4_hz);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets the song's LFO `index`, from 0 to 7
// (docs/adr/0031-lfos-and-a-routing-list.md), as `lfo` describes it. Values
// outside their ranges are brought within them. Every note hears it from the
// next 32 samples on. Returns what the screen shows about the sound. Fails
// on an index past the LFOs, or a shape or speed with no such name. Like
// `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_lfo(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    index: usize,
    lfo: LfoView,
) -> Result<SoundView, String> {
    let now = Instant::now();
    if index >= LFO_COUNT {
        return Err(format!("there is no LFO {}", index + 1));
    }
    let lfo = lfo_of_view(&lfo)?;

    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_lfo(&mut engine, index, lfo);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets connection `index` of the song's routing list, from 0 to 63, as
// `connection` describes it. Its amount is brought within its target's
// range. Returns what the screen shows about the sound. Fails on an index
// past the connections, or a source or target with no such name. Like
// `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_connection(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    index: usize,
    connection: ConnectionView,
) -> Result<SoundView, String> {
    let now = Instant::now();
    if index >= CONNECTION_COUNT {
        return Err(format!("there is no connection {}", index + 1));
    }
    let connection = connection_of_view(&connection)?;

    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    let mut wanted = composer.sound_profile().sound();
    wanted.connections[index] = connection;
    composer.check_picked_routing(&wanted.connections)?;
    engine.start_audio()?;
    composer.apply_sound(&mut engine, &wanted)?;
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets how long the song's vibrato key takes to rise when held and fall
// when let go, in ms, each brought within 0 to 10000
// (docs/adr/0032-the-vibrato-key.md). Returns what the screen shows about
// the sound. The UI sends them as `riseMs` and `fallMs`. Like `set_filter`,
// it opens the speakers first.
#[tauri::command]
pub fn set_vibrato_key_times(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    rise_ms: u32,
    fall_ms: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    let times = VibratoKeyTimes { rise_ms, fall_ms };
    composer.sound_profile_mut().set_vibrato_key_times(&mut engine, times);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Sets how long the song's melody notes take to glide while the glide key is
// held, in ms, brought within 0 to 10000 (docs/adr/0036-glide.md), for notes
// started from now on. Returns what the screen shows about the sound. The UI
// sends it as `glideMs`. Like `set_filter`, it opens the speakers first.
#[tauri::command]
pub fn set_glide_time(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    glide_ms: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.sound_profile_mut().set_glide_time(&mut engine, glide_ms);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Saves the song's sound profile as preset `name`, replacing one already
// called that, with upper and lower case taken as the same.
#[tauri::command]
pub fn save_preset(
    app: AppHandle,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    name: String,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let sounds = sounds_folder(&app)?;
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    let sound = composer.sound_profile().sound();
    let saved_name = presets::save(&sounds, &name, &sound)?;
    composer.saved_as_preset(&saved_name);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Why `name` can't name a preset, for the hint beside the name field, or
// None (null for the UI) if it can.
#[tauri::command]
pub fn preset_name_problem(name: String) -> Option<String> {
    presets::name_problem(&name)
}

// Marks preset `name` as the starting sound every new song starts with, or
// with None (null from the UI), unmarks it.
#[tauri::command]
pub fn mark_starting_preset(app: AppHandle, name: Option<String>) -> Result<(), String> {
    let settings = settings_folder(&app)?;
    presets::mark_starting(&settings, name.as_deref())
}

// The setting that says whether the keyboard lights the keys the picked
// track's loop presses as it plays: "off" hides them, and anything else,
// or nothing, shows them.
pub const LOOP_KEYS: &str = "loop_keys";

// Whether the keys the loop presses show, by the settings in `settings`.
fn loop_keys_shown_in(settings: &Path) -> bool {
    let saved = presets::setting(settings, LOOP_KEYS);
    saved.as_deref() != Some("off")
}

// Keeps whether the keys the loop presses show in the settings in
// `settings`, and answers with it.
fn show_loop_keys_in(settings: &Path, shown: bool) -> Result<bool, String> {
    let mut word = "off";
    if shown {
        word = "on";
    }
    presets::set_setting(settings, LOOP_KEYS, Some(word))?;
    Ok(shown)
}

// Whether the keyboard lights the keys the picked track's loop presses.
#[tauri::command]
pub fn loop_keys_shown(app: AppHandle) -> Result<bool, String> {
    let settings = settings_folder(&app)?;
    Ok(loop_keys_shown_in(&settings))
}

// Shows or hides the keys the picked track's loop presses, from now on and
// after Jello starts again. The lane's Keys switch does this.
#[tauri::command]
pub fn show_loop_keys(app: AppHandle, shown: bool) -> Result<bool, String> {
    let settings = settings_folder(&app)?;
    show_loop_keys_in(&settings, shown)
}

// Copies the starting sound, kept in `sounds`, into the song in
// `composer`, on `engine` too. The app does this as it starts. With no
// preset marked, or one that is gone or can't be read, the song keeps a
// new song's sound.
pub fn load_starting_sound(sounds: &Path, settings: &Path, composer: &mut Composer, engine: &mut Engine) {
    let Some(name) = presets::starting_name(settings) else {
        return;
    };
    let Ok(sound) = presets::read(sounds, &name, &SoundProfile::new()) else {
        return;
    };
    let _ = composer.take_preset(engine, &name, &sound);
}

// Does what a laptop key does when pressed: plays its note or chord, holds
// the vibrato key or the glide key, switches the wave, runs the looper or changes the tempo.
// `key` is the key's place on the keyboard, like "KeyQ". Returns what the
// screen shows about the sound, so the UI can show it.
//
// Commands read the clock before anything else, so waiting for a lock never
// counts toward how long a chord was held. Then they lock what they need in
// this order: the key map, Compose, the engine. So two of them can never end
// up waiting on each other.
#[tauri::command]
pub fn press_key(
    engine: State<'_, Mutex<Engine>>,
    key_stats: State<'_, Mutex<KeyStats>>,
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    key: String,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    // Only the player's own presses teach the optimizer, never the agent's.
    teach_timing(&mut key_stats.lock().unwrap(), &key_map, &key, now);
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();

    // Like `switch_kind`, it opens the speakers first: before they open,
    // nothing empties the engine's mailbox.
    engine.start_audio()?;
    press_key_on(&mut key_map, &mut composer, &mut engine, &key, now);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// A key that plays notes counts toward the player's timing; others don't.
fn teach_timing(key_stats: &mut KeyStats, key_map: &KeyMap, key: &str, now: Instant) {
    if !key_map.notes_of(key).is_empty() {
        key_stats.heard(key, now);
    }
}

// What `key` going down at `now` does, for the player's keys and the
// agent's phrases alike. The speakers must be open already.
pub(crate) fn press_key_on(key_map: &mut KeyMap, composer: &mut Composer, engine: &mut Engine, key: &str, now: Instant) {
    // A key that picks a layer for Esc plays nothing.
    if picks_layer(engine, key, now) {
        return;
    }
    follow_picked_track(key_map, composer);
    let Some(action) = key_down(key_map, composer, key, now) else {
        return;
    };
    if action == KeyAction::JumpToDrums {
        jump_to_drums(composer, engine);
        follow_picked_track(key_map, composer);
        return;
    }
    if action == KeyAction::NextDrums {
        next_drums(composer, engine);
        follow_picked_track(key_map, composer);
        return;
    }
    take_key_action(engine, composer, action, now);
}

// Drum mode follows the picked track: on for a drums track, so its letters
// hit drums (docs/design.md#tracks-and-sections).
pub(crate) fn follow_picked_track(key_map: &mut KeyMap, composer: &Composer) {
    let on = composer.tracks().picked_track().is_drums();
    key_map.set_drum_mode(on);
    let guitar = !on && plays_a_string(composer);
    key_map.set_guitar_mode(guitar);
    key_map.set_flute_mode(!on && !guitar && plays_a_flute(composer));
    key_map.follow(composer.keys_now());
}

// Whether the picked track's sound plays a flute, which makes its keys a
// flute (docs/adr/0052-the-keyboard-flute.md).
pub(crate) fn plays_a_flute(composer: &Composer) -> bool {
    for oscillator in composer.sound_profile().oscillators() {
        if oscillator.kind == Kind::Flute && oscillator.level > 0 {
            return true;
        }
    }
    false
}

// Whether the picked track's sound plays a string, which makes its keys a
// guitar (docs/adr/0049-the-keyboard-guitar.md).
pub(crate) fn plays_a_string(composer: &Composer) -> bool {
    for oscillator in composer.sound_profile().oscillators() {
        if oscillator.kind == Kind::String && oscillator.level > 0 {
            return true;
        }
    }
    false
}

// Right Option's jump: to the drums track used last, made if there is
// none, and back. With 9 tracks and none for drums, the top bar says why
// nothing happened.
fn jump_to_drums(composer: &mut Composer, engine: &mut Engine) {
    if composer.tracks_mut().jump(engine) {
        return;
    }
    if !composer.tracks().picked_track().is_drums() {
        engine.show_message("9 tracks is the most, so none can be made for drums");
    }
}

// Tab's step in drum mode: to the song's next drums track, each its own
// drum family (docs/design.md#drum-families). With only one, the top bar
// says how to add another.
fn next_drums(composer: &mut Composer, engine: &mut Engine) {
    if composer.tracks_mut().next_drums(engine) {
        return;
    }
    engine.show_message("This song has one drums track. + track beside a kit on the Drums page adds another");
}

// While Esc waits, 1 to 8 pick a layer for it to remove instead of playing
// (docs/adr/0026-layers.md). Returns true if `key`, going down at `now`,
// picked one. Esc's half second may be up first, and then the key does what
// it always does.
fn picks_layer(engine: &mut Engine, key: &str, now: Instant) -> bool {
    engine.finish_esc_wait(now);
    let number = match layer_number_of(key) {
        Some(number) => number,
        None => return false,
    };
    engine.pick_layer(number, now)
}

// What a key pressed at `now` does to the engine. The wave key and the tempo
// keys change the song in `composer`, which passes the change on to the
// engine. Kept apart from opening the speakers, so the tests can check every
// key on an engine without them.
fn take_key_action(engine: &mut Engine, composer: &mut Composer, action: KeyAction, now: Instant) {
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
        KeyAction::HitDrum(pad) => {
            engine.note_on(drum_note(pad), LAPTOP_VELOCITY);
        }
        // Every guitar key finishes a strum still going first, so the
        // strings never play out of turn.
        KeyAction::Pluck { after, note, velocity } => {
            engine.finish_strums();
            engine.pluck(Pluck { after, note, velocity });
        }
        KeyAction::Strum { plucks, gap_ms } => {
            engine.strum(&plucks, gap_ms, now);
        }
        KeyAction::ChangeStrings(changes) => {
            engine.finish_strums();
            change_strings(engine, changes);
        }
        KeyAction::Flute(moved) => {
            play_flute(engine, moved);
        }
        KeyAction::StopNotes(notes) => {
            engine.finish_strums();
            for note in notes {
                engine.note_off(note);
            }
        }
        // press_key_on jumps and steps, since drum mode follows in the key
        // map.
        KeyAction::JumpToDrums => {}
        KeyAction::NextDrums => {}
        KeyAction::SwitchWave => {
            composer.sound_profile_mut().switch_first_kind(engine);
        }
        // The looper's keys work on the loop, so an arrangement playing
        // stops and gives the loop back first.
        KeyAction::PressLooper => {
            arrange::stop(composer, engine);
            engine.press_looper();
        }
        KeyAction::RemoveLayer => {
            arrange::stop(composer, engine);
            engine.press_esc(now);
        }
        KeyAction::SlowDown => {
            composer.slow_down(engine);
        }
        KeyAction::SpeedUp => {
            composer.speed_up(engine);
        }
    }
}

// Lets go of the notes a laptop key started, except any that another held
// key is still playing, or of the vibrato key, the glide key or the pedal.
#[tauri::command]
pub fn release_key(
    engine: State<'_, Mutex<Engine>>,
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    key: String,
) {
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    release_key_on(&mut key_map, &mut composer, &mut engine, &key, now);
}

// What `key` coming up at `now` does, for the player's keys and the agent's
// phrases alike.
pub(crate) fn release_key_on(key_map: &mut KeyMap, composer: &mut Composer, engine: &mut Engine, key: &str, now: Instant) {
    // Forget the key first, whether or not the speakers are open.
    let lets_go_of_vibrato_key = key_map.holds_vibrato_key(key);
    let lets_go_of_glide_key = key_map.holds_glide_key(key);
    let lets_go_of_pedal = key_map.holds_pedal(key);
    let notes = key_up(key_map, composer, key, now);

    // Same reason as in `release_note`.
    if !engine.is_audio_running() {
        return;
    }
    if lets_go_of_vibrato_key {
        engine.set_vibrato_key(false);
    }
    if lets_go_of_glide_key {
        engine.set_glide_key(false);
    }
    if lets_go_of_pedal {
        engine.set_pedal_key(false);
    }
    let changes = key_map.take_released_changes();
    let_go(engine, notes, changes);
}

// Stops the `notes` a key let go of and makes its string `changes`. A strum
// still going finishes first, so its strings never play after them.
fn let_go(engine: &mut Engine, notes: Vec<u8>, changes: StringChanges) {
    if !notes.is_empty() || !changes.moves.is_empty() {
        engine.finish_strums();
    }
    for note in notes {
        engine.note_off(note);
    }
    change_strings(engine, changes);
}

// Blows or slurs the picked track's flute. A slur carries the note on as a
// moved string does, without starting it again.
pub(crate) fn play_flute(engine: &mut Engine, moved: FluteMove) {
    match moved {
        FluteMove::Blow { note, velocity } => engine.note_on(note, velocity),
        FluteMove::Slur { from, to } => engine.move_string(from, to),
    }
}

fn change_strings(engine: &mut Engine, changes: StringChanges) {
    for note in changes.stops {
        engine.note_off(note);
    }
    for (from, to) in changes.moves {
        engine.move_string(from, to);
    }
}

// The next three tell the key map and Compose about a key, at the time its
// command read the clock. They are kept apart from the engine, so the tests
// can play keys through the same steps without one.

// `key` went down at `now`. Returns what it does, or None for nothing.
pub(crate) fn key_down(key_map: &mut KeyMap, composer: &mut Composer, key: &str, now: Instant) -> Option<KeyAction> {
    let action = match key_map.press(key) {
        Some(action) => action,
        None => return None,
    };
    // Compose times every chord, so a chord added to the song keeps how long
    // it was held.
    match &action {
        KeyAction::PlayNotes(notes) => composer.notes_pressed(key, notes, now),
        KeyAction::PlayNote(note) => composer.note_pressed(key, *note, now),
        KeyAction::Pluck { note, .. } => composer.note_pressed(key, *note, now),
        // Compose hears a strum as the chord of its notes.
        KeyAction::Strum { plucks, .. } => {
            let mut notes = Vec::new();
            for pluck in plucks {
                if !notes.contains(&pluck.note) {
                    notes.push(pluck.note);
                }
            }
            composer.notes_pressed(key, &notes, now);
        }
        _ => {}
    }
    Some(action)
}

// `key` came up at `now`, so a chord it is still holding ends. Returns the
// notes to stop.
pub(crate) fn key_up(key_map: &mut KeyMap, composer: &mut Composer, key: &str, now: Instant) -> Vec<u8> {
    let notes = key_map.release(key);
    composer.key_released(key, now);
    notes
}

// Every key came up at once at `now`.
pub(crate) fn all_keys_up(key_map: &mut KeyMap, composer: &mut Composer, now: Instant) {
    // Otherwise a key held when the window lost focus would still count as
    // held, and its next press would be ignored.
    key_map.release_all();
    // Every chord still held ends now.
    composer.all_released(now);
}

// What the screen shows about the sound, so the UI can show it when it
// opens.
#[tauri::command]
pub fn sound_view(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>) -> SoundView {
    let now = Instant::now();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    sound_view_of(&mut engine, &composer, now)
}

// What every laptop key does, so the UI can draw each key's note or chord on
// it.
#[tauri::command]
pub fn key_layout(key_map: State<'_, Mutex<KeyMap>>, composer: State<'_, Mutex<Composer>>) -> LayoutForUi {
    let mut key_map = key_map.lock().unwrap();
    let composer = composer.lock().unwrap();
    follow_picked_track(&mut key_map, &composer);
    key_map.layout_for_ui()
}

// Picks track `track`, counted from 1 (docs/design.md#tracks-and-sections).
// With no such track it makes the next one, in the marked starting sound,
// and picks that: left Cmd + 7 with two tracks makes track 3. Notes held
// finish on their old track. Returns what the screen shows about the sound;
// the keys' layout may change too, since drum mode follows the track.
// Left Cmd and a number and the track row's tiles send it.
#[tauri::command]
pub fn pick_track(
    open: State<'_, Mutex<OpenSong>>,
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    track: usize,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let open = open.lock().unwrap();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    pick_track_on(&open, &mut composer, &mut engine, track)?;
    follow_picked_track(&mut key_map, &composer);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Picks track `track`, counted from 1, or makes the next one in the
// starting sound from `open`'s folders. Fails for track 0 or with 9 tracks
// already.
pub(crate) fn pick_track_on(open: &OpenSong, composer: &mut Composer, engine: &mut Engine, track: usize) -> Result<(), String> {
    if track < 1 {
        return Err(String::from("tracks are counted from 1"));
    }
    if composer.tracks_mut().pick(engine, track - 1) {
        return Ok(());
    }
    let Some(made) = composer.tracks_mut().add(engine, Track::new()) else {
        return Err(format!("{TRACK_COUNT} tracks is the most"));
    };
    composer.tracks_mut().pick(engine, made);
    if let Ok(folders) = open.folders() {
        load_starting_sound(&folders.sounds, &folders.settings, composer, engine);
    }
    Ok(())
}

// Names track `track`, counted from 1, `name`, or with a blank name lets
// its name follow its sound again. Returns what the screen shows about the
// sound. Fails for a track the song doesn't have.
#[tauri::command]
pub fn rename_track(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    track: usize,
    name: String,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    let Some(renamed) = track_of(&mut composer, track) else {
        return Err(format!("there is no track {track}"));
    };
    renamed.rename(Some(&name));
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Track `track`, counted from 1, or None.
fn track_of(composer: &mut Composer, track: usize) -> Option<&mut Track> {
    if track < 1 {
        return None;
    }
    composer.tracks_mut().get_mut(track - 1)
}

// Sets track `track`'s volume, counted from 1, to `volume` percent, from 0
// to 100, eased so it never clicks. Returns what the screen shows about
// the sound. Fails for a track the song doesn't have.
#[tauri::command]
pub fn set_track_volume(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    track: usize,
    volume: u32,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    if track < 1 || track > composer.tracks().len() {
        return Err(format!("there is no track {track}"));
    }
    composer.tracks_mut().set_volume(&mut engine, track - 1, volume);
    Ok(sound_view_of(&mut engine, &composer, now))
}

// Removes track `track`, counted from 1, with its layers. The tracks after
// it move one down, with their layers, and the sections forget it. The
// loop keeps playing if it was. Returns what the screen shows about the
// sound. Fails for the only track, one the song doesn't have, or while the
// looper counts in or records.
#[tauri::command]
pub fn remove_track(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    track: usize,
) -> Result<SoundView, String> {
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    remove_track_on(&mut composer, &mut engine, track)?;
    follow_picked_track(&mut key_map, &composer);
    Ok(sound_view_of(&mut engine, &composer, now))
}

pub(crate) fn remove_track_on(composer: &mut Composer, engine: &mut Engine, track: usize) -> Result<(), String> {
    if track < 1 || track > composer.tracks().len() {
        return Err(format!("there is no track {track}"));
    }
    if composer.tracks().len() == 1 {
        return Err(String::from("a song keeps at least one track"));
    }
    let state = engine.looper_status().state;
    let records = match state {
        LooperState::CountingIn => true,
        LooperState::Recording => true,
        LooperState::Layering => true,
        _ => false,
    };
    if records {
        return Err(String::from("finish recording before removing a track"));
    }

    arrange::stop(composer, engine);
    let removed = track - 1;
    let kept = engine.loop_to_keep();
    composer.tracks_mut().remove(engine, removed);
    composer.forget_track(engine, removed);

    // The loop opens again with the later tracks' layers one track down.
    let Some((bars, layers)) = kept else {
        return Ok(());
    };
    let mut moved = Vec::new();
    for mut layer in layers {
        if layer.track == removed {
            continue;
        }
        if layer.track > removed {
            layer.track -= 1;
        }
        moved.push(layer);
    }
    let tempo = engine.tempo();
    if moved.is_empty() {
        return engine.open_loop(tempo, 0, &[], LAPTOP_VELOCITY);
    }
    engine.open_loop(tempo, bars, &moved, LAPTOP_VELOCITY)?;
    if state == LooperState::Looping {
        engine.play_loop();
    }
    Ok(())
}

#[tauri::command]
pub fn shift_octave(key_map: State<'_, Mutex<KeyMap>>, steps: i8) -> LayoutForUi {
    let mut key_map = key_map.lock().unwrap();
    key_map.shift_octave(steps);
    key_map.layout_for_ui()
}

#[tauri::command]
pub fn edit_composition(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    action: String,
    place: usize,
) -> Result<ComposeView, String> {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    composer.edit(&action, place)?;
    if matches!(action.as_str(), "add_history" | "remove" | "left" | "right") {
        engine.stop_song();
    }
    Ok(composer.view(&key_map, engine.song_place(), now))
}

// Compose's commands. Each answers with everything Compose shows, so the UI
// can redraw it, including where the song is playing. Like the commands
// above, they read the clock first, then lock the key map, Compose and the
// engine, in that order.

// What Compose shows right now.
#[tauri::command]
pub fn compose_view(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> ComposeView {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let composer = composer.lock().unwrap();
    let engine = engine.lock().unwrap();
    composer.view(&key_map, engine.song_place(), now)
}

// Sets the song's key: `tonic` is its home note, from 0 (C) to 11 (B), and
// `mode` is "major" or "minor".
#[tauri::command]
pub fn pick_key(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    tonic: u8,
    mode: Mode,
) -> Result<ComposeView, String> {
    if tonic > 11 {
        return Err(format!("no key has home note {tonic}: it goes from 0 (C) to 11 (B)"));
    }
    let now = Instant::now();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    composer.pick_key(Key { tonic, mode });
    composer.send_vocal_scale(&mut engine);
    key_map.follow(composer.keys_now());
    Ok(composer.view(&key_map, engine.song_place(), now))
}

// Adds the chord played last to the end of the song, leaving out the chords
// tried before it. It keeps how long it was held, and if it still is, it
// keeps growing until it is let go. Compose's Return key does this.
#[tauri::command]
pub fn add_last_chord(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> ComposeView {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let engine = engine.lock().unwrap();
    composer.add_last_chord();
    composer.view(&key_map, engine.song_place(), now)
}

// Takes the last chord off the end of the song. Compose's Delete key does
// this.
#[tauri::command]
pub fn remove_last_chord(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> ComposeView {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let engine = engine.lock().unwrap();
    composer.remove_last_chord();
    composer.view(&key_map, engine.song_place(), now)
}

// Plays the chord at `place` in the song, from 0, for as long as it was
// held. Clicking a chord on the tape does this. Like `switch_kind`, it opens
// the speakers first.
#[tauri::command]
pub fn play_chord_in_song(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    place: usize,
) -> Result<ComposeView, String> {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.play_chord(place, &mut engine, now)?;
    Ok(composer.view(&key_map, engine.song_place(), now))
}

// Plays the whole song from its first chord. The tape's play button does
// this. Like `switch_kind`, it opens the speakers first.
#[tauri::command]
pub fn play_song(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<ComposeView, String> {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    composer.play_song(&mut engine, now)?;
    Ok(composer.view(&key_map, engine.song_place(), now))
}

// What the sections lane and details show
// (docs/design.md#tracks-and-sections).
#[tauri::command]
pub fn sections_view(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>) -> SectionsView {
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    sections::view(&mut composer, &mut engine)
}

// Makes one change to the song's sections, like saving the layers playing
// now as a section (left Cmd + Return) or playing them in order. Like
// `switch_kind`, an edit that plays opens the speakers first.
#[tauri::command]
pub fn edit_sections(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    edit: SectionEdit,
) -> Result<SectionsView, String> {
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    if edit.plays() {
        engine.start_audio()?;
    }
    sections::edit(&mut composer, &mut engine, edit)?;
    Ok(sections::view(&mut composer, &mut engine))
}

// Stops the song. Live notes and the loop play on.
#[tauri::command]
pub fn stop_song(
    key_map: State<'_, Mutex<KeyMap>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> ComposeView {
    let now = Instant::now();
    let key_map = key_map.lock().unwrap();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    // Same reason as in `release_note`: before the speakers open, no song
    // can be playing.
    if engine.is_audio_running() {
        engine.stop_song();
    }
    composer.view(&key_map, engine.song_place(), now)
}

// The top bar's Render WAV: renders the song to Music/Jello/Renders and
// returns where it went (docs/design.md#tracks-and-sections).
#[tauri::command]
pub fn render_wav(
    app: AppHandle,
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<String, String> {
    let takes_folder = open.lock().unwrap().vocals_folder();
    let song = {
        let composer = composer.lock().unwrap();
        let mut engine = engine.lock().unwrap();
        crate::song_session::song_now(&composer, &mut engine)
    };
    let folder = renders_folder(&app)?;
    let path = render_song_now(&song, takes_folder.as_deref(), &folder)?;
    Ok(path.display().to_string())
}

// Renders `song` into `folder`, named after the time now.
pub fn render_song_now(song: &crate::song_file::Song, takes_folder: Option<&Path>, folder: &Path) -> Result<PathBuf, String> {
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let stamp = since_1970.map_err(|error| error.to_string())?.as_millis();
    render_song(song, takes_folder, folder, stamp)
}

// Renders `song` into `folder`, stamped with `stamp`: its sections in order
// when it has some, otherwise one cycle of its loop. Returns the file.
fn render_song(
    song: &crate::song_file::Song,
    takes_folder: Option<&Path>,
    folder: &Path,
    stamp: u128,
) -> Result<PathBuf, String> {
    if !song.arrangement.is_empty() {
        let (samples, sample_rate) = arrange::render(song, takes_folder)?;
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        let path = folder.join(format!("Jello-song-{stamp}.wav"));
        write_wav(&path, &samples, sample_rate)?;
        return Ok(path);
    }
    if song.looped.is_none() {
        return Err(String::from("record a loop or save a section first"));
    }
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let path = folder.join(format!("Jello-loop-{stamp}.wav"));
    crate::listening::export_loop(song, &path)?;
    Ok(path)
}

// The Jello folder inside the user's Music folder, made if it is missing.
fn jello_music_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let music = app.path().audio_dir().map_err(|error| error.to_string())?;
    let folder = music.join("Jello");
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    Ok(folder)
}

// The folder songs are kept in: Songs, in the Jello folder in Music
// (docs/adr/0038-song-files.md).
pub fn songs_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Songs"))
}

// The folder instruments are read from: Instruments, in the Jello folder
// in Music (docs/design.md#sampler).
pub fn instruments_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Instruments"))
}

// The folder presets are kept in: Sounds, in the Jello folder in Music.
pub fn sounds_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Sounds"))
}

// The folder the agent's renders are kept in: Renders, in the Jello folder
// in Music.
pub fn renders_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Renders"))
}

// The folder the sketch is kept in: Sketches, in the Jello folder in Music
// (docs/design.md#sketch).
pub fn sketches_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Sketches"))
}

// The folder the agent's chats are kept in: Chats, in the Jello folder in
// Music.
pub fn chats_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Chats"))
}

// The folder the agent's memory and the practice results are kept in:
// Memory, in the Jello folder in Music.
pub fn memory_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let jello = jello_music_folder(app)?;
    Ok(jello.join("Memory"))
}

// Jello's own settings folder, where its settings file is kept.
pub fn settings_folder(app: &AppHandle) -> Result<PathBuf, String> {
    match app.path().app_config_dir() {
        Ok(folder) => Ok(folder),
        Err(error) => Err(error.to_string()),
    }
}

// These tests look at what the commands answer and what each key does to
// the engine. They render without speakers.
#[cfg(test)]
mod tests {
    use super::*;

    use std::time::Duration;

    use crate::modulation::{NO_CONNECTION, START_LFO};

    #[test]
    fn only_keys_that_play_notes_teach_the_players_timing() {
        let key_map = KeyMap::with_test_layout();
        let mut stats = KeyStats::default();
        let now = Instant::now();
        teach_timing(&mut stats, &key_map, "KeyF", now);
        teach_timing(&mut stats, &key_map, "Minus", now);
        teach_timing(&mut stats, &key_map, "KeyJ", now);
        assert_eq!(stats.pair("KeyF", "KeyJ").unwrap().count, 1);
        assert_eq!(stats.pair("KeyF", "Minus"), None);
    }

    // What key `key` does in the default layout.
    fn action_of(key: &str) -> KeyAction {
        let mut key_map = KeyMap::with_test_layout();
        key_map.press(key).unwrap()
    }

    // Takes key `key`'s action now, on `engine` and the song in `composer`.
    fn press(engine: &mut Engine, composer: &mut Composer, key: &str) {
        take_key_action(engine, composer, action_of(key), Instant::now());
    }

    // What the screen shows about the sound at `now`, with a new song, for
    // the tests that look only at the looper.
    fn view_of(engine: &mut Engine, now: Instant) -> SoundView {
        sound_view_of(engine, &Composer::new(), now)
    }

    // Renders `frames` frames and returns the loudest sample.
    fn loudest(engine: &mut Engine, frames: usize) -> f32 {
        let samples = engine.render(frames);
        let mut loudest = 0.0;
        for sample in samples {
            if sample.abs() > loudest {
                loudest = sample.abs();
            }
        }
        loudest
    }

    // A preset of a new song's sound on a saw at A4 = 432 Hz, saved in
    // `sounds` and marked as the starting sound in `settings`.
    fn save_starting_saw(sounds: &Path, settings: &Path) -> crate::sound_file::Sound {
        let mut sound = SoundProfile::new().sound();
        sound.oscillators[0].kind = Kind::Saw;
        sound.tuning_hz = 432.0;
        presets::save(sounds, "Low saw", &sound).unwrap();
        presets::mark_starting(settings, Some("Low saw")).unwrap();
        sound
    }

    #[test]
    fn the_starting_sound_reaches_the_engine_before_the_first_note() {
        let sounds = presets::test_folder("start-sounds");
        let settings = presets::test_folder("start-settings");
        save_starting_saw(&sounds, &settings);

        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        composer.send_all(&mut engine);
        load_starting_sound(&sounds, &settings, &mut composer, &mut engine);
        assert_eq!(composer.sound_profile().oscillators()[0].kind, Kind::Saw);
        assert_eq!(composer.sound_profile().tuning_hz(), 432.0);
        assert_eq!(composer.lit_preset(), Some("Low saw"));

        // The engine plays it, as an engine set by hand does.
        let mut by_hand = Engine::new().unwrap();
        let mut by_hand_composer = Composer::new();
        by_hand_composer.send_all(&mut by_hand);
        let profile = by_hand_composer.sound_profile_mut();
        let mut saw = profile.oscillators()[0];
        saw.kind = Kind::Saw;
        profile.set_oscillator(&mut by_hand, 0, saw);
        profile.set_tuning(&mut by_hand, 432.0);

        let mut new_song = Engine::new().unwrap();
        let mut new_song_composer = Composer::new();
        new_song_composer.send_all(&mut new_song);

        press(&mut engine, &mut composer, "KeyM");
        press(&mut by_hand, &mut by_hand_composer, "KeyM");
        press(&mut new_song, &mut new_song_composer, "KeyM");
        let started = engine.render(4800);
        assert!(started == by_hand.render(4800), "the engine does not play the starting sound");
        assert!(started != new_song.render(4800), "the starting sound sounds like a new song");
    }

    #[test]
    fn with_its_preset_gone_or_unreadable_the_song_starts_on_a_new_song_s_sound() {
        let sounds = presets::test_folder("gone-sounds");
        let settings = presets::test_folder("gone-settings");
        save_starting_saw(&sounds, &settings);

        fs::remove_file(sounds.join("Low saw.sound")).unwrap();
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        load_starting_sound(&sounds, &settings, &mut composer, &mut engine);
        assert!(*composer.sound_profile() == SoundProfile::new());
        assert_eq!(composer.lit_preset(), None);

        fs::write(sounds.join("Low saw.sound"), "this is [not a sound").unwrap();
        load_starting_sound(&sounds, &settings, &mut composer, &mut engine);
        assert!(*composer.sound_profile() == SoundProfile::new());
    }

    #[test]
    fn with_no_starting_sound_marked_the_song_starts_on_a_new_song_s_sound() {
        let sounds = presets::test_folder("unmarked-sounds");
        let settings = presets::test_folder("unmarked-settings");
        save_starting_saw(&sounds, &settings);
        presets::mark_starting(&settings, None).unwrap();

        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        load_starting_sound(&sounds, &settings, &mut composer, &mut engine);
        assert!(*composer.sound_profile() == SoundProfile::new());
    }

    #[test]
    fn note_and_chord_keys_play() {
        // M plays middle C, and C plays the C chord, whose three notes
        // together are louder than one.
        let mut composer = Composer::new();
        let mut note = Engine::new().unwrap();
        press(&mut note, &mut composer, "KeyM");
        let mut chord = Engine::new().unwrap();
        press(&mut chord, &mut composer, "KeyC");

        let note_loudness = loudest(&mut note, 4800);
        assert!(note_loudness > 0.0);
        assert!(loudest(&mut chord, 4800) > note_loudness);
    }

    #[test]
    fn f12_switches_the_song_s_first_kind() {
        // A new song starts on the triangle, so the switch lands on the
        // square, and the engine plays it.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        press(&mut engine, &mut composer, "F12");
        assert_eq!(composer.sound_profile().oscillators()[0].kind, Kind::Square);

        let mut square = Engine::new().unwrap();
        square.set_first_kind(Kind::Square);
        let mut square_composer = Composer::new();
        press(&mut engine, &mut composer, "KeyM");
        press(&mut square, &mut square_composer, "KeyM");
        let switched = engine.render(4800);
        let expected = square.render(4800);
        assert!(switched == expected, "the engine does not play the song's new kind");
    }

    #[test]
    fn right_shift_runs_the_looper_and_esc_cancels_the_count_in_at_once() {
        // During the count-in there is only the one layer, so Esc has
        // nothing to wait for.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        press(&mut engine, &mut composer, "ShiftRight");
        engine.render(10);
        assert_eq!(engine.looper_status().state, LooperState::CountingIn);

        press(&mut engine, &mut composer, "Escape");
        engine.render(10);
        assert_eq!(engine.looper_status().state, LooperState::Idle);
    }

    #[test]
    fn minus_and_equal_change_the_song_s_tempo_until_the_looper_starts() {
        // The engine plays each new tempo too.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        press(&mut engine, &mut composer, "Equal");
        assert_eq!(composer.tempo(), 125);
        assert_eq!(engine.tempo(), 125);
        press(&mut engine, &mut composer, "Minus");
        press(&mut engine, &mut composer, "Minus");
        assert_eq!(composer.tempo(), 115);
        assert_eq!(engine.tempo(), 115);

        press(&mut engine, &mut composer, "ShiftRight");
        press(&mut engine, &mut composer, "Equal");
        assert_eq!(composer.tempo(), 115);
    }

    #[test]
    fn the_ui_reads_the_lit_preset_by_this_name() {
        // ui/sound-picks.ts lights the tile `preset` names.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["preset"], serde_json::Value::Null);

        let sound = SoundProfile::new().sound();
        composer.take_preset(&mut engine, "Low saw", &sound).unwrap();
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["preset"], "Low saw");

        composer.sound_profile_mut().set_tuning(&mut engine, 450.0);
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["preset"], serde_json::Value::Null);
    }

    #[test]
    fn the_ui_reads_the_sound_by_these_names() {
        // ui/sound.ts reads these names, so renaming them here would leave
        // the wave key, the beat and looper keys and the oscillators blank.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        composer.speed_up(&mut engine);
        engine.press_looper();
        engine.render(10);

        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["oscillators"][0]["kind"], "triangle");
        assert_eq!(json["oscillators"][0]["level"], 100);
        assert_eq!(json["tempo"], 125);
        assert_eq!(json["looper"]["state"], "counting in");
        assert_eq!(json["looper"]["number"], 1);
        assert_eq!(json["looper"]["busy"], true);
        assert!(json["looper"]["beats_in"].as_f64().unwrap() > 0.0);
        assert_eq!(json["looper"]["layers"], serde_json::json!([]));
        assert_eq!(json["looper"]["removing"], serde_json::Value::Null);
        assert_eq!(json["looper"]["message"], serde_json::Value::Null);

        // And the song's filter, by the names the UI will read. Every value
        // is different, so two names mixed up would show.
        let profile = composer.sound_profile_mut();
        profile.set_filter(
            &mut engine,
            Filter {
                filter_type: FilterType::HighPass,
                cutoff_hz: 1000.0,
                resonance: 40,
            },
        );
        profile.set_filter_envelope(
            &mut engine,
            FilterEnvelope {
                amount: 2.5,
                attack_ms: 10,
                decay_ms: 200,
                sustain: 60,
                release_ms: 400,
            },
        );
        profile.set_key_tracking(&mut engine, 30);
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["filter"]["filter_type"], "high-pass");
        assert_eq!(json["filter"]["cutoff_hz"], 1000.0);
        assert_eq!(json["filter"]["resonance"], 40);
        assert_eq!(json["filter"]["amount"], 2.5);
        assert_eq!(json["filter"]["attack_ms"], 10);
        assert_eq!(json["filter"]["decay_ms"], 200);
        assert_eq!(json["filter"]["sustain"], 60);
        assert_eq!(json["filter"]["release_ms"], 400);
        assert_eq!(json["filter"]["key_tracking"], 30);

        // And the song's unison, oscillators, loudness envelope and tuning,
        // the same way.
        let profile = composer.sound_profile_mut();
        profile.set_unison(
            &mut engine,
            Unison {
                copies: 5,
                detune_cents: 30,
                spread: 70,
            },
        );
        profile.switch_first_kind(&mut engine);
        let third = Oscillator {
            kind: Kind::Noise,
            level: 35,
            octaves: -2,
            half_steps: 4,
            cents: -9,
            width: 30,
            touch: 110,
            string: crate::engine::START_STRING,
            flute: crate::engine::START_FLUTE,
        };
        profile.set_oscillator(&mut engine, 2, third);
        profile.set_loudness_envelope(
            &mut engine,
            LoudnessEnvelope {
                attack_ms: 15,
                decay_ms: 250,
                sustain: 80,
                release_ms: 500,
            },
        );
        profile.set_tuning(&mut engine, 432.0);
        profile.set_glide_time(&mut engine, 250);
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["oscillators"][0]["kind"], "square");
        assert_eq!(json["oscillators"][2]["kind"], "noise");
        assert_eq!(json["oscillators"][2]["level"], 35);
        assert_eq!(json["oscillators"][2]["octaves"], -2);
        assert_eq!(json["oscillators"][2]["half_steps"], 4);
        assert_eq!(json["oscillators"][2]["cents"], -9);
        assert_eq!(json["oscillators"][2]["width"], 30);
        assert_eq!(json["oscillators"][2]["touch"], 110);
        assert_eq!(json["unison"]["copies"], 5);
        assert_eq!(json["unison"]["detune_cents"], 30);
        assert_eq!(json["unison"]["spread"], 70);
        assert_eq!(json["loudness"]["attack_ms"], 15);
        assert_eq!(json["loudness"]["decay_ms"], 250);
        assert_eq!(json["loudness"]["sustain"], 80);
        assert_eq!(json["loudness"]["release_ms"], 500);
        assert_eq!(json["tuning_hz"], 432.0);
        assert_eq!(json["glide_ms"], 250);

        // And the loop's layers, by the names ui/sound.ts reads.
        let layers = [layer_of(&[LoopNote {
            note: A4,
            start: 12_000,
            end: None,
        }])];
        let mut view = looper_view_of(looping(1), true, 0, &layers, 120, SAMPLE_RATE);
        view.removing = Some(1);
        view.message = Some(String::from("There is no layer 7"));
        let json = serde_json::to_value(view).unwrap();
        let expected = serde_json::json!([{
            "bars": 0,
            "notes": [{ "note": 69, "start": 0.5, "end": null }],
            "volume": 100,
            "playing": true,
            "recording": false,
        }]);
        assert_eq!(json["layers"], expected);
        assert_eq!(json["removing"], 1);
        assert_eq!(json["message"], "There is no layer 7");
    }

    #[test]
    fn left_shift_holds_the_vibrato_key_and_left_control_plays_f_sharp_minor() {
        // With a new song's vibrato, middle C played with left Shift held
        // swings, so it sounds unlike middle C alone.
        let mut composer = Composer::new();
        let mut held = Engine::new().unwrap();
        let mut up = Engine::new().unwrap();
        for engine in [&mut held, &mut up] {
            composer.send_all(engine);
        }
        press(&mut held, &mut composer, "ShiftLeft");
        press(&mut held, &mut composer, "KeyM");
        press(&mut up, &mut composer, "KeyM");
        let held_sound = held.render(48_000);
        let up_sound = up.render(48_000);
        assert!(held_sound != up_sound, "left Shift moved nothing");

        // Left Control plays F#m: F#3, A3 and C#4.
        let mut control = Engine::new().unwrap();
        press(&mut control, &mut composer, "ControlLeft");
        let mut by_hand = Engine::new().unwrap();
        for note in [54, 57, 61] {
            by_hand.note_on(note, LAPTOP_VELOCITY);
        }
        assert!(control.render(4800) == by_hand.render(4800), "left Control did not play F#m");
    }

    #[test]
    fn a_string_or_a_key_let_go_finishes_a_strum_still_going() {
        let mut composer = Composer::new();
        let plucks = vec![
            Pluck { after: None, note: 40, velocity: LAPTOP_VELOCITY },
            Pluck { after: None, note: 45, velocity: LAPTOP_VELOCITY },
        ];
        let now = Instant::now();
        let strum = KeyAction::Strum { plucks: plucks.clone(), gap_ms: 50 };

        let mut engine = Engine::new().unwrap();
        take_key_action(&mut engine, &mut composer, strum.clone(), now);
        assert!(engine.strum_waiting());
        let pluck = KeyAction::Pluck { after: None, note: 50, velocity: LAPTOP_VELOCITY };
        take_key_action(&mut engine, &mut composer, pluck, now);
        assert!(!engine.strum_waiting());

        take_key_action(&mut engine, &mut composer, strum.clone(), now);
        let_go(&mut engine, Vec::new(), StringChanges::default());
        assert!(engine.strum_waiting(), "nothing let go, so the strum goes on");
        let_go(&mut engine, vec![50], StringChanges::default());
        assert!(!engine.strum_waiting());

        take_key_action(&mut engine, &mut composer, strum, now);
        let mut moves = StringChanges::default();
        moves.moves.push((40, 41));
        let_go(&mut engine, Vec::new(), moves);
        assert!(!engine.strum_waiting());
    }

    #[test]
    fn space_holds_the_pedal() {
        // Without a test layout's notes on Space, as a song's mapping has it.
        let mut key_map = KeyMap::new();
        let mut composer = Composer::new();
        let mut engine = Engine::new().unwrap();
        composer.send_all(&mut engine);
        let now = Instant::now();
        let action = key_down(&mut key_map, &mut composer, "Space", now).unwrap();
        take_key_action(&mut engine, &mut composer, action, now);
        engine.note_on(A4, 100);
        engine.render(4_800);
        engine.note_off(A4);
        engine.render(48_000);
        assert!(engine.render(4_800).iter().any(|sample| *sample != 0.0), "the pedal let the note go");
        assert!(key_map.holds_pedal("Space"));
    }

    #[test]
    fn left_option_holds_the_glide_key() {
        // With left Option held, C4 then E4 played over it glide: E4 bends
        // from C4, so it sounds unlike the two played without it.
        let mut composer = Composer::new();
        let mut held = Engine::new().unwrap();
        let mut up = Engine::new().unwrap();
        for engine in [&mut held, &mut up] {
            composer.send_all(engine);
        }
        press(&mut held, &mut composer, crate::key_map::GLIDE_KEY);
        for engine in [&mut held, &mut up] {
            press(engine, &mut composer, "KeyM");
            engine.render(4800);
            press(engine, &mut composer, "Comma");
        }
        let held_sound = held.render(48_000);
        let up_sound = up.render(48_000);
        assert!(held_sound != up_sound, "left Option glided nothing");
    }

    #[test]
    fn every_filter_type_is_found_by_its_name_and_an_odd_name_fails() {
        for filter_type in FilterType::ALL {
            assert_eq!(filter_type_named(filter_type.name()), Ok(filter_type));
        }
        let odd = filter_type_named("comb");
        assert_eq!(odd, Err(String::from("there is no filter type called comb")));
    }

    #[test]
    fn the_ui_reads_the_lfos_routing_list_and_key_times_by_these_names() {
        // Every value different, so two names mixed up would show.
        let mut engine = Engine::new().unwrap();
        let mut composer = Composer::new();
        let mut steps = [0.0; LFO_MOST_STEPS];
        steps[0] = -40.0;
        steps[1] = 70.0;
        let lfo = Lfo {
            shape: LfoShape::SawDown,
            step_count: 2,
            steps,
            per_note: false,
            speed: LfoSpeed::Presses,
            hz: 2.5,
            beats: 4.0,
            presses: 6,
            start: 20,
            spread: 30,
            delay_ms: 150,
            fade_ms: 250,
            delay_beats: 0.5,
            fade_beats: 1.5,
            smooth: 40,
            once: true,
        };
        let connection = Connection {
            source: Source::Lfo(2),
            target: Target::Cutoff,
            amount: -1.5,
            one_way: true,
            snap: true,
            scaled_by: Source::NoteHeight,
        };
        let profile = composer.sound_profile_mut();
        profile.set_lfo(&mut engine, 7, lfo);
        profile.set_connection(&mut engine, 63, connection);
        let times = VibratoKeyTimes {
            rise_ms: 120,
            fall_ms: 340,
        };
        profile.set_vibrato_key_times(&mut engine, times);

        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        let lfos = json["lfos"].as_array().unwrap();
        assert_eq!(lfos.len(), LFO_COUNT);
        let expected_lfo = serde_json::json!({
            "shape": "saw down",
            "step_count": 2,
            "steps": steps.to_vec(),
            "per_note": false,
            "speed": "presses",
            "hz": 2.5,
            "beats": 4.0,
            "presses": 6,
            "start": 20,
            "spread": 30,
            "delay_ms": 150,
            "fade_ms": 250,
            "delay_beats": 0.5,
            "fade_beats": 1.5,
            "smooth": 40,
            "once": true,
        });
        assert_eq!(lfos[7], expected_lfo);
        assert_eq!(lfos[0]["shape"], "sine");

        let connections = json["connections"].as_array().unwrap();
        assert_eq!(connections.len(), CONNECTION_COUNT);
        let expected_connection = serde_json::json!({
            "source": "lfo 3",
            "target": "cutoff",
            "amount": -1.5,
            "one_way": true,
            "snap": true,
            "scaled_by": "note height",
            "unit": "octaves",
        });
        assert_eq!(connections[63], expected_connection);
        // A new song's vibrato, and an unused connection.
        assert_eq!(connections[0]["source"], "lfo 1");
        assert_eq!(connections[0]["target"], "pitch");
        assert_eq!(connections[0]["scaled_by"], "vibrato key");
        assert_eq!(connections[0]["unit"], "cents");
        assert_eq!(connections[1]["source"], "none");

        assert_eq!(json["vibrato_key"]["rise_ms"], 120);
        assert_eq!(json["vibrato_key"]["fall_ms"], 340);
    }

    #[test]
    fn an_lfo_and_a_connection_come_back_from_the_screen_as_they_went() {
        // Every shape and speed, and every source and target, by name.
        for shape in LfoShape::ALL {
            for speed in LfoSpeed::ALL {
                let lfo = Lfo {
                    shape,
                    speed,
                    ..START_LFO
                };
                assert_eq!(lfo_of_view(&lfo_view_of(&lfo)), Ok(lfo));
            }
        }
        let mut sources = vec![Source::None, Source::VibratoKey, Source::NoteHeight, Source::Random];
        sources.push(Source::LoudnessEnvelope);
        sources.push(Source::FilterEnvelope);
        let mut targets = Target::OTHERS.to_vec();
        for index in 0..LFO_COUNT {
            sources.push(Source::Lfo(index));
            targets.push(Target::LfoSpeed(index));
        }
        for source in &sources {
            for target in &targets {
                let connection = Connection {
                    source: *source,
                    target: *target,
                    amount: 0.5,
                    one_way: true,
                    snap: false,
                    scaled_by: *source,
                };
                assert_eq!(connection_of_view(&connection_view_of(&connection)), Ok(connection));
            }
        }

        // The screen may send more steps than an LFO has, or fewer.
        let mut view = lfo_view_of(&START_LFO);
        view.steps = vec![50.0; LFO_MOST_STEPS + 8];
        assert_eq!(lfo_of_view(&view).unwrap().steps, [50.0; LFO_MOST_STEPS]);
        view.steps = vec![50.0, -50.0];
        let mut expected = [0.0; LFO_MOST_STEPS];
        expected[0] = 50.0;
        expected[1] = -50.0;
        assert_eq!(lfo_of_view(&view).unwrap().steps, expected);

        // And need not send a connection's unit back.
        let sent = serde_json::json!({
            "source": "vibrato key",
            "target": "pan",
            "amount": 50.0,
            "one_way": false,
            "snap": false,
            "scaled_by": "none",
        });
        let view: ConnectionView = serde_json::from_value(sent).unwrap();
        let expected = Connection {
            source: Source::VibratoKey,
            target: Target::Pan,
            amount: 50.0,
            one_way: false,
            snap: false,
            scaled_by: Source::None,
        };
        assert_eq!(connection_of_view(&view), Ok(expected));
    }

    #[test]
    fn an_lfo_or_connection_with_an_odd_name_fails() {
        let mut view = lfo_view_of(&START_LFO);
        view.shape = String::from("wobble");
        assert_eq!(lfo_of_view(&view), Err(String::from("there is no LFO shape called wobble")));
        let mut view = lfo_view_of(&START_LFO);
        view.speed = String::from("bars");
        assert_eq!(lfo_of_view(&view), Err(String::from("there is no LFO speed called bars")));

        let view = connection_view_of(&NO_CONNECTION);
        let odd_source = ConnectionView {
            source: String::from("lfo 9"),
            ..view.clone()
        };
        assert_eq!(connection_of_view(&odd_source), Err(String::from("there is no source called lfo 9")));
        let odd_scale = ConnectionView {
            scaled_by: String::from("mood"),
            ..view.clone()
        };
        assert_eq!(connection_of_view(&odd_scale), Err(String::from("there is no source called mood")));
        let odd_target = ConnectionView {
            target: String::from("volume"),
            ..view
        };
        assert_eq!(connection_of_view(&odd_target), Err(String::from("there is no target called volume")));
    }

    #[test]
    fn every_kind_is_found_by_its_name_and_an_odd_name_fails() {
        for kind in Kind::ALL {
            assert_eq!(kind_named(kind.name()), Ok(kind));
        }
        assert_eq!(kind_named("piano"), Err(String::from("there is no kind called piano")));
    }

    #[test]
    fn the_lane_leaves_out_the_vibrato_key_s_presses() {
        // A4 recorded with the key held under it: the layer keeps both, and
        // the lane shows A4 alone.
        let mut engine = Engine::new().unwrap();
        engine.press_looper();
        engine.render(96_000);
        engine.note_on(A4, 100);
        engine.set_vibrato_key(true);
        engine.render(12_000);
        engine.set_vibrato_key(false);
        engine.note_off(A4);
        engine.render(12_000);

        let notes = engine.loop_layers()[0].notes.clone();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[1].note, VIBRATO_KEY_NOTE);
        let view = view_of(&mut engine, Instant::now());
        let a4 = LoopNoteView {
            note: A4,
            start: 0.0,
            end: Some(0.5),
        };
        assert_eq!(view.looper.layers[0].notes, vec![a4]);
    }

    #[test]
    fn the_lane_leaves_out_the_pedal_s_presses() {
        assert!(!is_drawn_in_lane(PEDAL_KEY_NOTE));
        assert!(is_drawn_in_lane(A4));
    }

    #[test]
    fn the_lane_leaves_out_the_glide_key_s_presses() {
        // A4 recorded with the glide key held over it: the layer keeps
        // both, and the lane shows A4 alone.
        let mut engine = Engine::new().unwrap();
        engine.press_looper();
        engine.render(96_000);
        engine.set_glide_key(true);
        engine.note_on(A4, 100);
        engine.render(12_000);
        engine.note_off(A4);
        engine.set_glide_key(false);
        engine.render(12_000);

        let notes = engine.loop_layers()[0].notes.clone();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].note, GLIDE_KEY_NOTE);
        let view = view_of(&mut engine, Instant::now());
        let a4 = LoopNoteView {
            note: A4,
            start: 0.0,
            end: Some(0.5),
        };
        assert_eq!(view.looper.layers[0].notes, vec![a4]);
    }

    const SAMPLE_RATE: u32 = 48_000;
    const A4: u8 = 69;
    const C5: u8 = 72;

    // At 120 a beat is 24,000 samples, and a bar 96,000.
    const BAR: usize = 96_000;

    fn status(state: LooperState, number: u32) -> LooperStatus {
        LooperStatus {
            state,
            number,
            waiting: false,
        }
    }

    fn looping(bars: u32) -> LooperStatus {
        status(LooperState::Looping, bars)
    }

    // A layer played back at full volume, with `notes`.
    fn layer_of(notes: &[LoopNote]) -> LoopLayer {
        LoopLayer {
            bars: 0,
            notes: notes.to_vec(),
            volume: 100,
            playing: true,
            recording: false,
            track: 0,
        }
    }

    #[test]
    fn the_looper_s_place_is_counted_in_beats_at_the_tempo() {
        // At 120 a beat is 24,000 samples, so 36,000 is a beat and a half.
        let counting_in = status(LooperState::CountingIn, 2);
        let view = looper_view_of(counting_in, true, 36_000, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 1.5);

        // At 125 a beat is 23,040 samples.
        let recording = status(LooperState::Recording, 1);
        let view = looper_view_of(recording, true, 34_560, &[], 125, SAMPLE_RATE);
        assert_eq!(view.beats_in, 1.5);

        // Recording counts on past the first bar: 9 beats is bar 3.
        let view = looper_view_of(recording, true, 9 * 24_000, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 9.0);

        let idle = status(LooperState::Idle, 0);
        let view = looper_view_of(idle, false, 0, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 0.0);
    }

    #[test]
    fn a_place_past_the_loop_s_end_wraps_into_the_loop() {
        // Read right as a 2-bar loop closed: the recording's place, 8 and a
        // half beats in, is half a beat into the loop.
        let view = looper_view_of(looping(2), true, 204_000, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 0.5);

        // Inside the loop it stays as it is, and so it does while a layer
        // is recorded.
        let view = looper_view_of(looping(2), true, 180_000, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 7.5);
        let layering = status(LooperState::Layering, 2);
        let view = looper_view_of(layering, true, 204_000, &[], 120, SAMPLE_RATE);
        assert_eq!(view.beats_in, 0.5);
    }

    #[test]
    fn the_loop_s_layers_are_in_beats_while_recording_looping_or_layering() {
        let notes = [
            LoopNote {
                note: A4,
                start: 12_000,
                end: Some(36_000),
            },
            LoopNote {
                note: C5,
                start: 48_000,
                end: None,
            },
        ];
        let expected = vec![
            LoopNoteView {
                note: A4,
                start: 0.5,
                end: Some(1.5),
            },
            LoopNoteView {
                note: C5,
                start: 2.0,
                end: None,
            },
        ];
        let mut quiet = layer_of(&notes[..1]);
        quiet.volume = 40;
        let mut recorded = layer_of(&notes);
        recorded.recording = true;
        let layers = [quiet, recorded];

        for state in [LooperState::Recording, LooperState::Looping, LooperState::Layering] {
            let view = looper_view_of(status(state, 1), true, 0, &layers, 120, SAMPLE_RATE);
            assert_eq!(view.layers.len(), 2);
            assert_eq!(view.layers[0].notes[..], expected[..1]);
            assert_eq!(view.layers[0].volume, 40);
            assert!(!view.layers[0].recording);
            assert_eq!(view.layers[1].notes, expected);
            assert_eq!(view.layers[1].volume, 100);
            assert!(view.layers[1].recording);
        }

        // At 60 a beat is twice as long, so the same samples are half the
        // beats.
        let view = looper_view_of(looping(1), true, 0, &layers, 60, SAMPLE_RATE);
        assert_eq!(view.layers[1].notes[0].start, 0.25);

        // Nothing is shown before recording starts, or once cleared.
        let counting_in = status(LooperState::CountingIn, 3);
        let view = looper_view_of(counting_in, true, 0, &layers, 120, SAMPLE_RATE);
        assert!(view.layers.is_empty());
        let idle = status(LooperState::Idle, 0);
        let view = looper_view_of(idle, false, 0, &layers, 120, SAMPLE_RATE);
        assert!(view.layers.is_empty());
    }

    #[test]
    fn a_paused_loop_still_shows_its_layers_and_which_ones_play() {
        let note = LoopNote {
            note: A4,
            start: 12_000,
            end: Some(36_000),
        };
        let playing = layer_of(&[note]);
        let mut paused = layer_of(&[note]);
        paused.playing = false;
        let layers = [playing, paused];

        let view = looper_view_of(status(LooperState::Paused, 2), true, 0, &layers, 120, SAMPLE_RATE);
        assert_eq!(view.state, "paused");
        assert_eq!(view.number, 2);
        assert_eq!(view.layers.len(), 2);
        assert!(view.layers[0].playing);
        assert!(!view.layers[1].playing);
        assert_eq!(view.layers[1].notes[0].start, 0.5);
    }

    #[test]
    fn the_sound_view_shows_the_loop_as_it_is_recorded() {
        // The count-in takes the first bar, 96,000 samples at 120. A4 goes
        // down on the sample recording starts and up half a beat later; C5
        // goes down a beat in and is still held.
        let mut engine = Engine::new().unwrap();
        engine.press_looper();
        engine.render(96_000);
        engine.note_on(A4, 100);
        engine.render(12_000);
        engine.note_off(A4);
        engine.render(12_000);
        engine.note_on(C5, 100);
        engine.render(6_000);

        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "recording");
        assert_eq!(view.looper.beats_in, 1.25);
        let expected = vec![
            LoopNoteView {
                note: A4,
                start: 0.0,
                end: Some(0.5),
            },
            LoopNoteView {
                note: C5,
                start: 1.0,
                end: None,
            },
        ];
        assert_eq!(view.looper.layers.len(), 1);
        assert_eq!(view.looper.layers[0].notes, expected);
        assert!(view.looper.layers[0].recording);
    }

    #[test]
    fn the_sound_view_shows_the_loop_where_it_plays() {
        // A4 is played from 13,000 to 29,000 samples into the second bar
        // recorded, after the count-in's 96,000 and the first bar's. A beat
        // is 24,000 samples.
        let mut engine = Engine::new().unwrap();
        engine.press_looper();
        engine.render(96_000 + 96_000 + 13_000);
        engine.note_on(A4, 100);
        engine.render(16_000);
        engine.note_off(A4);
        engine.render(60_000);
        let as_played = vec![LoopNoteView {
            note: A4,
            start: 109_000.0 / 24_000.0,
            end: Some(125_000.0 / 24_000.0),
        }];

        // While recording it shows as played.
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "recording");
        assert_eq!(view.looper.layers[0].notes, as_played);

        // Pressed late in bar 2, the loop closes at its end, 2 bars long,
        // and plays A4 where it was played.
        engine.press_looper();
        engine.render(30_000);
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "looping");
        assert_eq!(view.looper.layers[0].notes, as_played);
    }

    // Plays A4 for half a beat, from now.
    fn play_a4(engine: &mut Engine) {
        engine.note_on(A4, 100);
        engine.render(12_000);
        engine.note_off(A4);
    }

    // An engine looping a 1-bar loop of `layers` layers, each holding one
    // A4, with the repeat after the last layer's just started.
    // The files in `folder`, by name, or none when it was never made.
    fn files_in(folder: &Path) -> Vec<String> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for entry in entries {
            names.push(entry.unwrap().file_name().to_string_lossy().into_owned());
        }
        names.sort();
        names
    }

    #[test]
    fn render_wav_with_no_loop_and_no_sections_says_what_to_do() {
        let folder = presets::test_folder("render-nothing");
        let mut engine = Engine::new().unwrap();
        let song = crate::song_session::song_now(&Composer::new(), &mut engine);
        let rendered = render_song(&song, None, &folder, 7);
        assert_eq!(rendered, Err(String::from("record a loop or save a section first")));
        assert!(files_in(&folder).is_empty());
    }

    #[test]
    fn render_wav_with_no_sections_renders_one_cycle_of_the_loop() {
        let folder = presets::test_folder("render-loop");
        let mut engine = engine_with_layers(2);
        let song = crate::song_session::song_now(&Composer::new(), &mut engine);
        let path = render_song(&song, None, &folder, 7).unwrap();
        assert_eq!(files_in(&folder), vec![String::from("Jello-loop-7.wav")]);
        let reader = hound::WavReader::open(&path).unwrap();
        // One bar at 120 BPM is 2 seconds.
        let seconds = reader.duration() as f64 / reader.spec().sample_rate as f64;
        assert!((seconds - 2.0).abs() < 0.01, "{seconds} s");
    }

    #[test]
    fn render_wav_with_sections_renders_them_and_not_the_loop() {
        let folder = presets::test_folder("render-sections");
        let mut engine = engine_with_layers(2);
        let mut composer = Composer::new();
        sections::edit(&mut composer, &mut engine, SectionEdit::Save).unwrap();
        sections::edit(&mut composer, &mut engine, SectionEdit::UseAgain { place: 1 }).unwrap();
        let song = crate::song_session::song_now(&composer, &mut engine);
        let path = render_song(&song, None, &folder, 7).unwrap();
        assert_eq!(files_in(&folder), vec![String::from("Jello-song-7.wav")]);
        let reader = hound::WavReader::open(&path).unwrap();
        // Two uses of a one-bar section, then the sound's tail.
        let seconds = reader.duration() as f64 / reader.spec().sample_rate as f64;
        assert!(seconds >= 4.0, "{seconds} s");
    }

    fn engine_with_layers(layers: usize) -> Engine {
        let mut engine = Engine::new().unwrap();
        // The count-in, then the first loop, closed at the end of its bar.
        engine.press_looper();
        engine.render(BAR);
        play_a4(&mut engine);
        engine.press_looper();
        engine.render(BAR - 12_000);

        // Each layer is recorded from beat 1 and stopped half a bar in.
        for _ in 1..layers {
            engine.press_looper();
            engine.render(10);
            play_a4(&mut engine);
            engine.render(BAR / 2 - 12_010);
            engine.press_looper();
            engine.render(BAR / 2);
        }
        engine.render(10);
        assert_eq!(engine.loop_layers().len(), layers);
        assert_eq!(engine.looper_status().state, LooperState::Looping);
        engine
    }

    // How many layers the engine has once it has acted on everything sent.
    fn layers_after_a_chunk(engine: &mut Engine) -> usize {
        engine.render(10);
        engine.loop_layers().len()
    }

    // Each layer's volume, oldest first.
    fn volumes(engine: &mut Engine) -> Vec<u32> {
        let mut volumes = Vec::new();
        for layer in engine.loop_layers() {
            volumes.push(layer.volume);
        }
        volumes
    }

    #[test]
    fn with_two_layers_esc_waits_half_a_second_then_removes_the_newest() {
        // Layer 1 is turned down, so we can tell which one goes.
        let mut engine = engine_with_layers(3);
        engine.set_layer_volume(1, 30).unwrap();
        let esc = Instant::now();
        let mut composer = Composer::new();
        take_key_action(&mut engine, &mut composer, KeyAction::RemoveLayer, esc);

        // Waiting: the screen shows which layer will go, and nothing has.
        let view = view_of(&mut engine, esc + Duration::from_millis(100));
        assert_eq!(view.looper.removing, Some(3));
        assert_eq!(layers_after_a_chunk(&mut engine), 3);
        let view = view_of(&mut engine, esc + Duration::from_millis(499));
        assert_eq!(view.looper.removing, Some(3));
        assert_eq!(layers_after_a_chunk(&mut engine), 3);

        // Half a second later the newest goes, the next time the screen
        // asks.
        let view = view_of(&mut engine, esc + Duration::from_millis(500));
        assert_eq!(view.looper.removing, None);
        assert_eq!(layers_after_a_chunk(&mut engine), 2);
        assert_eq!(volumes(&mut engine), vec![30, 100]);
        assert_eq!(engine.looper_status().state, LooperState::Looping);

        // A layer removed leaves no message.
        let view = view_of(&mut engine, esc + Duration::from_millis(600));
        assert_eq!(view.looper.message, None);
    }

    #[test]
    fn esc_twice_removes_the_newest_at_once() {
        let mut engine = engine_with_layers(3);
        let esc = Instant::now();
        engine.press_esc(esc);
        engine.press_esc(esc + Duration::from_millis(200));
        assert_eq!(layers_after_a_chunk(&mut engine), 2);
        assert_eq!(volumes(&mut engine), vec![100, 100]);
        assert_eq!(engine.loop_layers()[1].notes.len(), 1);

        // And nothing more goes once the half second is up.
        view_of(&mut engine, esc + Duration::from_millis(900));
        assert_eq!(layers_after_a_chunk(&mut engine), 2);
    }

    #[test]
    fn esc_then_a_number_removes_that_layer_instead() {
        // Layer 2's volume goes down first, so we can tell which one went.
        let mut engine = engine_with_layers(3);
        engine.set_layer_volume(2, 30).unwrap();
        let esc = Instant::now();
        engine.press_esc(esc);

        // Other keys play as usual while Esc waits.
        assert!(!picks_layer(&mut engine, "KeyM", esc + Duration::from_millis(100)));
        assert!(picks_layer(&mut engine, "Digit2", esc + Duration::from_millis(300)));
        assert_eq!(layers_after_a_chunk(&mut engine), 2);
        assert_eq!(volumes(&mut engine), vec![100, 100]);

        // Once picked, the half second is over, and numbers play again.
        view_of(&mut engine, esc + Duration::from_millis(900));
        assert_eq!(layers_after_a_chunk(&mut engine), 2);
        assert!(!picks_layer(&mut engine, "Digit1", esc + Duration::from_millis(950)));

        // The newest can be picked too.
        let again = esc + Duration::from_millis(1_000);
        engine.press_esc(again);
        assert!(picks_layer(&mut engine, "Digit2", again + Duration::from_millis(100)));
        assert_eq!(layers_after_a_chunk(&mut engine), 1);
    }

    #[test]
    fn a_number_after_the_half_second_plays_as_usual() {
        // The newest goes first, then 1 plays its chord.
        let mut engine = engine_with_layers(2);
        let esc = Instant::now();
        engine.press_esc(esc);
        let later = esc + Duration::from_millis(600);
        assert!(!picks_layer(&mut engine, "Digit1", later));
        assert_eq!(layers_after_a_chunk(&mut engine), 1);
    }

    #[test]
    fn esc_then_a_number_with_no_layer_says_so() {
        let mut engine = engine_with_layers(2);
        let esc = Instant::now();
        engine.press_esc(esc);
        assert!(engine.pick_layer(7, esc + Duration::from_millis(100)));
        assert_eq!(layers_after_a_chunk(&mut engine), 2);

        // The message comes once.
        let view = view_of(&mut engine, esc + Duration::from_millis(150));
        assert_eq!(view.looper.message, Some(String::from("There is no layer 7")));
        assert_eq!(view.looper.removing, None);
        let view = view_of(&mut engine, esc + Duration::from_millis(200));
        assert_eq!(view.looper.message, None);
    }

    #[test]
    fn esc_on_the_only_layer_clears_the_loop_at_once() {
        let mut engine = engine_with_layers(1);
        engine.press_esc(Instant::now());
        engine.render(10);
        assert_eq!(engine.looper_status().state, LooperState::Idle);
        assert!(engine.loop_layers().is_empty());
    }

    #[test]
    fn the_layer_keys_are_1_to_8() {
        assert_eq!(layer_number_of("Digit1"), Some(1));
        assert_eq!(layer_number_of("Digit8"), Some(8));
        assert_eq!(layer_number_of("Digit9"), None);
        assert_eq!(layer_number_of("Digit0"), None);
        assert_eq!(layer_number_of("KeyA"), None);
    }

    #[test]
    fn a_ninth_layer_is_refused_with_a_message() {
        let mut engine = engine_with_layers(8);
        engine.press_looper();
        engine.render(10);
        assert_eq!(engine.looper_status().state, LooperState::Looping);
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(
            view.looper.message,
            Some(String::from("8 layers is the most on a track, Esc removes one"))
        );
        assert_eq!(view.looper.layers.len(), 8);
    }

    #[test]
    fn a_layer_stopped_with_nothing_played_is_dropped_with_a_message() {
        let mut engine = engine_with_layers(2);
        engine.press_looper();
        engine.render(10);
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "layering");
        assert_eq!(view.looper.layers.len(), 3);
        assert!(view.looper.layers[2].recording);

        engine.press_looper();
        engine.render(10);
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "looping");
        assert_eq!(view.looper.layers.len(), 2);
        assert_eq!(view.looper.message, Some(String::from("Nothing played, no layer added")));
    }

    #[test]
    fn a_layer_s_volume_shows_and_odd_volumes_fail() {
        let mut engine = engine_with_layers(2);
        engine.set_layer_volume(2, 55).unwrap();
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.layers[0].volume, 100);
        assert_eq!(view.looper.layers[1].volume, 55);

        assert!(engine.set_layer_volume(2, 101).is_err());
        assert!(engine.set_layer_volume(3, 50).is_err());
        assert!(engine.set_layer_volume(0, 50).is_err());
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.layers[1].volume, 55);
    }

    #[test]
    fn the_loop_s_keys_show_until_hidden_and_stay_as_set() {
        let settings = presets::test_folder("loop-keys");
        // With no settings file yet, they show.
        assert!(loop_keys_shown_in(&settings));

        assert_eq!(show_loop_keys_in(&settings, false), Ok(false));
        assert!(!loop_keys_shown_in(&settings));
        assert_eq!(show_loop_keys_in(&settings, true), Ok(true));
        assert!(loop_keys_shown_in(&settings));

        // Other settings stay, and a word it doesn't know shows them.
        presets::mark_starting(&settings, Some("Low saw")).unwrap();
        show_loop_keys_in(&settings, false).unwrap();
        assert_eq!(presets::starting_name(&settings), Some(String::from("Low saw")));
        presets::set_setting(&settings, LOOP_KEYS, Some("maybe")).unwrap();
        assert!(loop_keys_shown_in(&settings));
    }

    // C5 as played 13,000 samples into a repeat, held for 16,000.
    fn c5_as_played() -> LoopNoteView {
        LoopNoteView {
            note: C5,
            start: 13_010.0 / 24_000.0,
            end: Some(29_010.0 / 24_000.0),
        }
    }

    #[test]
    fn the_layer_being_recorded_shows_as_played_and_the_others_where_they_play() {
        // The first loop's A4, played from beat 1 for half a beat, plays
        // from 0 to 0.5. The layer's C5, played 13,000 samples into the
        // repeat, shows as played, and still does once the layer stops.
        let mut engine = engine_with_layers(1);
        engine.press_looper();
        engine.render(13_000);
        engine.note_on(C5, 100);
        engine.render(16_000);
        engine.note_off(C5);
        engine.render(10);

        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.state, "layering");
        let a4 = LoopNoteView {
            note: A4,
            start: 0.0,
            end: Some(0.5),
        };
        assert_eq!(view.looper.layers[0].notes, vec![a4]);
        assert_eq!(view.looper.layers[1].notes, vec![c5_as_played()]);

        engine.press_looper();
        engine.render(10);
        let view = view_of(&mut engine, Instant::now());
        assert_eq!(view.looper.layers[1].notes, vec![c5_as_played()]);
        assert!(!view.looper.layers[1].recording);
    }
}

// Pointer controls use the same song tempo and engine as laptop keys.
#[tauri::command]
pub fn set_tempo(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>, tempo: u32) -> Result<SoundView, String> {
    if !(40..=240).contains(&tempo) {
        return Err(String::from("tempo must be 40 to 240 BPM"));
    }
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    if engine.is_looper_busy() {
        return Err(String::from("clear the loop before changing tempo"));
    }
    engine.start_audio()?;
    composer.set_tempo(&mut engine, tempo);
    Ok(sound_view_of(&mut engine, &composer, Instant::now()))
}

#[tauri::command]
pub fn set_layer_bars(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>, layer: u32, bars: u32) -> Result<SoundView, String> {
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.set_layer_bars(layer, bars)?;
    Ok(sound_view_of(&mut engine, &composer, Instant::now()))
}

#[cfg(test)]
mod track_tests {
    use super::*;

    use crate::key_map::DRUM_MODE_KEY;
    use crate::song_session::Folders;

    // A song open with folders of its own, its starting sound a saw at
    // A4 = 432 Hz, and a new song's Compose and an engine.
    fn starting(label: &str) -> (OpenSong, KeyMap, Composer, Engine) {
        let folders = Folders {
            songs: presets::test_folder(&format!("{label}-songs")),
            sounds: presets::test_folder(&format!("{label}-sounds")),
            settings: presets::test_folder(&format!("{label}-settings")),
            renders: presets::test_folder(&format!("{label}-renders")),
            sketches: presets::test_folder(&format!("{label}-sketches")),
        };
        let mut sound = SoundProfile::new().sound();
        sound.oscillators[0].kind = Kind::Saw;
        presets::save(&folders.sounds, "Low saw", &sound).unwrap();
        presets::mark_starting(&folders.settings, Some("Low saw")).unwrap();
        let open = OpenSong::new(Some(folders));
        (open, KeyMap::with_test_layout(), Composer::new(), Engine::new().unwrap())
    }

    fn layer_on(track: usize, note: u8) -> LoopLayer {
        LoopLayer {
            bars: 0,
            notes: vec![LoopNote {
                note,
                start: 0,
                end: Some(1000),
            }],
            volume: FULL_VOLUME,
            playing: true,
            recording: false,
            track,
        }
    }

    // The tracks of each layer of the loop and its first note.
    fn layers_of(engine: &mut Engine) -> Vec<(usize, u8)> {
        let mut found = Vec::new();
        for layer in engine.loop_layers() {
            found.push((layer.track, layer.notes[0].note));
        }
        found
    }

    use crate::engine::FULL_VOLUME;

    #[test]
    fn a_number_past_the_last_track_makes_the_next_one_in_the_starting_sound() {
        let (open, _, mut composer, mut engine) = starting("tracks-make");
        pick_track_on(&open, &mut composer, &mut engine, 7).unwrap();
        assert_eq!(composer.tracks().len(), 2);
        assert_eq!(composer.tracks().picked(), 1);
        assert_eq!(engine.track(), 1);
        assert_eq!(composer.sound_profile().oscillators()[0].kind, Kind::Saw);
        assert_eq!(composer.tracks().picked_track().name(2), "Low saw");

        // An existing track is only picked.
        pick_track_on(&open, &mut composer, &mut engine, 1).unwrap();
        assert_eq!(composer.tracks().len(), 2);
        assert_eq!(composer.tracks().picked(), 0);
        assert!(pick_track_on(&open, &mut composer, &mut engine, 0).is_err());

        for _ in 2..TRACK_COUNT {
            pick_track_on(&open, &mut composer, &mut engine, 9).unwrap();
        }
        assert_eq!(composer.tracks().len(), TRACK_COUNT);
        pick_track_on(&open, &mut composer, &mut engine, 9).unwrap();
        assert_eq!(composer.tracks().picked(), 8);
    }

    #[test]
    fn right_option_jumps_to_drums_and_the_letters_follow() {
        let (_, mut key_map, mut composer, mut engine) = starting("tracks-jump");
        let now = Instant::now();
        press_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        release_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        assert_eq!(composer.tracks().len(), 2);
        assert_eq!(composer.tracks().picked(), 1);
        assert!(key_map.drum_mode());
        assert_eq!(key_map.press("Space"), Some(KeyAction::HitDrum(0)));
        key_map.release("Space");

        press_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        release_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        assert_eq!(composer.tracks().picked(), 0);
        assert!(!key_map.drum_mode());
        assert_eq!(key_map.press("KeyM"), Some(KeyAction::PlayNote(60)));
    }

    #[test]
    fn with_9_tracks_and_no_drums_right_option_says_why_nothing_happened() {
        let (open, mut key_map, mut composer, mut engine) = starting("tracks-full");
        pick_track_on(&open, &mut composer, &mut engine, 9).unwrap();
        for _ in 2..TRACK_COUNT {
            pick_track_on(&open, &mut composer, &mut engine, 9).unwrap();
        }
        press_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, Instant::now());
        assert_eq!(composer.tracks().picked(), 8);
        let message = engine.take_looper_message().unwrap();
        assert_eq!(message, "9 tracks is the most, so none can be made for drums");
    }

    #[test]
    fn new_track_adds_a_drums_track_playing_the_kit_in_its_groups() {
        crate::instruments::testing::use_test_folder();
        let family = crate::instruments::testing::FAMILY;
        let (open, mut key_map, mut composer, mut engine) = starting("tracks-family");
        assert_eq!(add_drums_track_on(&mut composer, &mut engine, family), Ok(2));
        follow_picked_track(&mut key_map, &composer);
        assert_eq!(composer.tracks().picked(), 1);
        assert!(key_map.drum_mode());
        let drums = composer.drums();
        assert_eq!(drums.kit.as_deref(), Some(family));
        assert_eq!(drums.pads[0].group, 2);
        assert_eq!(drums.pads[6].group, 0);
        assert_eq!(drums.pads[4].group, 1);

        // The pads show what the kit calls them, and their own names.
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        let pads = json["drums"]["pads"].as_array().unwrap();
        assert_eq!(pads[0]["name"], "kick");
        assert_eq!(pads[0]["label"], "deep taiko");
        assert_eq!(pads[14]["label"], "gong");
        assert_eq!(pads[1]["label"], "snare");

        // A kit that isn't there makes nothing.
        let missing = add_drums_track_on(&mut composer, &mut engine, "No such kit");
        assert_eq!(missing, Err(String::from("there is no instrument called No such kit")));
        let outside = add_drums_track_on(&mut composer, &mut engine, "../Test family");
        assert!(outside.is_err());
        assert_eq!(composer.tracks().len(), 2);

        // Nine tracks is the most.
        for _ in 3..=TRACK_COUNT {
            pick_track_on(&open, &mut composer, &mut engine, 9).unwrap();
        }
        let full = add_drums_track_on(&mut composer, &mut engine, family);
        assert_eq!(full, Err(String::from("9 tracks is the most, so none can be made for Test family")));
        assert_eq!(composer.tracks().len(), TRACK_COUNT);
    }

    #[test]
    fn tab_steps_to_the_next_drums_track_and_says_when_there_is_none() {
        crate::instruments::testing::use_test_folder();
        let (_, mut key_map, mut composer, mut engine) = starting("tracks-tab");
        let now = Instant::now();

        // On an instrument track Tab plays its chord, as ever.
        let chord = press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, "Tab", now);
        assert!(chord.is_none());
        assert_eq!(composer.tracks().picked(), 0);

        // With one drums track, Tab says how to add another.
        press_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        release_key_on(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        assert_eq!(composer.tracks().picked(), 1);
        let said = press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, "Tab", now);
        assert_eq!(said.as_deref(), Some("This song has one drums track. + track beside a kit on the Drums page adds another"));
        assert_eq!(composer.tracks().picked(), 1);

        // With two, it steps between them, and right Option still goes back.
        add_drums_track_on(&mut composer, &mut engine, crate::instruments::testing::FAMILY).unwrap();
        composer.tracks_mut().pick(&mut engine, 0);
        follow_picked_track(&mut key_map, &composer);
        press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        assert_eq!(composer.tracks().picked(), 2);
        press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, "Tab", now);
        assert_eq!(composer.tracks().picked(), 1);
        assert!(key_map.drum_mode());
        press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, "Tab", now);
        assert_eq!(composer.tracks().picked(), 2);
        press_key_on_and_tell(&mut key_map, &mut composer, &mut engine, DRUM_MODE_KEY, now);
        assert_eq!(composer.tracks().picked(), 0);
        assert!(!key_map.drum_mode());
    }

    // Presses and lets go of `key`, and returns what the top bar was told.
    fn press_key_on_and_tell(key_map: &mut KeyMap, composer: &mut Composer, engine: &mut Engine, key: &str, now: Instant) -> Option<String> {
        press_key_on(key_map, composer, engine, key, now);
        release_key_on(key_map, composer, engine, key, now);
        engine.take_looper_message()
    }

    #[test]
    fn the_lane_shows_the_picked_track_s_layers() {
        let (open, _, mut composer, mut engine) = starting("tracks-lane");
        pick_track_on(&open, &mut composer, &mut engine, 2).unwrap();
        let layers = [layer_on(0, 60), layer_on(1, 62), layer_on(0, 64)];
        engine.open_loop(120, 1, &layers, LAPTOP_VELOCITY).unwrap();
        engine.render(64);

        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        let lane = json["looper"]["layers"].as_array().unwrap();
        assert_eq!(lane.len(), 1);
        assert_eq!(lane[0]["notes"][0]["note"], 62);

        pick_track_on(&open, &mut composer, &mut engine, 1).unwrap();
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["looper"]["layers"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn removing_a_track_takes_its_layers_and_moves_the_later_ones_down() {
        let (open, mut key_map, mut composer, mut engine) = starting("tracks-remove");
        pick_track_on(&open, &mut composer, &mut engine, 2).unwrap();
        pick_track_on(&open, &mut composer, &mut engine, 3).unwrap();
        let layers = [layer_on(0, 60), layer_on(1, 62), layer_on(2, 64), layer_on(2, 65)];
        engine.open_loop(120, 1, &layers, LAPTOP_VELOCITY).unwrap();
        engine.render(64);
        // The engine's word that it took in the first loop is still waiting
        // when the second is sent.
        engine.play_loop();
        engine.render(64);

        remove_track_on(&mut composer, &mut engine, 2).unwrap();
        follow_picked_track(&mut key_map, &composer);
        engine.render(64);
        assert_eq!(composer.tracks().len(), 2);
        assert_eq!(composer.tracks().picked(), 1);
        assert_eq!(layers_of(&mut engine), vec![(0, 60), (1, 64), (1, 65)]);
        assert_eq!(engine.looper_status().state, LooperState::Looping);

        // The last track goes, and the loop with it, and the only one stays.
        remove_track_on(&mut composer, &mut engine, 2).unwrap();
        engine.render(64);
        assert_eq!(layers_of(&mut engine), vec![(0, 60)]);
        assert!(remove_track_on(&mut composer, &mut engine, 1).is_err());
        assert!(remove_track_on(&mut composer, &mut engine, 5).is_err());
    }

    #[test]
    fn a_track_can_t_be_removed_while_the_looper_records() {
        let (open, _, mut composer, mut engine) = starting("tracks-recording");
        pick_track_on(&open, &mut composer, &mut engine, 2).unwrap();
        engine.press_looper();
        engine.render(64);
        assert!(remove_track_on(&mut composer, &mut engine, 1).is_err());
        assert_eq!(composer.tracks().len(), 2);
    }

    #[test]
    fn the_ui_reads_the_tracks_by_these_names() {
        let (open, _, mut composer, mut engine) = starting("tracks-names");
        // Track 2 is made on the starting sound, and right Option's jump
        // makes a drums track after it.
        pick_track_on(&open, &mut composer, &mut engine, 2).unwrap();
        assert!(composer.tracks_mut().jump(&mut engine));
        composer.set_drum_kit(&mut engine, Some("Black Pearl")).unwrap();
        pick_track_on(&open, &mut composer, &mut engine, 2).unwrap();
        composer.tracks_mut().set_volume(&mut engine, 1, 40);
        let json = serde_json::to_value(sound_view_of(&mut engine, &composer, Instant::now())).unwrap();
        assert_eq!(json["picked_track"], 2);
        assert_eq!(json["tracks"][2]["name"], "Black Pearl");
        assert_eq!(json["tracks"][2]["drums"], true);
        assert_eq!(json["tracks"][2]["kit"], "Black Pearl");
        assert_eq!(json["tracks"][0]["drums"], false);
        assert_eq!(json["tracks"][1]["name"], "Low saw");
        assert_eq!(json["tracks"][1]["drums"], false);
        assert_eq!(json["tracks"][1]["kit"], serde_json::Value::Null);
        assert_eq!(json["tracks"][1]["volume"], 40);
    }
}
