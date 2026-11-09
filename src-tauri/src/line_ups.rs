// The line-ups remembered (docs/adr/0051-vocals.md): for each pair of
// speakers and mic, how many samples the sound takes from the engine out of
// the speakers, into the mic and back (src/line_up.rs finds it). Vocal
// takes are shifted back by it. It is the same every time for the same
// devices, so it is measured once and kept in Line-ups.toml in the
// settings folder:
//
//   [[line_up]]
//   speakers = "MacBook Pro Speakers"
//   mic = "MacBook Pro Microphone"
//   round_trip = 3024

use std::fs;
use std::path::Path;

use toml::{Table, Value};

const FILE: &str = "Line-ups.toml";
const LINE_UP: &str = "line_up";
const SPEAKERS: &str = "speakers";
const MIC: &str = "mic";
const ROUND_TRIP: &str = "round_trip";

// The most pairs kept. A new pair past it lets the oldest go.
const MOST_KEPT: usize = 32;

// Longer than any real round trip, in samples: two seconds at 48 kHz. A
// file saying more is not believed.
const LONGEST_ROUND_TRIP: u64 = 96_000;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Remembered {
    speakers: String,
    mic: String,
    round_trip: u64,
}

// The round trip remembered for `speakers` and `mic`, or None.
pub fn remembered(settings: &Path, speakers: &str, mic: &str) -> Option<u64> {
    for kept in read(settings) {
        if kept.speakers == speakers && kept.mic == mic {
            return Some(kept.round_trip);
        }
    }
    None
}

// Remembers `round_trip` for `speakers` and `mic`, in place of what was
// remembered for them.
pub fn remember(settings: &Path, speakers: &str, mic: &str, round_trip: u64) -> Result<(), String> {
    let mut list = Vec::new();
    for kept in read(settings) {
        if kept.speakers == speakers && kept.mic == mic {
            continue;
        }
        list.push(kept);
    }
    list.push(Remembered {
        speakers: String::from(speakers),
        mic: String::from(mic),
        round_trip,
    });
    if list.len() > MOST_KEPT {
        let extra = list.len() - MOST_KEPT;
        list.drain(..extra);
    }

    let mut entries = Vec::new();
    for kept in &list {
        let mut entry = Table::new();
        entry.insert(String::from(SPEAKERS), Value::String(kept.speakers.clone()));
        entry.insert(String::from(MIC), Value::String(kept.mic.clone()));
        entry.insert(String::from(ROUND_TRIP), Value::Integer(kept.round_trip as i64));
        entries.push(Value::Table(entry));
    }
    let mut file = Table::new();
    file.insert(String::from(LINE_UP), Value::Array(entries));

    if let Err(error) = fs::create_dir_all(settings) {
        return Err(error.to_string());
    }
    if let Err(error) = fs::write(settings.join(FILE), file.to_string()) {
        return Err(error.to_string());
    }
    Ok(())
}

// Everything remembered, oldest first. A missing or broken file is none,
// and an entry missing a part or out of range is skipped.
fn read(settings: &Path) -> Vec<Remembered> {
    let mut list = Vec::new();
    let Ok(text) = fs::read_to_string(settings.join(FILE)) else {
        return list;
    };
    let Ok(file) = text.parse::<Table>() else {
        return list;
    };
    let Some(Value::Array(entries)) = file.get(LINE_UP) else {
        return list;
    };
    for entry in entries {
        let Value::Table(entry) = entry else {
            continue;
        };
        let Some(Value::String(speakers)) = entry.get(SPEAKERS) else {
            continue;
        };
        let Some(Value::String(mic)) = entry.get(MIC) else {
            continue;
        };
        let Some(Value::Integer(round_trip)) = entry.get(ROUND_TRIP) else {
            continue;
        };
        let Ok(round_trip) = u64::try_from(*round_trip) else {
            continue;
        };
        if round_trip > LONGEST_ROUND_TRIP {
            continue;
        }
        list.push(Remembered {
            speakers: speakers.clone(),
            mic: mic.clone(),
            round_trip,
        });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("jello-line-ups-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_line_up_is_remembered_for_its_own_devices_only() {
        let settings = Scratch::new("own");
        assert_eq!(remembered(&settings.0, "Speakers", "Mic"), None);
        remember(&settings.0, "Speakers", "Mic", 3024).unwrap();
        remember(&settings.0, "Headphones", "Mic", 4100).unwrap();
        assert_eq!(remembered(&settings.0, "Speakers", "Mic"), Some(3024));
        assert_eq!(remembered(&settings.0, "Headphones", "Mic"), Some(4100));
        assert_eq!(remembered(&settings.0, "Speakers", "Other mic"), None);

        // A new line-up of the same devices takes the old one's place.
        remember(&settings.0, "Speakers", "Mic", 3100).unwrap();
        assert_eq!(remembered(&settings.0, "Speakers", "Mic"), Some(3100));
        assert_eq!(read(&settings.0).len(), 2);
    }

    #[test]
    fn odd_names_are_kept_exactly() {
        let settings = Scratch::new("odd");
        let speakers = "Anu's \"AirPods\" Pro = [ ] # \\ ünï";
        remember(&settings.0, speakers, "", 0).unwrap();
        assert_eq!(remembered(&settings.0, speakers, ""), Some(0));
    }

    #[test]
    fn only_the_newest_pairs_are_kept() {
        let settings = Scratch::new("newest");
        for number in 0..MOST_KEPT + 2 {
            remember(&settings.0, &format!("Speakers {number}"), "Mic", number as u64).unwrap();
        }
        assert_eq!(read(&settings.0).len(), MOST_KEPT);
        assert_eq!(remembered(&settings.0, "Speakers 0", "Mic"), None);
        assert_eq!(remembered(&settings.0, "Speakers 1", "Mic"), None);
        assert_eq!(remembered(&settings.0, "Speakers 2", "Mic"), Some(2));
    }

    #[test]
    fn a_broken_file_or_entry_is_skipped() {
        let settings = Scratch::new("broken");
        fs::create_dir_all(&settings.0).unwrap();
        fs::write(settings.0.join(FILE), "not [ toml").unwrap();
        assert_eq!(remembered(&settings.0, "Speakers", "Mic"), None);

        let text = r#"
            line_up = [
              { speakers = "A", mic = "M", round_trip = -5 },
              { speakers = "B", mic = "M", round_trip = 96001 },
              { speakers = "C", round_trip = 10 },
              { speakers = "D", mic = "M", round_trip = "10" },
              "not a table",
              { speakers = "E", mic = "M", round_trip = 96000 },
            ]
        "#;
        fs::write(settings.0.join(FILE), text).unwrap();
        let kept = read(&settings.0);
        assert_eq!(kept.len(), 1);
        assert_eq!(remembered(&settings.0, "E", "M"), Some(96_000));

        // Remembering over a broken file starts it again.
        remember(&settings.0, "F", "M", 7).unwrap();
        assert_eq!(remembered(&settings.0, "F", "M"), Some(7));
        assert_eq!(remembered(&settings.0, "E", "M"), Some(96_000));
    }
}
