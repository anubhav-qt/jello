// The song's vocal track (docs/adr/0051-vocals.md): which track it is, how
// loud its typed melody plays as a guide, how autotune bends the voice, and
// the takes sung on each section. A take's sound lives in its own WAV file
// (src/vocal_takes.rs); the song file only names it by number.
//
// In the song file:
//
// [vocal]
// track = 2
// guide = 0.3
// strength = 0.8
// speed_ms = 50
// raw = false
// takes = [
//   { number = 1, section = "Verse", kept = true },
//   { number = 2, section = "Verse", kept = false, strength = 0.5, speed_ms = 50, raw = false },
// ]
//
// Reading is forgiving like the rest of the song file: a value out of range
// takes the new vocal track's, a vocal track on a track the song doesn't
// have, or on drums, is no vocal track, and a take naming a section the song
// doesn't have, or a number used before, is skipped. A section keeps at most
// one kept take, the first.

use toml::{Table, Value};

use crate::engine::{AUTOTUNE_SLOWEST_MS, TakeSound};
use crate::sound_file::{group, read_count, read_f64, read_flag, read_word, start_group, write_flag, write_number};

// The most takes a song keeps, over all its sections.
pub const MOST_SONG_TAKES: usize = 256;

// A new vocal track's: the guide quiet under the voice, and autotune pulling
// most of the way, quickly but not robotically.
pub const START_GUIDE: f32 = 0.3;
pub const START_STRENGTH: f32 = 0.8;
pub const START_SPEED_MS: f32 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub struct SongVocal {
    // From 0. Never a drums track.
    pub track: usize,
    // How loud the melody plays under the voice, from 0 to 1.
    pub guide: f32,
    // How autotune bends every take that has no sound of its own.
    pub sound: TakeSound,
    // In the order they were sung.
    pub takes: Vec<VocalTake>,
}

// One pass sung over a section.
#[derive(Clone, Debug, PartialEq)]
pub struct VocalTake {
    // Its file is "<number>.wav" in the song's Vocals folder. From 1.
    pub number: u32,
    pub section: String,
    // The one take of its section that plays in the song.
    pub kept: bool,
    // Its own bend, or None to follow the vocal track's.
    pub sound: Option<TakeSound>,
}

impl SongVocal {
    pub fn new(track: usize) -> SongVocal {
        SongVocal {
            track,
            guide: START_GUIDE,
            sound: start_sound(),
            takes: Vec::new(),
        }
    }

    // The take kept for `section`, if any.
    pub fn kept_take(&self, section: &str) -> Option<&VocalTake> {
        for take in &self.takes {
            if take.section == section && take.kept {
                return Some(take);
            }
        }
        None
    }

    pub fn take(&self, number: u32) -> Option<&VocalTake> {
        for take in &self.takes {
            if take.number == number {
                return Some(take);
            }
        }
        None
    }

    // How take `take` plays: its own bend, or the track's.
    pub fn sound_of(&self, take: &VocalTake) -> TakeSound {
        match take.sound {
            Some(sound) => sound,
            None => self.sound,
        }
    }

    // A number no take has yet, one past the highest.
    pub fn next_number(&self) -> u32 {
        let mut highest = 0;
        for take in &self.takes {
            if take.number > highest {
                highest = take.number;
            }
        }
        highest + 1
    }

    // Adds take `number` for `section`. A section's first take is kept, so
    // the song plays it until another is picked. Fails when the song has
    // MOST_SONG_TAKES or the number is taken.
    pub fn add_take(&mut self, number: u32, section: &str) -> Result<(), String> {
        if self.takes.len() >= MOST_SONG_TAKES {
            return Err(format!("a song keeps at most {MOST_SONG_TAKES} takes: drop some first"));
        }
        if number < 1 || self.take(number).is_some() {
            return Err(format!("take {number} is already used"));
        }
        let kept = self.kept_take(section).is_none();
        self.takes.push(VocalTake {
            number,
            section: String::from(section),
            kept,
            sound: None,
        });
        Ok(())
    }

