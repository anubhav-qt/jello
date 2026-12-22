// The song open now (docs/adr/0038-song-files.md): its name, saving it a
// moment after each change, and opening, making and renaming songs. Every
// song, even a new one, has a file in the Songs folder from the start.
//
// Saving works by looking, not by being told: a few times a second Jello
// writes the song out as text, and once that text has stayed the same for
// a second and differs from what was saved last, it is saved. So every
// change is caught, whichever command made it, and a chord or loop note
// still held is saved once it is let go.
//
// Commands lock what they need in this order: the open song, the key map,
// Compose, the engine. So two of them can never end up waiting on each
// other.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::State;

use crate::arrange;
use crate::commands::load_starting_sound;
use crate::compose::Composer;
use crate::engine::{Engine, LoopLayer, LoopNote, LooperState, START_TEMPO};
use crate::key_map::LAPTOP_VELOCITY;
use crate::presets;
use crate::song_file::{BeatNote, Song, SongLayer, SongLoop, SongTrack, beats_of, samples_of, song_of, text_of};
use crate::songs::{self, SongView};
use crate::vocal_session;
use crate::vocal_takes;
use crate::sound_profile::SoundProfile;
use crate::takes::Takes;

// How long a change has to stay before it is saved.
const SAVE_AFTER: Duration = Duration::from_secs(1);

// How often Jello looks for changes to save.
pub const SAVE_CHECK: Duration = Duration::from_millis(250);

// Where songs, presets, settings and the agent's renders are kept.
#[derive(Clone, Debug)]
pub struct Folders {
    pub songs: PathBuf,
    pub sounds: PathBuf,
    pub settings: PathBuf,
    pub renders: PathBuf,
    // Where the one sketch is kept while it isn't open (docs/design.md#sketch).
    pub sketches: PathBuf,
}

// The sketch's file name in the Sketches folder.
pub const SKETCH_NAME: &str = "Sketch";

pub struct OpenSong {
    // None when the folders couldn't be found: then nothing is saved, and
    // the song can't be renamed or switched.
    folders: Option<Folders>,
    // The song's name: its file's name. Empty until a song is opened or
    // made.
    name: String,
    // The text saved last, so a song that hasn't changed isn't written
    // again.
    saved_text: String,
    // The text seen last that differs from the saved one, and when it was
    // first seen.
    changed: Option<(String, Instant)>,
    // False if the engine refused the song's loop when it opened. Saving
    // would then leave the loop out of the file, so the file is kept as it
    // is until another song opens.
    saves: bool,
    // While the sketch is open, the song set aside for it, which opens again
    // once the sketch closes. None while a song is open.
    set_aside: Option<String>,
}

// What the Songs panel shows: every song, and the one open.
#[derive(Debug, PartialEq, Serialize)]
pub struct SongsView {
    songs: Vec<SongView>,
    open: String,
}

impl OpenSong {
    // No song open yet, with songs kept in `folders`.
    pub fn new(folders: Option<Folders>) -> OpenSong {
        OpenSong {
            folders,
            name: String::new(),
            saved_text: String::new(),
            changed: None,
            saves: true,
            set_aside: None,
        }
    }

    // The open song's name, empty before one is opened or made.
    pub fn name(&self) -> &str {
        &self.name
    }

    // The folders, or an error saying they couldn't be found.
    pub(crate) fn folders(&self) -> Result<Folders, String> {
        match &self.folders {
            Some(folders) => Ok(folders.clone()),
            None => Err(String::from("the Songs folder couldn't be found")),
        }
    }

    // The open song's Vocals folder (src/vocal_takes.rs), or None before a
    // song is opened or when the folders couldn't be found.
    pub fn vocals_folder(&self) -> Option<PathBuf> {
        let folders = self.folders.as_ref()?;
        if self.name.is_empty() {
            return None;
        }
        Some(crate::vocal_takes::folder_of(self.open_folder(&folders), &self.name))
    }

    // True while the sketch is open in the song's place.
    pub fn in_sketch(&self) -> bool {
        self.set_aside.is_some()
    }

    // Fails while the sketch is open: songs are opened, made and renamed
    // only once Sketch is left, so the sketch never ends up in Songs by
    // mistake.
    pub fn refuse_in_sketch(&self) -> Result<(), String> {
        if self.in_sketch() {
            return Err(String::from("the sketch is open: songs open again once Sketch is left"));
        }
        Ok(())
    }

    // The folder the open song's file is in: Sketches while the sketch is
    // open, Songs otherwise.
    fn open_folder<'a>(&self, folders: &'a Folders) -> &'a PathBuf {
        if self.in_sketch() {
            return &folders.sketches;
        }
        &folders.songs
    }

    // True while there is a song file to save to.
    fn can_save(&self) -> bool {
        if self.folders.is_none() {
            return false;
        }
        if self.name.is_empty() {
            return false;
        }
        self.saves
    }
}

// The song in `composer` and `engine` as it is now, as its file holds it.
pub fn song_now(composer: &Composer, engine: &mut Engine) -> Song {
    let tracks = composer.tracks();
    let mut song_tracks = Vec::new();
    for (number, track) in tracks.list().iter().enumerate() {
        let mut song_track = SongTrack::new(&SoundProfile::new());
        song_track.name = Some(track.name(number + 1));
        song_track.volume = track.volume();
        if track.is_drums() {
            song_track.drums = Some(track.drums().clone());
            let sound = track.sound_profile().sound();
            song_track.sound.lfos = sound.lfos;
            song_track.sound.connections = sound.connections;
        } else {
            song_track.preset = track.preset().map(String::from);
            song_track.sound = track.sound_profile().sound();
        }
        song_tracks.push(song_track);
    }
    Song {
        key: composer.key(),
        scale: composer.scale(),
        keys: composer.main_keys().clone(),
        tempo: composer.tempo(),
        picked: tracks.picked(),
        chords: composer.held_chords(),
        looped: loop_kept(composer, engine),
        tracks: song_tracks,
        sections: composer.sections().to_vec(),
        arrangement: composer.arrangement().to_vec(),
        mix: composer.mix_now(),
        path: composer.path().clone(),
        vocal: composer.vocal().cloned(),
    }
}

