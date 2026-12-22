// Singing over the song (docs/adr/0051-vocals.md). One section loops while
// the mic records; each pass sung becomes a take, its raw voice written to
// the song's Vocals folder (src/vocal_takes.rs) and named in the song file
// (src/vocal_track.rs). A section's first take is the one it plays.
//
// The voice reaches the engine a round trip late: out of the speakers, into
// the singer's ears, out of their mouth and back in through the mic. A
// line-up measures that once for each pair of devices (src/line_ups.rs), and
// every pass is cut that much later, so the take lines up with the song.
//
// Whether the singer hears their own voice while singing depends on that
// round trip too: a voice heard more than LIVE_MOST_MS late is worse than
// none, so then it is only recorded, and tuned when the take plays.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::arrange::{self, SectionTake};
use crate::compose::Composer;
use crate::engine::{Engine, TakeSound};
use crate::song_file::MOST_ARRANGED;
use crate::vocal_takes;
use crate::vocal_track::MOST_SONG_TAKES;

// The latest a voice may come back and still be heard while singing.
pub const LIVE_MOST_MS: f64 = 20.0;

// A pass whose loudest sample is under this held no voice, so it makes no
// take: about -50 dB, under a quiet room through a laptop mic.
pub const SILENT_PASS: f32 = 0.003;

// How the singer hears their own voice while singing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hearing {
    // Bent by autotune as they sing.
    Tuned,
    // As it is; it is tuned when the take plays.
    Raw,
    // Not at all, only recorded; it is tuned when the take plays.
    Unheard,
}

// One section looping while the mic records.
pub struct Singing {
    // The section sung, by name, as its takes name it.
    section: String,
    // The song's Vocals folder.
    folder: PathBuf,
    // One pass, and the round trip, in samples.
    pass_length: u64,
    round_trip: u64,
    // How many passes the arrangement plays.
    passes: usize,
    // The raw voice recorded and not cut into takes yet, starting `sung_from`
    // samples after the recording started.
    sung: Vec<f32>,
    sung_from: u64,
    // The next pass to cut.
    next_pass: usize,
    // The takes made so far, by number.
    made: Vec<u32>,
    hearing: Hearing,
    // Whether singing opened the mic, so it closes it again.
    opened_mic: bool,
    bluetooth: bool,
}

impl Singing {
    pub fn section(&self) -> &str {
        &self.section
    }

    pub fn made(&self) -> &[u32] {
        &self.made
    }

    pub fn hearing(&self) -> Hearing {
        self.hearing
    }

    pub fn bluetooth(&self) -> bool {
        self.bluetooth
    }
}

// How the voice is heard live, for a voice that comes back `round_trip`
// samples late, or None before a line-up. Autotune adds `tuning_latency`.
pub fn hearing_for(round_trip: Option<u64>, tuning_latency: u64, sample_rate: u32) -> Hearing {
    let Some(round_trip) = round_trip else {
        return Hearing::Unheard;
    };
    let most = (LIVE_MOST_MS * f64::from(sample_rate) / 1000.0) as u64;
    if round_trip + tuning_latency <= most {
        return Hearing::Tuned;
    }
    if round_trip <= most {
        return Hearing::Raw;
    }
    Hearing::Unheard
}

// Sends how the live voice is heard to `engine`, bent like `sound` when
// tuned.
fn send_hearing(engine: &mut Engine, hearing: Hearing, sound: TakeSound) {
    match hearing {
        Hearing::Tuned => {
            engine.set_vocal_heard(true);
            engine.set_vocal_hear_raw(sound.raw);
            engine.set_live_autotune(sound.strength, sound.speed_ms);
        }
        Hearing::Raw => {
            engine.set_vocal_heard(true);
            engine.set_vocal_hear_raw(true);
        }
        Hearing::Unheard => {
            engine.set_vocal_heard(false);
        }
    }
}

// What singing needs besides the song.
pub struct SingingSetup {
    // The song's Vocals folder, where each pass is written.
    pub folder: PathBuf,
    // The line-up's, in samples.
    pub round_trip: u64,
    // Whether the mic was opened for singing, so finishing closes it.
    pub opened_mic: bool,
    // Whether the speakers or the mic are Bluetooth, too slow to sing with.
    pub bluetooth: bool,
}