    // Makes take `number` the one its section plays, and no other.
    pub fn keep(&mut self, number: u32) -> Result<(), String> {
        let Some(picked) = self.take(number) else {
            return Err(format!("there is no take {number}"));
        };
        let section = picked.section.clone();
        for take in &mut self.takes {
            if take.section != section {
                continue;
            }
            take.kept = take.number == number;
        }
        Ok(())
    }

    // Takes take `number` off the song and gives it back. Its section then
    // keeps none until another is picked.
    pub fn drop_take(&mut self, number: u32) -> Option<VocalTake> {
        let place = self.takes.iter().position(|take| take.number == number)?;
        Some(self.takes.remove(place))
    }

    // Gives take `number` its own bend, or None to follow the track's.
    pub fn set_take_sound(&mut self, number: u32, sound: Option<TakeSound>) -> Result<(), String> {
        if let Some(sound) = sound {
            sound_problem(sound)?;
        }
        for take in &mut self.takes {
            if take.number == number {
                take.sound = sound;
                return Ok(());
            }
        }
        Err(format!("there is no take {number}"))
    }

    pub fn set_sound(&mut self, sound: TakeSound) -> Result<(), String> {
        sound_problem(sound)?;
        self.sound = sound;
        Ok(())
    }

    pub fn set_guide(&mut self, guide: f32) -> Result<(), String> {
        if !(0.0..=1.0).contains(&guide) {
            return Err(String::from("the guide's level goes from 0 to 1"));
        }
        self.guide = guide;
        Ok(())
    }

    // A section was renamed: its takes follow it.
    pub fn rename_section(&mut self, from: &str, to: &str) {
        for take in &mut self.takes {
            if take.section == from {
                take.section = String::from(to);
            }
        }
    }

    // A section was removed: its takes go with it, and are given back so
    // their files can be let go of.
    pub fn forget_section(&mut self, section: &str) -> Vec<VocalTake> {
        let mut forgotten = Vec::new();
        let mut kept = Vec::new();
        for take in self.takes.drain(..) {
            if take.section == section {
                forgotten.push(take);
            } else {
                kept.push(take);
            }
        }
        self.takes = kept;
        forgotten
    }

    // Track `removed` was removed. Returns false if it was the vocal track
    // itself, which leaves no vocal track; a later one moves down.
    pub fn forget_track(&mut self, removed: usize) -> bool {
        if self.track == removed {
            return false;
        }
        if self.track > removed {
            self.track -= 1;
        }
        true
    }
}

pub fn start_sound() -> TakeSound {
    TakeSound {
        strength: START_STRENGTH,
        speed_ms: START_SPEED_MS,
        raw: false,
    }
}

// Why `sound` can't bend a voice, or Ok.
pub fn sound_problem(sound: TakeSound) -> Result<(), String> {
    if !(0.0..=1.0).contains(&sound.strength) {
        return Err(String::from("autotune's strength goes from 0 to 1"));
    }
    if !(0.0..=AUTOTUNE_SLOWEST_MS).contains(&sound.speed_ms) {
        return Err(format!("autotune's speed goes from 0 to {AUTOTUNE_SLOWEST_MS} ms"));
    }
    Ok(())
}

// Writes `vocal` under [vocal].
pub fn write_vocal(text: &mut String, vocal: &SongVocal) {
    start_group(text, "[vocal]");
    write_number(text, "track", vocal.track + 1);
    write_number(text, "guide", vocal.guide);
    write_sound_values(text, vocal.sound);
    if vocal.takes.is_empty() {
        text.push_str("takes = []\n");
        return;
    }
    text.push_str("takes = [\n");
    for take in &vocal.takes {
        let section = Value::String(take.section.clone()).to_string();
        let mut own = String::new();
        if let Some(sound) = take.sound {
            own = format!(
                ", strength = {}, speed_ms = {}, raw = {}",
                sound.strength, sound.speed_ms, sound.raw
            );
        }
        text.push_str(&format!(
            "  {{ number = {}, section = {section}, kept = {}{own} }},\n",
            take.number, take.kept
        ));
    }
    text.push_str("]\n");
}

