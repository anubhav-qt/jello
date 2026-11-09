// Vocal takes on disk (docs/adr/0051-vocals.md): each take is the raw voice
// of one pass, mono, as a 32-bit float WAV named by its number, in a folder
// beside the song file: Songs/Night drive Vocals/3.wav. The song file says
// which section each take belongs to (src/vocal_track.rs). The raw voice is
// all that is kept; autotune bends it again each time it plays.
//
// Everything here works on folders it is given, so the tests can use a
// folder of their own.

use std::fs;
use std::path::{Path, PathBuf};

// What a song's Vocals folder is called after the song's name.
const FOLDER_ENDING: &str = " Vocals";

// The folder song `song`'s takes are kept in, inside the Songs folder.
pub fn folder_of(songs: &Path, song: &str) -> PathBuf {
    songs.join(format!("{song}{FOLDER_ENDING}"))
}

fn path_of(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.wav"))
}

// Writes take `number`'s raw voice into `folder`, made if it is missing.
// The sound goes to a hidden file first, which then takes its place, so a
// crash halfway never leaves half a take.
pub fn write_take(folder: &Path, number: u32, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    if let Err(error) = fs::create_dir_all(folder) {
        return Err(format!("the Vocals folder couldn't be made: {error}"));
    }
    let hidden = folder.join(format!(".{number}.wav"));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&hidden, spec).map_err(|error| error.to_string())?;
    for sample in samples {
        writer.write_sample(*sample).map_err(|error| error.to_string())?;
    }
    writer.finalize().map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&hidden, path_of(folder, number)) {
        return Err(error.to_string());
    }
    Ok(())
}

// Take `number`'s raw voice, mono at `sample_rate`. A take written at
// another rate is stretched to it, keeping its length in seconds.
pub fn read_take(folder: &Path, number: u32, sample_rate: u32) -> Result<Vec<f32>, String> {
    let path = path_of(folder, number);
    let reader = match hound::WavReader::open(&path) {
        Ok(reader) => reader,
        Err(error) => return Err(format!("take {number} couldn't be read: {error}")),
    };
    let spec = reader.spec();
    if spec.channels != 1 {
        return Err(format!("take {number} is not one channel"));
    }
    if spec.sample_format != hound::SampleFormat::Float || spec.bits_per_sample != 32 {
        return Err(format!("take {number} is not a Jello take"));
    }
    let mut samples = Vec::new();
    for sample in reader.into_samples::<f32>() {
        match sample {
            Ok(sample) => samples.push(sample),
            Err(error) => return Err(format!("take {number} couldn't be read: {error}")),
        }
    }
    Ok(stretched(&samples, spec.sample_rate, sample_rate))
}

// Lets take `number`'s file go. A file already gone is fine.
pub fn delete_take(folder: &Path, number: u32) -> Result<(), String> {
    let path = path_of(folder, number);
    if !path.exists() {
        return Ok(());
    }
    if let Err(error) = fs::remove_file(path) {
        return Err(error.to_string());
    }
    Ok(())
}