// Starts singing section `place` over and over, each pass recorded as
// `setup` says. The mic must be open.
pub fn start(composer: &mut Composer, engine: &mut Engine, place: usize, setup: SingingSetup) -> Result<(), String> {
    let Some(vocal) = composer.vocal() else {
        return Err(String::from("pick a vocal track first"));
    };
    let Some(section) = composer.sections().get(place) else {
        return Err(format!("there is no section {}", place + 1));
    };
    let room = MOST_SONG_TAKES.saturating_sub(vocal.takes.len());
    if room == 0 {
        return Err(format!("a song keeps at most {MOST_SONG_TAKES} takes: drop some first"));
    }
    let section = section.name.clone();
    let sound = vocal.sound;
    let passes = room.min(MOST_ARRANGED);
    let arrangement = vec![place; passes];
    // No take plays while a new one is sung.
    arrange::play_these(composer, engine, &arrangement, Vec::new(), true)?;
    let Some(player) = composer.arranging() else {
        return Err(String::from("the section didn't start"));
    };
    let Some((_, pass_length)) = player.use_span(0) else {
        return Err(String::from("the section didn't start"));
    };

    let hearing = hearing_for(Some(setup.round_trip), engine.vocal_latency() as u64, engine.sample_rate());
    send_hearing(engine, hearing, sound);
    engine.set_vocal_listening(true);
    composer.set_vocal_problem(None);
    composer.set_singing(Some(Singing {
        section,
        folder: setup.folder,
        pass_length,
        round_trip: setup.round_trip,
        passes,
        sung: Vec::new(),
        sung_from: 0,
        next_pass: 0,
        made: Vec::new(),
        hearing,
        opened_mic: setup.opened_mic,
        bluetooth: setup.bluetooth,
    }));
    Ok(())
}

// Takes the voice recorded since the last time and cuts each whole pass into
// a take. Returns the takes made just now. A problem keeping one stops the
// singing and says why.
pub fn keep_singing(composer: &mut Composer, engine: &mut Engine) -> Result<Vec<u32>, String> {
    let Some(mut singing) = composer.set_singing(None) else {
        return Ok(Vec::new());
    };
    singing.sung.extend(engine.read_sung());
    let mut made = Vec::new();
    let mut result = cut_passes(composer, engine, &mut singing, &mut made);
    if result.is_ok() && engine.sung_dropped() > 0 {
        result = Err(String::from("some of the voice came too fast to keep: sing the section again"));
    }
    composer.set_singing(Some(singing));
    if let Err(problem) = result {
        arrange::stop(composer, engine);
        return Err(problem);
    }
    Ok(made)
}

// Stops recording, cuts the last whole passes into takes and closes the mic
// if singing opened it. Gives the takes made just now. Nothing happens when
// no one is singing. The arrangement stopping does this.
pub fn finish(composer: &mut Composer, engine: &mut Engine) -> Result<Vec<u32>, String> {
    let Some(mut singing) = composer.set_singing(None) else {
        return Ok(Vec::new());
    };
    engine.stop_vocal_recording();
    singing.sung.extend(engine.read_sung());
    let mut made = Vec::new();
    let result = cut_passes(composer, engine, &mut singing, &mut made);
    engine.set_vocal_listening(false);
    engine.set_vocal_heard(true);
    if singing.opened_mic {
        engine.stop_capture();
    }
    result?;
    Ok(made)
}

// Cuts every whole pass in `singing.sung` into a take, adding the numbers to
// `made`. A pass's voice starts a round trip after the pass does.
fn cut_passes(composer: &mut Composer, engine: &mut Engine, singing: &mut Singing, made: &mut Vec<u32>) -> Result<(), String> {
    while singing.next_pass < singing.passes {
        let pass_start = singing.next_pass as u64 * singing.pass_length + singing.round_trip;
        let pass_end = pass_start + singing.pass_length;
        let sung_end = singing.sung_from + singing.sung.len() as u64;
        if sung_end < pass_end {
            return Ok(());
        }
        let from = (pass_start - singing.sung_from) as usize;
        let to = (pass_end - singing.sung_from) as usize;
        let pass = singing.sung[from..to].to_vec();
        singing.sung.drain(..to);
        singing.sung_from = pass_end;
        singing.next_pass += 1;
        if let Some(number) = keep_pass(composer, engine, singing, &pass)? {
            singing.made.push(number);
            made.push(number);
        }
    }
    Ok(())
}