// The loop as its file holds it, in beats at the tempo it plays at, its
// layers by track. A note still held is left out until it is let go, and so
// is a layer left with no notes.
pub(crate) fn loop_now(engine: &mut Engine) -> Option<SongLoop> {
    let (bars, layers) = engine.loop_to_keep()?;
    let tempo = engine.tempo();
    let sample_rate = engine.sample_rate();

    let mut song_layers = Vec::new();
    for layer in layers {
        let mut notes = Vec::new();
        for played in &layer.notes {
            let Some(end) = played.end else {
                continue;
            };
            notes.push(BeatNote {
                note: played.note,
                start: beats_of(played.start, tempo, sample_rate),
                end: beats_of(end, tempo, sample_rate),
            });
        }
        if notes.is_empty() {
            continue;
        }
        song_layers.push(SongLayer {
            track: layer.track,
            bars: layer.bars,
            volume: layer.volume,
            playing: layer.playing,
            notes,
        });
    }

    if song_layers.is_empty() {
        return None;
    }
    // Each track's in the order it recorded them, as the file lists them.
    song_layers.sort_by_key(|layer| layer.track);
    Some(SongLoop {
        bars,
        layers: song_layers,
    })
}

// The loop as its file holds it: the one the arrangement or a section's
// practice put away while it plays, or else the engine's.
pub(crate) fn loop_kept(composer: &Composer, engine: &mut Engine) -> Option<SongLoop> {
    if let Some(player) = composer.arranging() {
        return Some(player.looped().clone());
    }
    if let Some(looped) = composer.practice_loop() {
        return Some(looped.clone());
    }
    loop_now(engine)
}

// Puts the loop away while a section is practiced, so the ladder can set
// the tempo and Jello's parts play on the layer slots alone. Nothing
// happens with no loop. Fails, changing nothing, while the looper records.
pub(crate) fn put_loop_away_for_practice(composer: &mut Composer, engine: &mut Engine) -> Result<(), String> {
    crate::arrange::stop(composer, engine);
    let state = engine.looper_status().state;
    let recording = match state {
        LooperState::CountingIn => true,
        LooperState::Recording => true,
        LooperState::Layering => true,
        _ => false,
    };
    if recording {
        return Err(String::from("the looper is recording: finish it first"));
    }
    let Some(looped) = loop_now(engine) else {
        return Ok(());
    };
    engine.open_loop(composer.tempo(), 0, &[], LAPTOP_VELOCITY)?;
    composer.set_practice_loop(Some(looped));
    Ok(())
}

// Gives back the loop a section's practice put away, paused at the song's
// tempo. Anything that needs the loop calls this first, through
// arrange::stop. If the engine refuses it, the loop stays put away, so the
// song still saves it.
pub(crate) fn give_back_practice_loop(composer: &mut Composer, engine: &mut Engine) {
    let Some(looped) = composer.set_practice_loop(None) else {
        return;
    };
    let opened = open_song_loop(engine, composer.tempo(), Some(&looped));
    if opened.is_err() {
        composer.set_practice_loop(Some(looped));
    }
}

// Opens `song`'s loop on `engine`, paused, at its tempo, or with no loop,
// forgets the one there is.
pub(crate) fn open_loop_of(engine: &mut Engine, song: &Song) -> Result<(), String> {
    open_song_loop(engine, song.tempo, song.looped.as_ref())
}

// Opens `looped` on `engine`, paused, at `tempo`, or with None, forgets the
// loop there is. The beats become samples at that tempo.
pub(crate) fn open_song_loop(engine: &mut Engine, tempo: u32, looped: Option<&SongLoop>) -> Result<(), String> {
    let Some(looped) = looped else {
        return engine.open_loop(tempo, 0, &[], LAPTOP_VELOCITY);
    };

    let sample_rate = engine.sample_rate();
    let mut layers = Vec::new();
    for layer in &looped.layers {
        let mut notes = Vec::new();
        for note in &layer.notes {
            notes.push(LoopNote {
                note: note.note,
                start: samples_of(note.start, tempo, sample_rate),
                end: Some(samples_of(note.end, tempo, sample_rate)),
            });
        }
        layers.push(LoopLayer {
            bars: layer.bars,
            notes,
            volume: layer.volume,
            playing: layer.playing,
            recording: false,
            track: layer.track,
        });
    }
    engine.open_loop(tempo, looped.bars, &layers, LAPTOP_VELOCITY)
}

// Sets the song's tempo to `tempo` for an agent. The player's own tempo keys
// stay locked while there is a loop; here the loop opens again at the new
// tempo with every note on its beat, as a section's does, and goes on
// playing if it was. Fails, changing nothing, while the looper records.
pub(crate) fn change_tempo(composer: &mut Composer, engine: &mut Engine, tempo: u32) -> Result<(), String> {
    arrange::stop(composer, engine);
    if !engine.is_looper_busy() {
        composer.set_tempo(engine, tempo);
        return Ok(());
    }
    let state = engine.looper_status().state;
    if matches!(state, LooperState::CountingIn | LooperState::Recording | LooperState::Layering) {
        return Err(String::from("the tempo can't change while the looper records"));
    }
    let Some(looped) = loop_now(engine) else {
        return Err(String::from("the tempo can't change yet: the looper is still busy"));
    };
    let before = engine.tempo();
    if let Err(why) = open_song_loop(engine, tempo, Some(&looped)) {
        open_song_loop(engine, before, Some(&looped))?;
        return Err(why);
    }
    composer.follow_tempo(engine);
    if state == LooperState::Looping {
        engine.play_loop();
    }
    Ok(())
}

// Saves the open song now if it changed since it was saved last.
pub fn save_now(open: &mut OpenSong, composer: &Composer, engine: &mut Engine) -> Result<(), String> {
    if !open.can_save() {
        return Ok(());
    }
    let text = text_of(&song_now(composer, engine));
    if text == open.saved_text {
        return Ok(());
    }
    let folders = open.folders()?;
    songs::save_text(open.open_folder(&folders), &open.name, &text)?;
    open.saved_text = text;
    open.changed = None;
    Ok(())
}

// Looks for a change at `now`, and saves the song once a change has stayed
// for SAVE_AFTER. A save that fails is tried again next time.
pub fn save_if_settled(open: &mut OpenSong, composer: &Composer, engine: &mut Engine, now: Instant) {
    if !open.can_save() {
        return;
    }
    let text = text_of(&song_now(composer, engine));
    if text == open.saved_text {
        open.changed = None;
        return;
    }

    let mut settled = false;
    if let Some((seen, seen_at)) = &open.changed {
        if *seen == text {
            settled = now.saturating_duration_since(*seen_at) >= SAVE_AFTER;
        } else {
            open.changed = Some((text.clone(), now));
        }
    } else {
        open.changed = Some((text.clone(), now));
    }
    if !settled {
        return;
    }

    let Ok(folders) = open.folders() else {
        return;
    };
    if songs::save_text(open.open_folder(&folders), &open.name, &text).is_ok() {
        open.saved_text = text;
        open.changed = None;
    }
}