fn write_sound_values(text: &mut String, sound: TakeSound) {
    write_number(text, "strength", sound.strength);
    write_number(text, "speed_ms", sound.speed_ms);
    write_flag(text, "raw", sound.raw);
}

// The vocal track [vocal] in `table` describes, or None if there is none or
// it names no instrument track. `is_instrument` says whether a track, from
// 0, is one, and `has_section` whether the song has a section by that name.
pub fn read_vocal(
    table: &Table,
    is_instrument: impl Fn(usize) -> bool,
    has_section: impl Fn(&str) -> bool,
) -> Option<SongVocal> {
    let vocal_table = group(table, "vocal")?;
    let track = read_count(vocal_table, "track", 0) as usize;
    if track < 1 {
        return None;
    }
    if !is_instrument(track - 1) {
        return None;
    }

    let mut vocal = SongVocal::new(track - 1);
    let guide = read_f64(vocal_table, "guide", START_GUIDE as f64) as f32;
    if (0.0..=1.0).contains(&guide) {
        vocal.guide = guide;
    }
    vocal.sound = read_sound(vocal_table, start_sound());

    let Some(Value::Array(list)) = vocal_table.get("takes") else {
        return Some(vocal);
    };
    for item in list {
        if vocal.takes.len() == MOST_SONG_TAKES {
            break;
        }
        let Value::Table(entry) = item else {
            continue;
        };
        let Some(take) = read_take(entry, &vocal) else {
            continue;
        };
        if !has_section(&take.section) {
            continue;
        }
        vocal.takes.push(take);
    }
    Some(vocal)
}

// A take of the list, or None if its number or section can't be read or its
// number is used before. It is kept only if its section has no kept take
// before it.
fn read_take(entry: &Table, vocal: &SongVocal) -> Option<VocalTake> {
    let number = read_count(entry, "number", 0);
    if number < 1 {
        return None;
    }
    if vocal.take(number).is_some() {
        return None;
    }
    let section = read_word(entry, "section")?.trim();
    if section.is_empty() {
        return None;
    }
    let mut kept = read_flag(entry, "kept", false);
    if vocal.kept_take(section).is_some() {
        kept = false;
    }

    // Its own bend only if it names one.
    let mut sound = None;
    let names_one = entry.contains_key("strength") || entry.contains_key("speed_ms") || entry.contains_key("raw");
    if names_one {
        sound = Some(read_sound(entry, vocal.sound));
    }
    Some(VocalTake {
        number,
        section: String::from(section),
        kept,
        sound,
    })
}