// Keeps `pass` as a new take of the section sung, unless it held no voice,
// and loads it to play if it is the one its section keeps.
fn keep_pass(composer: &mut Composer, engine: &mut Engine, singing: &Singing, pass: &[f32]) -> Result<Option<u32>, String> {
    if loudest(pass) < SILENT_PASS {
        return Ok(None);
    }
    let Some(vocal) = composer.vocal_mut() else {
        return Err(String::from("the vocal track is gone"));
    };
    let mut number = vocal.next_number();
    let after_files = vocal_takes::highest_on_disk(&singing.folder) + 1;
    if after_files > number {
        number = after_files;
    }
    vocal_takes::write_take(&singing.folder, number, pass, engine.sample_rate())?;
    if let Err(problem) = vocal.add_take(number, &singing.section) {
        let _ = vocal_takes::delete_take(&singing.folder, number);
        return Err(problem);
    }
    let mut is_kept = false;
    if let Some(kept) = vocal.kept_take(&singing.section) {
        is_kept = kept.number == number;
    }
    if is_kept {
        let Some(take) = engine.add_take(pass) else {
            return Err(String::from("the engine holds no more takes"));
        };
        composer.take_loaded(number, take);
    }
    Ok(Some(number))
}

fn loudest(samples: &[f32]) -> f32 {
    let mut loudest = 0.0f32;
    for sample in samples {
        loudest = loudest.max(sample.abs());
    }
    loudest
}

// Lets go of every take loaded in the engine.
pub fn forget_loaded(composer: &mut Composer, engine: &mut Engine) {
    let loaded: Vec<(u32, usize)> = composer.loaded_takes().to_vec();
    for (number, take) in loaded {
        composer.take_unloaded(number);
        engine.forget_take(take);
    }
    engine.tidy_takes();
}

// Lets go of every loaded take that is not the one its section keeps,
// except take `except`.
pub fn forget_unkept(composer: &mut Composer, engine: &mut Engine, except: Option<u32>) {
    let loaded: Vec<(u32, usize)> = composer.loaded_takes().to_vec();
    for (number, take) in loaded {
        if Some(number) == except {
            continue;
        }
        let mut kept = false;
        if let Some(vocal) = composer.vocal() {
            if let Some(found) = vocal.take(number) {
                kept = found.kept;
            }
        }
        if kept {
            continue;
        }
        composer.take_unloaded(number);
        engine.forget_take(take);
    }
    engine.tidy_takes();
}

// Loads take `number` from `folder` into the engine, if it isn't loaded,
// and gives its engine number.
pub fn load_take(composer: &mut Composer, engine: &mut Engine, folder: &Path, number: u32) -> Result<usize, String> {
    if let Some(take) = composer.loaded_take(number) {
        return Ok(take);
    }
    let voice = vocal_takes::read_take(folder, number, engine.sample_rate())?;
    let Some(take) = engine.add_take(&voice) else {
        return Err(format!("take {number} couldn't be loaded: it is empty, or the engine holds no more"));
    };
    composer.take_loaded(number, take);
    Ok(take)
}

