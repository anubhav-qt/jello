// The vocal track in the C++ engine (engine/src/vocal_lane.h,
// docs/design.md#vocals-in-the-engine-approved-and-built-2026-11-06):
// the mic's voice or a kept take plays on one track, bent toward the melody
// by autotune.

use std::ffi::{CStr, c_char, c_int};

use super::{Engine, JelloEngine, READ_CHUNK};
use crate::line_up;

// Room for a device's name, its ending 0 included.
const DEVICE_NAME_BYTES: usize = 256;

// More than a line-up ever keeps: a second at 48 kHz.
const LINE_UP_MOST: usize = 48_000;

// The most takes kept at once (`JELLO_MOST_TAKES`) and autotune's slowest
// speed (`JELLO_AUTOTUNE_SLOWEST_MS`).
pub const MOST_TAKES: usize = 64;
pub const AUTOTUNE_SLOWEST_MS: f32 = 500.0;

unsafe extern "C" {
    fn jello_engine_set_vocal_track(engine: *mut JelloEngine, track: c_int) -> bool;
    fn jello_engine_set_vocal_listening(engine: *mut JelloEngine, listening: bool);
    fn jello_engine_set_live_autotune(engine: *mut JelloEngine, strength: f32, speed_ms: f32) -> bool;
    fn jello_engine_set_vocal_hear_raw(engine: *mut JelloEngine, raw: bool);
    fn jello_engine_set_vocal_heard(engine: *mut JelloEngine, heard: bool);
    fn jello_engine_set_vocal_scale(engine: *mut JelloEngine, notes: c_int) -> bool;
    fn jello_engine_set_guide_level(engine: *mut JelloEngine, level: f32) -> bool;
    fn jello_engine_start_vocal_recording(engine: *mut JelloEngine);
    fn jello_engine_stop_vocal_recording(engine: *mut JelloEngine);
    fn jello_engine_vocal_recording_from(engine: *mut JelloEngine) -> i64;
    fn jello_engine_samples_played(engine: *mut JelloEngine) -> u64;
    fn jello_engine_read_sung(engine: *mut JelloEngine, out: *mut f32, most: c_int) -> c_int;
    fn jello_engine_sung_dropped(engine: *mut JelloEngine) -> u64;
    fn jello_engine_add_take(engine: *mut JelloEngine, samples: *const f32, frames: c_int) -> c_int;
    fn jello_engine_forget_take(engine: *mut JelloEngine, take: c_int);
    fn jello_engine_tidy_takes(engine: *mut JelloEngine);
    fn jello_engine_takes_kept(engine: *mut JelloEngine) -> c_int;
    fn jello_engine_play_take(
        engine: *mut JelloEngine,
        take: c_int,
        from: i64,
        strength: f32,
        speed_ms: f32,
        raw: bool,
    ) -> bool;
    fn jello_engine_stop_take(engine: *mut JelloEngine);
    fn jello_engine_take_in_use(engine: *mut JelloEngine) -> c_int;
    fn jello_engine_vocal_heard_hz(engine: *mut JelloEngine) -> f32;
    fn jello_engine_vocal_tuned_hz(engine: *mut JelloEngine) -> f32;
    fn jello_engine_vocal_latency(engine: *mut JelloEngine) -> c_int;
    fn jello_engine_start_line_up(engine: *mut JelloEngine);
    fn jello_engine_line_up_done(engine: *mut JelloEngine) -> bool;
    fn jello_engine_read_line_up(engine: *mut JelloEngine, out: *mut f32, most: c_int) -> c_int;
    fn jello_engine_line_up_sound(engine: *mut JelloEngine, out: *mut f32, most: c_int) -> c_int;
    fn jello_engine_set_chunk_frames(engine: *mut JelloEngine, frames: c_int) -> bool;
    fn jello_engine_output_device(engine: *mut JelloEngine, name: *mut c_char, length: c_int, bluetooth: *mut bool) -> bool;
    fn jello_engine_input_device(engine: *mut JelloEngine, name: *mut c_char, length: c_int, bluetooth: *mut bool) -> bool;
}

// An open speaker or mic: its name, and whether it is reached over
// Bluetooth, which is too slow to sing along with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenDevice {
    pub name: String,
    pub bluetooth: bool,
}