// Opens song `name` at `now`, after saving the one open. Fails, changing
// nothing, if the open song can't be saved or the file can't be read. The
// engine needs its speakers running, so the loop it is sent is taken in.
pub fn open_song_named(
    open: &mut OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    name: &str,
    now: Instant,
) -> Result<(), String> {
    let folders = open.folders()?;
    save_now(open, composer, engine)?;
    let song = songs::read(&folders.songs, name, &SoundProfile::new())?;
    open_read_song(open, composer, engine, name, now, song)
}

fn open_read_song(
    open: &mut OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    name: &str,
    now: Instant,
    song: Song,
) -> Result<(), String> {
    let folders = open.folders()?;
    let dropped_before = engine.dropped_messages();
    // Takes sung so far stay with the song they were sung in.
    if let Err(problem) = vocal_session::finish(composer, engine) {
        composer.set_vocal_problem(Some(problem));
    }
    vocal_session::forget_loaded(composer, engine);
    engine.make_room();
    engine.stop_song();
    // The arrangement goes with the song it played.
    engine.stop_sequence();
    // Layers removed from the song before were its sections' to forget.
    engine.take_removed_layers();
    let loop_opened = open_loop_of(engine, &song);
    *composer = Composer::opened(engine, &song, now);
    for (number, track) in song.tracks.iter().enumerate() {
        let Some(preset) = &track.preset else {
            continue;
        };
        if let Ok(sound) = presets::read(&folders.sounds, preset, &SoundProfile::new()) {
            composer.remember_preset_if_same(number, preset, &sound);
        }
    }

    open.name = String::from(name);
    open.saved_text = text_of(&song_now(composer, engine));
    open.changed = None;
    open.saves = loop_opened.is_ok();
    // Jello opens on the song open last, never on the sketch.
    if !open.in_sketch() {
        let _ = songs::remember_last_song(&folders.settings, name);
    }
    let vocals = vocal_takes::folder_of(open.open_folder(&folders), name);
    let takes_loaded = vocal_session::load_kept_takes(composer, engine, &vocals);
    loop_opened?;
    if engine.dropped_messages() > dropped_before {
        return Err(String::from("the engine was too busy to take all of the song: open it again"));
    }
    if let Err(problem) = takes_loaded {
        return Err(format!("the song is open, but a vocal take won't play: {problem}"));
    }
    Ok(())
}

// Puts song `name` back as `text`, its file text kept earlier, and opens it
// at `now`, after saving the one open. Undo of the agent's replies does
// this (src/undo.rs). Fails, changing nothing, if `text` can't be read.
pub fn put_back_song(
    open: &mut OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    name: &str,
    text: &str,
    now: Instant,
) -> Result<(), String> {
    let folders = open.folders()?;
    song_of(text, &SoundProfile::new())?;
    save_now(open, composer, engine)?;
    // While the sketch is open, what is put back is the sketch.
    let folder = open.open_folder(&folders).clone();
    songs::save_text(&folder, name, text)?;
    let song = songs::read(&folder, name, &SoundProfile::new())?;
    open_read_song(open, composer, engine, name, now, song)
}

// Makes a new song at `now`, after saving the one open: "Untitled 1" or
// the next free number, with no key, no chords and no loop, at a new
// song's tempo, on the starting sound. Its file is written at once.
pub fn new_song(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine) -> Result<(), String> {
    let folders = open.folders()?;
    save_now(open, composer, engine)?;
    make_and_open_new_song(open, composer, engine, &folders)
}

fn make_and_open_new_song(
    open: &mut OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    folders: &Folders,
) -> Result<(), String> {
    let name = songs::new_name(&folders.songs);
    open_empty(open, composer, engine, folders, &name)?;
    let _ = songs::remember_last_song(&folders.settings, &open.name);
    Ok(())
}

// Opens an empty song called `name` in the open folder, and writes its file.
fn open_empty(
    open: &mut OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    folders: &Folders,
    name: &str,
) -> Result<(), String> {
    if let Err(problem) = vocal_session::finish(composer, engine) {
        composer.set_vocal_problem(Some(problem));
    }
    vocal_session::forget_loaded(composer, engine);
    engine.stop_song();
    engine.stop_sequence();
    // Layers removed from the song before were its sections' to forget.
    engine.take_removed_layers();
    engine.open_loop(START_TEMPO, 0, &[], LAPTOP_VELOCITY)?;
    *composer = Composer::new();
    composer.send_all(engine);
    load_starting_sound(&folders.sounds, &folders.settings, composer, engine);

    open.name = String::from(name);
    open.saved_text = String::new();
    open.changed = None;
    open.saves = true;
    save_now(open, composer, engine)
}

// Sets the open song aside and opens the sketch in its place at `now`,
// after saving the song (docs/design.md#sketch). A sketch never kept
// before starts empty, like a new song. Opening it again changes nothing.
pub fn open_sketch(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine, now: Instant) -> Result<(), String> {
    if open.in_sketch() {
        return Ok(());
    }
    let folders = open.folders()?;
    save_now(open, composer, engine)?;
    let mut kept = None;
    if sketch_is_kept(&folders) {
        // A sketch that can't be read leaves the song open.
        kept = Some(songs::read(&folders.sketches, SKETCH_NAME, &SoundProfile::new())?);
    }
    open.set_aside = Some(open.name.clone());
    match kept {
        Some(sketch) => open_read_song(open, composer, engine, SKETCH_NAME, now, sketch),
        None => open_empty(open, composer, engine, &folders, SKETCH_NAME),
    }
}

// Whether the Sketches folder holds the sketch.
fn sketch_is_kept(folders: &Folders) -> bool {
    for kept in songs::list(&folders.sketches) {
        if kept.name == SKETCH_NAME {
            return true;
        }
    }
    false
}

// Saves the sketch and opens the song set aside for it again at `now`. If
// that song is gone, a new song opens. Does nothing while no sketch is open.
pub fn close_sketch(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine, now: Instant) -> Result<(), String> {
    let Some(song_name) = open.set_aside.clone() else {
        return Ok(());
    };
    let folders = open.folders()?;
    save_now(open, composer, engine)?;
    open.set_aside = None;
    match songs::read(&folders.songs, &song_name, &SoundProfile::new()) {
        Ok(song) => open_read_song(open, composer, engine, &song_name, now, song),
        Err(_) => make_and_open_new_song(open, composer, engine, &folders),
    }
}

