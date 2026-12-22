// What the sing-along screen sends (docs/adr/0051-vocals.md): picking the
// vocal track and how it sounds, singing a section over and over, keeping,
// dropping and hearing takes, and lining the mic up. Each answers with the
// vocal track as the screen shows it. Tracks and sections count from 1.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::arrange;
use crate::compose::Composer;
use crate::engine::{Engine, LineUp, TakeSound};
use crate::line_ups;
use crate::mic::Mic;
use crate::song_session::OpenSong;
use crate::vocal_session::{self, Hearing, SingingSetup};
use crate::vocal_takes;
use crate::vocal_track::{SongVocal, sound_problem};

// How long the mic settles after opening before a line-up plays its sweep,
// how often it is asked whether the line-up is done, and the longest wait.
const MIC_SETTLES: Duration = Duration::from_millis(500);
const LINE_UP_CHECK: Duration = Duration::from_millis(20);
const LINE_UP_LONGEST: Duration = Duration::from_secs(3);

// True while a line-up has the mic.
static LINING_UP: AtomicBool = AtomicBool::new(false);

// The vocal track as the screen shows it.
#[derive(Serialize, Debug, PartialEq)]
pub struct VocalView {
    // From 1, or None for no vocal track.
    track: Option<usize>,
    guide: f32,
    sound: TakeSound,
    // Every section of the song, in order, with its takes.
    sections: Vec<SectionTakesView>,
    singing: Option<SingingView>,
    // Why the last singing stopped early, shown once.
    problem: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
struct SectionTakesView {
    name: String,
    takes: Vec<TakeView>,
}

#[derive(Serialize, Debug, PartialEq)]
struct TakeView {
    number: u32,
    kept: bool,
    // Its own bend, or None when it follows the track's.
    sound: Option<TakeSound>,
}

#[derive(Serialize, Debug, PartialEq)]
struct SingingView {
    section: String,
    // How many takes this singing made so far.
    made: usize,
    hearing: Hearing,
    bluetooth: bool,
}

// A take's bend as the screen sends it.
#[derive(Deserialize, Debug, Clone, Copy)]
pub struct SoundSent {
    strength: f32,
    speed_ms: f32,
    raw: bool,
}

impl SoundSent {
    fn sound(self) -> TakeSound {
        TakeSound {
            strength: self.strength,
            speed_ms: self.speed_ms,
            raw: self.raw,
        }
    }
}

pub fn view_of(composer: &mut Composer) -> VocalView {
    let problem = composer.take_vocal_problem();
    let mut singing = None;
    if let Some(now) = composer.singing() {
        singing = Some(SingingView {
            section: String::from(now.section()),
            made: now.made().len(),
            hearing: now.hearing(),
            bluetooth: now.bluetooth(),
        });
    }
    let Some(vocal) = composer.vocal() else {
        return VocalView {
            track: None,
            guide: 0.0,
            sound: crate::vocal_track::start_sound(),
            sections: Vec::new(),
            singing,
            problem,
        };
    };
    let mut sections = Vec::new();
    for section in composer.sections() {
        let mut takes = Vec::new();
        for take in &vocal.takes {
            if take.section != section.name {
                continue;
            }
            takes.push(TakeView {
                number: take.number,
                kept: take.kept,
                sound: take.sound,
            });
        }
        sections.push(SectionTakesView {
            name: section.name.clone(),
            takes,
        });
    }
    VocalView {
        track: Some(vocal.track + 1),
        guide: vocal.guide,
        sound: vocal.sound,
        sections,
        singing,
        problem,
    }
}

// Makes track `track`, from 1, the vocal track, or with None, no track. A
// new vocal track starts with no takes; moving it to another track keeps
// them. With None its takes leave the song; their files stay.
pub fn set_track_on(composer: &mut Composer, engine: &mut Engine, track: Option<usize>) -> Result<(), String> {
    let Some(track) = track else {
        arrange::stop(composer, engine);
        composer.set_vocal(None);
        vocal_session::forget_loaded(composer, engine);
        composer.send_vocal(engine);
        return Ok(());
    };
    let tracks = composer.tracks().list();
    if track < 1 || track > tracks.len() {
        return Err(format!("there is no track {track}"));
    }
    if tracks[track - 1].is_drums() {
        return Err(String::from("a drums track can't sing: pick another track"));
    }
    arrange::stop(composer, engine);
    match composer.vocal_mut() {
        Some(vocal) => vocal.track = track - 1,
        None => {
            composer.set_vocal(Some(SongVocal::new(track - 1)));
        }
    }
    composer.send_vocal(engine);
    Ok(())
}

// Sets how loud the guide plays and how autotune bends takes with no bend
// of their own. Nothing changes if any of it is out of range.
pub fn set_sound_on(composer: &mut Composer, engine: &mut Engine, guide: f32, sound: TakeSound) -> Result<(), String> {
    sound_problem(sound)?;
    let Some(vocal) = composer.vocal_mut() else {
        return Err(String::from("pick a vocal track first"));
    };
    vocal.set_guide(guide)?;
    vocal.set_sound(sound)?;
    engine.set_guide_level(guide);
    Ok(())
}

// Makes take `number` the one its section plays.
pub fn keep_take_on(open: &OpenSong, composer: &mut Composer, engine: &mut Engine, number: u32) -> Result<(), String> {
    let Some(folder) = open.vocals_folder() else {
        return Err(String::from("open or make a song first"));
    };
    let Some(vocal) = composer.vocal_mut() else {
        return Err(String::from("pick a vocal track first"));
    };
    if vocal.take(number).is_none() {
        return Err(format!("there is no take {number}"));
    }
    // The load comes first, so a take that won't play is never kept.
    arrange::stop(composer, engine);
    vocal_session::load_take(composer, engine, &folder, number)?;
    if let Some(vocal) = composer.vocal_mut() {
        vocal.keep(number)?;
    }
    vocal_session::forget_unkept(composer, engine, None);
    Ok(())
}

// Takes take `number` off the song and deletes its file. Its section keeps
// none until another is picked.
pub fn drop_take_on(open: &OpenSong, composer: &mut Composer, engine: &mut Engine, number: u32) -> Result<(), String> {
    let Some(folder) = open.vocals_folder() else {
        return Err(String::from("open or make a song first"));
    };
    if composer.is_singing() {
        return Err(String::from("stop singing before dropping a take"));
    }
    let Some(vocal) = composer.vocal_mut() else {
        return Err(String::from("pick a vocal track first"));
    };
    if vocal.take(number).is_none() {
        return Err(format!("there is no take {number}"));
    }
    arrange::stop(composer, engine);
    vocal_takes::delete_take(&folder, number)?;
    if let Some(vocal) = composer.vocal_mut() {
        vocal.drop_take(number);
    }
    vocal_session::forget_unkept(composer, engine, None);
    Ok(())
}

// Starts singing section `section`, from 1, over and over, if the speakers
// and mic in use were lined up.
pub fn start_singing_on(
    open: &OpenSong,
    composer: &mut Composer,
    engine: &mut Engine,
    mic_busy: bool,
    section: usize,
) -> Result<(), String> {
    if section < 1 {
        return Err(format!("there is no section {section}"));
    }
    if mic_busy {
        return Err(String::from("the mic is busy listening for words"));
    }
    if LINING_UP.load(Ordering::SeqCst) {
        return Err(String::from("wait for the line-up to finish"));
    }
    let Some(folder) = open.vocals_folder() else {
        return Err(String::from("open or make a song first"));
    };
    let settings = open.folders()?.settings;
    if composer.vocal().is_none() {
        return Err(String::from("pick a vocal track first"));
    }
    arrange::stop(composer, engine);
    let Some(speakers) = engine.output_device() else {
        return Err(String::from("the speakers are off"));
    };
    engine.start_capture(None)?;
    let Some(mic) = engine.input_device() else {
        engine.stop_capture();
        return Err(String::from("the mic couldn't be opened"));
    };
    let Some(round_trip) = line_ups::remembered(&settings, &speakers.name, &mic.name) else {
        engine.stop_capture();
        return Err(format!("line up {} and {} first", speakers.name, mic.name));
    };
    let setup = SingingSetup {
        folder,
        round_trip,
        opened_mic: true,
        bluetooth: speakers.bluetooth || mic.bluetooth,
    };
    if let Err(problem) = vocal_session::start(composer, engine, section - 1, setup) {
        engine.stop_capture();
        return Err(problem);
    }
    Ok(())
}

#[tauri::command]
pub fn vocal_view(composer: State<'_, Mutex<Composer>>) -> VocalView {
    let mut composer = composer.lock().unwrap();
    view_of(&mut composer)
}

#[tauri::command]
pub fn set_vocal_track(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    track: Option<usize>,
) -> Result<VocalView, String> {
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    set_track_on(&mut composer, &mut engine, track)?;
    Ok(view_of(&mut composer))
}

#[tauri::command]
pub fn set_vocal_sound(
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    guide: f32,
    sound: SoundSent,
) -> Result<VocalView, String> {
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    set_sound_on(&mut composer, &mut engine, guide, sound.sound())?;
    Ok(view_of(&mut composer))
}

// Gives take `number` its own bend, or with None, the track's.
#[tauri::command]
pub fn set_vocal_take_sound(
    composer: State<'_, Mutex<Composer>>,
    number: u32,
    sound: Option<SoundSent>,
) -> Result<VocalView, String> {
    let mut composer = composer.lock().unwrap();
    let Some(vocal) = composer.vocal_mut() else {
        return Err(String::from("pick a vocal track first"));
    };
    vocal.set_take_sound(number, sound.map(SoundSent::sound))?;
    Ok(view_of(&mut composer))
}

#[tauri::command]
pub fn keep_vocal_take(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    number: u32,
) -> Result<VocalView, String> {
    let open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    keep_take_on(&open, &mut composer, &mut engine, number)?;
    Ok(view_of(&mut composer))
}

#[tauri::command]
pub fn drop_vocal_take(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    number: u32,
) -> Result<VocalView, String> {
    let open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    drop_take_on(&open, &mut composer, &mut engine, number)?;
    Ok(view_of(&mut composer))
}

// Plays take `number`'s section once, with that take.
#[tauri::command]
pub fn play_vocal_take(
    open: State<'_, Mutex<OpenSong>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    number: u32,
) -> Result<VocalView, String> {
    let open = open.lock().unwrap();
    let Some(folder) = open.vocals_folder() else {
        return Err(String::from("open or make a song first"));
    };
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    vocal_session::play_take(&mut composer, &mut engine, &folder, number)?;
    Ok(view_of(&mut composer))
}

#[tauri::command]
pub fn start_singing(
    open: State<'_, Mutex<OpenSong>>,
    mic: State<'_, Mutex<Mic>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
    section: usize,
) -> Result<VocalView, String> {
    let mic_busy = mic.lock().unwrap().is_listening();
    let open = open.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    start_singing_on(&open, &mut composer, &mut engine, mic_busy, section)?;
    Ok(view_of(&mut composer))
}

// Stops singing, keeping every whole pass sung.
#[tauri::command]
pub fn stop_singing(composer: State<'_, Mutex<Composer>>, engine: State<'_, Mutex<Engine>>) -> VocalView {
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    arrange::stop(&mut composer, &mut engine);
    view_of(&mut composer)
}

// Plays a short sweep and listens for it, to learn how late the mic hears
// the speakers. Tells the screen with "vocal-line-up" once it is done:
// whether it was heard, how late in ms, how the voice will be heard while
// singing, and whether a device is Bluetooth.
#[tauri::command]
pub fn line_up_vocals(
    app: AppHandle,
    open: State<'_, Mutex<OpenSong>>,
    mic: State<'_, Mutex<Mic>>,
    composer: State<'_, Mutex<Composer>>,
    engine: State<'_, Mutex<Engine>>,
) -> Result<(), String> {
    if mic.lock().unwrap().is_listening() {
        return Err(String::from("the mic is busy listening for words"));
    }
    let settings = open.lock().unwrap().folders()?.settings;
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    if composer.vocal().is_none() {
        return Err(String::from("pick a vocal track first: the sweep plays on it"));
    }
    if composer.is_singing() {
        return Err(String::from("stop singing first"));
    }
    if LINING_UP.swap(true, Ordering::SeqCst) {
        return Err(String::from("a line-up is already listening"));
    }
    // Nothing else plays, so only the sweep is heard.
    arrange::stop(&mut composer, &mut engine);
    if engine.output_device().is_none() {
        LINING_UP.store(false, Ordering::SeqCst);
        return Err(String::from("the speakers are off"));
    }
    if let Err(problem) = engine.start_capture(None) {
        LINING_UP.store(false, Ordering::SeqCst);
        return Err(problem);
    }
    // Heard back, the voice would howl through speakers.
    engine.set_vocal_heard(false);
    engine.set_vocal_listening(true);
    drop(engine);
    drop(composer);
    thread::spawn(move || {
        let result = line_up(&app, &settings);
        LINING_UP.store(false, Ordering::SeqCst);
        let _ = app.emit("vocal-line-up", result);
    });
    Ok(())
}

// Runs a line-up on the open mic, closes it, and remembers what it found.
fn line_up(app: &AppHandle, settings: &std::path::Path) -> serde_json::Value {
    thread::sleep(MIC_SETTLES);
    let engine = app.state::<Mutex<Engine>>();
    engine.lock().unwrap().start_line_up();
    let mut waited = Duration::ZERO;
    let mut found = LineUp::Listening;
    while found == LineUp::Listening && waited < LINE_UP_LONGEST {
        thread::sleep(LINE_UP_CHECK);
        waited += LINE_UP_CHECK;
        found = engine.lock().unwrap().line_up();
    }

    let mut engine = engine.lock().unwrap();
    let speakers = engine.output_device();
    let mic = engine.input_device();
    let rate = engine.sample_rate();
    let tuning_latency = engine.vocal_latency() as u64;
    engine.set_vocal_listening(false);
    engine.set_vocal_heard(true);
    engine.stop_capture();
    drop(engine);

    let (Some(speakers), Some(mic)) = (speakers, mic) else {
        return json!({ "heard": false, "problem": "the speakers or the mic closed during the line-up" });
    };
    let bluetooth = speakers.bluetooth || mic.bluetooth;
    let LineUp::Heard(round_trip) = found else {
        let problem = "the mic didn't hear the sweep: turn the sound up, or hold headphones to the mic";
        return json!({ "heard": false, "problem": problem, "bluetooth": bluetooth });
    };
    if let Err(problem) = line_ups::remember(settings, &speakers.name, &mic.name, round_trip) {
        return json!({ "heard": false, "problem": problem, "bluetooth": bluetooth });
    }
    let hearing = vocal_session::hearing_for(Some(round_trip), tuning_latency, rate);
    json!({
        "heard": true,
        "ms": 1000.0 * round_trip as f64 / f64::from(rate),
        "hearing": hearing,
        "bluetooth": bluetooth,
        "speakers": speakers.name,
        "mic": mic.name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::test_folder;
    use crate::song_file::{SectionLayer, SongSection};
    use crate::song_session::{Folders, new_song};
    use crate::tracks::Track;
    use crate::vocal_track::{START_GUIDE, start_sound};

    fn section(name: &str) -> SongSection {
        SongSection {
            words: String::new(),
            keys: None,
            name: String::from(name),
            bars: 1,
            tempo: 120,
            key_shift: 0,
            layers: vec![SectionLayer { track: 0, layer: 0 }],
            automation: Vec::new(),
        }
    }

    // A new song, open, with a Verse and a Chorus, in folders of its own.
    fn started(label: &str) -> (OpenSong, Composer, Engine) {
        let folders = Folders {
            songs: test_folder(&format!("{label}-vocal-songs")),
            sounds: test_folder(&format!("{label}-vocal-sounds")),
            settings: test_folder(&format!("{label}-vocal-settings")),
            renders: test_folder(&format!("{label}-vocal-renders")),
            sketches: test_folder(&format!("{label}-vocal-sketches")),
        };
        let mut open = OpenSong::new(Some(folders));
        let mut composer = Composer::new();
        let mut engine = Engine::new().unwrap();
        new_song(&mut open, &mut composer, &mut engine).unwrap();
        composer.set_sections(vec![section("Verse"), section("Chorus")], vec![0, 1]);
        (open, composer, engine)
    }

    fn sound(strength: f32, speed_ms: f32, raw: bool) -> TakeSound {
        TakeSound { strength, speed_ms, raw }
    }

    #[test]
    fn the_vocal_track_is_picked_moved_and_taken_away() {
        let (_open, mut composer, mut engine) = started("track");
        assert_eq!(view_of(&mut composer).track, None);
        composer.tracks_mut().add(&mut engine, Track::new_drums());

        assert_eq!(set_track_on(&mut composer, &mut engine, Some(0)), Err(String::from("there is no track 0")));
        assert_eq!(set_track_on(&mut composer, &mut engine, Some(3)), Err(String::from("there is no track 3")));
        let drums = set_track_on(&mut composer, &mut engine, Some(2));
        assert_eq!(drums, Err(String::from("a drums track can't sing: pick another track")));
        assert!(composer.vocal().is_none());

        set_track_on(&mut composer, &mut engine, Some(1)).unwrap();
        let view = view_of(&mut composer);
        assert_eq!(view.track, Some(1));
        assert_eq!(view.guide, START_GUIDE);
        assert_eq!(view.sound, start_sound());
        let names: Vec<&str> = view.sections.iter().map(|each| each.name.as_str()).collect();
        assert_eq!(names, vec!["Verse", "Chorus"]);

        set_track_on(&mut composer, &mut engine, None).unwrap();
        assert!(composer.vocal().is_none());
        // None twice is fine.
        set_track_on(&mut composer, &mut engine, None).unwrap();
    }

    #[test]
    fn a_sound_out_of_range_changes_nothing() {
        let (_open, mut composer, mut engine) = started("sound");
        let none = set_sound_on(&mut composer, &mut engine, 0.5, start_sound());
        assert_eq!(none, Err(String::from("pick a vocal track first")));
        set_track_on(&mut composer, &mut engine, Some(1)).unwrap();

        assert!(set_sound_on(&mut composer, &mut engine, 0.5, sound(1.5, 50.0, false)).is_err());
        assert!(set_sound_on(&mut composer, &mut engine, 0.5, sound(0.5, -1.0, false)).is_err());
        assert!(set_sound_on(&mut composer, &mut engine, 1.01, sound(0.5, 50.0, false)).is_err());
        assert!(set_sound_on(&mut composer, &mut engine, f32::NAN, sound(0.5, 50.0, false)).is_err());
        let vocal = composer.vocal().unwrap();
        assert_eq!(vocal.guide, START_GUIDE);
        assert_eq!(vocal.sound, start_sound());

        set_sound_on(&mut composer, &mut engine, 0.0, sound(1.0, 0.0, true)).unwrap();
        let vocal = composer.vocal().unwrap();
        assert_eq!(vocal.guide, 0.0);
        assert_eq!(vocal.sound, sound(1.0, 0.0, true));
    }

    #[test]
    fn keeping_and_dropping_takes_loads_and_lets_go_of_them() {
        let (open, mut composer, mut engine) = started("keep");
        let folder = open.vocals_folder().unwrap();
        set_track_on(&mut composer, &mut engine, Some(1)).unwrap();
        let vocal = composer.vocal_mut().unwrap();
        for number in 1..=3 {
            vocal.add_take(number, "Verse").unwrap();
            vocal_takes::write_take(&folder, number, &[0.5; 64], 48_000).unwrap();
        }
        let missing = keep_take_on(&open, &mut composer, &mut engine, 9);
        assert_eq!(missing, Err(String::from("there is no take 9")));

        keep_take_on(&open, &mut composer, &mut engine, 2).unwrap();
        assert_eq!(composer.vocal().unwrap().kept_take("Verse").unwrap().number, 2);
        assert!(composer.loaded_take(2).is_some());
        assert!(composer.loaded_take(1).is_none());

        // A take whose file is gone is never kept.
        std::fs::remove_file(folder.join("3.wav")).unwrap();
        assert!(keep_take_on(&open, &mut composer, &mut engine, 3).is_err());
        assert_eq!(composer.vocal().unwrap().kept_take("Verse").unwrap().number, 2);

        drop_take_on(&open, &mut composer, &mut engine, 2).unwrap();
        assert!(!folder.join("2.wav").exists());
        assert!(composer.vocal().unwrap().kept_take("Verse").is_none());
        assert!(composer.loaded_takes().is_empty());
        let view = view_of(&mut composer);
        let numbers: Vec<u32> = view.sections[0].takes.iter().map(|take| take.number).collect();
        assert_eq!(numbers, vec![1, 3]);
        assert!(view.sections[1].takes.is_empty());

        // Its file already gone, take 3 still drops.
        drop_take_on(&open, &mut composer, &mut engine, 3).unwrap();
        let again = drop_take_on(&open, &mut composer, &mut engine, 3);
        assert_eq!(again, Err(String::from("there is no take 3")));
        let _ = std::fs::remove_dir_all(&open.folders().unwrap().songs);
    }

    #[test]
    fn singing_is_refused_until_everything_it_needs_is_there() {
        let (open, mut composer, mut engine) = started("refused");
        let start = |composer: &mut Composer, engine: &mut Engine, busy: bool, section: usize| {
            start_singing_on(&open, composer, engine, busy, section)
        };
        assert_eq!(start(&mut composer, &mut engine, false, 0), Err(String::from("there is no section 0")));
        let busy = start(&mut composer, &mut engine, true, 1);
        assert_eq!(busy, Err(String::from("the mic is busy listening for words")));
        let no_track = start(&mut composer, &mut engine, false, 1);
        assert_eq!(no_track, Err(String::from("pick a vocal track first")));
        set_track_on(&mut composer, &mut engine, Some(1)).unwrap();
        // The speakers never started in a test.
        let off = start(&mut composer, &mut engine, false, 1);
        assert_eq!(off, Err(String::from("the speakers are off")));
        assert!(!composer.is_singing());

        let none_open = OpenSong::new(None);
        let nowhere = start_singing_on(&none_open, &mut composer, &mut engine, false, 1);
        assert_eq!(nowhere, Err(String::from("open or make a song first")));
    }

    #[test]
    fn a_problem_is_shown_once() {
        let (_open, mut composer, _engine) = started("problem");
        composer.set_vocal_problem(Some(String::from("the disk is full")));
        assert_eq!(view_of(&mut composer).problem, Some(String::from("the disk is full")));
        assert_eq!(view_of(&mut composer).problem, None);
    }
}