// Loads each section's kept take from `folder`, after letting go of every
// take loaded before. Every take that loads stays; the first problem is
// given back.
pub fn load_kept_takes(composer: &mut Composer, engine: &mut Engine, folder: &Path) -> Result<(), String> {
    forget_loaded(composer, engine);
    let Some(vocal) = composer.vocal() else {
        return Ok(());
    };
    let mut kept = Vec::new();
    for take in &vocal.takes {
        if take.kept {
            kept.push(take.number);
        }
    }
    let mut first_problem = None;
    for number in kept {
        if let Err(problem) = load_take(composer, engine, folder, number) {
            if first_problem.is_none() {
                first_problem = Some(problem);
            }
        }
    }
    match first_problem {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

// Plays take `number`'s section once, with that take, loading it from
// `folder` if it must.
pub fn play_take(composer: &mut Composer, engine: &mut Engine, folder: &Path, number: u32) -> Result<(), String> {
    let Some(vocal) = composer.vocal() else {
        return Err(String::from("pick a vocal track first"));
    };
    let Some(found) = vocal.take(number) else {
        return Err(format!("there is no take {number}"));
    };
    let sound = vocal.sound_of(found);
    let section = found.section.clone();
    let Some(place) = composer.sections().iter().position(|each| each.name == section) else {
        return Err(format!("take {number}'s section is gone"));
    };
    arrange::stop(composer, engine);
    forget_unkept(composer, engine, Some(number));
    let take = load_take(composer, engine, folder, number)?;
    let mut takes = vec![None; composer.sections().len()];
    takes[place] = Some(SectionTake { take, sound });
    arrange::play_these(composer, engine, &[place], takes, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::fs;
    use std::time::Instant;

    use crate::engine::LineUp;
    use crate::song_file::{BeatNote, SectionLayer, Song, SongLayer, SongLoop, SongSection};
    use crate::song_session::{open_loop_of, song_now};
    use crate::sound_profile::SoundProfile;
    use crate::vocal_track::SongVocal;

    const RATE: u32 = 48_000;
    // How much is rendered at a time, like the speakers asking.
    const STEP: usize = 128;
    // A bar at 120 beats a minute.
    const BAR: u64 = 96_000;
    // How far into each pass the singer sings, as they hear it, and for how
    // long.
    const SUNG_AT: u64 = 1000;
    const SUNG_FOR: u64 = 64;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("jello-vocal-session-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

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

    // Verse then Chorus, a bar each, over a held A3 on track 0, the vocal
    // track.
    fn song() -> Song {
        let mut song = Song::new(&SoundProfile::new());
        song.tempo = 120;
        let held = BeatNote {
            note: 57,
            start: 0.0,
            end: 4.0,
        };
        song.looped = Some(SongLoop {
            bars: 1,
            layers: vec![SongLayer {
                track: 0,
                bars: 1,
                volume: 80,
                playing: true,
                notes: vec![held],
            }],
        });
        song.sections = vec![section("Verse"), section("Chorus")];
        song.arrangement = vec![0, 1];
        song.vocal = Some(SongVocal::new(0));
        song
    }

    fn setup(folder: &Path, round_trip: u64) -> SingingSetup {
        SingingSetup {
            folder: folder.to_path_buf(),
            round_trip,
            opened_mic: false,
            bluetooth: false,
        }
    }

    fn opened(song: &Song) -> (Composer, Engine) {
        let mut engine = Engine::new().unwrap();
        let composer = Composer::opened(&mut engine, song, Instant::now());
        open_loop_of(&mut engine, song).unwrap();
        engine.render(512);
        (composer, engine)
    }

    // A room where the mic hears the speakers `delay` samples late.
    struct Room {
        air: VecDeque<f32>,
    }

    impl Room {
        fn new(delay: usize) -> Room {
            Room {
                air: VecDeque::from(vec![0.0; delay]),
            }
        }

        // Renders a step, and the mic hears what was played `delay` ago.
        fn step(&mut self, engine: &mut Engine) {
            let mut heard = Vec::new();
            for _ in 0..STEP {
                heard.push(self.air.pop_front().unwrap());
            }
            engine.feed_capture(&heard);
            let played = engine.render(STEP);
            for frame in played.chunks(2) {
                self.air.push_back(frame[0]);
            }
        }
    }

    // A line-up in a room with speakers `delay` samples from the mic.
    fn line_up_in(engine: &mut Engine, delay: usize) -> u64 {
        let mut room = Room::new(delay);
        engine.set_vocal_heard(false);
        engine.set_vocal_listening(true);
        engine.start_line_up();
        for _ in 0..1000 {
            room.step(engine);
            match engine.line_up() {
                LineUp::Listening => {}
                LineUp::HeardNothing => panic!("the line-up heard nothing"),
                LineUp::Heard(round_trip) => {
                    engine.set_vocal_listening(false);
                    return round_trip;
                }
            }
        }
        panic!("the line-up never ended");
    }

    // Sings the first `passes` passes of the section playing, SUNG_AT into
    // each as heard from the speakers, which the mic hears `delay` samples
    // later, and stays quiet through `played` passes and a little more,
    // cutting takes as the app's tick does.
    fn sing(composer: &mut Composer, engine: &mut Engine, passes: u64, played: u64, delay: u64) {
        let total = played * BAR + 2 * delay + 20 * STEP as u64;
        let mut now = 0;
        let mut steps = 0;
        while now < total {
            let mut mic = Vec::new();
            for sample in now..now + STEP as u64 {
                let mut voice = 0.0;
                if sample >= delay {
                    let heard_at = sample - delay;
                    let pass = heard_at / BAR;
                    let into = heard_at % BAR;
                    if pass < passes && into >= SUNG_AT && into < SUNG_AT + SUNG_FOR {
                        voice = 0.5;
                    }
                }
                mic.push(voice);
            }
            engine.feed_capture(&mic);
            engine.render(STEP);
            now += STEP as u64;
            steps += 1;
            if steps % 16 == 0 {
                keep_singing(composer, engine).unwrap();
                arrange::keep_playing(composer, engine);
            }
        }
    }

    fn first_sound(samples: &[f32]) -> Option<usize> {
        samples.iter().position(|sample| sample.abs() > 0.1)
    }

    #[test]
    fn each_pass_sung_becomes_a_take_lined_up_with_its_section() {
        let songs = Scratch::new("passes");
        let folder = songs.0.join("Song Vocals");
        let delay = 3000;
        let (mut composer, mut engine) = opened(&song());
        let round_trip = line_up_in(&mut engine, delay);
        assert!(round_trip >= delay as u64, "round trip {round_trip}");

        start(&mut composer, &mut engine, 1, setup(&folder, round_trip)).unwrap();
        assert_eq!(composer.singing().unwrap().hearing(), Hearing::Unheard);
        sing(&mut composer, &mut engine, 3, 3, delay as u64);
        arrange::stop(&mut composer, &mut engine);
        assert!(!composer.is_singing());
        assert_eq!(composer.take_vocal_problem(), None);

        let vocal = composer.vocal().unwrap();
        let mut numbers = Vec::new();
        for take in &vocal.takes {
            assert_eq!(take.section, "Chorus");
            numbers.push(take.number);
        }
        assert_eq!(numbers, vec![1, 2, 3]);
        assert_eq!(vocal.kept_take("Chorus").unwrap().number, 1);
        assert!(vocal.kept_take("Verse").is_none());
        // Only the kept take waits in the engine.
        assert!(composer.loaded_take(1).is_some());
        assert!(composer.loaded_take(2).is_none());

        for number in numbers {
            let take = vocal_takes::read_take(&folder, number, RATE).unwrap();
            assert_eq!(take.len() as u64, BAR);
            let sung_at = first_sound(&take).unwrap() as i64;
            let off = sung_at - SUNG_AT as i64;
            assert!(off.abs() <= 2, "take {number} is {off} samples off");
        }
    }

    #[test]
    fn a_quiet_pass_makes_no_take_and_a_half_pass_is_let_go() {
        let songs = Scratch::new("quiet");
        let folder = songs.0.join("Song Vocals");
        let delay = 1000;
        let (mut composer, mut engine) = opened(&song());
        let round_trip = line_up_in(&mut engine, delay);
        start(&mut composer, &mut engine, 0, setup(&folder, round_trip)).unwrap();
        // One pass sung, two quiet ones, and half of a fourth.
        sing(&mut composer, &mut engine, 1, 3, delay as u64);
        for _ in 0..(BAR / 2) as usize / STEP {
            engine.render(STEP);
        }
        keep_singing(&mut composer, &mut engine).unwrap();
        arrange::stop(&mut composer, &mut engine);
        let vocal = composer.vocal().unwrap();
        assert_eq!(vocal.takes.len(), 1);
        assert!(folder.join("1.wav").exists());
        assert!(!folder.join("2.wav").exists());
    }

    #[test]
    fn a_new_take_never_writes_over_a_file_the_song_no_longer_names() {
        let songs = Scratch::new("over");
        let folder = songs.0.join("Song Vocals");
        vocal_takes::write_take(&folder, 7, &[0.25], RATE).unwrap();
        let (mut composer, mut engine) = opened(&song());
        let round_trip = line_up_in(&mut engine, 500);
        start(&mut composer, &mut engine, 0, setup(&folder, round_trip)).unwrap();
        sing(&mut composer, &mut engine, 1, 1, 500);
        arrange::stop(&mut composer, &mut engine);
        assert_eq!(composer.vocal().unwrap().takes[0].number, 8);
        assert_eq!(vocal_takes::read_take(&folder, 7, RATE).unwrap(), vec![0.25]);
    }

    #[test]
    fn opening_a_song_loads_only_its_kept_takes() {
        let songs = Scratch::new("open");
        let folder = songs.0.join("Song Vocals");
        let mut song = song();
        let vocal = song.vocal.as_mut().unwrap();
        vocal.add_take(1, "Verse").unwrap();
        vocal.add_take(2, "Verse").unwrap();
        vocal.add_take(3, "Chorus").unwrap();
        vocal.keep(2).unwrap();
        for number in 1..=3 {
            vocal_takes::write_take(&folder, number, &[0.5; 100], RATE).unwrap();
        }
        let (mut composer, mut engine) = opened(&song);
        load_kept_takes(&mut composer, &mut engine, &folder).unwrap();
        assert!(composer.loaded_take(1).is_none());
        assert!(composer.loaded_take(2).is_some());
        assert!(composer.loaded_take(3).is_some());
        assert_eq!(engine.takes_kept(), 2);

        // Loading again lets go of the ones before.
        fs::remove_file(folder.join("3.wav")).unwrap();
        let problem = load_kept_takes(&mut composer, &mut engine, &folder).unwrap_err();
        assert!(problem.starts_with("take 3 couldn't be read"), "{problem}");
        assert!(composer.loaded_take(2).is_some());
        assert!(composer.loaded_take(3).is_none());
        assert_eq!(composer.loaded_takes().len(), 1);

        forget_loaded(&mut composer, &mut engine);
        assert!(composer.loaded_takes().is_empty());
    }

    #[test]
    fn singing_needs_a_vocal_track_a_section_and_room() {
        let songs = Scratch::new("needs");
        let folder = songs.0.join("Song Vocals");
        let mut song = song();
        song.vocal = None;
        let (mut composer, mut engine) = opened(&song);
        let none = start(&mut composer, &mut engine, 0, setup(&folder, 0));
        assert_eq!(none, Err(String::from("pick a vocal track first")));

        composer.set_vocal(Some(SongVocal::new(0)));
        let missing = start(&mut composer, &mut engine, 2, setup(&folder, 0));
        assert_eq!(missing, Err(String::from("there is no section 3")));

        let vocal = composer.vocal_mut().unwrap();
        for number in 1..=MOST_SONG_TAKES as u32 {
            vocal.add_take(number, "Verse").unwrap();
        }
        let full = start(&mut composer, &mut engine, 0, setup(&folder, 0));
        assert_eq!(full, Err(String::from("a song keeps at most 256 takes: drop some first")));
        assert!(!composer.is_singing());
    }

    #[test]
    fn the_kept_take_plays_on_time_in_a_render_and_a_section_without_one_is_silent() {
        let songs = Scratch::new("render");
        let folder = songs.0.join("Song Vocals");
        let delay = 2000;
        let mut song = song();
        // Only the voice is heard.
        song.vocal.as_mut().unwrap().guide = 0.0;
        let (mut composer, mut engine) = opened(&song);
        let round_trip = line_up_in(&mut engine, delay);
        start(&mut composer, &mut engine, 0, setup(&folder, round_trip)).unwrap();
        sing(&mut composer, &mut engine, 1, 1, delay as u64);
        arrange::stop(&mut composer, &mut engine);

        let mut sung = song_now(&composer, &mut engine);
        // Raw, so the voice comes out as it went in.
        sung.vocal.as_mut().unwrap().sound.raw = true;
        let (samples, rate) = arrange::render(&sung, Some(&folder)).unwrap();
        assert_eq!(rate, RATE);
        let left: Vec<f32> = samples.chunks(2).map(|frame| frame[0]).collect();
        let verse = &left[..BAR as usize];
        let chorus = &left[BAR as usize..2 * BAR as usize];
        let sung_at = verse.iter().position(|sample| sample.abs() > 0.01).unwrap() as i64;
        assert!((sung_at - SUNG_AT as i64).abs() <= 2, "the voice plays at {sung_at}");
        assert!(chorus.iter().all(|sample| sample.abs() < 0.01));

        // With no Vocals folder, a kept take can't be found.
        let missing = arrange::render(&sung, None);
        assert_eq!(missing, Err(String::from("the Vocals folder couldn't be found")));
    }

    #[test]
    fn the_voice_is_heard_live_only_when_it_comes_back_soon_enough() {
        // 20 ms at 48 kHz is 960 samples.
        assert_eq!(hearing_for(None, 0, RATE), Hearing::Unheard);
        assert_eq!(hearing_for(Some(500), 460, RATE), Hearing::Tuned);
        assert_eq!(hearing_for(Some(500), 461, RATE), Hearing::Raw);
        assert_eq!(hearing_for(Some(960), 976, RATE), Hearing::Raw);
        assert_eq!(hearing_for(Some(961), 0, RATE), Hearing::Unheard);
        // This Mac's speakers and mic: 63 ms.
        assert_eq!(hearing_for(Some(3024), 976, RATE), Hearing::Unheard);
    }
}