// Turns the sketch into a new song in Songs, open now just as the sketch
// was, and empties the Sketches folder for the next sketch. Returns the new
// song's name. Fails, changing nothing, while no sketch is open.
pub fn sketch_to_song(open: &mut OpenSong, composer: &Composer, engine: &mut Engine) -> Result<String, String> {
    if !open.in_sketch() {
        return Err(String::from("no sketch is open"));
    }
    let song = song_now(composer, engine);
    if is_empty_sketch(&song) {
        return Err(String::from("the sketch is empty: pick a scale or add a part first"));
    }
    let folders = open.folders()?;
    let text = text_of(&song);
    let name = songs::new_name(&folders.songs);
    songs::save_text(&folders.songs, &name, &text)?;
    songs::remove(&folders.sketches, SKETCH_NAME)?;
    open.set_aside = None;
    open.name = name.clone();
    open.saved_text = text;
    open.changed = None;
    let _ = songs::remember_last_song(&folders.settings, &name);
    Ok(name)
}

// Whether `song` holds nothing to make a song of: no key or scale, no
// chords, no parts and no notes in the loop. Its sounds and mix alone don't
// count.
pub fn is_empty_sketch(song: &Song) -> bool {
    if song.key.is_some() || song.scale.is_some() {
        return false;
    }
    if !song.chords.is_empty() || !song.sections.is_empty() {
        return false;
    }
    if let Some(looped) = &song.looped {
        for layer in &looped.layers {
            if !layer.notes.is_empty() {
                return false;
            }
        }
    }
    true
}

// Opens the song open last, or if it is gone or can't be read, makes a new
// one. Jello does this as it starts.
pub fn open_last_song(open: &mut OpenSong, composer: &mut Composer, engine: &mut Engine, now: Instant) {
    let Ok(folders) = open.folders() else {
        return;
    };
    if let Some(name) = songs::last_song(&folders.settings) {
        if open_song_named(open, composer, engine, &name, now).is_ok() {
            return;
        }
    }
    let _ = new_song(open, composer, engine);
}

// Renames the open song to `to`, after saving it. Fails for a name
// songs::rename_problem refuses.
pub fn rename_open_song(
    open: &mut OpenSong,
    composer: &Composer,
    engine: &mut Engine,
    to: &str,
) -> Result<(), String> {
    if composer.is_singing() {
        return Err(String::from("stop singing before renaming the song"));
    }
    let folders = open.folders()?;
    save_now(open, composer, engine)?;
    let renamed = songs::rename(&folders.songs, &open.name, to)?;
    open.name = renamed;
    let _ = songs::remember_last_song(&folders.settings, &open.name);
    Ok(())
}

// Every song and the one open.
pub(crate) fn songs_view_of(open: &OpenSong) -> SongsView {
    let mut songs = Vec::new();
    if let Some(folders) = &open.folders {
        songs = songs::list(&folders.songs);
    }
    SongsView {
        songs,
        open: open.name.clone(),
    }
}

// Every song in the Songs folder, sorted by name, and the one open. The
// Songs panel asks each time it opens, so songs added, renamed or removed
// in the folder show up.
#[tauri::command]
pub fn song_list(open: State<'_, Mutex<OpenSong>>) -> SongsView {
    let open = open.lock().unwrap();
    songs_view_of(&open)
}

// Opens song `name`, after saving the one open. The loop comes in paused.
#[tauri::command]
pub fn open_song(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    takes: State<'_, Mutex<Takes>>,
    name: String,
) -> Result<SongsView, String> {
    let now = Instant::now();
    let mut open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    open.refuse_in_sketch()?;
    let folders = open.folders()?;
    save_now(&mut open, &composer, &mut engine)?;
    let song = songs::read(&folders.songs, &name, &SoundProfile::new())?;
    engine.start_audio()?;
    open_read_song(&mut open, &mut composer, &mut engine, &name, now, song)?;
    takes.lock().unwrap().song_left(open.name());
    Ok(songs_view_of(&open))
}

// Makes a new song, after saving the one open.
#[tauri::command]
pub fn make_new_song(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    takes: State<'_, Mutex<Takes>>,
) -> Result<SongsView, String> {
    let mut open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    open.refuse_in_sketch()?;
    engine.start_audio()?;
    new_song(&mut open, &mut composer, &mut engine)?;
    takes.lock().unwrap().song_left(open.name());
    Ok(songs_view_of(&open))
}

// Renames the open song to `name`.
#[tauri::command]
pub fn rename_song(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    takes: State<'_, Mutex<Takes>>,
    name: String,
) -> Result<SongsView, String> {
    let mut open = open.lock().unwrap();
    let composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    open.refuse_in_sketch()?;
    let was = String::from(open.name());
    rename_open_song(&mut open, &composer, &mut engine, &name)?;
    takes.lock().unwrap().song_renamed(&was, open.name());
    Ok(songs_view_of(&open))
}