// The bend `table` says, each value out of range taking `missing`'s.
fn read_sound(table: &Table, missing: TakeSound) -> TakeSound {
    let mut sound = missing;
    let strength = read_f64(table, "strength", missing.strength as f64) as f32;
    if (0.0..=1.0).contains(&strength) {
        sound.strength = strength;
    }
    let speed_ms = read_f64(table, "speed_ms", missing.speed_ms as f64) as f32;
    if (0.0..=AUTOTUNE_SLOWEST_MS).contains(&speed_ms) {
        sound.speed_ms = speed_ms;
    }
    sound.raw = read_flag(table, "raw", missing.raw);
    sound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<SongVocal> {
        let table = text.parse::<Table>().unwrap();
        // Tracks 1 and 2 are instruments, 3 is drums; sections Verse and Chorus.
        read_vocal(&table, |track| track < 2, |name| name == "Verse" || name == "Chorus")
    }

    fn written(vocal: &SongVocal) -> String {
        let mut text = String::new();
        write_vocal(&mut text, vocal);
        text
    }

    #[test]
    fn a_vocal_track_is_written_and_read_back_the_same() {
        let mut vocal = SongVocal::new(1);
        vocal.guide = 0.25;
        vocal.sound = TakeSound {
            strength: 0.5,
            speed_ms: 120.0,
            raw: false,
        };
        vocal.add_take(1, "Verse").unwrap();
        vocal.add_take(2, "Verse").unwrap();
        vocal.add_take(5, "Chorus").unwrap();
        let own = TakeSound {
            strength: 1.0,
            speed_ms: 0.0,
            raw: true,
        };
        vocal.set_take_sound(2, Some(own)).unwrap();

        let text = written(&vocal);
        assert!(text.contains("[vocal]\ntrack = 2\nguide = 0.25\nstrength = 0.5\nspeed_ms = 120\nraw = false\n"));
        assert!(text.contains("  { number = 1, section = \"Verse\", kept = true },\n"));
        assert!(text.contains(
            "  { number = 2, section = \"Verse\", kept = false, strength = 1, speed_ms = 0, raw = true },\n"
        ));
        assert_eq!(read(&text), Some(vocal));
    }

    #[test]
    fn no_vocal_or_one_on_a_missing_or_drums_track_is_none() {
        assert_eq!(read(""), None);
        assert_eq!(read("[vocal]\n"), None);
        assert_eq!(read("[vocal]\ntrack = 0\n"), None);
        assert_eq!(read("[vocal]\ntrack = 3\n"), None);
        assert_eq!(read("[vocal]\ntrack = 9\n"), None);
        assert_eq!(read("[vocal]\ntrack = \"one\"\n"), None);
        assert_eq!(read("[vocal]\ntrack = 1\n"), Some(SongVocal::new(0)));
    }

    #[test]
    fn values_out_of_range_take_a_new_vocal_track_s() {
        let vocal = read("[vocal]\ntrack = 1\nguide = 2\nstrength = -1\nspeed_ms = 501\nraw = \"yes\"\n").unwrap();
        assert_eq!(vocal, SongVocal::new(0));
        let vocal = read("[vocal]\ntrack = 1\nguide = nan\nstrength = nan\nspeed_ms = inf\n").unwrap();
        assert_eq!(vocal, SongVocal::new(0));
    }

    #[test]
    fn takes_that_cannot_be_read_are_skipped_and_one_kept_per_section() {
        let text = "[vocal]\ntrack = 1\ntakes = [\n\
            { number = 1, section = \"Verse\", kept = true },\n\
            { number = 1, section = \"Chorus\", kept = true },\n\
            { number = 2, section = \"Bridge\", kept = true },\n\
            { number = 0, section = \"Verse\" },\n\
            { number = 3 },\n\
            { number = 4, section = \"  \" },\n\
            { number = 5, section = \" Verse \", kept = true },\n\
            { number = 6, section = \"Chorus\", strength = 7 },\n\
            \"seven\",\n\
            ]\n";
        let vocal = read(text).unwrap();
        let numbers: Vec<u32> = vocal.takes.iter().map(|take| take.number).collect();
        assert_eq!(numbers, vec![1, 5, 6]);
        assert!(vocal.takes[0].kept);
        assert!(!vocal.takes[1].kept);
        assert_eq!(vocal.takes[1].section, "Verse");
        // Its own bend names a strength out of range, so that part follows
        // the track's.
        assert_eq!(vocal.takes[2].sound, Some(start_sound()));
        assert_eq!(vocal.kept_take("Chorus"), None);
    }

    #[test]
    fn a_song_keeps_at_most_its_most_takes() {
        let mut text = String::from("[vocal]\ntrack = 1\ntakes = [\n");
        for number in 1..=MOST_SONG_TAKES + 3 {
            text.push_str(&format!("{{ number = {number}, section = \"Verse\" }},\n"));
        }
        text.push_str("]\n");
        let mut vocal = read(&text).unwrap();
        assert_eq!(vocal.takes.len(), MOST_SONG_TAKES);
        assert!(vocal.add_take(9999, "Verse").is_err());
    }

    #[test]
    fn the_first_take_of_a_section_is_kept_and_keeping_another_lets_it_go() {
        let mut vocal = SongVocal::new(0);
        assert_eq!(vocal.next_number(), 1);
        vocal.add_take(1, "Verse").unwrap();
        vocal.add_take(2, "Verse").unwrap();
        vocal.add_take(3, "Chorus").unwrap();
        assert_eq!(vocal.next_number(), 4);
        assert_eq!(vocal.kept_take("Verse").unwrap().number, 1);
        assert_eq!(vocal.kept_take("Chorus").unwrap().number, 3);
        assert!(vocal.add_take(2, "Chorus").is_err());
        assert!(vocal.add_take(0, "Chorus").is_err());

        vocal.keep(2).unwrap();
        assert_eq!(vocal.kept_take("Verse").unwrap().number, 2);
        assert!(!vocal.take(1).unwrap().kept);
        // Another section's kept take stays.
        assert_eq!(vocal.kept_take("Chorus").unwrap().number, 3);
        assert!(vocal.keep(9).is_err());

        let dropped = vocal.drop_take(2).unwrap();
        assert_eq!(dropped.number, 2);
        assert_eq!(vocal.kept_take("Verse"), None);
        assert_eq!(vocal.drop_take(2), None);
    }

    #[test]
    fn a_take_follows_the_track_s_bend_until_it_has_its_own() {
        let mut vocal = SongVocal::new(0);
        vocal.add_take(1, "Verse").unwrap();
        let take = vocal.take(1).unwrap().clone();
        assert_eq!(vocal.sound_of(&take), start_sound());
        let raw = TakeSound {
            strength: 0.0,
            speed_ms: 0.0,
            raw: true,
        };
        vocal.set_take_sound(1, Some(raw)).unwrap();
        let take = vocal.take(1).unwrap().clone();
        assert_eq!(vocal.sound_of(&take), raw);
        vocal.set_take_sound(1, None).unwrap();
        let take = vocal.take(1).unwrap().clone();
        assert_eq!(vocal.sound_of(&take), start_sound());

        let too_strong = TakeSound {
            strength: 1.5,
            speed_ms: 0.0,
            raw: false,
        };
        assert!(vocal.set_take_sound(1, Some(too_strong)).is_err());
        assert!(vocal.set_sound(too_strong).is_err());
        let too_slow = TakeSound {
            strength: 1.0,
            speed_ms: 600.0,
            raw: false,
        };
        assert!(vocal.set_sound(too_slow).is_err());
        assert!(vocal.set_take_sound(7, None).is_err());
        assert!(vocal.set_guide(1.1).is_err());
        assert!(vocal.set_guide(-0.1).is_err());
        assert!(vocal.set_guide(f32::NAN).is_err());
        assert!(vocal.set_guide(0.0).is_ok());
    }

    #[test]
    fn takes_follow_their_section_and_tracks_moving() {
        let mut vocal = SongVocal::new(2);
        vocal.add_take(1, "Verse").unwrap();
        vocal.add_take(2, "Chorus").unwrap();
        vocal.add_take(3, "Verse").unwrap();
        vocal.rename_section("Verse", "Verse 1");
        assert_eq!(vocal.kept_take("Verse 1").unwrap().number, 1);
        assert_eq!(vocal.take(3).unwrap().section, "Verse 1");

        let gone = vocal.forget_section("Verse 1");
        assert_eq!(gone.len(), 2);
        assert_eq!(vocal.takes.len(), 1);

        assert!(vocal.forget_track(3));
        assert_eq!(vocal.track, 2);
        assert!(vocal.forget_track(0));
        assert_eq!(vocal.track, 1);
        assert!(!vocal.forget_track(1));
    }
}