// What the engine says about one device, or None while it is not open.
fn open_device(
    engine: *mut JelloEngine,
    describe: unsafe extern "C" fn(*mut JelloEngine, *mut c_char, c_int, *mut bool) -> bool,
) -> Option<OpenDevice> {
    let mut name = [0 as c_char; DEVICE_NAME_BYTES];
    let mut bluetooth = false;
    // SAFETY: `engine` points to a live engine, `name` holds
    // DEVICE_NAME_BYTES bytes, which the engine ends with a 0, and
    // `bluetooth` is a live bool.
    let open = unsafe { describe(engine, name.as_mut_ptr(), DEVICE_NAME_BYTES as c_int, &mut bluetooth) };
    if !open {
        return None;
    }
    // SAFETY: the engine wrote a 0-ended name into `name`.
    let text = unsafe { CStr::from_ptr(name.as_ptr()) };
    Some(OpenDevice {
        name: text.to_string_lossy().into_owned(),
        bluetooth,
    })
}

// How autotune bends a voice: how far toward the note, from 0 to 1, and how
// quickly, in ms, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct TakeSound {
    pub strength: f32,
    pub speed_ms: f32,
    pub raw: bool,
}

// What a line-up found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineUp {
    Listening,
    HeardNothing,
    // The round trip from the speakers to the mic, in samples.
    Heard(u64),
}