// Why the open song can't be renamed `name`, for the hint beside the name
// field, or None (null for the UI) if it can.
#[tauri::command]
pub fn song_name_problem(open: State<'_, Mutex<OpenSong>>, name: String) -> Option<String> {
    let open = open.lock().unwrap();
    let Ok(folders) = open.folders() else {
        return Some(String::from("The Songs folder couldn't be found"));
    };
    songs::rename_problem(&folders.songs, &open.name, &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::mix::{Mix, Place, Slot};
    use crate::path::SongPath;
    use crate::engine::{EffectKind, TRACK_COUNT, FULL_VOLUME, GLIDE_KEY_NOTE, Kind, LooperState, VIBRATO_KEY_NOTE};
    use crate::harmony::{Chord, Key, Mode, Quality};
    use crate::presets::{mark_starting, test_folder};
    use crate::key_mapping::KeyMapping;
    use crate::scales::Scale;
    use crate::song_file::{HeldChord, SectionLayer, SongSection};
    use crate::sound_file::Sound;

    // A4 and C5 by their MIDI numbers.
    const A4: u8 = 69;
    const C5: u8 = 72;

    // Folders of their own for one test.
    fn folders_for(label: &str) -> Folders {
        Folders {
            songs: test_folder(&format!("{label}-songs")),
            sounds: test_folder(&format!("{label}-sounds")),
            settings: test_folder(&format!("{label}-settings")),
            renders: test_folder(&format!("{label}-renders")),
            sketches: test_folder(&format!("{label}-sketches")),
        }
    }

    // No song open yet, a new song's Compose and an engine, with songs kept
    // in folders of their own.
    fn starting(label: &str) -> (OpenSong, Composer, Engine) {
        let open = OpenSong::new(Some(folders_for(label)));
        (open, Composer::new(), Engine::new().unwrap())
    }

    fn a_minor() -> Key {
        Key {
            tonic: 9,
            mode: Mode::Minor,
        }
    }

    fn am() -> Chord {
        Chord {
            root: 57,
            quality: Quality::Minor,
        }
    }

    // A new song's sound with its first oscillator on a saw.
    fn saw_sound() -> Sound {
        let mut sound = SoundProfile::new().sound();
        sound.oscillators[0].kind = Kind::Saw;
        sound
    }

    fn note(note: u8, start: f64, end: f64) -> BeatNote {
        BeatNote { note, start, end }
    }

    // A song with every part moved away from a new song's, at 100 beats per
    // minute, where a beat is 28,800 samples, so its beats are whole
    // samples: a saw track and a drums track, picked, a layer on each, and
    // a section playing both.
    fn night_drive() -> Song {
        let mut sound = saw_sound();
        sound.filter.cutoff_hz = 1234.5;
        let saw = SongTrack {
            name: Some(String::from("Track 1")),
            volume: 70,
            preset: None,
            sound,
            drums: None,
        };
        let mut kit = SongTrack::new(&SoundProfile::new());
        kit.name = Some(String::from("Track 2"));
        kit.drums = Some(crate::drums::Drums::new());
        let verse = SongSection {
            words: String::new(),
            keys: None,
            name: String::from("Verse"),
            bars: 2,
            tempo: 90,
            key_shift: 2,
            layers: vec![
                SectionLayer { track: 0, layer: 0 },
                SectionLayer { track: 1, layer: 0 },
            ],
            automation: Vec::new(),
        };
        let first = SongLayer {
            track: 0,
            bars: 0,
            volume: 80,
            playing: true,
            notes: vec![note(A4, 0.0, 0.5), note(VIBRATO_KEY_NOTE, 1.0, 2.0)],
        };
        let second = SongLayer {
            track: 1,
            bars: 0,
            volume: 40,
            playing: false,
            notes: vec![note(C5, 4.25, 7.5), note(GLIDE_KEY_NOTE, 6.0, 6.5)],
        };
        Song {
            key: Some(a_minor()),
            scale: Some(Scale::of_key(a_minor())),
            keys: KeyMapping::default_for(Scale::of_key(a_minor())),
            tempo: 100,
            picked: 1,
            chords: vec![
                HeldChord {
                    chord: am(),
                    held_ms: 1250,
                    notes: None,
                },
                HeldChord {
                    chord: Chord {
                        root: 53,
                        quality: Quality::Major,
                    },
                    held_ms: 400,
                    notes: None,
                },
            ],
            looped: Some(SongLoop {
                bars: 2,
                layers: vec![first, second],
            }),
            tracks: vec![saw, kit],
            sections: vec![verse],
            arrangement: vec![0, 0],
            mix: Mix::new(2),
            path: SongPath {
                learn: true,
                done: vec![String::from("idea")],
            },
            vocal: None,
        }
    }

    // Writes `song` into the Songs folder as `name`.
    fn put(open: &OpenSong, name: &str, song: &Song) {
        let folders = open.folders().unwrap();
        songs::save_text(&folders.songs, name, &text_of(song)).unwrap();
    }

    // Song `name` as its file holds it now.
    fn file_of(open: &OpenSong, name: &str) -> Song {
        let folders = open.folders().unwrap();
        songs::read(&folders.songs, name, &SoundProfile::new()).unwrap()
    }

    fn last_song_of(open: &OpenSong) -> Option<String> {
        songs::last_song(&open.folders().unwrap().settings)
    }

    #[test]
    fn a_new_song_is_saved_at_once_as_the_next_untitled() {
        let (mut open, mut composer, mut engine) = starting("session-new");
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        assert_eq!(open.name(), "Untitled 1");
        let song = file_of(&open, "Untitled 1");
        assert_eq!(song.tempo, START_TEMPO);
        assert_eq!(song.key, None);
        assert!(song.chords.is_empty());
        assert!(song.looped.is_none());
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 1")));

        new_song(&mut open, &mut composer, &mut engine).unwrap();
        assert_eq!(open.name(), "Untitled 2");
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 2")));
    }

    #[test]
    fn a_new_song_starts_on_the_starting_sound() {
        let (mut open, mut composer, mut engine) = starting("session-starting");
        let folders = open.folders().unwrap();
        presets::save(&folders.sounds, "Saw", &saw_sound()).unwrap();
        mark_starting(&folders.settings, Some("Saw")).unwrap();

        new_song(&mut open, &mut composer, &mut engine).unwrap();
        assert_eq!(composer.sound_profile().sound(), saw_sound());
        assert_eq!(composer.lit_preset(), Some("Saw"));
        let song = file_of(&open, "Untitled 1");
        assert_eq!(song.tracks[0].sound, saw_sound());
        assert_eq!(song.tracks[0].preset, Some(String::from("Saw")));
        assert_eq!(song.tracks[0].name, Some(String::from("Saw")));
    }

    #[test]
    fn a_change_is_saved_once_it_has_stayed_for_a_second() {
        let (mut open, mut composer, mut engine) = starting("session-settle");
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        let start = Instant::now();

        composer.pick_key(a_minor());
        save_if_settled(&mut open, &composer, &mut engine, start);
        let half_a_second = start + Duration::from_millis(500);
        save_if_settled(&mut open, &composer, &mut engine, half_a_second);
        assert_eq!(file_of(&open, "Untitled 1").key, None);

        let a_second = start + SAVE_AFTER;
        save_if_settled(&mut open, &composer, &mut engine, a_second);
        assert_eq!(file_of(&open, "Untitled 1").key, Some(a_minor()));
    }

    #[test]
    fn another_change_waits_a_second_again() {
        let (mut open, mut composer, mut engine) = starting("session-again");
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        // The engine takes in the new song, so the tempo can change.
        engine.render(64);
        let start = Instant::now();

        composer.pick_key(a_minor());
        save_if_settled(&mut open, &composer, &mut engine, start);
        composer.speed_up(&mut engine);
        let later = start + Duration::from_millis(800);
        save_if_settled(&mut open, &composer, &mut engine, later);
        let a_second_from_start = start + SAVE_AFTER;
        save_if_settled(&mut open, &composer, &mut engine, a_second_from_start);
        assert_eq!(file_of(&open, "Untitled 1").key, None);

        save_if_settled(&mut open, &composer, &mut engine, later + SAVE_AFTER);
        let song = file_of(&open, "Untitled 1");
        assert_eq!(song.key, Some(a_minor()));
        assert_eq!(song.tempo, START_TEMPO + 5);
    }

    #[test]
    fn an_opened_song_is_exactly_as_it_was_left() {
        let (mut open, mut composer, mut engine) = starting("session-reopen");
        let song = night_drive();
        put(&open, "Night drive", &song);

        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", Instant::now()).unwrap();
        assert_eq!(open.name(), "Night drive");
        // The loop counts as opened before the engine takes it in, and after.
        assert_eq!(song_now(&composer, &mut engine), song);
        engine.render(64);
        assert_eq!(engine.looper_status().state, crate::engine::LooperState::Paused);
        assert_eq!(engine.tempo(), 100);
        assert_eq!(song_now(&composer, &mut engine), song);
        assert_eq!(last_song_of(&open), Some(String::from("Night drive")));

        // Nothing changed, so nothing is written again.
        let path = open.folders().unwrap().songs.join("Night drive.song");
        std::fs::write(&path, "left alone").unwrap();
        save_now(&mut open, &composer, &mut engine).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "left alone");
    }

    #[test]
    fn opening_a_song_saves_the_open_one_first() {
        let (mut open, mut composer, mut engine) = starting("session-switch");
        put(&open, "Night drive", &night_drive());
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        composer.pick_key(a_minor());

        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", Instant::now()).unwrap();
        assert_eq!(file_of(&open, "Untitled 1").key, Some(a_minor()));
    }

    #[test]
    fn a_song_that_can_t_be_read_changes_nothing() {
        let (mut open, mut composer, mut engine) = starting("session-unreadable");
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        let songs_folder = open.folders().unwrap().songs;
        std::fs::write(songs_folder.join("Broken.song"), "tempo = [oops").unwrap();
        composer.pick_key(a_minor());

        let now = Instant::now();
        assert!(open_song_named(&mut open, &mut composer, &mut engine, "Broken", now).is_err());
        assert!(open_song_named(&mut open, &mut composer, &mut engine, "Missing", now).is_err());
        assert_eq!(open.name(), "Untitled 1");
        assert_eq!(composer.key(), Some(a_minor()));
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 1")));
    }

    // The sketch as its file in the Sketches folder holds it now.
    fn sketch_file_of(open: &OpenSong) -> Option<Song> {
        let folders = open.folders().unwrap();
        songs::read(&folders.sketches, SKETCH_NAME, &SoundProfile::new()).ok()
    }

    // Night drive open, as Jello would have it before Sketch opens.
    fn night_drive_open(label: &str) -> (OpenSong, Composer, Engine) {
        let (mut open, mut composer, mut engine) = starting(label);
        put(&open, "Night drive", &night_drive());
        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", Instant::now()).unwrap();
        (open, composer, engine)
    }

    #[test]
    fn opening_sketch_sets_the_song_aside_and_opens_an_empty_sketch() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-opens");
        composer.pick_key(Key { tonic: 0, mode: Mode::Major });

        open_sketch(&mut open, &mut composer, &mut engine, Instant::now()).unwrap();
        assert!(open.in_sketch());
        assert_eq!(open.name(), SKETCH_NAME);
        // The song's change was saved before it was set aside.
        assert_eq!(file_of(&open, "Night drive").key, Some(Key { tonic: 0, mode: Mode::Major }));
        // The sketch starts empty, and its file is written at once.
        assert_eq!(composer.key(), None);
        assert!(song_now(&composer, &mut engine).looped.is_none());
        assert!(sketch_file_of(&open).is_some());
        // Jello still opens on the song next time.
        assert_eq!(last_song_of(&open), Some(String::from("Night drive")));
        // The sketch never shows in Songs.
        assert_eq!(songs::list(&open.folders().unwrap().songs).len(), 1);
    }

    #[test]
    fn the_sketch_saves_to_sketches_and_leaving_it_brings_the_song_back() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-leaves");
        let song_before = song_now(&composer, &mut engine);
        let now = Instant::now();
        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        composer.pick_key(a_minor());
        save_if_settled(&mut open, &composer, &mut engine, now);
        save_if_settled(&mut open, &composer, &mut engine, now + SAVE_AFTER);
        assert_eq!(sketch_file_of(&open).unwrap().key, Some(a_minor()));

        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert!(!open.in_sketch());
        assert_eq!(open.name(), "Night drive");
        assert_eq!(song_now(&composer, &mut engine), song_before);
        assert_eq!(file_of(&open, "Night drive"), song_before);
        // The song never heard of the sketch's change.
        assert_eq!(last_song_of(&open), Some(String::from("Night drive")));
    }

    #[test]
    fn the_sketch_is_kept_until_sketch_opens_again() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-kept");
        let now = Instant::now();
        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        composer.pick_key(a_minor());
        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(composer.key(), Some(a_minor()));

        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(composer.key(), Some(a_minor()));
    }

    #[test]
    fn opening_sketch_twice_or_closing_it_while_shut_changes_nothing() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-twice");
        let now = Instant::now();
        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(open.name(), "Night drive");

        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        composer.pick_key(a_minor());
        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(composer.key(), Some(a_minor()));
        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(open.name(), "Night drive");
    }

    #[test]
    fn a_sketch_that_can_t_be_read_leaves_the_song_open() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-broken");
        let folders = open.folders().unwrap();
        songs::save_text(&folders.sketches, SKETCH_NAME, "tempo = [oops").unwrap();

        assert!(open_sketch(&mut open, &mut composer, &mut engine, Instant::now()).is_err());
        assert!(!open.in_sketch());
        assert_eq!(open.name(), "Night drive");
        assert_eq!(song_now(&composer, &mut engine), night_drive());
    }

    #[test]
    fn a_song_gone_while_sketching_leaves_a_new_song_open() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-song-gone");
        let now = Instant::now();
        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        composer.pick_key(a_minor());
        songs::remove(&open.folders().unwrap().songs, "Night drive").unwrap();

        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert!(!open.in_sketch());
        assert_eq!(open.name(), "Untitled 1");
        assert_eq!(composer.key(), None);
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 1")));
        // The sketch was saved, not turned into the new song.
        assert_eq!(sketch_file_of(&open).unwrap().key, Some(a_minor()));
    }

    #[test]
    fn a_sketch_is_empty_until_it_has_a_scale_chords_parts_or_notes() {
        let mut song = song_of("", &SoundProfile::new()).unwrap();
        assert!(is_empty_sketch(&song));
        song.tracks.push(SongTrack::new(&SoundProfile::new()));
        assert!(is_empty_sketch(&song));

        let full = night_drive();
        let mut with_key = song.clone();
        with_key.key = full.key;
        assert!(!is_empty_sketch(&with_key));
        let mut with_scale = song.clone();
        with_scale.scale = full.scale;
        assert!(!is_empty_sketch(&with_scale));
        let mut with_chords = song.clone();
        with_chords.chords = full.chords.clone();
        assert!(!is_empty_sketch(&with_chords));
        let mut with_parts = song.clone();
        with_parts.sections = full.sections.clone();
        assert!(!is_empty_sketch(&with_parts));

        let mut looped = full.looped.clone().unwrap();
        let mut with_notes = song.clone();
        with_notes.looped = Some(looped.clone());
        assert!(!is_empty_sketch(&with_notes));
        for layer in &mut looped.layers {
            layer.notes.clear();
        }
        let mut with_silent_loop = song.clone();
        with_silent_loop.looped = Some(looped);
        assert!(is_empty_sketch(&with_silent_loop));
    }

    #[test]
    fn a_sketch_becomes_a_new_song_and_the_next_sketch_starts_empty() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-to-song");
        let now = Instant::now();
        assert!(sketch_to_song(&mut open, &composer, &mut engine).is_err());

        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        // An empty sketch makes no song.
        assert!(sketch_to_song(&mut open, &composer, &mut engine).is_err());
        assert!(open.in_sketch());
        composer.pick_key(a_minor());
        let name = sketch_to_song(&mut open, &composer, &mut engine).unwrap();
        assert_eq!(name, "Untitled 1");
        assert!(!open.in_sketch());
        assert_eq!(open.name(), "Untitled 1");
        assert_eq!(file_of(&open, "Untitled 1").key, Some(a_minor()));
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 1")));
        assert!(sketch_file_of(&open).is_none());
        // The song set aside is left as it was.
        assert_eq!(file_of(&open, "Night drive"), night_drive());

        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(composer.key(), None);
        close_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        assert_eq!(open.name(), "Untitled 1");
    }

    #[test]
    fn songs_open_and_change_name_only_outside_sketch() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-refuses");
        assert!(open.refuse_in_sketch().is_ok());
        open_sketch(&mut open, &mut composer, &mut engine, Instant::now()).unwrap();
        assert!(open.refuse_in_sketch().is_err());
    }

    #[test]
    fn putting_back_while_sketching_puts_back_the_sketch() {
        let (mut open, mut composer, mut engine) = night_drive_open("sketch-put-back");
        let now = Instant::now();
        open_sketch(&mut open, &mut composer, &mut engine, now).unwrap();
        let mut earlier = song_now(&composer, &mut engine);
        earlier.key = Some(a_minor());

        put_back_song(&mut open, &mut composer, &mut engine, SKETCH_NAME, &text_of(&earlier), now).unwrap();
        assert!(open.in_sketch());
        assert_eq!(composer.key(), Some(a_minor()));
        assert_eq!(sketch_file_of(&open).unwrap().key, Some(a_minor()));
        assert_eq!(file_of(&open, "Night drive"), night_drive());
        assert_eq!(songs::list(&open.folders().unwrap().songs).len(), 1);
    }

    #[test]
    fn a_new_song_forgets_the_open_song_s_loop() {
        let (mut open, mut composer, mut engine) = starting("session-new-forgets");
        put(&open, "Night drive", &night_drive());
        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", Instant::now()).unwrap();
        engine.render(64);

        new_song(&mut open, &mut composer, &mut engine).unwrap();
        engine.render(64);
        assert_eq!(engine.looper_status().state, LooperState::Idle);
        assert!(song_now(&composer, &mut engine).looped.is_none());
    }

    // A song with one layer of `count` short notes.
    fn song_with_notes(count: usize) -> Song {
        let mut notes = Vec::new();
        for i in 0..count {
            let start = i as f64 * 0.0008;
            notes.push(note(A4, start, start + 0.0004));
        }
        let layer = SongLayer {
            track: 0,
            bars: 0,
            volume: FULL_VOLUME,
            playing: true,
            notes,
        };
        let mut song = night_drive();
        song.looped = Some(SongLoop {
            bars: 2,
            layers: vec![layer],
        });
        song
    }

    #[test]
    fn a_song_whose_loop_the_engine_refuses_is_never_saved_over() {
        // 9,000 notes still wait for audio, so 9,000 more do not fit.
        let (mut open, mut composer, mut engine) = starting("session-refused");
        put(&open, "Big one", &song_with_notes(9000));
        put(&open, "Big two", &song_with_notes(9000));
        let big_two = open.folders().unwrap().songs.join("Big two.song");
        let text = std::fs::read_to_string(&big_two).unwrap();
        let now = Instant::now();
        open_song_named(&mut open, &mut composer, &mut engine, "Big one", now).unwrap();
        engine.render(1);
        open_loop_of(&mut engine, &song_with_notes(9000)).unwrap();
        assert!(open_song_named(&mut open, &mut composer, &mut engine, "Big two", now).is_err());

        composer.pick_key(Key {
            tonic: 0,
            mode: Mode::Major,
        });
        save_now(&mut open, &composer, &mut engine).unwrap();
        save_if_settled(&mut open, &composer, &mut engine, now + Duration::from_secs(5));
        assert_eq!(std::fs::read_to_string(&big_two).unwrap(), text);
    }

    #[test]
    fn launch_reopens_the_last_song() {
        let (mut open, mut composer, mut engine) = starting("session-launch");
        put(&open, "Night drive", &night_drive());
        songs::remember_last_song(&open.folders().unwrap().settings, "Night drive").unwrap();

        open_last_song(&mut open, &mut composer, &mut engine, Instant::now());
        assert_eq!(open.name(), "Night drive");
        assert_eq!(composer.key(), Some(a_minor()));
    }

    #[test]
    fn launch_makes_a_new_song_when_the_last_one_is_gone() {
        let (mut open, mut composer, mut engine) = starting("session-launch-new");
        open_last_song(&mut open, &mut composer, &mut engine, Instant::now());
        assert_eq!(open.name(), "Untitled 1");

        let (mut open, mut composer, mut engine) = starting("session-launch-gone");
        songs::remember_last_song(&open.folders().unwrap().settings, "Night drive").unwrap();
        open_last_song(&mut open, &mut composer, &mut engine, Instant::now());
        assert_eq!(open.name(), "Untitled 1");
        assert_eq!(last_song_of(&open), Some(String::from("Untitled 1")));
    }

    #[test]
    fn a_renamed_song_saves_under_its_new_name() {
        let (mut open, mut composer, mut engine) = starting("session-rename");
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        // The engine takes in the new song, so the tempo can change.
        engine.render(64);
        composer.pick_key(a_minor());

        rename_open_song(&mut open, &composer, &mut engine, " Night drive ").unwrap();
        assert_eq!(open.name(), "Night drive");
        assert_eq!(file_of(&open, "Night drive").key, Some(a_minor()));
        let folders = open.folders().unwrap();
        assert_eq!(songs::list(&folders.songs).len(), 1);
        assert_eq!(last_song_of(&open), Some(String::from("Night drive")));

        composer.speed_up(&mut engine);
        save_now(&mut open, &composer, &mut engine).unwrap();
        assert_eq!(file_of(&open, "Night drive").tempo, START_TEMPO + 5);
        assert_eq!(songs::list(&folders.songs).len(), 1);
    }

    // Night drive's first track on every track, with an effect on the last
    // track and on the master, the last things a song sends.
    fn every_track_song() -> Song {
        let mut song = night_drive();
        song.tracks.truncate(1);
        song.sections = Vec::new();
        song.arrangement = Vec::new();
        while song.tracks.len() < TRACK_COUNT {
            let copy = song.tracks[0].clone();
            song.tracks.push(copy);
        }
        song.mix = Mix::new(TRACK_COUNT);
        let last = TRACK_COUNT - 1;
        song.mix.tracks[last].chain[0] = Some(Slot::new(EffectKind::Eq, Place::Track(last)));
        song.mix.master[0] = Some(Slot::new(EffectKind::Eq, Place::Master));
        song
    }

    #[test]
    fn opening_a_song_on_every_track_loses_nothing_with_no_audio() {
        let (mut open, mut composer, mut engine) = starting("session-every-track");
        put(&open, "Every track", &every_track_song());
        open_song_named(&mut open, &mut composer, &mut engine, "Every track", Instant::now()).unwrap();
        assert_eq!(engine.dropped_messages(), 0);
        assert_eq!(engine.effect_count(), 2);
    }

    #[test]
    fn opening_a_song_on_every_track_loses_nothing_while_audio_takes_chunks() {
        let (mut open, mut composer, mut engine) = starting("session-every-track-audio");
        put(&open, "Every track", &every_track_song());
        let stop = Arc::new(AtomicBool::new(false));
        let audio = engine.pretend_audio_runs(stop.clone());
        let opened = open_song_named(&mut open, &mut composer, &mut engine, "Every track", Instant::now());
        // Audio stops first: a failed check would free the engine it renders.
        stop.store(true, Ordering::Relaxed);
        audio.join().unwrap();
        opened.unwrap();
        assert_eq!(engine.dropped_messages(), 0);
        assert_eq!(engine.effect_count(), 2);
    }

    #[test]
    fn opening_a_song_says_so_when_stalled_audio_loses_part_of_it() {
        let (mut open, mut composer, mut engine) = starting("session-stalled");
        put(&open, "Every track", &every_track_song());
        engine.pretend_audio_stalls();
        let opened = open_song_named(&mut open, &mut composer, &mut engine, "Every track", Instant::now());
        assert!(opened.is_err());
        assert!(engine.dropped_messages() > 0);
    }

    #[test]
    fn a_preset_lights_again_only_if_the_sound_still_matches_it() {
        let (mut open, mut composer, mut engine) = starting("session-preset");
        let folders = open.folders().unwrap();
        let mut song = night_drive();
        song.tracks[0].preset = Some(String::from("Lead"));
        song.tracks[0].name = Some(String::from("Lead"));
        put(&open, "Night drive", &song);
        let now = Instant::now();

        presets::save(&folders.sounds, "Lead", &song.tracks[0].sound).unwrap();
        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", now).unwrap();
        let lead = composer.tracks().get(0).unwrap();
        assert_eq!(lead.lit_preset(), Some("Lead"));
        assert_eq!(lead.renamed(), None);

        presets::save(&folders.sounds, "Lead", &saw_sound()).unwrap();
        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", now).unwrap();
        let lead = composer.tracks().get(0).unwrap();
        assert_eq!(lead.lit_preset(), None);
        // Still named for it and saved with it, since its sound came from it.
        assert_eq!(lead.name(1), "Lead");
        assert_eq!(song_now(&composer, &mut engine).tracks[0].preset, Some(String::from("Lead")));
    }

    #[test]
    fn a_held_chord_waits_until_it_is_let_go() {
        let mut composer = Composer::new();
        let mut engine = Engine::new().unwrap();
        let start = Instant::now();
        composer.chord_pressed("a", am(), start);
        composer.add_last_chord();
        assert!(song_now(&composer, &mut engine).chords.is_empty());

        composer.key_released("a", start + Duration::from_millis(700));
        let expected = HeldChord {
            chord: am(),
            held_ms: 700,
            notes: None,
        };
        assert_eq!(song_now(&composer, &mut engine).chords, vec![expected]);
    }

    #[test]
    fn a_layer_still_recording_is_left_out() {
        let (mut open, mut composer, mut engine) = starting("session-recording");
        let song = night_drive();
        put(&open, "Night drive", &song);
        open_song_named(&mut open, &mut composer, &mut engine, "Night drive", Instant::now()).unwrap();
        engine.render(64);

        // Right Shift plays the loop, and again records a layer over it.
        engine.press_looper();
        engine.render(64);
        engine.press_looper();
        engine.note_on(A4, LAPTOP_VELOCITY);
        engine.render(64);
        engine.note_off(A4);
        engine.render(64);
        assert_eq!(engine.loop_layers().len(), 3);
        assert!(engine.loop_layers()[2].recording);

        let kept = song_now(&composer, &mut engine).looped.unwrap();
        assert_eq!(kept, song.looped.unwrap());
    }

    #[test]
    fn the_ui_reads_the_songs_by_these_names() {
        let view = SongsView {
            songs: vec![SongView {
                name: String::from("Night drive"),
                readable: false,
            }],
            open: String::from("Night drive"),
        };
        let json = serde_json::to_value(view).unwrap();
        let expected = serde_json::json!({
            "songs": [{ "name": "Night drive", "readable": false }],
            "open": "Night drive",
        });
        assert_eq!(json, expected);
    }
}
