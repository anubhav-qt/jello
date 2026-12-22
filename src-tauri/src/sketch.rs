// The Sketch tab (docs/design.md#sketch): a sketchpad that needs no song.
// The sketch is a song file of its own in Music/Jello/Sketches. Opening the
// tab sets the open song aside and opens the sketch in its place, so the
// keys, sounds, mix and agent all work on the sketch as on any song.
// Leaving the tab opens the song again. src/song_session.rs does the
// swapping; these are the page's commands for it.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::{follow_picked_track, sounds_folder};
use crate::compose::Composer;
use crate::engine::Engine;
use crate::instruments;
use crate::key_map::KeyMap;
use crate::phrases::{self, Phrases};
use crate::presets;
use crate::roles::{self, Role, SketchSound};
use crate::sketch_flavors::{self, Flavor};
use crate::sketch_phrases;
use crate::sketch_tracks::{self, Made};
use crate::song_session::{self, OpenSong};
use crate::sound_profile::SoundProfile;
use crate::takes::Takes;
use crate::tool_server;

// How long a new phrase waits for the one it stops to let go of its keys.
const STOP_WAIT: Duration = Duration::from_millis(1000);
const STOP_CHECK: Duration = Duration::from_millis(5);

// What the Sketch tab shows of the sketch besides the tracks and mix every
// tab shows.
#[derive(Serialize)]
pub struct SketchView {
    // The flavors on the picked track, by word.
    flavors: Vec<&'static str>,
    // False when the click's phrase could not play: the keys play nothing
    // it needs, as with no scale picked.
    heard: bool,
    // True while the sketch holds nothing to make a song of
    // (song_session::is_empty_sketch), so Open in Compose waits.
    empty: bool,
}

// Takes on no song are left open, so `song_left` keeps none of them open.
const NO_SONG: &str = "";

// The page opened Sketch: the song is saved and set aside, and the sketch
// opens in its place.
#[tauri::command]
pub fn open_sketch(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    takes: State<'_, Mutex<Takes>>,
) -> Result<(), String> {
    let mut open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    open_on(&mut open, &mut composer, &mut engine, &mut takes.lock().unwrap())
}

// The same, for the agent's jello_screen too (src/screen_tool.rs).
pub fn open_on(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine, takes: &mut Takes) -> Result<(), String> {
    let was_in_sketch = open.in_sketch();
    song_session::open_sketch(open, composer, engine, Instant::now())?;
    if !was_in_sketch {
        // A take open on the song stays with the song.
        takes.song_left(NO_SONG);
    }
    Ok(())
}

// The page left Sketch: the sketch is saved and the song set aside opens
// again.
#[tauri::command]
pub fn close_sketch(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    takes: State<'_, Mutex<Takes>>,
) -> Result<(), String> {
    let mut open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    if !open.in_sketch() {
        return Ok(());
    }
    engine.start_audio()?;
    close_on(&mut open, &mut composer, &mut engine, &mut takes.lock().unwrap())
}

// The same, for the agent's jello_screen too. With no sketch open, nothing
// happens.
pub fn close_on(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine, takes: &mut Takes) -> Result<(), String> {
    if !open.in_sketch() {
        return Ok(());
    }
    song_session::close_sketch(open, composer, engine, Instant::now())?;
    // A take open on the sketch stays with the sketch.
    takes.song_left(open.name());
    Ok(())
}


// Fails unless the sketch is open: Sketch's own changes never reach a song.
fn refuse_outside_sketch(open: &OpenSong) -> Result<(), String> {
    if open.in_sketch() {
        return Ok(());
    }
    Err(String::from("open Sketch first"))
}

fn sketch_view_of(composer: &Composer, engine: &mut Engine, heard: bool) -> SketchView {
    let mix = composer.mix_now();
    let picked = composer.tracks().picked();
    let mut flavors = Vec::new();
    for flavor in sketch_flavors::flavors_on(&mix, picked) {
        flavors.push(flavor.word());
    }
    let empty = song_session::is_empty_sketch(&song_session::song_now(composer, engine));
    SketchView { flavors, heard, empty }
}

// Every sound the Sketch tab lists, each with its role (src/roles.rs).
#[tauri::command]
pub fn sketch_sounds(app: AppHandle) -> Result<Vec<SketchSound>, String> {
    let sounds = sounds_folder(&app)?;
    let instruments_folder = instruments::folder();
    Ok(roles::sketch_sounds(&sounds, instruments_folder.as_deref()))
}

