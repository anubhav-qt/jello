// Finds the line-up sweep in what the mic heard (engine/src/vocal_lane.h):
// how many samples after it was played it came back, for lining up vocal
// takes with the song. It is found by its shape, so room sound louder than
// the sweep itself does not fool it.

// The sweep is matched in this many parts, low to high, and a place
// counts only as much as its worst part: a click or a whistle can look
// like one part of the glide, never all of it.
const PARTS: usize = 4;

// The best match must stand this many times above the typical one. Over a
// half-second search noise alone reaches about 1.2, a loud click 0.9 and
// a faint sweep under louder noise 6.5.
const LEAST_STAND_OUT: f32 = 4.0;

// Energy under this is silence, where nothing can match.
const SILENCE: f32 = 1e-12;

// Where `sweep` starts in `heard`, in samples, or None when it was not
// clearly heard.
pub fn find_sweep(heard: &[f32], sweep: &[f32]) -> Option<u64> {
    if sweep.len() < PARTS || heard.len() < sweep.len() {
        return None;
    }
    if energy_of(sweep) < SILENCE {
        return None;
    }

    let scores = whole_sweep_scores(heard, sweep);
    let mut best_place = 0;
    let mut best_score = 0.0;
    for (place, score) in scores.iter().enumerate() {
        if *score > best_score {
            best_place = place;
            best_score = *score;
        }
    }

    if best_score <= 0.0 {
        return None;
    }
    let typical = typical_score(&scores);
    if best_score < LEAST_STAND_OUT * typical {
        return None;
    }
    Some(best_place as u64)
}

// For each place the sweep could start in `heard`, its worst part's score.
fn whole_sweep_scores(heard: &[f32], sweep: &[f32]) -> Vec<f32> {
    let places = heard.len() - sweep.len() + 1;
    let part_length = sweep.len() / PARTS;
    let mut worst = vec![1.0f32; places];
    for part in 0..PARTS {
        let offset = part * part_length;
        let piece = &sweep[offset..offset + part_length];
        let scores = match_scores(&heard[offset..], piece, places);
        for place in 0..places {
            if scores[place] < worst[place] {
                worst[place] = scores[place];
            }
        }
    }
    worst
}

// How much `heard` looks like `piece`, from -1 to 1, starting at each of
// the first `places` places.
fn match_scores(heard: &[f32], piece: &[f32], places: usize) -> Vec<f32> {
    let piece_size = energy_of(piece).sqrt();
    let mut scores = Vec::with_capacity(places);
    for place in 0..places {
        let window = &heard[place..place + piece.len()];
        let window_energy = energy_of(window);
        let mut score = 0.0;
        if window_energy > SILENCE && piece_size > 0.0 {
            score = dot(window, piece) / (window_energy.sqrt() * piece_size);
        }
        scores.push(score);
    }
    scores
}

fn energy_of(sound: &[f32]) -> f32 {
    dot(sound, sound)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sum = 0.0;
    for (x, y) in a.iter().zip(b) {
        sum += x * y;
    }
    sum
}

// The root of the mean square of all scores.
fn typical_score(scores: &[f32]) -> f32 {
    if scores.is_empty() {
        return 0.0;
    }
    let squares = energy_of(scores);
    (squares / scores.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: usize = 48_000;
    const LISTEN: usize = RATE / 2 + SWEEP;
    const SWEEP: usize = RATE / 20;

    // A rising sweep like the engine's, 500 Hz to 8 kHz.
    fn sweep() -> Vec<f32> {
        let spread = (8000.0f32 / 500.0).ln();
        let seconds = SWEEP as f32 / RATE as f32;
        let mut sound = Vec::with_capacity(SWEEP);
        for n in 0..SWEEP {
            let time = n as f32 / RATE as f32;
            let rise = (time * spread / seconds).exp() - 1.0;
            sound.push(0.5 * (2.0 * PI * 500.0 * seconds / spread * rise).sin());
        }
        sound
    }

    // Even noise from -level to level, the same every run.
    fn noise(level: f32, samples: usize, seed: u32) -> Vec<f32> {
        let mut state = seed;
        let mut sound = Vec::with_capacity(samples);
        for _ in 0..samples {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let even = (state >> 8) as f32 / (1u32 << 24) as f32;
            sound.push(level * (2.0 * even - 1.0));
        }
        sound
    }

    // `noise` with the sweep, made `loudness` times as loud, added at `at`.
    fn heard_with_sweep(at: usize, loudness: f32, noise_level: f32) -> Vec<f32> {
        let mut heard = noise(noise_level, LISTEN, 7);
        for (n, sample) in sweep().iter().enumerate() {
            heard[at + n] += loudness * sample;
        }
        heard
    }

    #[test]
    fn a_clean_sweep_is_found_on_its_exact_sample() {
        let heard = heard_with_sweep(700, 0.5, 0.0);
        assert_eq!(find_sweep(&heard, &sweep()), Some(700));
        let heard = heard_with_sweep(0, 0.5, 0.0);
        assert_eq!(find_sweep(&heard, &sweep()), Some(0));
        let last = LISTEN - SWEEP;
        let heard = heard_with_sweep(last, 0.5, 0.0);
        assert_eq!(find_sweep(&heard, &sweep()), Some(last as u64));
    }

    #[test]
    fn a_faint_sweep_under_louder_room_sound_is_still_found() {
        // The sweep at a fiftieth of its level, peaks of 0.01, under noise
        // reaching 0.03, like the MacBook's mic heard the old click.
        let heard = heard_with_sweep(1500, 0.02, 0.03);
        assert_eq!(find_sweep(&heard, &sweep()), Some(1500));
    }

    #[test]
    fn noise_alone_or_silence_is_heard_as_nothing() {
        for seed in 1..6 {
            let heard = noise(0.1, LISTEN, seed);
            assert_eq!(find_sweep(&heard, &sweep()), None, "seed {seed}");
        }
        assert_eq!(find_sweep(&vec![0.0; LISTEN], &sweep()), None);
    }

    #[test]
    fn a_sweep_buried_far_under_noise_is_not_guessed() {
        let heard = heard_with_sweep(1500, 0.001, 0.3);
        assert_eq!(find_sweep(&heard, &sweep()), None);
    }

    #[test]
    fn a_loud_click_is_not_taken_for_the_sweep() {
        let mut heard = noise(0.01, LISTEN, 3);
        for n in 3000..3240 {
            heard[n] = (2.0 * PI * 1000.0 * n as f32 / RATE as f32).sin();
        }
        assert_eq!(find_sweep(&heard, &sweep()), None);
    }

    #[test]
    fn too_little_heard_or_no_sweep_finds_nothing() {
        assert_eq!(find_sweep(&[0.1; 10], &sweep()), None);
        assert_eq!(find_sweep(&heard_with_sweep(10, 0.5, 0.0), &[]), None);
        assert_eq!(find_sweep(&heard_with_sweep(10, 0.5, 0.0), &[0.0; 100]), None);
    }
}