// The highest take number with a file in `folder`, or 0. A new take takes
// a number past both this and the song's, so it never writes over a file
// left from a take the song no longer names.
pub fn highest_on_disk(folder: &Path) -> u32 {
    let mut highest = 0;
    let Ok(entries) = fs::read_dir(folder) else {
        return highest;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(extension) = path.extension() else {
            continue;
        };
        if extension != "wav" {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Ok(number) = stem.parse::<u32>() else {
            continue;
        };
        if number > highest {
            highest = number;
        }
    }
    highest
}

// Why song `from`'s Vocals folder can't follow it to `to`, or None. Only a
// folder already called `to`'s is in the way; changing only the case of a
// name is fine.
pub fn rename_problem(songs: &Path, from: &str, to: &str) -> Option<String> {
    let from_folder = folder_of(songs, from);
    if !from_folder.exists() {
        return None;
    }
    if from.to_lowercase() == to.to_lowercase() {
        return None;
    }
    if folder_of(songs, to).exists() {
        return Some(format!("A folder called {to}{FOLDER_ENDING} is already in the Songs folder"));
    }
    None
}

// Moves song `from`'s Vocals folder to song `to`'s, if it has one.
pub fn rename_folder(songs: &Path, from: &str, to: &str) -> Result<(), String> {
    if let Some(problem) = rename_problem(songs, from, to) {
        return Err(problem);
    }
    let from_folder = folder_of(songs, from);
    if !from_folder.exists() {
        return Ok(());
    }
    if let Err(error) = fs::rename(from_folder, folder_of(songs, to)) {
        return Err(error.to_string());
    }
    Ok(())
}

// `samples` at `from` a second, at `to` a second instead, each new sample
// read between its two nearest old ones.
fn stretched(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || samples.is_empty() {
        return samples.to_vec();
    }
    let step = from as f64 / to as f64;
    let count = (samples.len() as f64 / step).floor() as usize;
    let last = samples.len() - 1;
    let mut out = Vec::with_capacity(count);
    for place in 0..count {
        let at = place as f64 * step;
        let before = (at.floor() as usize).min(last);
        let after = (before + 1).min(last);
        let between = (at - before as f64) as f32;
        let sample = samples[before] + between * (samples[after] - samples[before]);
        out.push(sample);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // A folder of its own for each test, removed when it ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("jello-vocal-takes-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_take_is_written_and_read_back_on_its_exact_samples() {
        let songs = Scratch::new("exact");
        let folder = folder_of(&songs.0, "Night drive");
        assert_eq!(folder, songs.0.join("Night drive Vocals"));
        let voice = vec![0.0, 0.25, -0.5, 1.5, -1e-7];
        write_take(&folder, 3, &voice, 48_000).unwrap();
        assert!(folder.join("3.wav").exists());
        assert!(!folder.join(".3.wav").exists());
        assert_eq!(read_take(&folder, 3, 48_000).unwrap(), voice);

        // An empty take is fine too.
        write_take(&folder, 4, &[], 48_000).unwrap();
        assert_eq!(read_take(&folder, 4, 48_000).unwrap(), Vec::<f32>::new());
    }

    #[test]
    fn a_take_written_at_another_rate_keeps_its_length() {
        let songs = Scratch::new("rate");
        let folder = folder_of(&songs.0, "Song");
        let voice = vec![0.5; 44_100];
        write_take(&folder, 1, &voice, 44_100).unwrap();
        let read = read_take(&folder, 1, 48_000).unwrap();
        assert_eq!(read.len(), 48_000);
        assert!(read.iter().all(|sample| (*sample - 0.5).abs() < 1e-6));
        assert_eq!(stretched(&[0.0, 1.0], 1, 2), vec![0.0, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn a_missing_or_foreign_file_is_refused() {
        let songs = Scratch::new("foreign");
        let folder = folder_of(&songs.0, "Song");
        assert!(read_take(&folder, 1, 48_000).is_err());

        fs::create_dir_all(&folder).unwrap();
        let stereo = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        hound::WavWriter::create(folder.join("2.wav"), stereo).unwrap().finalize().unwrap();
        assert_eq!(read_take(&folder, 2, 48_000), Err(String::from("take 2 is not one channel")));

        let sixteen_bit = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        hound::WavWriter::create(folder.join("5.wav"), sixteen_bit).unwrap().finalize().unwrap();
        assert_eq!(read_take(&folder, 5, 48_000), Err(String::from("take 5 is not a Jello take")));

        fs::write(folder.join("6.wav"), "not a wav").unwrap();
        assert!(read_take(&folder, 6, 48_000).is_err());
    }

    #[test]
    fn deleting_a_take_lets_its_file_go_and_a_gone_one_is_fine() {
        let songs = Scratch::new("delete");
        let folder = folder_of(&songs.0, "Song");
        write_take(&folder, 1, &[0.1], 48_000).unwrap();
        delete_take(&folder, 1).unwrap();
        assert!(!folder.join("1.wav").exists());
        delete_take(&folder, 1).unwrap();
        delete_take(&folder_of(&songs.0, "Nothing"), 1).unwrap();
    }

    #[test]
    fn the_highest_number_on_disk_skips_other_files() {
        let songs = Scratch::new("highest");
        let folder = folder_of(&songs.0, "Song");
        assert_eq!(highest_on_disk(&folder), 0);
        write_take(&folder, 2, &[0.1], 48_000).unwrap();
        write_take(&folder, 11, &[0.1], 48_000).unwrap();
        fs::write(folder.join("99.txt"), "").unwrap();
        fs::write(folder.join("take.wav"), "").unwrap();
        fs::write(folder.join(".50.wav"), "").unwrap();
        assert_eq!(highest_on_disk(&folder), 11);
    }

    #[test]
    fn the_vocals_folder_follows_its_song_s_new_name() {
        let songs = Scratch::new("rename");
        // A song with no takes has nothing to move.
        rename_folder(&songs.0, "Empty", "Still empty").unwrap();
        assert!(!folder_of(&songs.0, "Still empty").exists());

        write_take(&folder_of(&songs.0, "Old"), 1, &[0.1], 48_000).unwrap();
        rename_folder(&songs.0, "Old", "New").unwrap();
        assert!(!folder_of(&songs.0, "Old").exists());
        assert!(folder_of(&songs.0, "New").join("1.wav").exists());

        // Only the case changing is fine.
        rename_folder(&songs.0, "New", "NEW").unwrap();
        assert!(folder_of(&songs.0, "NEW").join("1.wav").exists());

        // A folder already called the new name is in the way, and nothing moves.
        write_take(&folder_of(&songs.0, "Other"), 1, &[0.1], 48_000).unwrap();
        let problem = Some(String::from("A folder called Other Vocals is already in the Songs folder"));
        assert_eq!(rename_problem(&songs.0, "NEW", "Other"), problem);
        assert!(rename_folder(&songs.0, "NEW", "Other").is_err());
        assert!(folder_of(&songs.0, "NEW").join("1.wav").exists());
    }
}