// What the Sketch tab shows now.
#[tauri::command]
pub fn sketch_view(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>) -> SketchView {
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    sketch_view_of(&composer, &mut engine, true)
}

// A click on sound `name` in the Sketch tab: its track is picked, made if
// the sketch has none (src/sketch_tracks.rs), and it plays its role's
// phrase (src/sketch_phrases.rs), stopping one already playing. Fails for
// a sound Jello doesn't list, or with the sketch full.
#[tauri::command]
pub fn pick_sketch_sound(app: AppHandle, name: String) -> Result<SketchView, String> {
    let Some(sound) = listed_sound(&app, &name)? else {
        return Err(format!("there is no sound called {name}"));
    };
    let made = made_of(&app, &sound)?;

    let open = app.state::<Mutex<OpenSong>>();
    let key_map = app.state::<Mutex<KeyMap>>();
    let composer = app.state::<Mutex<Composer>>();
    let engine = app.state::<Mutex<Engine>>();
    let open = open.lock().unwrap();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    refuse_outside_sketch(&open)?;
    engine.start_audio()?;
    sketch_tracks::pick_sound(&mut composer, &mut engine, &sound.name, &made)?;
    follow_picked_track(&mut key_map, &composer);

    let mut phrase = None;
    if let Some(written) = sketch_phrases::phrase_for(sound.role, &key_map, composer.scale()) {
        phrase = phrases::phrase_of(&written, &key_map, composer.tempo()).ok();
    }
    let view = sketch_view_of(&composer, &mut engine, phrase.is_some());
    drop(engine);
    drop(composer);
    drop(key_map);
    drop(open);

    if let Some(phrase) = phrase {
        thread::spawn(move || {
            stop_playing_phrase(app.state::<Phrases>().inner());
            let result = tool_server::with_studio(&app, |studio| phrases::play(studio, &phrase));
            if let Err(why) = result {
                let _ = app.emit("sketch-phrase-failed", why);
            }
        });
    }
    Ok(view)
}

// The listed sound called `name`, if there is one.
fn listed_sound(app: &AppHandle, name: &str) -> Result<Option<SketchSound>, String> {
    for sound in sketch_sounds(app.clone())? {
        if sound.name == name {
            return Ok(Some(sound));
        }
    }
    Ok(None)
}

// What `sound` is made of: its preset read from its file, a kit, or an
// instrument.
fn made_of(app: &AppHandle, sound: &SketchSound) -> Result<Made, String> {
    if !sound.instrument {
        let preset = presets::read(&sounds_folder(app)?, &sound.name, &SoundProfile::new())?;
        return Ok(Made::Preset(preset));
    }
    if sound.role == Role::Drums {
        return Ok(Made::Kit);
    }
    Ok(Made::Instrument)
}

// Stops a phrase playing, and waits a little for it to let go of its keys.
fn stop_playing_phrase(phrases: &Phrases) {
    if !phrases.is_playing() {
        return;
    }
    phrases.stop();
    let started = Instant::now();
    while phrases.is_playing() && started.elapsed() < STOP_WAIT {
        thread::sleep(STOP_CHECK);
    }
}

// Switches flavor `flavor` (room, hall, echo, warm, punch or wide) on or
// off on the picked track (src/sketch_flavors.rs).
#[tauri::command]
pub fn set_sketch_flavor(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    flavor: String,
    on: bool,
) -> Result<SketchView, String> {
    let Some(flavor) = Flavor::of_word(&flavor) else {
        return Err(format!("there is no flavor called {flavor}"));
    };
    let open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    refuse_outside_sketch(&open)?;
    engine.start_audio()?;
    let picked = composer.tracks().picked();
    sketch_flavors::set_flavor(composer.mix_mut(), &mut engine, picked, flavor, on)?;
    Ok(sketch_view_of(&composer, &mut engine, true))
}

// Open in Compose: the sketch becomes a new song in Songs, open now, and
// the next Sketch starts empty. Returns the new song's name.
#[tauri::command]
pub fn sketch_to_song(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<String, String> {
    let mut open = open.lock().unwrap();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    song_session::sketch_to_song(&mut open, &composer, &mut engine)
}