impl Engine {
    // Makes `track` the vocal track, or none. Returns false for a track
    // that does not exist.
    pub fn set_vocal_track(&mut self, track: Option<usize>) -> bool {
        let number = match track {
            Some(track) => c_int::try_from(track).unwrap_or(c_int::MAX),
            None => -1,
        };
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_vocal_track(self.raw, number) }
    }

    // Whether the mic's voice plays on the vocal track.
    pub fn set_vocal_listening(&mut self, listening: bool) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_vocal_listening(self.raw, listening) };
    }

    pub fn set_live_autotune(&mut self, strength: f32, speed_ms: f32) -> bool {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_live_autotune(self.raw, strength, speed_ms) }
    }

    pub fn set_vocal_hear_raw(&mut self, raw: bool) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_vocal_hear_raw(self.raw, raw) };
    }

    // Whether the live voice reaches the speakers; it is recorded either way.
    pub fn set_vocal_heard(&mut self, heard: bool) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_vocal_heard(self.raw, heard) };
    }

    // The scale's notes as 12 bits, C first.
    pub fn set_vocal_scale(&mut self, notes: u16) -> bool {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_vocal_scale(self.raw, c_int::from(notes)) }
    }

    pub fn set_guide_level(&mut self, level: f32) -> bool {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_guide_level(self.raw, level) }
    }

    pub fn start_vocal_recording(&mut self) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_start_vocal_recording(self.raw) };
    }

    pub fn stop_vocal_recording(&mut self) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_stop_vocal_recording(self.raw) };
    }

    // The engine sample recording started on, or None while not recording.
    pub fn vocal_recording_from(&mut self) -> Option<u64> {
        // SAFETY: `raw` points to a live engine until Drop.
        let from = unsafe { jello_engine_vocal_recording_from(self.raw) };
        u64::try_from(from).ok()
    }

    pub fn samples_played(&mut self) -> u64 {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_samples_played(self.raw) }
    }

    // Takes out the raw voice recorded and not read yet, oldest first.
    pub fn read_sung(&mut self) -> Vec<f32> {
        let mut sung = Vec::new();
        let mut chunk = vec![0.0; READ_CHUNK];
        loop {
            // SAFETY: `raw` points to a live engine until Drop, and `chunk`
            // has room for READ_CHUNK samples.
            let taken = unsafe { jello_engine_read_sung(self.raw, chunk.as_mut_ptr(), READ_CHUNK as c_int) };
            let taken = taken.max(0) as usize;
            sung.extend_from_slice(&chunk[..taken]);
            if taken < READ_CHUNK {
                return sung;
            }
        }
    }

    pub fn sung_dropped(&mut self) -> u64 {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_sung_dropped(self.raw) }
    }

    // Keeps a copy of `samples` as a take, or None when no more fit.
    pub fn add_take(&mut self, samples: &[f32]) -> Option<usize> {
        let frames = c_int::try_from(samples.len()).ok()?;
        // SAFETY: `raw` points to a live engine until Drop, and `samples`
        // holds `frames` floats, copied before this returns.
        let take = unsafe { jello_engine_add_take(self.raw, samples.as_ptr(), frames) };
        usize::try_from(take).ok()
    }

    pub fn forget_take(&mut self, take: usize) {
        let take = c_int::try_from(take).unwrap_or(-1);
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_forget_take(self.raw, take) };
    }

    pub fn tidy_takes(&mut self) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_tidy_takes(self.raw) };
    }

    pub fn takes_kept(&mut self) -> usize {
        // SAFETY: `raw` points to a live engine until Drop.
        let kept = unsafe { jello_engine_takes_kept(self.raw) };
        kept.max(0) as usize
    }

    // Plays `take` from its sample `from`. Returns false for a take not kept
    // or a sound out of range.
    pub fn play_take(&mut self, take: usize, from: u64, sound: TakeSound) -> bool {
        let Ok(take) = c_int::try_from(take) else {
            return false;
        };
        let Ok(from) = i64::try_from(from) else {
            return false;
        };
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_play_take(self.raw, take, from, sound.strength, sound.speed_ms, sound.raw) }
    }

    pub fn stop_take(&mut self) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_stop_take(self.raw) };
    }

    pub fn take_in_use(&mut self) -> Option<usize> {
        // SAFETY: `raw` points to a live engine until Drop.
        let take = unsafe { jello_engine_take_in_use(self.raw) };
        usize::try_from(take).ok()
    }

    // The live voice's pitch before and after autotune, in Hz, or None.
    pub fn vocal_heard_hz(&mut self) -> Option<f32> {
        // SAFETY: `raw` points to a live engine until Drop.
        let hz = unsafe { jello_engine_vocal_heard_hz(self.raw) };
        if hz > 0.0 { Some(hz) } else { None }
    }

    pub fn vocal_tuned_hz(&mut self) -> Option<f32> {
        // SAFETY: `raw` points to a live engine until Drop.
        let hz = unsafe { jello_engine_vocal_tuned_hz(self.raw) };
        if hz > 0.0 { Some(hz) } else { None }
    }

    pub fn vocal_latency(&mut self) -> usize {
        // SAFETY: `raw` points to a live engine until Drop.
        let latency = unsafe { jello_engine_vocal_latency(self.raw) };
        latency.max(0) as usize
    }

    pub fn start_line_up(&mut self) {
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_start_line_up(self.raw) };
    }

    // Where the newest line-up stands. Once it has heard all it listens
    // for, the sweep is looked for in it (line_up.rs).
    pub fn line_up(&mut self) -> LineUp {
        // SAFETY: `raw` points to a live engine until Drop.
        let done = unsafe { jello_engine_line_up_done(self.raw) };
        if !done {
            return LineUp::Listening;
        }
        let heard = self.line_up_heard();
        let sweep = self.line_up_sound();
        match line_up::find_sweep(&heard, &sweep) {
            Some(samples) => LineUp::Heard(samples),
            None => LineUp::HeardNothing,
        }
    }

    // What the newest line-up heard, empty until it is done.
    fn line_up_heard(&mut self) -> Vec<f32> {
        let mut heard = vec![0.0; LINE_UP_MOST];
        // SAFETY: `raw` points to a live engine until Drop, and `heard`
        // holds LINE_UP_MOST floats.
        let count = unsafe { jello_engine_read_line_up(self.raw, heard.as_mut_ptr(), LINE_UP_MOST as c_int) };
        heard.truncate(count.max(0) as usize);
        heard
    }

    // The sweep a line-up plays.
    pub fn line_up_sound(&mut self) -> Vec<f32> {
        let mut sweep = vec![0.0; LINE_UP_MOST];
        // SAFETY: `raw` points to a live engine until Drop, and `sweep`
        // holds LINE_UP_MOST floats.
        let count = unsafe { jello_engine_line_up_sound(self.raw, sweep.as_mut_ptr(), LINE_UP_MOST as c_int) };
        sweep.truncate(count.max(0) as usize);
        sweep
    }

    // The speakers playing now, or None while they are closed.
    pub fn output_device(&mut self) -> Option<OpenDevice> {
        open_device(self.raw, jello_engine_output_device)
    }

    // The mic listening now, or None while it is closed.
    pub fn input_device(&mut self) -> Option<OpenDevice> {
        open_device(self.raw, jello_engine_input_device)
    }

    // How many frames the devices ask for at a time, or None for the
    // system's choice. Takes effect the next time each starts.
    pub fn set_chunk_frames(&mut self, frames: Option<usize>) -> bool {
        let frames = match frames {
            Some(frames) => c_int::try_from(frames).unwrap_or(c_int::MAX),
            None => 0,
        };
        // SAFETY: `raw` points to a live engine until Drop.
        unsafe { jello_engine_set_chunk_frames(self.raw, frames) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch;
    use std::f32::consts::PI;

    const RATE: usize = 48_000;
    // How many samples are fed and rendered at a time, like a mic and the
    // speakers taking turns.
    const STEP: usize = 128;
    const A3: u8 = 57;
    const A3_HZ: f32 = 220.0;
    const C4: u8 = 60;
    const C4_HZ: f32 = 261.6256;
    // A little flat of A3, as a singer might be.
    const FLAT_A3_HZ: f32 = 210.0;
    // Just A, as a scale.
    const ONLY_A: u16 = 1 << 9;

    // A voice-like sound: a note with ten overtones, softer the higher.
    fn voice(hz: f32, samples: usize) -> Vec<f32> {
        let mut sound = Vec::with_capacity(samples);
        for n in 0..samples {
            let time = n as f32 / RATE as f32;
            let mut sample = 0.0;
            for overtone in 1..=10 {
                let k = overtone as f32;
                sample += (2.0 * PI * hz * k * time).sin() / k;
            }
            sound.push(0.2 * sample);
        }
        sound
    }

    fn left_of(stereo: &[f32]) -> Vec<f32> {
        let mut left = Vec::with_capacity(stereo.len() / 2);
        for frame in stereo.chunks(2) {
            left.push(frame[0]);
        }
        left
    }

    // A vocal engine with the guide silent, so only the voice is heard.
    fn vocal_engine() -> Engine {
        let mut engine = Engine::new().unwrap();
        assert!(engine.set_vocal_track(Some(0)));
        assert!(engine.set_guide_level(0.0));
        engine
    }

    // Feeds `sound` as the mic, STEP at a time, rendering as it goes, and
    // gives back the left channel.
    fn sing(engine: &mut Engine, sound: &[f32]) -> Vec<f32> {
        let mut heard = Vec::new();
        for piece in sound.chunks(STEP) {
            engine.feed_capture(piece);
            let rendered = engine.render(piece.len());
            heard.extend(left_of(&rendered));
        }
        heard
    }

    // The pitch near the end of `sound`.
    fn pitch_at_end(sound: &[f32]) -> f32 {
        let frame = &sound[sound.len() - 4096..];
        pitch::hz_of(frame, RATE as u32).expect("the end has a pitch")
    }

    fn cents_apart(a: f32, b: f32) -> f32 {
        (1200.0 * (a / b).log2()).abs()
    }

    #[test]
    fn autotune_pulls_a_flat_voice_onto_the_melody_note() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);

        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        let hz = pitch_at_end(&out);
        assert!(cents_apart(hz, A3_HZ) < 10.0, "came out at {hz} Hz");
        let heard = engine.vocal_heard_hz().unwrap();
        assert!(cents_apart(heard, FLAT_A3_HZ) < 10.0, "heard {heard} Hz");
        let tuned = engine.vocal_tuned_hz().unwrap();
        assert!(cents_apart(tuned, A3_HZ) < 10.0, "tuned to {tuned} Hz");
    }

    #[test]
    fn strength_zero_and_hearing_raw_leave_the_voice_where_it_was() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(0.0, 0.0));
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        assert!(cents_apart(pitch_at_end(&out), FLAT_A3_HZ) < 10.0);

        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        engine.set_vocal_hear_raw(true);
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        assert!(cents_apart(pitch_at_end(&out), FLAT_A3_HZ) < 10.0);
    }

    #[test]
    fn half_strength_goes_half_way() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(0.5, 0.0));
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        let half_way = FLAT_A3_HZ * (A3_HZ / FLAT_A3_HZ).sqrt();
        assert!(cents_apart(pitch_at_end(&out), half_way) < 10.0);
    }

    #[test]
    fn a_melody_typed_an_octave_up_still_pulls_to_the_nearest_octave() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        engine.set_vocal_listening(true);
        engine.note_on(A3 + 12, 100);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        assert!(cents_apart(pitch_at_end(&out), A3_HZ) < 10.0);
    }

    #[test]
    fn with_no_melody_the_scale_is_the_target_and_with_neither_nothing_moves() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        assert!(engine.set_vocal_scale(ONLY_A));
        engine.set_vocal_listening(true);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        assert!(cents_apart(pitch_at_end(&out), A3_HZ) < 10.0);

        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        engine.set_vocal_listening(true);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE));
        assert!(cents_apart(pitch_at_end(&out), FLAT_A3_HZ) < 10.0);
    }

    #[test]
    fn the_newest_held_note_is_the_melody_and_letting_go_goes_back() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, 0.0));
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);
        engine.note_on(C4, 100);
        // A voice between the two, nearer A3: C4 is held newest, so it wins.
        let between = voice(235.0, RATE);
        let out = sing(&mut engine, &between);
        assert!(cents_apart(pitch_at_end(&out), C4_HZ) < 10.0);

        engine.note_off(C4);
        let out = sing(&mut engine, &between);
        assert!(cents_apart(pitch_at_end(&out), A3_HZ) < 10.0);
    }

    #[test]
    fn a_slow_speed_takes_its_time_to_reach_the_note() {
        let mut engine = vocal_engine();
        assert!(engine.set_live_autotune(1.0, AUTOTUNE_SLOWEST_MS));
        engine.set_vocal_listening(true);
        engine.note_on(A3, 100);
        // 120 ms in, a 500 ms glide is still well short of the note.
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE / 4));
        let hz = pitch_at_end(&out);
        assert!(cents_apart(hz, A3_HZ) > 30.0, "already at {hz} Hz");
        assert!(hz > FLAT_A3_HZ, "never moved from {hz} Hz");
    }

    #[test]
    fn the_guide_plays_at_its_level() {
        let mut engine = Engine::new().unwrap();
        engine.note_on(A3, 100);
        let full = left_of(&engine.render(RATE / 10));
        let loudest_full = full.iter().fold(0.0_f32, |most, s| most.max(s.abs()));

        let mut engine = Engine::new().unwrap();
        assert!(engine.set_vocal_track(Some(0)));
        assert!(engine.set_guide_level(0.5));
        engine.note_on(A3, 100);
        let half = left_of(&engine.render(RATE / 10));
        let loudest_half = half.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
        assert!((loudest_half / loudest_full - 0.5).abs() < 0.02);

        let mut engine = vocal_engine();
        engine.note_on(A3, 100);
        let silent = left_of(&engine.render(RATE / 10));
        assert!(silent.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn only_the_vocal_track_carries_the_voice() {
        let mut engine = vocal_engine();
        assert!(engine.set_vocal_track(None));
        engine.set_vocal_listening(true);
        let out = sing(&mut engine, &voice(FLAT_A3_HZ, RATE / 4));
        assert!(out.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn out_of_range_settings_are_refused() {
        let mut engine = Engine::new().unwrap();
        assert!(!engine.set_vocal_track(Some(9)));
        assert!(!engine.set_live_autotune(1.1, 0.0));
        assert!(!engine.set_live_autotune(-0.1, 0.0));
        assert!(!engine.set_live_autotune(f32::NAN, 0.0));
        assert!(!engine.set_live_autotune(1.0, AUTOTUNE_SLOWEST_MS + 1.0));
        assert!(!engine.set_live_autotune(1.0, -1.0));
        assert!(!engine.set_vocal_scale(1 << 12));
        assert!(!engine.set_guide_level(1.5));
        assert!(!engine.set_chunk_frames(Some(16)));
        assert!(!engine.set_chunk_frames(Some(8192)));
        assert!(engine.set_chunk_frames(Some(128)));
        assert!(engine.set_chunk_frames(None));
    }

    #[test]
    fn a_take_plays_on_its_exact_samples_raw_or_bent() {
        // A click at sample 1000 of the take: no note, so bending leaves it.
        let mut samples = vec![0.0; 4000];
        samples[1000] = 0.8;
        let mut engine = vocal_engine();
        let take = engine.add_take(&samples).unwrap();
        let sound = TakeSound { strength: 1.0, speed_ms: 0.0, raw: false };
        assert!(engine.play_take(take, 0, sound));
        let out = left_of(&engine.render(4000));
        let loudest = loudest_place(&out);
        assert_eq!(loudest, 1000);
        assert!((out[1000] - 0.8).abs() < 0.01);

        let mut engine = vocal_engine();
        let take = engine.add_take(&samples).unwrap();
        let raw = TakeSound { strength: 0.0, speed_ms: 0.0, raw: true };
        assert!(engine.play_take(take, 500, raw));
        let out = left_of(&engine.render(4000));
        assert_eq!(loudest_place(&out), 500);
        assert_eq!(out[500], 0.8);
    }

    fn loudest_place(sound: &[f32]) -> usize {
        let mut best = 0;
        for (place, sample) in sound.iter().enumerate() {
            if sample.abs() > sound[best].abs() {
                best = place;
            }
        }
        best
    }

    #[test]
    fn a_take_is_bent_again_each_time_it_plays() {
        let mut engine = vocal_engine();
        engine.note_on(A3, 100);
        let take = engine.add_take(&voice(FLAT_A3_HZ, RATE)).unwrap();

        let bent = TakeSound { strength: 1.0, speed_ms: 0.0, raw: false };
        assert!(engine.play_take(take, 0, bent));
        let out = left_of(&engine.render(RATE / 2));
        assert!(cents_apart(pitch_at_end(&out), A3_HZ) < 10.0);

        let raw = TakeSound { strength: 1.0, speed_ms: 0.0, raw: true };
        assert!(engine.play_take(take, 0, raw));
        let out = left_of(&engine.render(RATE / 2));
        assert!(cents_apart(pitch_at_end(&out), FLAT_A3_HZ) < 10.0);
    }

    #[test]
    fn a_take_stops_at_its_end_or_when_told() {
        let mut engine = vocal_engine();
        let take = engine.add_take(&voice(FLAT_A3_HZ, 1000)).unwrap();
        let raw = TakeSound { strength: 0.0, speed_ms: 0.0, raw: true };
        assert!(engine.play_take(take, 0, raw));
        let out = left_of(&engine.render(2000));
        assert!(out[1000..].iter().all(|s| *s == 0.0));
        assert_eq!(engine.take_in_use(), None);

        assert!(engine.play_take(take, 0, raw));
        engine.render(100);
        assert_eq!(engine.take_in_use(), Some(take));
        engine.stop_take();
        let out = left_of(&engine.render(500));
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(engine.take_in_use(), None);
    }

    #[test]
    fn takes_are_freed_only_once_the_audio_thread_lets_go() {
        let mut engine = vocal_engine();
        let sound = voice(FLAT_A3_HZ, RATE);
        let take = engine.add_take(&sound).unwrap();
        let raw = TakeSound { strength: 0.0, speed_ms: 0.0, raw: true };
        assert!(engine.play_take(take, 0, raw));
        engine.render(100);

        engine.forget_take(take);
        engine.render(100);
        engine.render(100);
        engine.tidy_takes();
        assert_eq!(engine.takes_kept(), 1, "freed while still playing");
        // A forgotten take cannot be played again.
        assert!(!engine.play_take(take, 0, raw));

        engine.stop_take();
        engine.render(100);
        engine.tidy_takes();
        assert_eq!(engine.takes_kept(), 0);
    }

    #[test]
    fn a_take_taken_away_before_its_message_plays_nothing() {
        let mut engine = vocal_engine();
        let take = engine.add_take(&voice(FLAT_A3_HZ, RATE)).unwrap();
        let raw = TakeSound { strength: 0.0, speed_ms: 0.0, raw: true };
        assert!(engine.play_take(take, 0, raw));
        engine.forget_take(take);
        let out = left_of(&engine.render(1000));
        assert!(out.iter().all(|s| *s == 0.0));
        engine.render(100);
        engine.tidy_takes();
        assert_eq!(engine.takes_kept(), 0);
    }

    #[test]
    fn takes_are_capped_and_bad_takes_refused() {
        let mut engine = Engine::new().unwrap();
        assert_eq!(engine.add_take(&[]), None);
        for _ in 0..MOST_TAKES {
            assert!(engine.add_take(&[0.1]).is_some());
        }
        assert_eq!(engine.add_take(&[0.1]), None);
        let raw = TakeSound { strength: 0.0, speed_ms: 0.0, raw: true };
        assert!(!engine.play_take(MOST_TAKES, 0, raw));
        let too_strong = TakeSound { strength: 2.0, speed_ms: 0.0, raw: false };
        assert!(!engine.play_take(0, 0, too_strong));

        engine.forget_take(3);
        engine.render(100);
        engine.render(100);
        assert_eq!(engine.add_take(&[0.1]), Some(3));
    }

    #[test]
    fn recording_keeps_every_sample_from_its_start_silence_included() {
        let mut engine = vocal_engine();
        engine.set_vocal_listening(true);
        engine.render(1000);
        assert_eq!(engine.samples_played(), 1000);
        assert_eq!(engine.vocal_recording_from(), None);
        engine.start_vocal_recording();
        let sound = voice(FLAT_A3_HZ, RATE / 2);
        sing(&mut engine, &sound);
        assert_eq!(engine.vocal_recording_from(), Some(1000));
        assert_eq!(engine.samples_played(), 1000 + RATE as u64 / 2);

        let sung = engine.read_sung();
        assert_eq!(sung.len(), RATE / 2);
        assert_eq!(engine.sung_dropped(), 0);
        // The cushion's first moment is silence, then the voice in order.
        // The voice itself starts on a 0, so both are matched from their
        // first sound.
        let first_sound = sung.iter().position(|s| *s != 0.0).unwrap();
        assert!(first_sound > 0 && first_sound < 1024, "started at {first_sound}");
        let voice_starts = sound.iter().position(|s| *s != 0.0).unwrap();
        let recorded = &sung[first_sound..first_sound + 500];
        let fed = &sound[voice_starts..voice_starts + 500];
        assert_eq!(recorded, fed);

        engine.stop_vocal_recording();
        sing(&mut engine, &sound);
        assert_eq!(engine.vocal_recording_from(), None);
        assert!(engine.read_sung().is_empty());
    }

    #[test]
    fn an_unheard_voice_is_silent_but_still_recorded_and_tracked() {
        let mut engine = vocal_engine();
        engine.set_vocal_heard(false);
        engine.set_vocal_listening(true);
        engine.start_vocal_recording();
        let sound = voice(FLAT_A3_HZ, RATE / 2);
        let out = sing(&mut engine, &sound);
        assert!(out.iter().all(|s| *s == 0.0), "the voice reached the speakers");
        let heard = engine.vocal_heard_hz().unwrap();
        assert!(cents_apart(heard, FLAT_A3_HZ) < 10.0, "heard {heard} Hz");
        let sung = engine.read_sung();
        assert_eq!(sung.len(), RATE / 2);
        assert!(sung.iter().any(|s| *s != 0.0));

        // Heard again, it plays.
        engine.set_vocal_heard(true);
        let out = sing(&mut engine, &sound);
        assert!(out.iter().any(|s| *s != 0.0));
    }

    #[test]
    fn a_line_up_still_plays_its_sweep_while_the_voice_is_unheard() {
        let mut engine = vocal_engine();
        engine.set_vocal_heard(false);
        engine.set_vocal_listening(true);
        engine.start_line_up();
        let out = sing(&mut engine, &vec![0.0; RATE / 5]);
        assert!(out.iter().any(|s| s.abs() > 0.1), "no sweep played");
    }

    #[test]
    fn the_voice_never_runs_dry_when_the_mic_runs_slow_or_fast() {
        for fed in [STEP - 1, STEP + 1] {
            let mut engine = vocal_engine();
            engine.set_vocal_listening(true);
            engine.set_vocal_hear_raw(true);
            engine.start_vocal_recording();
            let sound = voice(FLAT_A3_HZ, fed * 2000);
            for piece in sound.chunks(fed) {
                engine.feed_capture(piece);
                engine.render(STEP);
            }
            // After the first moment, no stretch of silence at all.
            let sung = engine.read_sung();
            let start = sung.iter().position(|s| *s != 0.0).unwrap();
            let mut quiet_run = 0;
            let mut longest_quiet = 0;
            for sample in &sung[start..] {
                if sample.abs() < 1e-6 {
                    quiet_run += 1;
                } else {
                    quiet_run = 0;
                }
                longest_quiet = longest_quiet.max(quiet_run);
            }
            assert!(longest_quiet < 4, "fed {fed}: {longest_quiet} silent samples in a row");
        }
    }

    #[test]
    fn a_line_up_times_the_click_coming_back() {
        let mut engine = vocal_engine();
        engine.set_vocal_listening(true);
        // The mic hears the sweep a fifth as loud, 300 samples after it was
        // played, under quiet hiss.
        engine.start_line_up();
        assert_eq!(engine.line_up(), LineUp::Listening);
        let sweep = engine.line_up_sound();
        assert_eq!(sweep.len(), RATE / 20);
        let played_at = RATE / 20;
        let heard_at = played_at + 300;
        let mut mic = vec![0.001; RATE];
        for (n, sample) in sweep.iter().enumerate() {
            mic[heard_at + n] += 0.2 * sample;
        }
        sing(&mut engine, &mic);
        let LineUp::Heard(samples) = engine.line_up() else {
            panic!("heard nothing");
        };
        // The cushion the lane keeps adds a little.
        assert!(samples >= 300 && samples < 300 + 600, "took {samples}");

        // A second line-up listens afresh and, hearing only hiss, says so.
        engine.start_line_up();
        assert_eq!(engine.line_up(), LineUp::Listening);
        sing(&mut engine, &vec![0.001; RATE]);
        assert_eq!(engine.line_up(), LineUp::HeardNothing);
    }

    #[test]
    fn the_bent_voice_comes_out_a_fixed_time_late() {
        let mut engine = Engine::new().unwrap();
        // Two of the longest cycles moved, 100 Hz at 48 kHz, and a little.
        assert_eq!(engine.vocal_latency(), 2 * 480 + 16);
    }

    // One line-up on the real speakers and mic, in samples.
    fn real_round_trip(chunk_frames: Option<usize>) -> LineUp {
        let mut engine = Engine::new().unwrap();
        assert!(engine.set_chunk_frames(chunk_frames));
        engine.start_audio().unwrap();
        engine.start_capture(None).unwrap();
        assert!(engine.set_vocal_track(Some(0)));
        assert!(engine.set_guide_level(0.0));
        engine.set_vocal_listening(true);
        engine.set_vocal_hear_raw(true);
        // Let both devices settle before the click.
        std::thread::sleep(std::time::Duration::from_millis(500));

        engine.start_line_up();
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let result = engine.line_up();
            if result != LineUp::Listening {
                return result;
            }
        }
        engine.line_up()
    }

    #[test]
    fn closed_devices_say_nothing() {
        let mut engine = Engine::new().unwrap();
        assert_eq!(engine.output_device(), None);
        assert_eq!(engine.input_device(), None);
    }

    // Opens the real speakers and mic, silently, so it only runs by hand:
    // cargo test --lib real_devices_say_their_names -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_devices_say_their_names() {
        let mut engine = Engine::new().unwrap();
        engine.start_audio().unwrap();
        engine.start_capture(None).unwrap();
        let output = engine.output_device().unwrap();
        let input = engine.input_device().unwrap();
        println!("speakers {output:?}, mic {input:?}");
        assert!(!output.name.is_empty());
        assert!(!input.name.is_empty());
        engine.stop_capture();
        assert_eq!(engine.input_device(), None);
    }

    // Plays real sweeps out loud, so it only runs by hand:
    // cargo test --lib real_mic_to_speaker_delay -- --ignored --nocapture
    // It needs headphones held to the mic. On speakers the mic hears its own
    // voice played back, round and round, and the sweep is lost in the howl.
    #[test]
    #[ignore]
    fn real_mic_to_speaker_delay() {
        let shifter_ms = 1000.0 * 976.0 / RATE as f32;
        for chunk_frames in [Some(128), None] {
            for _ in 0..3 {
                let result = real_round_trip(chunk_frames);
                let LineUp::Heard(samples) = result else {
                    println!("chunks {chunk_frames:?}: heard nothing");
                    continue;
                };
                let raw_ms = 1000.0 * samples as f32 / RATE as f32;
                println!(
                    "chunks {chunk_frames:?}: raw {raw_ms:.1} ms, with autotune {:.1} ms",
                    raw_ms + shifter_ms
                );
            }
        }
    }
}

