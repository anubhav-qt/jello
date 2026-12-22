// Sampled instruments (docs/design.md#sampler): recordings of a real
// instrument, kept as folders in Music/Jello/Instruments. A folder holds
// either an SFZ file, which says which recording plays which notes, or
// WAV, FLAC or OGG files named by the note they were recorded at (C4.wav,
// F#2.flac) or by the drum they are (kick.wav, closed hat.wav).
//
// Reading one takes a while, so it is done once and kept: every engine
// that plays an instrument shares the one read. The recordings are turned
// into what the engine plays: 48,000 frames a second, one or two channels,
// at most MOST_LAYERS velocity layers, each cut to 15 seconds unless it loops,
// and the whole instrument made as loud as the others. A note recorded more
// than once keeps up to MOST_REPEATS of them, which take turns, so a note
// played again never sounds exactly the same. One hit recorded by several
// microphones is mixed into one recording. The recordings of keys
// coming up and of the pedal are kept beside the notes
// (docs/adr/0048-the-grand-piano.md).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use lewton::inside_ogg::OggStreamReader;
use lewton::samples::InterleavedSamples;
use lewton::VorbisError;

use crate::drums::{gm_notes_of, pad_named};

// The engine plays at 48,000 frames a second, so every recording is turned
// into that.
pub const SAMPLE_RATE: u32 = 48000;

// A medium hit: the velocity layer a drum kit's pads play, and the one that
// sets how loud an instrument is.
const MEDIUM_VELOCITY: u8 = 80;

// The most velocity layers kept of each note, spread evenly from the softest
// to the hardest: each layer of a piano's is about 135 MB in memory, and laptop
// keys can only pick one at a time.
const MOST_LAYERS: usize = 6;

// The most repeats kept of each note at each touch: enough that the ear can't
// follow them round, few enough to stay small in memory.
const MOST_REPEATS: usize = 6;

// How long a recording that plays once is kept, and how long it fades out
// over where it is cut, so a low piano note, still ringing there, dies away.
const LONGEST_SECONDS: u64 = 15;
const CUT_FADE_MS: u64 = 1000;

// A recording that plays once and is still louder than this share of its
// peak where it stops (60 dB down) was cut while it sounded. It fades out
// over its last quarter, at most CUT_FADE_MS, so it never ends in a click.
const STILL_SOUNDS: f32 = 0.001;
const STOP_FADE_PART: usize = 4;
const STOP_LOOK_FRAMES: usize = 240;

// How long a recording fades in when its start is skipped, so starting it
// partway through never clicks.
const SKIPPED_START_FADE_FRAMES: usize = 48;

// How loud an instrument's loudest frame is made, just under full.
const PEAK: f32 = 0.9;

// How deep SFZ files can #include one another.
const MOST_INCLUDES: usize = 8;

// The size of a WAV file's plain format chunk, and the other sizes hound
// reads.
const PLAIN_FORMAT_BYTES: usize = 16;
const KNOWN_FORMAT_BYTES: [usize; 2] = [18, 40];

// The files that hold recordings.
const AUDIO_EXTENSIONS: [&str; 3] = ["wav", "flac", "ogg"];

// One recording and the notes it plays (`JelloSampleZone` in
// engine/include/jello_engine.h).
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub lowest: u8,
    pub highest: u8,
    // The note it was recorded at, and how far off that it is, in cents.
    pub root: u8,
    pub tune_cents: f32,
    // The touches it was recorded for, from 1 to 127, and when it plays.
    pub lowest_touch: u8,
    pub highest_touch: u8,
    pub trigger: Trigger,
    // For a release: how many decibels quieter it starts for each second the
    // note sounded, and the share of its loudness a soft touch takes away.
    pub fade_db_per_second: f32,
    pub touch_share: f32,
    // 1 or 2; in stereo left and right take turns.
    pub channels: u16,
    // Shared by every zone that plays the same recording the same way.
    pub frames: Arc<Vec<f32>>,
    // How loud it plays: every frame times this.
    pub gain: f32,
    // Where its loop starts and ends, in frames; the same for none.
    pub loop_start: u64,
    pub loop_end: u64,
}

impl Zone {
    pub fn frame_count(&self) -> u64 {
        self.frames.len() as u64 / u64::from(self.channels)
    }

    // Its loudest frame, as it plays.
    pub fn peak(&self) -> f32 {
        let mut loudest: f32 = 0.0;
        for sample in self.frames.iter() {
            loudest = loudest.max(sample.abs());
        }
        loudest * self.gain
    }

    fn plays_touch(&self, touch: u8) -> bool {
        self.lowest_touch <= touch && touch <= self.highest_touch
    }
}

// When a recording plays (`JELLO_TRIGGER_` in engine/include/jello_engine.h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trigger {
    Attack,
    Release,
    PedalDown,
    PedalUp,
}

impl Trigger {
    pub fn number(self) -> i32 {
        match self {
            Trigger::Attack => 0,
            Trigger::Release => 1,
            Trigger::PedalDown => 2,
            Trigger::PedalUp => 3,
        }
    }
}

// An instrument as the engine plays it.
#[derive(Debug, PartialEq)]
pub struct Instrument {
    pub zones: Vec<Zone>,
}

impl Instrument {
    // Every zone that starts `note`, soft to hard with their repeats: what a
    // drum pad on `note` plays.
    pub fn zones_on(&self, note: u8) -> Vec<&Zone> {
        let mut found = Vec::new();
        for zone in &self.zones {
            if zone.trigger != Trigger::Attack {
                continue;
            }
            if zone.lowest <= note && note <= zone.highest {
                found.push(zone);
            }
        }
        found
    }
}

// Where an instrument is, as the screen and the agent are told.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Read,
    Loading,
    // It can't be read, and why.
    Failed(String),
    // Nothing has asked for it yet.
    Unread,
}

// Every instrument read so far, by name, and those being read now.
struct Library {
    folder: Option<PathBuf>,
    read: HashMap<String, Arc<Instrument>>,
    loading: HashSet<String>,
    failed: HashMap<String, String>,
    // Called once an instrument read in the background is ready.
    on_loaded: Option<Arc<dyn Fn() + Send + Sync>>,
}

fn library() -> &'static Mutex<Library> {
    static LIBRARY: OnceLock<Mutex<Library>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        Mutex::new(Library {
            folder: None,
            read: HashMap::new(),
            loading: HashSet::new(),
            failed: HashMap::new(),
            on_loaded: None,
        })
    })
}

// Makes `folder` the one instruments are read from. The app does this as
// it starts.
pub fn set_folder(folder: PathBuf) {
    library().lock().unwrap().folder = Some(folder);
}

// The folder instruments are read from, if it is known.
pub fn folder() -> Option<PathBuf> {
    library().lock().unwrap().folder.clone()
}

// Calls `hook` each time an instrument read in the background is ready
// (or has failed), on the thread that read it.
pub fn on_loaded(hook: impl Fn() + Send + Sync + 'static) {
    library().lock().unwrap().on_loaded = Some(Arc::new(hook));
}

// The instruments in the folder, by name, in order, ignoring case.
pub fn list() -> Vec<String> {
    let folder = library().lock().unwrap().folder.clone();
    let Some(folder) = folder else {
        return Vec::new();
    };
    names_in(&folder)
}

// The name of every instrument in `folder`: each folder in it that isn't
// hidden, in name order with upper and lower case together, and none if
// the folder can't be read.
pub fn names_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        names.push(name);
    }
    names.sort_by_key(|name| name.to_lowercase());
    names
}

// Where instrument `name`'s folder is, in Instruments or put away in the
// archive, if the Instruments folder is known and the name stays inside it.
// The folder may not exist.
pub fn folder_of(name: &str) -> Option<PathBuf> {
    if !is_plain_name(name) {
        return None;
    }
    let folder = library().lock().unwrap().folder.clone()?;
    Some(place_of(&folder, name))
}

// Where instrument `name` is kept: in `folder`, or else put away in
// Archive/Instruments beside it. Songs still play an instrument that is put
// away, but nothing lists it.
fn place_of(folder: &Path, name: &str) -> PathBuf {
    let listed = folder.join(name);
    if listed.is_dir() {
        return listed;
    }
    let Some(jello) = folder.parent() else {
        return listed;
    };
    let put_away = jello.join("Archive").join("Instruments").join(name);
    if put_away.is_dir() {
        return put_away;
    }
    listed
}

// Lets instrument `name` be read again if it failed, say once its files
// are fixed. Picking an instrument does this.
pub fn try_again(name: &str) {
    library().lock().unwrap().failed.remove(name);
}

// Where instrument `name` is now.
pub fn status(name: &str) -> Status {
    let library = library().lock().unwrap();
    if library.read.contains_key(name) {
        return Status::Read;
    }
    if library.loading.contains(name) {
        return Status::Loading;
    }
    if let Some(why) = library.failed.get(name) {
        return Status::Failed(why.clone());
    }
    Status::Unread
}

// Instrument `name`, read now if it is not read yet, or why it can't be.
pub fn load(name: &str) -> Result<Arc<Instrument>, String> {
    let folder = {
        let library = library().lock().unwrap();
        if let Some(found) = library.read.get(name) {
            return Ok(found.clone());
        }
        library.folder.clone()
    };
    let Some(folder) = folder else {
        return Err(String::from("the Instruments folder can't be found"));
    };
    let result = read_named(&folder, name);
    let mut library = library().lock().unwrap();
    match result {
        Ok(instrument) => {
            let instrument = Arc::new(instrument);
            library.read.insert(String::from(name), instrument.clone());
            Ok(instrument)
        }
        Err(why) => {
            library.failed.insert(String::from(name), why.clone());
            Err(why)
        }
    }
}

// Instrument `name` if it is read, or None while it is read on another
// thread, started now if it isn't yet. None too for one that failed.
pub fn load_in_background(name: &str) -> Option<Arc<Instrument>> {
    let mut shelf = library().lock().unwrap();
    if let Some(found) = shelf.read.get(name) {
        return Some(found.clone());
    }
    if shelf.loading.contains(name) {
        return None;
    }
    if shelf.failed.contains_key(name) {
        return None;
    }
    let folder = shelf.folder.clone()?;
    shelf.loading.insert(String::from(name));

    drop(shelf);
    let name = String::from(name);
    thread::spawn(move || {
        let result = read_named(&folder, &name);
        // The thread holds the instrument until the hook has run, so
        // let_go_of_unused can't free it before the engine takes it.
        let mut ready = None;
        let hook = {
            let mut library = library().lock().unwrap();
            library.loading.remove(&name);
            match result {
                Ok(instrument) => {
                    let instrument = Arc::new(instrument);
                    library.read.insert(name, instrument.clone());
                    ready = Some(instrument);
                }
                Err(why) => {
                    library.failed.insert(name, why);
                }
            }
            library.on_loaded.clone()
        };
        if let Some(hook) = hook {
            hook();
        }
        drop(ready);
    });
    None
}

// Lets go of every instrument read that no engine plays any more, so its
// memory is freed. Reading it again takes a while.
pub fn let_go_of_unused() {
    let mut library = library().lock().unwrap();
    library.read.retain(|_, instrument| Arc::strong_count(instrument) > 1);
}

// Instrument `name` from `folder`, or why it can't be read.
fn read_named(folder: &Path, name: &str) -> Result<Instrument, String> {
    if !is_plain_name(name) {
        return Err(format!("there is no instrument called {name}"));
    }
    let path = place_of(folder, name);
    if !path.is_dir() {
        return Err(format!("there is no instrument called {name}"));
    }
    read_instrument(&path)
}

// A name that stays inside the folder: no slashes, and not "." or "..".
fn is_plain_name(name: &str) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    if name.contains('/') || name.contains('\\') {
        return false;
    }
    name != "." && name != ".."
}

// One recording an instrument plays, and how, before it is read.
#[derive(Clone, Debug, PartialEq)]
struct Region {
    sample: PathBuf,
    lowest: u8,
    highest: u8,
    root: u8,
    tune_cents: f32,
    // The velocities it was recorded for, and when it plays.
    lowest_touch: u8,
    highest_touch: u8,
    trigger: Trigger,
    // How many decibels quieter a release starts for each second the note
    // sounded (rt_decay), and how much velocity moves it (amp_veltrack).
    fade_db_per_second: f32,
    touch_share: f32,
    // How much louder or quieter it plays, as a gain.
    gain: f32,
    // From the SFZ file: loop it, play it once, or as the file says.
    looping: Looping,
    loop_points: Option<(u64, u64)>,
    // How long the loop's end blends into its start, in seconds, so going
    // round is never heard; 0 for not at all.
    loop_crossfade: f64,
    // Where in the recording it starts and ends, in frames; None for its
    // end.
    offset: u64,
    end: Option<u64>,
    // Its place among the note's repeats: the SFZ file's seq_position, then
    // its lorand.
    sequence: u32,
    random_from: f64,
    // Other microphones' recordings of the same hit, mixed into this one.
    mixed_with: Vec<Region>,
}

impl Region {
    // Whether `other` plays the same recording from start to end the same way,
    // so one copy of its frames does for both.
    fn plays_the_same_frames(&self, other: &Region) -> bool {
        if self.sample != other.sample || self.mixed_with != other.mixed_with {
            return false;
        }
        if !self.mixed_with.is_empty() && self.gain != other.gain {
            return false;
        }
        if self.offset != other.offset || self.end != other.end {
            return false;
        }
        if self.looping != other.looping || self.loop_points != other.loop_points {
            return false;
        }
        self.loop_crossfade == other.loop_crossfade
    }

    // Whether `other` is this same hit through another microphone, so the two
    // sound at once and can be mixed: the same touches and turn, tuned alike,
    // and neither one looping.
    fn sounds_with(&self, other: &Region) -> bool {
        if !self.is_same_turn(other) {
            return false;
        }
        if self.root != other.root || self.tune_cents != other.tune_cents {
            return false;
        }
        self.looping != Looping::Loops && other.looping != Looping::Loops
    }

    fn is_same_turn(&self, other: &Region) -> bool {
        if !self.is_same_layer(other) {
            return false;
        }
        self.sequence == other.sequence && self.random_from == other.random_from
    }

    fn is_same_layer(&self, other: &Region) -> bool {
        self.lowest_touch == other.lowest_touch && self.highest_touch == other.highest_touch
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Looping {
    Loops,
    Once,
    AsRecorded,
}

// The instrument in `folder`.
pub fn read_instrument(folder: &Path) -> Result<Instrument, String> {
    let regions = match first_sfz_in(folder) {
        Some(sfz) => with_few_layers(read_sfz(&sfz)?),
        None => regions_from_names(folder)?,
    };
    if regions.is_empty() {
        return Err(format!("{} has no recordings Jello can play", folder_name(folder)));
    }

    let recordings = decode_all(&regions)?;
    let mut zones: Vec<Zone> = Vec::new();
    let mut made: Vec<&Region> = Vec::new();
    for region in &regions {
        let same = made.iter().position(|other| region.plays_the_same_frames(other));
        let zone = match same {
            Some(place) => zone_sharing(region, &zones[place]),
            None => whole_zone_of(region, &recordings),
        };
        made.push(region);
        zones.push(zone);
    }
    make_as_loud(&mut zones);
    Ok(Instrument { zones })
}

// The zone `region` plays, with its other microphones mixed in.
fn whole_zone_of(region: &Region, recordings: &HashMap<PathBuf, Recording>) -> Zone {
    let mut zone = zone_of(region, &recordings[&region.sample]);
    for other in &region.mixed_with {
        zone = mixed(zone, zone_of(other, &recordings[&other.sample]));
    }
    zone
}

// Every recording `regions` name, read on as many threads as there are
// cores, since an instrument can have hundreds.
fn decode_all(regions: &[Region]) -> Result<HashMap<PathBuf, Recording>, String> {
    let mut paths = HashSet::new();
    for region in regions {
        paths.insert(&region.sample);
        for other in &region.mixed_with {
            paths.insert(&other.sample);
        }
    }
    let paths: Vec<&PathBuf> = paths.into_iter().collect();
    let threads = thread::available_parallelism().map_or(1, |count| count.get());
    let share = paths.len().div_ceil(threads).max(1);

    let results: Vec<Result<Vec<(PathBuf, Recording)>, String>> = thread::scope(|scope| {
        let mut workers = Vec::new();
        for some_paths in paths.chunks(share) {
            workers.push(scope.spawn(move || {
                let mut decoded = Vec::new();
                for path in some_paths {
                    decoded.push(((*path).clone(), decode(path)?));
                }
                Ok(decoded)
            }));
        }
        let mut results = Vec::new();
        for worker in workers {
            match worker.join() {
                Ok(result) => results.push(result),
                Err(_) => results.push(Err(String::from("reading a recording crashed"))),
            }
        }
        results
    });

    let mut recordings = HashMap::new();
    for result in results {
        for (path, recording) in result? {
            recordings.insert(path, recording);
        }
    }
    Ok(recordings)
}

// `regions` with at most MOST_LAYERS velocity layers of each group of notes,
// and at most MOST_REPEATS of each layer. The layers kept meet with no gaps,
// from velocity 1 to 127, so every touch plays one. Only the notes have
// layers: a key coming up or the pedal keep the velocities their file gives.
fn with_few_layers(regions: Vec<Region>) -> Vec<Region> {
    let mut kept = Vec::new();
    let mut groups: Vec<((u8, u8), Vec<Region>)> = Vec::new();
    for region in regions {
        if region.trigger != Trigger::Attack {
            kept.push(region);
            continue;
        }
        let notes = (region.lowest, region.highest);
        match groups.iter_mut().find(|(group_notes, _)| *group_notes == notes) {
            Some((_, group)) => group.push(region),
            None => groups.push((notes, vec![region])),
        }
    }

    let mut notes = Vec::new();
    for (_, mut group) in groups {
        group.sort_by(|a, b| {
            let layers = (a.lowest_touch, a.highest_touch).cmp(&(b.lowest_touch, b.highest_touch));
            let sequences = a.sequence.cmp(&b.sequence);
            layers.then(sequences).then(a.random_from.total_cmp(&b.random_from))
        });
        let chosen = evenly_chosen(rising(layers_of(group)));
        let mut next_touch = 1;
        let last = chosen.len() - 1;
        for (place, layer) in chosen.into_iter().enumerate() {
            let lowest_touch = next_touch;
            let mut highest_touch = layer[0].highest_touch;
            if place == last {
                highest_touch = 127;
            }
            next_touch = highest_touch.saturating_add(1);
            for mut region in layer {
                region.lowest_touch = lowest_touch;
                region.highest_touch = highest_touch;
                notes.push(region);
            }
        }
    }
    notes.extend(kept);
    notes
}

// One group of notes' `regions`, sorted by touch and then by turn, as layers,
// each its repeats in turn. The microphones of one hit become one region, and
// a second recording for the same turn that can't be mixed in is left out.
fn layers_of(regions: Vec<Region>) -> Vec<Vec<Region>> {
    let mut layers: Vec<Vec<Region>> = Vec::new();
    for region in regions {
        let Some(layer) = layers.last_mut() else {
            layers.push(vec![region]);
            continue;
        };
        let last = layer.len() - 1;
        if !layer[last].is_same_layer(&region) {
            layers.push(vec![region]);
        } else if layer[last].is_same_turn(&region) {
            if layer[last].sounds_with(&region) {
                layer[last].mixed_with.push(region);
            }
        } else if layer.len() < MOST_REPEATS {
            layer.push(region);
        }
    }
    layers
}

// `layers`, sorted by touch, without the ones that end no harder than one
// before them: layers may overlap in a file, and those have no touch left.
fn rising(layers: Vec<Vec<Region>>) -> Vec<Vec<Region>> {
    let mut hardest = 0;
    let mut kept = Vec::new();
    for layer in layers {
        if layer[0].highest_touch > hardest {
            hardest = layer[0].highest_touch;
            kept.push(layer);
        }
    }
    kept
}

// At most MOST_LAYERS of `layers`, the first, the last and those evenly
// between them.
fn evenly_chosen(layers: Vec<Vec<Region>>) -> Vec<Vec<Region>> {
    if layers.len() <= MOST_LAYERS {
        return layers;
    }
    let last = layers.len() - 1;
    let mut chosen = Vec::new();
    for turn in 0..MOST_LAYERS {
        chosen.push(layers[turn * last / (MOST_LAYERS - 1)].clone());
    }
    chosen
}

fn folder_name(folder: &Path) -> String {
    match folder.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => folder.to_string_lossy().to_string(),
    }
}

// The first SFZ file in `folder` by name, or None.
fn first_sfz_in(folder: &Path) -> Option<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if extension_of(&path) == "sfz" {
            found.push(path);
        }
    }
    found.sort();
    found.into_iter().next()
}

fn extension_of(path: &Path) -> String {
    match path.extension() {
        Some(extension) => extension.to_string_lossy().to_lowercase(),
        None => String::new(),
    }
}

// The regions of a folder of recordings named by note or drum. Drums come
// first. Each note's recording plays the notes from halfway to the one
// below it to halfway to the one above.
fn regions_from_names(folder: &Path) -> Result<Vec<Region>, String> {
    let entries = fs::read_dir(folder).map_err(|error| error.to_string())?;
    let mut drums = Vec::new();
    let mut notes = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !AUDIO_EXTENSIONS.contains(&extension_of(&path).as_str()) {
            continue;
        }
        let Some(stem) = path.file_stem() else {
            continue;
        };
        let stem = stem.to_string_lossy().to_string();
        if let Some(pad) = pad_named(&stem) {
            let note = gm_notes_of(pad)[0];
            drums.push(plain_region(path, note, note, note));
        } else if let Some(note) = note_in_name(&stem) {
            notes.push((note, path));
        }
    }
    drums.sort_by_key(|region| region.root);
    notes.sort_by_key(|(note, _)| *note);
    notes.dedup_by_key(|(note, _)| *note);

    let mut regions = drums;
    for (place, (root, path)) in notes.iter().enumerate() {
        let mut lowest = 0;
        if place > 0 {
            let below = notes[place - 1].0;
            lowest = (below + root) / 2 + 1;
        }
        let mut highest = 127;
        if place + 1 < notes.len() {
            let above = notes[place + 1].0;
            highest = (root + above) / 2;
        }
        regions.push(plain_region(path.clone(), lowest, highest, *root));
    }
    Ok(regions)
}

fn plain_region(sample: PathBuf, lowest: u8, highest: u8, root: u8) -> Region {
    Region {
        sample,
        lowest,
        highest,
        root,
        tune_cents: 0.0,
        lowest_touch: 1,
        highest_touch: 127,
        trigger: Trigger::Attack,
        fade_db_per_second: 0.0,
        touch_share: 0.0,
        gain: 1.0,
        looping: Looping::AsRecorded,
        loop_points: None,
        loop_crossfade: 0.0,
        offset: 0,
        end: None,
        sequence: 1,
        random_from: 0.0,
        mixed_with: Vec::new(),
    }
}

// The note a file is named by, from the last word of its name that is a
// note: "Piano C4" and "piano_c#4" are both. None if no word is.
fn note_in_name(stem: &str) -> Option<u8> {
    let words: Vec<&str> = stem.split([' ', '_', '-', '.']).collect();
    for word in words.iter().rev() {
        if let Some(note) = note_named(word) {
            return Some(note);
        }
    }
    // "C-1" is split by its dash, so it is tried whole too.
    note_named(stem)
}

// The MIDI number of a note name, middle C being C4 = 60: a letter, a
// sharp (# or s) or flat (b), then the octave, from -1 to 9. Case does not
// matter. None for anything else, or a note past 127.
pub fn note_named(name: &str) -> Option<u8> {
    let lower = name.trim().to_lowercase();
    let mut chars = lower.chars();
    let letter = chars.next()?;
    let mut semitone: i32 = match letter {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let mut rest: &str = &lower[1..];
    if rest.starts_with('#') || rest.starts_with('s') {
        semitone += 1;
        rest = &rest[1..];
    } else if rest.starts_with('b') {
        semitone -= 1;
        rest = &rest[1..];
    }
    let octave: i32 = rest.parse().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let note = (octave + 1) * 12 + semitone;
    if !(0..=127).contains(&note) {
        return None;
    }
    Some(note as u8)
}

// A key number in an SFZ file: a number or a note name.
fn key_of(value: &str) -> Option<u8> {
    if let Ok(number) = value.trim().parse::<i32>() {
        if (0..=127).contains(&number) {
            return Some(number as u8);
        }
        return None;
    }
    note_named(value)
}

// The SFZ file at `path` read into regions. Only the parts Jello plays are
// read: which recording, its notes and the note it was recorded at, the
// velocities it is for, its tuning and volume, its loop and where it starts
// and ends, and whether it plays as a key comes up or the pedal moves. Its
// repeats, by seq_position or lorand, are kept for the notes and the pedal; a
// key coming up keeps only the first.
fn read_sfz(path: &Path) -> Result<Vec<Region>, String> {
    let mut defines = Vec::new();
    let folder = path.parent().unwrap_or(Path::new("."));
    let text = sfz_text(path, folder, &mut defines, 0)?;

    let mut control: HashMap<String, String> = HashMap::new();
    let mut global: HashMap<String, String> = HashMap::new();
    let mut master: HashMap<String, String> = HashMap::new();
    let mut group: HashMap<String, String> = HashMap::new();
    let mut region: Option<HashMap<String, String>> = None;
    let mut heading = String::new();
    let mut regions = Vec::new();

    for part in sfz_parts(&text) {
        match part {
            SfzPart::Heading(name) => {
                if let Some(finished) = region.take() {
                    let merged = merged_opcodes(&[&global, &master, &group, &finished]);
                    if let Some(made) = region_of(&merged, &control, folder) {
                        regions.push(made);
                    }
                }
                if name == "global" {
                    global.clear();
                    master.clear();
                    group.clear();
                } else if name == "master" {
                    master.clear();
                    group.clear();
                } else if name == "group" {
                    group.clear();
                } else if name == "region" {
                    region = Some(HashMap::new());
                }
                heading = name;
            }
            SfzPart::Opcode(name, value) => {
                if heading == "control" {
                    control.insert(name, value);
                } else if heading == "global" {
                    global.insert(name, value);
                } else if heading == "master" {
                    master.insert(name, value);
                } else if heading == "group" {
                    group.insert(name, value);
                } else if heading == "region" {
                    if let Some(opcodes) = region.as_mut() {
                        opcodes.insert(name, value);
                    }
                }
            }
        }
    }
    if let Some(finished) = region.take() {
        let merged = merged_opcodes(&[&global, &master, &group, &finished]);
        if let Some(made) = region_of(&merged, &control, folder) {
            regions.push(made);
        }
    }
    Ok(regions)
}

// The opcodes of every level, the later ones winning.
fn merged_opcodes(levels: &[&HashMap<String, String>]) -> HashMap<String, String> {
    let mut merged = HashMap::new();
    for level in levels {
        for (name, value) in level.iter() {
            merged.insert(name.clone(), value.clone());
        }
    }
    merged
}

// The region a set of opcodes makes, or None for one Jello leaves out.
fn region_of(opcodes: &HashMap<String, String>, control: &HashMap<String, String>, folder: &Path) -> Option<Region> {
    let sample = opcodes.get("sample")?;

    // A keyswitch only ever stays on its default.
    if let (Some(needed), Some(default)) = (opcodes.get("sw_last"), opcodes.get("sw_default")) {
        if key_of(needed) != key_of(default) {
            return None;
        }
    }

    let trigger = trigger_of(opcodes)?;
    let from_pedal = trigger == Trigger::PedalDown || trigger == Trigger::PedalUp;
    if !from_pedal {
        if !controllers_allow(opcodes, control) {
            return None;
        }
    }
    let random_from = number_or(opcodes, "lorand", 0.0);
    let sequence = number_or(opcodes, "seq_position", 1.0).max(1.0) as u32;
    if trigger == Trigger::Release {
        if random_from > 0.0 || sequence > 1 {
            return None;
        }
    }

    let lowest_touch = number_or(opcodes, "lovel", 1.0).clamp(1.0, 127.0) as u8;
    let highest_touch = number_or(opcodes, "hivel", 127.0).clamp(1.0, 127.0) as u8;
    if lowest_touch > highest_touch {
        return None;
    }

    // A pedal makes its sound whatever the keys do, so its file's keys may
    // say anything.
    let mut lowest = 0;
    let mut highest = 127;
    let mut root = 60;
    if !from_pedal {
        lowest = key_or(opcodes, "lokey", 0)?;
        highest = key_or(opcodes, "hikey", 127)?;
        root = key_or(opcodes, "pitch_keycenter", 60).unwrap_or(60);
        if let Some(key) = opcodes.get("key") {
            let key = key_of(key)?;
            lowest = key;
            highest = key;
            root = key;
        }
    }
    if lowest > highest {
        return None;
    }
    let shift = number_or(control, "note_offset", 0.0) + 12.0 * number_or(control, "octave_offset", 0.0);
    lowest = shifted(lowest, shift);
    highest = shifted(highest, shift);
    root = shifted(root, shift);

    // Tuning up plays the recording higher, as if it had been made lower,
    // so it counts against how far off the recording is. Whole half steps
    // go into the note it was recorded at.
    let off_cents = -number_or(opcodes, "tune", 0.0) - 100.0 * number_or(opcodes, "transpose", 0.0);
    let half_steps = (off_cents / 100.0).round();
    let recorded_at = f64::from(root) + half_steps;
    root = recorded_at.clamp(0.0, 127.0) as u8;
    let tune_cents = (off_cents - half_steps * 100.0) as f32;

    let decibels = number_or(opcodes, "volume", 0.0);
    let amplitude = number_or(opcodes, "amplitude", 100.0) / 100.0;
    let gain = (10f64.powf(decibels / 20.0) * amplitude) as f32;

    let looping = match opcodes.get("loop_mode").map(String::as_str) {
        Some("loop_continuous") => Looping::Loops,
        Some("loop_sustain") => Looping::Loops,
        Some("no_loop") => Looping::Once,
        Some("one_shot") => Looping::Once,
        _ => Looping::AsRecorded,
    };
    let loop_start = whole_number(opcodes, "loop_start").or(whole_number(opcodes, "loopstart"));
    let loop_end = whole_number(opcodes, "loop_end").or(whole_number(opcodes, "loopend"));
    let mut loop_points = None;
    if let (Some(start), Some(end)) = (loop_start, loop_end) {
        // An SFZ loop ends on its last frame; Jello's ends just after.
        if end >= start {
            loop_points = Some((start, end + 1));
        }
    }

    let default_path = control.get("default_path").cloned().unwrap_or_default();
    let relative = format!("{default_path}{sample}").replace('\\', "/");
    Some(Region {
        sample: folder.join(relative),
        lowest,
        highest,
        root,
        tune_cents,
        lowest_touch,
        highest_touch,
        trigger,
        fade_db_per_second: number_or(opcodes, "rt_decay", 0.0).max(0.0) as f32,
        touch_share: (number_or(opcodes, "amp_veltrack", 100.0) / 100.0).clamp(0.0, 1.0) as f32,
        gain,
        looping,
        loop_points,
        loop_crossfade: number_or(opcodes, "loop_crossfade", 0.0).max(0.0),
        offset: start_of(opcodes, control),
        end: whole_number(opcodes, "end").map(|last| last + 1),
        sequence,
        random_from,
        mixed_with: Vec::new(),
    })
}

// When the region plays, or None for a kind Jello leaves out. Controller 64
// is the pedal: a region set off as it reaches its top or bottom plays as the
// pedal goes down or up.
fn trigger_of(opcodes: &HashMap<String, String>) -> Option<Trigger> {
    let mut from_controller = false;
    for name in opcodes.keys() {
        if name.starts_with("on_lo") || name.starts_with("on_hi") {
            from_controller = true;
        }
    }
    if from_controller {
        let lowest = whole_number(opcodes, "on_locc64")?;
        if lowest >= 64 {
            return Some(Trigger::PedalDown);
        }
        return Some(Trigger::PedalUp);
    }
    match opcodes.get("trigger").map(String::as_str) {
        None | Some("attack") => Some(Trigger::Attack),
        Some("release") | Some("release_key") => Some(Trigger::Release),
        _ => None,
    }
}

// Whether a region's locc and hicc opcodes allow it, with every controller
// where the file's control heading starts it (set_cc, or set_hdcc from 0 to 1),
// and at 0 otherwise.
fn controllers_allow(opcodes: &HashMap<String, String>, control: &HashMap<String, String>) -> bool {
    for (name, limit) in opcodes {
        let Ok(limit) = limit.trim().parse::<f64>() else {
            continue;
        };
        if let Some(number) = name.strip_prefix("locc") {
            if controller_start(control, number) < limit {
                return false;
            }
        }
        if let Some(number) = name.strip_prefix("hicc") {
            if controller_start(control, number) > limit {
                return false;
            }
        }
    }
    true
}

fn controller_start(control: &HashMap<String, String>, number: &str) -> f64 {
    let exact = number_or(control, &format!("set_hdcc{number}"), 0.0) * 127.0;
    number_or(control, &format!("set_cc{number}"), exact)
}

// The frame a region starts on: its offset, and on past any lead-in the file
// lets a controller labelled "offset" skip, so a chord's notes all speak at
// once and as soon as the key is pressed.
fn start_of(opcodes: &HashMap<String, String>, control: &HashMap<String, String>) -> u64 {
    let mut start = whole_number(opcodes, "offset").unwrap_or(0);
    for (name, label) in control {
        let Some(number) = name.strip_prefix("label_cc") else {
            continue;
        };
        if label.trim().to_lowercase() != "offset" {
            continue;
        }
        if let Some(lead_in) = whole_number(opcodes, &format!("offset_oncc{number}")) {
            start += lead_in;
        }
    }
    start
}

fn number_or(opcodes: &HashMap<String, String>, name: &str, otherwise: f64) -> f64 {
    match opcodes.get(name) {
        Some(value) => value.trim().parse().unwrap_or(otherwise),
        None => otherwise,
    }
}

fn whole_number(opcodes: &HashMap<String, String>, name: &str) -> Option<u64> {
    opcodes.get(name)?.trim().parse().ok()
}

// A key opcode's note, `otherwise` when it is left out, or None for one
// that can't be read.
fn key_or(opcodes: &HashMap<String, String>, name: &str, otherwise: u8) -> Option<u8> {
    match opcodes.get(name) {
        Some(value) => key_of(value),
        None => Some(otherwise),
    }
}

fn shifted(note: u8, shift: f64) -> u8 {
    (f64::from(note) + shift).clamp(0.0, 127.0) as u8
}

// The text of the SFZ file at `path` with its comments taken out, its
// #include lines replaced by the files they name and its #define names
// replaced by their values. `main_folder` is where the first SFZ file is.
fn sfz_text(path: &Path, main_folder: &Path, defines: &mut Vec<(String, String)>, depth: usize) -> Result<String, String> {
    if depth > MOST_INCLUDES {
        return Err(String::from("the SFZ files include each other too deeply"));
    }
    let raw = fs::read(path).map_err(|error| format!("{} can't be read: {error}", path.display()))?;
    let raw = String::from_utf8_lossy(&raw).to_string();
    let without_blocks = without_block_comments(&raw);
    let folder = path.parent().unwrap_or(Path::new("."));

    let mut text = String::new();
    for line in without_blocks.lines() {
        let line = match line.find("//") {
            Some(start) => &line[..start],
            None => line,
        };
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#define") {
            let mut words = rest.split_whitespace();
            if let (Some(name), Some(value)) = (words.next(), words.next()) {
                // A name defined again takes its new value from here on.
                defines.retain(|(known, _)| known != name);
                defines.push((String::from(name), String::from(value)));
                // The longest first, so $NOTE2 is never read as $NOTE.
                defines.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
            }
            continue;
        }
        // An #include can sit anywhere on a line, even between opcodes.
        let mut rest = line;
        while let Some(start) = rest.find("#include") {
            push_with_defines(&mut text, &rest[..start], defines);
            let (included, after) = included_name(&rest[start + "#include".len()..]);
            let included = included_file(folder, main_folder, included);
            text.push_str(&sfz_text(&included, main_folder, defines, depth + 1)?);
            text.push('\n');
            rest = after;
        }
        push_with_defines(&mut text, rest, defines);
    }
    Ok(text)
}

// Adds `line` to `text` as its own line, with #define names replaced.
fn push_with_defines(text: &mut String, line: &str, defines: &[(String, String)]) {
    let mut line = String::from(line);
    for (name, value) in defines {
        line = line.replace(name.as_str(), value);
    }
    text.push_str(&line);
    text.push('\n');
}

// Where an #include's file is: beside the file naming it, or else beside
// the first SFZ file, as some instruments write it.
fn included_file(folder: &Path, main_folder: &Path, name: &str) -> PathBuf {
    let name = name.replace('\\', "/");
    let beside = folder.join(&name);
    if beside.is_file() {
        return beside;
    }
    main_folder.join(&name)
}

// The file an #include names, and what comes after it on the line. A name
// without quotes runs to the end of the line.
fn included_name(text: &str) -> (&str, &str) {
    let text = text.trim();
    if let Some(quoted) = text.strip_prefix('"') {
        if let Some(end) = quoted.find('"') {
            return (&quoted[..end], &quoted[end + 1..]);
        }
        return (quoted, "");
    }
    (text, "")
}

fn without_block_comments(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        kept.push_str(&rest[..start]);
        match rest[start..].find("*/") {
            Some(end) => rest = &rest[start + end + 2..],
            None => rest = "",
        }
    }
    kept.push_str(rest);
    kept
}

#[derive(Debug, PartialEq)]
enum SfzPart {
    Heading(String),
    Opcode(String, String),
}

// The headings and opcodes of SFZ text, in order. An opcode's value runs to
// the end of its line or to the next opcode or heading, so a recording's
// name may have spaces in it.
fn sfz_parts(text: &str) -> Vec<SfzPart> {
    let mut parts = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix('<') {
                let Some(end) = after.find('>') else {
                    break;
                };
                parts.push(SfzPart::Heading(after[..end].trim().to_lowercase()));
                rest = after[end + 1..].trim_start();
                continue;
            }
            let Some(equals) = rest.find('=') else {
                break;
            };
            let name = rest[..equals].trim();
            let after = &rest[equals + 1..];
            let value_end = next_part_start(after);
            let value = after[..value_end].trim();
            if is_opcode_name(name) {
                parts.push(SfzPart::Opcode(String::from(name), String::from(value)));
            }
            rest = after[value_end..].trim_start();
        }
    }
    parts
}

// Where the next opcode or heading starts in `text`, or its end.
fn next_part_start(text: &str) -> usize {
    let bytes = text.as_bytes();
    for place in 0..bytes.len() {
        if bytes[place] == b'<' {
            return place;
        }
        if !bytes[place].is_ascii_whitespace() {
            continue;
        }
        // Whitespace, then a name, then "=".
        let mut end = place + 1;
        while end < bytes.len() && is_name_byte(bytes[end]) {
            end += 1;
        }
        if end > place + 1 && end < bytes.len() && bytes[end] == b'=' {
            return place;
        }
    }
    bytes.len()
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_opcode_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    name.bytes().all(is_name_byte)
}

// A recording as its file holds it.
#[derive(Debug)]
struct Recording {
    channels: u16,
    rate: u32,
    frames: Vec<f32>,
    // Its own loop, as a WAV file's sampler chunk says, ending just after.
    loop_points: Option<(u64, u64)>,
}

impl Recording {
    fn frame_count(&self) -> u64 {
        self.frames.len() as u64 / u64::from(self.channels)
    }
}

fn decode(path: &Path) -> Result<Recording, String> {
    let extension = extension_of(path);
    if extension == "wav" {
        return decode_wav(path);
    }
    if extension == "flac" {
        return decode_flac(path);
    }
    if extension == "ogg" {
        return decode_ogg(path);
    }
    Err(format!("{} is not a WAV, FLAC or OGG file", path.display()))
}

fn decode_wav(path: &Path) -> Result<Recording, String> {
    let cant = |error: hound::Error| format!("{} can't be read: {error}", path.display());
    let bytes = fs::read(path).map_err(|error| format!("{} can't be read: {error}", path.display()))?;
    let bytes = with_known_format(bytes);
    let mut reader = hound::WavReader::new(bytes.as_slice()).map_err(cant)?;
    let spec = reader.spec();
    let mut samples = Vec::new();
    if spec.sample_format == hound::SampleFormat::Float {
        for sample in reader.samples::<f32>() {
            samples.push(sample.map_err(cant)?);
        }
    } else {
        let full = (1u64 << (spec.bits_per_sample - 1)) as f32;
        for sample in reader.samples::<i32>() {
            samples.push(sample.map_err(cant)? as f32 / full);
        }
    }
    let (channels, frames) = first_two_channels(samples, spec.channels);
    Ok(Recording {
        channels,
        rate: spec.sample_rate,
        frames,
        loop_points: wav_loop(&bytes),
    })
}

fn decode_flac(path: &Path) -> Result<Recording, String> {
    let cant = |error: claxon::Error| format!("{} can't be read: {error}", path.display());
    let mut reader = claxon::FlacReader::open(path).map_err(cant)?;
    let info = reader.streaminfo();
    let full = (1u64 << (info.bits_per_sample - 1)) as f32;
    let mut samples = Vec::new();
    for sample in reader.samples() {
        samples.push(sample.map_err(cant)? as f32 / full);
    }
    let (channels, frames) = first_two_channels(samples, info.channels as u16);
    Ok(Recording {
        channels,
        rate: info.sample_rate,
        frames,
        loop_points: None,
    })
}

// Reads the Vorbis sound of an OGG file.
fn decode_ogg(path: &Path) -> Result<Recording, String> {
    let cant = |error: VorbisError| format!("{} can't be read: {error}", path.display());
    let bytes = fs::read(path).map_err(|error| format!("{} can't be read: {error}", path.display()))?;
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(cant)?;
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_generic::<InterleavedSamples<f32>>().map_err(cant)? {
        samples.extend(packet.samples);
    }
    let (channels, frames) = first_two_channels(samples, u16::from(reader.ident_hdr.audio_channels));
    Ok(Recording {
        channels,
        rate: reader.ident_hdr.audio_sample_rate,
        frames,
        loop_points: None,
    })
}

// Interleaved `samples` with `channels` channels, keeping at most the first
// two.
fn first_two_channels(samples: Vec<f32>, channels: u16) -> (u16, Vec<f32>) {
    if channels <= 2 {
        return (channels.max(1), samples);
    }
    let mut kept = Vec::new();
    for frame in samples.chunks(usize::from(channels)) {
        if frame.len() >= 2 {
            kept.push(frame[0]);
            kept.push(frame[1]);
        }
    }
    (2, kept)
}

// Where the chunk called `name` is in a WAV file's `bytes`: its body's
// place and size, or None.
fn wav_chunk(bytes: &[u8], name: &[u8; 4]) -> Option<(usize, usize)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut place = 12;
    while place + 8 <= bytes.len() {
        let size = u32_at(bytes, place + 4)? as usize;
        let body = place + 8;
        if &bytes[place..place + 4] == name {
            return Some((body, size));
        }
        // Chunks are padded to an even length.
        place = body + size + (size % 2);
    }
    None
}

// `bytes`, a WAV file, with a format chunk of a size hound can read. Some
// recorders write a few empty bytes after the format, and hound refuses the
// file for it. They say nothing, so they are taken out.
fn with_known_format(mut bytes: Vec<u8>) -> Vec<u8> {
    let Some((body, size)) = wav_chunk(&bytes, b"fmt ") else {
        return bytes;
    };
    let end = body + size + (size % 2);
    if size <= PLAIN_FORMAT_BYTES || KNOWN_FORMAT_BYTES.contains(&size) || end > bytes.len() {
        return bytes;
    }
    bytes.drain(body + PLAIN_FORMAT_BYTES..end);
    bytes[body - 4..body].copy_from_slice(&(PLAIN_FORMAT_BYTES as u32).to_le_bytes());
    let whole = bytes.len() as u32 - 8;
    bytes[4..8].copy_from_slice(&whole.to_le_bytes());
    bytes
}

// The first loop in a WAV file's sampler ("smpl") chunk, or None.
fn wav_loop(bytes: &[u8]) -> Option<(u64, u64)> {
    let (body, _) = wav_chunk(bytes, b"smpl")?;
    let loop_count = u32_at(bytes, body + 28)?;
    if loop_count == 0 {
        return None;
    }
    // Each loop: id, type, start, end (its last frame), ...
    let start = u32_at(bytes, body + 36 + 8)?;
    let end = u32_at(bytes, body + 36 + 12)?;
    if end < start {
        return None;
    }
    Some((u64::from(start), u64::from(end) + 1))
}

fn u32_at(bytes: &[u8], place: usize) -> Option<u32> {
    let four = bytes.get(place..place + 4)?;
    Some(u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
}

// The zone `region` plays from `recording`: cut to where the region starts
// and ends, at 48,000 frames a second and, unless it loops, at most
// LONGEST_SECONDS long.
fn zone_of(region: &Region, recording: &Recording) -> Zone {
    let channels = usize::from(recording.channels);
    let count = recording.frame_count();
    let start = region.offset.min(count);
    let end = region.end.unwrap_or(count).clamp(start, count);
    let cut = &recording.frames[start as usize * channels..end as usize * channels];
    let mut frames = resampled(cut, recording.channels, recording.rate);
    if start > 0 {
        fade_in(&mut frames, recording.channels);
    }

    let mut loop_start = 0;
    let mut loop_end = 0;
    let loop_points = match region.looping {
        Looping::Loops => region.loop_points.or(recording.loop_points),
        Looping::Once => None,
        Looping::AsRecorded => region.loop_points.or(recording.loop_points),
    };
    let frame_total = frames.len() as u64 / u64::from(recording.channels);
    if let Some((first, after)) = loop_points {
        let first = rescaled(first.saturating_sub(start), recording.rate);
        let after = rescaled(after.saturating_sub(start), recording.rate).min(frame_total);
        if after > first {
            loop_start = first;
            loop_end = after;
            let crossfade = (region.loop_crossfade * f64::from(SAMPLE_RATE)) as u64;
            blend_loop(&mut frames, recording.channels, first, after, crossfade);
            // A note never gets past its loop, so the rest isn't kept.
            frames.truncate(after as usize * channels);
        }
    }
    if loop_end == loop_start {
        end_quietly(&mut frames, recording.channels);
    }

    Zone {
        lowest: region.lowest,
        highest: region.highest,
        root: region.root,
        tune_cents: region.tune_cents,
        lowest_touch: region.lowest_touch,
        highest_touch: region.highest_touch,
        trigger: region.trigger,
        fade_db_per_second: region.fade_db_per_second,
        touch_share: region.touch_share,
        channels: recording.channels,
        frames: Arc::new(frames),
        gain: region.gain,
        loop_start,
        loop_end,
    }
}

// The zone `region` plays from the frames `made` already plays, which are the
// same ones (Region::plays_the_same_frames).
fn zone_sharing(region: &Region, made: &Zone) -> Zone {
    let mut gain = region.gain;
    if !region.mixed_with.is_empty() {
        gain = made.gain;
    }
    Zone {
        lowest: region.lowest,
        highest: region.highest,
        root: region.root,
        tune_cents: region.tune_cents,
        lowest_touch: region.lowest_touch,
        highest_touch: region.highest_touch,
        trigger: region.trigger,
        fade_db_per_second: region.fade_db_per_second,
        touch_share: region.touch_share,
        gain,
        ..made.clone()
    }
}

// `zone` with `other`'s sound added to it, each at its own gain, as long as
// the longer of the two, and in stereo if either is.
fn mixed(zone: Zone, other: Zone) -> Zone {
    let channels = zone.channels.max(other.channels);
    let mut frames = played_frames(&zone, channels);
    let added = played_frames(&other, channels);
    if added.len() > frames.len() {
        frames.resize(added.len(), 0.0);
    }
    for (sample, more) in frames.iter_mut().zip(&added) {
        *sample += more;
    }
    Zone {
        channels,
        frames: Arc::new(frames),
        gain: 1.0,
        ..zone
    }
}

// `zone`'s frames at its gain, as `channels` channels: a mono recording goes
// to both sides.
fn played_frames(zone: &Zone, channels: u16) -> Vec<f32> {
    let mut played = Vec::with_capacity(zone.frame_count() as usize * usize::from(channels));
    for sample in zone.frames.iter() {
        played.push(sample * zone.gain);
        if zone.channels < channels {
            played.push(sample * zone.gain);
        }
    }
    played
}

// Blends the last `length` frames before a loop's end into those before its
// start, so the end runs into the start as if the recording went straight on.
// At most the loop itself and what comes before it are blended.
fn blend_loop(frames: &mut [f32], channels: u16, loop_start: u64, loop_end: u64, length: u64) {
    let channels = usize::from(channels);
    let length = length.min(loop_start).min(loop_end - loop_start) as usize;
    let before_start = (loop_start as usize - length) * channels;
    let before_end = (loop_end as usize - length) * channels;
    let samples = length * channels;
    let coming = frames[before_start..before_start + samples].to_vec();
    let going = &mut frames[before_end..before_end + samples];

    let alike = likeness(&coming, going);
    for (place, sample) in going.iter_mut().enumerate() {
        let share = (place / channels + 1) as f32 / (length + 1) as f32;
        let left = 1.0 - share;
        // Two sounds that differ add up quieter than either halfway, and two
        // that match don't, so the blend is made as loud as they are alike.
        let loudness = (share * share + left * left + 2.0 * share * left * alike).sqrt();
        *sample = (*sample * left + coming[place] * share) / loudness;
    }
}

// How alike `a` and `b` move, from 0 (not at all) to 1 (the same).
fn likeness(a: &[f32], b: &[f32]) -> f32 {
    let mut together = 0.0;
    let mut power = 0.0;
    for (first, second) in a.iter().zip(b) {
        together += f64::from(first * second);
        power += f64::from(first * first + second * second) / 2.0;
    }
    if power == 0.0 {
        return 1.0;
    }
    (together / power).clamp(0.0, 1.0) as f32
}

// Fades the first SKIPPED_START_FADE_FRAMES frames of `frames` in.
fn fade_in(frames: &mut [f32], channels: u16) {
    let channels = usize::from(channels);
    let count = frames.len() / channels;
    for frame in 0..SKIPPED_START_FADE_FRAMES.min(count) {
        let share = frame as f32 / SKIPPED_START_FADE_FRAMES as f32;
        for channel in 0..channels {
            frames[frame * channels + channel] *= share;
        }
    }
}

// A frame number at `rate` turned into one at SAMPLE_RATE.
fn rescaled(frame: u64, rate: u32) -> u64 {
    frame * u64::from(SAMPLE_RATE) / u64::from(rate)
}

// `frames` at `rate` frames a second, turned into SAMPLE_RATE, read between
// frames the way the engine does (4-point Hermite).
fn resampled(frames: &[f32], channels: u16, rate: u32) -> Vec<f32> {
    if rate == SAMPLE_RATE || rate == 0 {
        return frames.to_vec();
    }
    let channels = usize::from(channels);
    let count = frames.len() / channels;
    let new_count = (count as u64 * u64::from(SAMPLE_RATE) / u64::from(rate)) as usize;
    let step = f64::from(rate) / f64::from(SAMPLE_RATE);
    let at = |index: i64, channel: usize| -> f64 {
        if index < 0 || index as usize >= count {
            return 0.0;
        }
        f64::from(frames[index as usize * channels + channel])
    };
    let mut made = Vec::with_capacity(new_count * channels);
    for frame in 0..new_count {
        let place = frame as f64 * step;
        let whole = place.floor();
        let share = place - whole;
        let index = whole as i64;
        for channel in 0..channels {
            let height = hermite(
                at(index - 1, channel),
                at(index, channel),
                at(index + 1, channel),
                at(index + 2, channel),
                share,
            );
            made.push(height as f32);
        }
    }
    made
}

fn hermite(before: f64, a: f64, b: f64, after: f64, t: f64) -> f64 {
    let c1 = 0.5 * (b - before);
    let c2 = before - 2.5 * a + 2.0 * b - 0.5 * after;
    let c3 = 0.5 * (after - before) + 1.5 * (a - b);
    ((c3 * t + c2) * t + c1) * t + a
}

// Cuts a recording longer than LONGEST_SECONDS to that, and fades it out if
// it stops while it still sounds, there or where the recording itself ends.
fn end_quietly(frames: &mut Vec<f32>, channels: u16) {
    let channels = usize::from(channels);
    let longest = LONGEST_SECONDS as usize * SAMPLE_RATE as usize;
    frames.truncate(longest * channels);
    let count = frames.len() / channels;
    let look = STOP_LOOK_FRAMES.min(count) * channels;
    let last = loudest_of(&frames[frames.len() - look..]);
    if last <= loudest_of(frames) * STILL_SOUNDS {
        return;
    }
    let longest_fade = (CUT_FADE_MS * u64::from(SAMPLE_RATE) / 1000) as usize;
    let fade = longest_fade.min(count / STOP_FADE_PART);
    for step in 0..fade {
        let frame = count - fade + step;
        let left = (fade - step) as f32 / fade as f32;
        for channel in 0..channels {
            frames[frame * channels + channel] *= left;
        }
    }
}

fn loudest_of(frames: &[f32]) -> f32 {
    let mut loudest: f32 = 0.0;
    for sample in frames {
        loudest = loudest.max(sample.abs());
    }
    loudest
}

// Makes every zone louder or quieter by the same amount, so the loudest
// frame of a medium hit is at PEAK. Harder layers go past it, as they should:
// the mix keeps the sum in range.
fn make_as_loud(zones: &mut [Zone]) {
    let mut loudest: f32 = 0.0;
    for zone in zones.iter() {
        // The notes set it: the sounds around them are meant to be quieter.
        if zone.trigger != Trigger::Attack || !zone.plays_touch(MEDIUM_VELOCITY) {
            continue;
        }
        loudest = loudest.max(zone.peak());
    }
    if loudest == 0.0 {
        return;
    }
    let gain = PEAK / loudest;
    for zone in zones.iter_mut() {
        zone.gain *= gain;
    }
}

// Test instruments, made once in a folder of their own, for the tests that
// play them: "Test tone", a sine recorded at C4 and at C5, and "Test kit",
// a kick, a closed hat and an open hat.
#[cfg(test)]
pub mod testing {
    use super::*;

    pub const TONE: &str = "Test tone";
    pub const KIT: &str = "Test kit";
    // A kit with a kit.toml (src/kit_file.rs): the kick called "deep
    // taiko" in group 2, the china "gong", and the open hat in no group.
    pub const FAMILY: &str = "Test family";
    // Middle C alone: a low C for a soft touch and a high C for a hard one,
    // told apart by pitch. "Test piano" has every sound around its notes too,
    // "Test strings" only what a key coming up plays, and "Test notes" none.
    pub const PIANO: &str = "Test piano";
    pub const STRINGS: &str = "Test strings";
    pub const NOTES: &str = "Test notes";
    // Middle C recorded three times, each told apart by pitch, and a kick
    // recorded soft once and hard twice.
    pub const REPEATS: &str = "Test repeats";
    pub const REPEAT_HZ: [f64; 3] = [400.0, 800.0, 1600.0];
    pub const LAYERED_KIT: &str = "Test layered kit";
    pub const SOFT_KICK_HZ: f64 = 200.0;
    pub const HARD_KICK_HZ: [f64; 2] = [400.0, 800.0];
    pub const SOFT_HZ: f64 = 261.6256;
    pub const HARD_HZ: f64 = 523.2511;

    // How long each test recording lasts, in frames.
    pub const TONE_FRAMES: usize = 48000;
    pub const KICK_FRAMES: usize = 4800;
    pub const OPEN_HAT_FRAMES: usize = 24000;

    // Makes the test instruments' folder the one read from.
    pub fn use_test_folder() {
        static MADE: OnceLock<PathBuf> = OnceLock::new();
        let folder = MADE.get_or_init(|| {
            let folder = std::env::temp_dir().join(format!("jello-test-instruments-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let tone = folder.join(TONE);
            fs::create_dir_all(&tone).unwrap();
            write_wav(&tone.join("C4.wav"), &sine(261.6256, TONE_FRAMES));
            write_wav(&tone.join("C5.wav"), &sine(523.2511, TONE_FRAMES));
            let kit = folder.join(KIT);
            fs::create_dir_all(&kit).unwrap();
            write_wav(&kit.join("kick.wav"), &sine(60.0, KICK_FRAMES));
            write_wav(&kit.join("closed hat.wav"), &sine(3000.0, KICK_FRAMES));
            write_wav(&kit.join("open_hat.wav"), &sine(5000.0, OPEN_HAT_FRAMES));
            let family = folder.join(FAMILY);
            fs::create_dir_all(&family).unwrap();
            write_wav(&family.join("kick.wav"), &sine(80.0, KICK_FRAMES));
            let kit_toml = "[labels]\nkick = \"deep taiko\"\nchina = \"gong\"\n[groups]\nkick = 2\n\"open hat\" = 0\n";
            fs::write(family.join("kit.toml"), kit_toml).unwrap();

            let notes = "<region> sample=soft.wav key=60 lovel=1 hivel=64\n\
                         <region> sample=hard.wav key=60 lovel=65 hivel=127\n";
            let released = "<region> sample=strings.wav key=60 trigger=release rt_decay=6 amp_veltrack=0 lovel=45\n";
            let pedal = "<region> sample=down.wav on_locc64=127 on_hicc64=127\n\
                         <region> sample=up.wav on_locc64=0 on_hicc64=0\n";
            let makes = [(PIANO, format!("{notes}{released}{pedal}")), (STRINGS, format!("{notes}{released}")), (NOTES, String::from(notes))];
            for (name, sfz) in makes {
                let piano = folder.join(name);
                fs::create_dir_all(&piano).unwrap();
                fs::write(piano.join("piano.sfz"), sfz).unwrap();
                write_wav(&piano.join("soft.wav"), &sine(SOFT_HZ, TONE_FRAMES));
                write_wav(&piano.join("hard.wav"), &sine(HARD_HZ, TONE_FRAMES));
                write_wav(&piano.join("strings.wav"), &sine(1000.0, TONE_FRAMES));
                write_wav(&piano.join("down.wav"), &sine(3000.0, KICK_FRAMES));
                write_wav(&piano.join("up.wav"), &sine(5000.0, KICK_FRAMES));
            }

            let repeats = folder.join(REPEATS);
            fs::create_dir_all(&repeats).unwrap();
            for (place, hz) in REPEAT_HZ.iter().enumerate() {
                write_wav(&repeats.join(format!("{place}.wav")), &sine(*hz, TONE_FRAMES));
            }
            let sfz = "<group> lokey=48 hikey=72 pitch_keycenter=60 seq_length=3\n\
                       <region> sample=1.wav seq_position=2\n\
                       <region> sample=2.wav seq_position=3\n\
                       <region> sample=0.wav seq_position=1\n";
            fs::write(repeats.join("repeats.sfz"), sfz).unwrap();

            let layered = folder.join(LAYERED_KIT);
            fs::create_dir_all(&layered).unwrap();
            write_wav(&layered.join("soft.wav"), &sine(SOFT_KICK_HZ, KICK_FRAMES));
            write_wav(&layered.join("hard1.wav"), &sine(HARD_KICK_HZ[0], KICK_FRAMES));
            write_wav(&layered.join("hard2.wav"), &sine(HARD_KICK_HZ[1], KICK_FRAMES));
            let sfz = "<global> key=36\n\
                       <region> sample=soft.wav hivel=60\n\
                       <region> sample=hard1.wav lovel=61 hirand=0.5\n\
                       <region> sample=hard2.wav lovel=61 lorand=0.5\n";
            fs::write(layered.join("kit.sfz"), sfz).unwrap();
            folder
        });
        set_folder(folder.clone());
    }

    pub fn sine(hz: f64, frames: usize) -> Vec<f32> {
        let mut samples = Vec::new();
        for frame in 0..frames {
            let phase = frame as f64 * hz / f64::from(SAMPLE_RATE);
            samples.push((phase * std::f64::consts::TAU).sin() as f32 * 0.5);
        }
        samples
    }

    // A mono float WAV at SAMPLE_RATE.
    pub fn write_wav(path: &Path, samples: &[f32]) {
        write_wav_at(path, samples, 1, SAMPLE_RATE);
    }

    pub fn write_wav_at(path: &Path, samples: &[f32], channels: u16, rate: u32) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    // A new empty folder for one test.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("jello-instruments-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    // How many times `samples` (mono) cross zero going up.
    fn rises(samples: &[f32]) -> usize {
        let mut count = 0;
        for pair in samples.windows(2) {
            if pair[0] < 0.0 && pair[1] >= 0.0 {
                count += 1;
            }
        }
        count
    }

    #[test]
    fn note_names_are_read_with_middle_c_at_60() {
        assert_eq!(note_named("C4"), Some(60));
        assert_eq!(note_named("c#4"), Some(61));
        assert_eq!(note_named("Db4"), Some(61));
        assert_eq!(note_named("Fs2"), Some(42));
        assert_eq!(note_named("A0"), Some(21));
        assert_eq!(note_named("C-1"), Some(0));
        assert_eq!(note_named("G9"), Some(127));
        assert_eq!(note_named("G#9"), None);
        assert_eq!(note_named("H4"), None);
        assert_eq!(note_named("C10"), None);
        assert_eq!(note_named("kick"), None);
        assert_eq!(note_in_name("Piano_C#4"), Some(61));
        assert_eq!(note_in_name("Grand A0 soft"), Some(21));
        assert_eq!(note_in_name("C-1"), Some(0));
    }

    #[test]
    fn names_that_reach_outside_the_folder_are_refused() {
        assert!(!is_plain_name("../Secret"));
        assert!(!is_plain_name("a/b"));
        assert!(!is_plain_name(".."));
        assert!(!is_plain_name(" "));
        assert!(is_plain_name("Grand piano"));
    }

    #[test]
    fn recordings_named_by_note_play_halfway_to_their_neighbours() {
        let folder = scratch("names");
        for name in ["C4.wav", "E4.wav", "C5.wav", "notes.txt"] {
            write_wav(&folder.join(name), &sine(440.0, 100));
        }
        write_wav(&folder.join("snare.wav"), &sine(200.0, 100));
        let regions = regions_from_names(&folder).unwrap();
        let ranges: Vec<(u8, u8, u8)> = regions.iter().map(|r| (r.lowest, r.highest, r.root)).collect();
        // The snare first, on its General MIDI note, then the notes.
        assert_eq!(ranges, vec![(38, 38, 38), (0, 62, 60), (63, 68, 64), (69, 127, 72)]);
    }

    #[test]
    fn an_sfz_file_keeps_its_layers_and_reads_its_tuning_loops_and_includes() {
        let folder = scratch("sfz");
        fs::create_dir_all(folder.join("samples")).unwrap();
        write_wav(&folder.join("samples/low soft.wav"), &sine(100.0, 480));
        write_wav(&folder.join("samples/low hard.wav"), &sine(100.0, 480));
        write_wav(&folder.join("samples/high.wav"), &sine(100.0, 480));
        write_wav(&folder.join("samples/release.wav"), &sine(100.0, 480));
        fs::write(
            folder.join("more.sfz"),
            "<region> sample=high.wav lokey=c5 hikey=127 pitch_keycenter=72 transpose=1 tune=-30\n\
             <region> sample=high.wav lokey=c5 hikey=127 seq_position=2\n\
             <region> sample=high.wav lokey=c5 hikey=127 lorand=0.5 hirand=1\n",
        )
        .unwrap();
        fs::write(
            folder.join("piano.sfz"),
            "/* a block\n comment */ #define $LOW 40\n\
             <control> default_path=samples/ // a comment\n\
             <global> volume=-6\n\
             <group> lokey=0 hikey=$LOW pitch_keycenter=36\n\
             <region> sample=low soft.wav lovel=1 hivel=64\n\
             <region> sample=low hard.wav lovel=65 hivel=127 loop_mode=loop_continuous loop_start=10 loop_end=109\n\
             <group> trigger=release\n\
             <region> sample=release.wav\n\
             <group>\n\
             #include \"more.sfz\"\n",
        )
        .unwrap();
        let regions = read_sfz(&folder.join("piano.sfz")).unwrap();
        // Both layers, the release, and more.sfz's note with its repeats.
        assert_eq!(regions.len(), 6);
        assert_eq!((regions[4].sequence, regions[4].random_from), (2, 0.0));
        assert_eq!((regions[5].sequence, regions[5].random_from), (1, 0.5));
        assert_eq!(regions[0].sample, folder.join("samples/low soft.wav"));
        assert_eq!((regions[0].lowest_touch, regions[0].highest_touch), (1, 64));
        assert_eq!(regions[2].trigger, Trigger::Release);

        let low = &regions[1];
        assert_eq!(low.sample, folder.join("samples/low hard.wav"));
        assert_eq!((low.lowest_touch, low.highest_touch), (65, 127));
        assert_eq!((low.lowest, low.highest, low.root), (0, 40, 36));
        assert!((low.gain - 0.501).abs() < 0.001);
        assert_eq!(low.looping, Looping::Loops);
        assert_eq!(low.loop_points, Some((10, 110)));

        // Up a half step and down 30 cents: as if recorded 70 cents lower
        // than C5, which is 30 cents above B4.
        let high = &regions[3];
        assert_eq!((high.lowest, high.highest), (72, 127));
        assert_eq!(high.root, 71);
        assert!((high.tune_cents - 30.0).abs() < 0.001);
        // The global volume reaches every region after it.
        assert!((high.gain - 0.501).abs() < 0.001);
    }

    #[test]
    fn an_sfz_file_can_include_mid_line_define_again_and_keyswitch() {
        let folder = scratch("sfz-switches");
        for name in ["soft.wav", "hard.wav"] {
            write_wav(&folder.join(name), &sine(100.0, 480));
        }
        // Files in Data name each other from the first SFZ file's folder.
        fs::create_dir_all(folder.join("Data")).unwrap();
        fs::write(folder.join("Data/soft.txt"), "#define $LAYER soft\n").unwrap();
        fs::write(folder.join("Data/hard.txt"), "#define $LAYER hard\n").unwrap();
        fs::write(folder.join("Data/natural.txt"), "#define $TUNING 0\n").unwrap();
        fs::write(folder.join("Data/retuned.txt"), "#define $TUNING 25\n").unwrap();
        fs::write(folder.join("Data/region.txt"), "<region> key=60 tune=$TUNING sample=$LAYER.wav\n").unwrap();
        fs::write(
            folder.join("Data/notes.txt"),
            "<group> #include \"Data/soft.txt\" lovel=1 hivel=64 #include \"Data/region.txt\"\n\
             <group> #include \"Data/hard.txt\" lovel=65 hivel=127 #include \"Data/region.txt\"\n",
        )
        .unwrap();
        fs::write(
            folder.join("piano.sfz"),
            "#define $NATURAL c0\n\
             <global> sw_default=$NATURAL\n\
             <master> sw_last=$NATURAL\n\
             #include \"Data/natural.txt\"\n\
             #include \"Data/notes.txt\"\n\
             <master> sw_last=c#0\n\
             #include \"Data/retuned.txt\"\n\
             #include \"Data/notes.txt\"\n",
        )
        .unwrap();

        let regions = read_sfz(&folder.join("piano.sfz")).unwrap();
        // Each loudness with the file its own #define named, and only the
        // keyswitch's default.
        assert_eq!(regions.len(), 2);
        assert_eq!(regions[0].sample, folder.join("soft.wav"));
        assert_eq!(regions[1].sample, folder.join("hard.wav"));
        assert_eq!(regions[0].tune_cents, 0.0);
    }

    // A region for each of `count` layers of two notes' worth of keys, at
    // `count` equal velocity ranges with gaps between them.
    fn layered_regions(count: u8) -> Vec<Region> {
        let mut regions = Vec::new();
        for layer in 0..count {
            let lowest_touch = 1 + layer * 4;
            regions.push(Region {
                lowest_touch,
                highest_touch: lowest_touch + 1,
                ..plain_region(PathBuf::from(format!("v{layer}.wav")), 60, 61, 60)
            });
        }
        regions
    }

    #[test]
    fn at_most_six_layers_are_kept_evenly_and_they_meet_with_no_gaps() {
        let kept = with_few_layers(layered_regions(16));
        let names: Vec<String> = kept.iter().map(|region| region.sample.display().to_string()).collect();
        assert_eq!(names, ["v0.wav", "v3.wav", "v6.wav", "v9.wav", "v12.wav", "v15.wav"]);
        assert_eq!(kept[0].lowest_touch, 1);
        for pair in kept.windows(2) {
            assert_eq!(pair[1].lowest_touch, pair[0].highest_touch + 1);
        }
        assert_eq!(kept[5].highest_touch, 127);

        // Fewer are all kept, and still meet.
        let few = with_few_layers(layered_regions(2));
        assert_eq!(few.len(), 2);
        assert_eq!((few[0].lowest_touch, few[0].highest_touch), (1, 2));
        assert_eq!((few[1].lowest_touch, few[1].highest_touch), (3, 127));
    }

    #[test]
    fn repeats_take_turns_in_order_and_only_so_many_are_kept() {
        let mut regions = Vec::new();
        for turn in (1..=9).rev() {
            regions.push(Region {
                sequence: turn,
                ..plain_region(PathBuf::from(format!("turn{turn}.wav")), 60, 61, 60)
            });
        }
        // A softer layer has its own repeats, by chance.
        for (name, random_from) in [("late", 0.6), ("early", 0.0), ("middle", 0.3)] {
            regions.push(Region {
                highest_touch: 50,
                random_from,
                ..plain_region(PathBuf::from(format!("{name}.wav")), 60, 61, 60)
            });
        }
        let kept = with_few_layers(regions);
        let names: Vec<String> = kept.iter().map(|region| region.sample.display().to_string()).collect();
        let soft = ["early.wav", "middle.wav", "late.wav"];
        let hard = ["turn1.wav", "turn2.wav", "turn3.wav", "turn4.wav", "turn5.wav", "turn6.wav"];
        assert_eq!(names, [&soft[..], &hard[..]].concat());
        // Every repeat of a layer has the layer's touches, so none is ever
        // skipped, and the layers meet.
        for region in &kept[..3] {
            assert_eq!((region.lowest_touch, region.highest_touch), (1, 50));
        }
        for region in &kept[3..] {
            assert_eq!((region.lowest_touch, region.highest_touch), (51, 127));
        }
    }

    #[test]
    fn one_hit_s_microphones_are_mixed_into_one_recording() {
        let folder = scratch("sfz-microphones");
        write_wav(&folder.join("close.wav"), &[0.5; 100]);
        let mut room = Vec::new();
        for _ in 0..200 {
            room.extend([0.25, -0.25]);
        }
        write_wav_at(&folder.join("room.wav"), &room, 2, SAMPLE_RATE);
        write_wav(&folder.join("again.wav"), &[0.1; 100]);
        fs::write(
            folder.join("kit.sfz"),
            "<global> key=38\n\
             <region> sample=close.wav seq_position=1\n\
             <region> sample=room.wav seq_position=1\n\
             <region> sample=again.wav seq_position=2\n",
        )
        .unwrap();
        let instrument = read_instrument(&folder).unwrap();
        assert_eq!(instrument.zones.len(), 2);
        let hit = &instrument.zones[0];
        // As long as the room, in stereo, the close one on both sides.
        assert_eq!((hit.channels, hit.frame_count()), (2, 200));
        assert!((hit.frames[0] * hit.gain - PEAK).abs() < 0.001);
        assert!((hit.frames[1] * hit.gain - PEAK / 3.0).abs() < 0.001);
        // The close one is over by now, and the room not yet fading out.
        assert!((hit.frames[261] * hit.gain - PEAK / 3.0).abs() > 0.1);
        assert!((hit.frames[261 + 1] * hit.gain - PEAK / 3.0).abs() < 0.001);
        assert_eq!(instrument.zones[1].channels, 1);
    }

    #[test]
    fn layers_that_overlap_still_give_every_touch_one_layer() {
        let folder = scratch("sfz-overlap");
        write_wav(&folder.join("a.wav"), &sine(400.0, 480));
        fs::write(
            folder.join("a.sfz"),
            "<global> sample=a.wav key=60\n\
             <region> lovel=1 hivel=80\n\
             <region> lovel=1 hivel=60\n\
             <region> lovel=61 hivel=110\n\
             <region> lovel=70 hivel=90\n\
             <region> lovel=81 hivel=127\n\
             <region> lovel=111 hivel=127\n",
        )
        .unwrap();
        let mut touches = Vec::new();
        for zone in read_instrument(&folder).unwrap().zones {
            touches.push((zone.lowest_touch, zone.highest_touch));
        }
        assert_eq!(touches, vec![(1, 60), (61, 80), (81, 110), (111, 127)]);
    }

    #[test]
    fn zones_playing_the_same_recording_share_one_copy() {
        let folder = scratch("sfz-shared");
        write_wav(&folder.join("a.wav"), &sine(400.0, 4800));
        fs::write(
            folder.join("a.sfz"),
            "<region> sample=a.wav lokey=0 hikey=60 pitch_keycenter=60\n\
             <region> sample=a.wav lokey=61 hikey=70 pitch_keycenter=60 volume=-6 tune=20\n\
             <region> sample=a.wav lokey=71 hikey=127 pitch_keycenter=60 offset=100\n",
        )
        .unwrap();
        let zones = read_instrument(&folder).unwrap().zones;
        assert!(Arc::ptr_eq(&zones[0].frames, &zones[1].frames));
        assert!(!Arc::ptr_eq(&zones[0].frames, &zones[2].frames));
        // Each keeps its own loudness, tuning and notes.
        assert!((zones[1].gain / zones[0].gain - 0.501).abs() < 0.001);
        assert_eq!((zones[1].lowest, zones[1].highest, zones[1].tune_cents), (61, 70, -20.0));
    }

    #[test]
    fn a_loop_and_another_tuning_are_never_mixed() {
        let plain = plain_region(PathBuf::from("a.wav"), 60, 60, 60);
        let mut looping = plain.clone();
        looping.looping = Looping::Loops;
        let mut tuned = plain.clone();
        tuned.tune_cents = 5.0;
        for other in [looping, tuned] {
            let kept = with_few_layers(vec![plain.clone(), other]);
            assert_eq!(kept, std::slice::from_ref(&plain));
        }
    }

    #[test]
    fn only_notes_are_thinned_and_each_group_of_notes_on_its_own() {
        let mut regions = layered_regions(8);
        for mut region in layered_regions(2) {
            region.lowest = 70;
            region.highest = 71;
            regions.push(region);
        }
        let mut released = plain_region(PathBuf::from("rel.wav"), 60, 60, 60);
        released.trigger = Trigger::Release;
        released.lowest_touch = 45;
        regions.push(released);

        let kept = with_few_layers(regions);
        let mut in_first_group = 0;
        let mut in_second_group = 0;
        for region in &kept {
            if region.trigger != Trigger::Attack {
                continue;
            }
            if region.lowest == 60 {
                in_first_group += 1;
            } else {
                in_second_group += 1;
            }
        }
        assert_eq!((in_first_group, in_second_group), (6, 2));
        let release = kept.iter().find(|region| region.trigger == Trigger::Release).unwrap();
        // A release keeps the velocities its file gives.
        assert_eq!((release.lowest_touch, release.highest_touch), (45, 127));
    }

    #[test]
    fn an_sfz_file_s_releases_pedals_and_lead_ins_are_read() {
        let folder = scratch("sfz-piano");
        fs::write(
            folder.join("piano.sfz"),
            "<control> label_cc98=Offset label_cc40=Damper label_cc20=String Res set_hdcc20=0.5 set_cc30=10\n\
             <global> lovel=1 hivel=127\n\
             <region> sample=note.wav key=60 offset=5 offset_oncc98=100 offset_oncc40=9000\n\
             <global> trigger=release\n\
             <master> locc20=1\n\
             <group> volume=-4 amp_veltrack=94 rt_decay=6 lovel=45\n\
             <region> sample=strings.wav key=60\n\
             <master> locc40=1\n\
             <region> sample=needs a controller nothing starts.wav key=61\n\
             <master> hicc30=5\n\
             <region> sample=controller past its top.wav key=62\n\
             <global>\n\
             <master> lokey=-1 hikey=-1\n\
             <group> volume=-20 on_locc64=127 on_hicc64=127 locc64=127 hicc64=127\n\
             <region> lorand=0 hirand=0.5 sample=down one.wav\n\
             <region> lorand=0.5 hirand=1 sample=down two.wav\n\
             <group> on_locc64=0 on_hicc64=0 locc64=0 hicc64=0\n\
             <region> sample=up.wav\n\
             <group> on_locc20=1 on_hicc20=127\n\
             <region> sample=another controller.wav\n\
             <global> trigger=first\n\
             <region> sample=first.wav key=63\n",
        )
        .unwrap();
        let regions = read_sfz(&folder.join("piano.sfz")).unwrap();
        let names: Vec<String> = regions
            .iter()
            .map(|region| region.sample.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, ["note.wav", "strings.wav", "down one.wav", "down two.wav", "up.wav"]);

        // On past the lead-in only the labelled controller skips.
        assert_eq!(regions[0].offset, 105);
        assert_eq!(regions[0].trigger, Trigger::Attack);

        let strings = &regions[1];
        assert_eq!(strings.trigger, Trigger::Release);
        assert_eq!((strings.lowest_touch, strings.highest_touch), (45, 127));
        assert_eq!(strings.fade_db_per_second, 6.0);
        assert_eq!(strings.touch_share, 0.94);

        assert_eq!(regions[2].trigger, Trigger::PedalDown);
        assert_eq!(regions[3].trigger, Trigger::PedalDown);
        assert_eq!(regions[4].trigger, Trigger::PedalUp);
        // A pedal's sound ignores the keys its file gives.
        assert_eq!((regions[2].lowest, regions[2].highest), (0, 127));
    }

    #[test]
    fn a_skipped_start_fades_in_and_the_notes_alone_set_the_loudness() {
        let region = Region {
            offset: 10,
            ..plain_region(PathBuf::new(), 0, 127, 60)
        };
        let recording = Recording {
            channels: 1,
            rate: SAMPLE_RATE,
            frames: vec![0.5; 200],
            loop_points: None,
        };
        let zone = zone_of(&region, &recording);
        assert_eq!(zone.frame_count(), 190);
        assert_eq!(zone.frames[0], 0.0);
        assert!(zone.frames[24] > 0.2 && zone.frames[24] < 0.3);
        assert_eq!(zone.frames[48], 0.5);

        // Right from its start, it needs no fade.
        let whole = zone_of(&plain_region(PathBuf::new(), 0, 127, 60), &recording);
        assert_eq!(whole.frames[0], 0.5);

        let mut release = whole.clone();
        release.trigger = Trigger::Release;
        release.frames = Arc::new(vec![1.0; 10]);
        let mut zones = vec![whole, release];
        make_as_loud(&mut zones);
        assert!((zones[0].peak() - PEAK).abs() < 0.001);
        assert!((zones[1].peak() - 2.0 * PEAK).abs() < 0.001);

        // So do the medium hits alone: a hard one goes past them.
        let mut hard = zones[0].clone();
        hard.lowest_touch = 100;
        hard.frames = Arc::new(vec![1.0; 10]);
        let mut medium = zones[0].clone();
        medium.highest_touch = 99;
        medium.frames = Arc::new(vec![0.5; 10]);
        let mut zones = vec![medium, hard];
        make_as_loud(&mut zones);
        assert!((zones[0].peak() - PEAK).abs() < 0.001);
        assert!((zones[1].peak() - 2.0 * PEAK).abs() < 0.001);
    }

    #[test]
    fn a_drum_pad_has_every_layer_and_no_release() {
        let folder = scratch("sfz-kit");
        for name in ["soft.wav", "medium.wav", "hard.wav", "off.wav"] {
            write_wav(&folder.join(name), &sine(100.0, 100));
        }
        fs::write(
            folder.join("kit.sfz"),
            "<group> key=36\n\
             <region> sample=soft.wav lovel=1 hivel=40\n\
             <region> sample=medium.wav lovel=41 hivel=90\n\
             <region> sample=hard.wav lovel=91 hivel=127\n\
             <region> sample=off.wav trigger=release\n",
        )
        .unwrap();
        let instrument = read_instrument(&folder).unwrap();
        assert_eq!(instrument.zones.len(), 4);
        let mut touches = Vec::new();
        for zone in instrument.zones_on(36) {
            assert_eq!(zone.trigger, Trigger::Attack);
            touches.push((zone.lowest_touch, zone.highest_touch));
        }
        assert_eq!(touches, [(1, 40), (41, 90), (91, 127)]);
        assert!(instrument.zones_on(37).is_empty());
    }

    #[test]
    fn a_recording_at_another_rate_keeps_its_pitch() {
        let folder = scratch("rate");
        let mut samples = Vec::new();
        for frame in 0..44100 {
            let phase = frame as f64 * 441.0 / 44100.0;
            samples.push((phase * std::f64::consts::TAU).sin() as f32);
        }
        write_wav_at(&folder.join("A4.wav"), &samples, 1, 44100);
        let instrument = read_instrument(&folder).unwrap();
        let zone = &instrument.zones[0];
        assert_eq!(zone.frame_count(), 48000);
        let rises = rises(&zone.frames);
        assert!((440..=442).contains(&rises), "{rises} rises in a second");
        // Made as loud as an instrument is.
        assert!((zone.peak() - PEAK).abs() < 0.001);
    }

    #[test]
    fn stereo_stays_stereo_and_more_channels_keep_the_first_two() {
        let folder = scratch("channels");
        let mut four = Vec::new();
        for frame in 0..100 {
            let height = frame as f32 / 200.0;
            four.extend([height, -height, 0.9, 0.9]);
        }
        write_wav_at(&folder.join("C4.wav"), &four, 4, SAMPLE_RATE);
        let instrument = read_instrument(&folder).unwrap();
        let zone = &instrument.zones[0];
        assert_eq!(zone.channels, 2);
        assert_eq!(zone.frame_count(), 100);
        assert!(zone.frames[3] < 0.0);
    }

    #[test]
    fn a_long_recording_is_cut_with_a_fade_unless_it_loops() {
        let mut long = vec![0.5f32; (LONGEST_SECONDS as usize + 2) * SAMPLE_RATE as usize];
        end_quietly(&mut long, 1);
        assert_eq!(long.len(), LONGEST_SECONDS as usize * SAMPLE_RATE as usize);
        assert!(long[long.len() - 1] < 0.001);
        assert_eq!(long[0], 0.5);

        let region = Region {
            looping: Looping::Loops,
            loop_points: Some((100, 200)),
            ..plain_region(PathBuf::new(), 0, 127, 60)
        };
        let recording = Recording {
            channels: 1,
            rate: SAMPLE_RATE,
            frames: vec![0.5; (LONGEST_SECONDS as usize + 2) * SAMPLE_RATE as usize],
            loop_points: None,
        };
        let zone = zone_of(&region, &recording);
        // What comes after the loop is never heard, so it isn't kept.
        assert_eq!(zone.frame_count(), 200);
        assert_eq!((zone.loop_start, zone.loop_end), (100, 200));
    }

    #[test]
    fn a_recording_that_stops_while_it_sounds_fades_out_and_a_finished_one_is_left_alone() {
        // Stereo, 4,000 frames: the last 1,000 fade.
        let mut stopped = vec![0.5f32; 8000];
        end_quietly(&mut stopped, 2);
        assert_eq!(stopped.len(), 8000);
        assert_eq!(stopped[5999], 0.5);
        assert!((stopped[7000] - 0.25).abs() < 0.001);
        assert_eq!(stopped[7000], stopped[7001]);
        assert!(stopped[7999] < 0.001);

        // One whose last frames are 60 dB down or more has died away.
        let mut finished = vec![0.5f32; 4000];
        finished[3700..].fill(0.0004);
        let before = finished.clone();
        end_quietly(&mut finished, 1);
        assert_eq!(finished, before);

        end_quietly(&mut Vec::new(), 1);
        let mut one = vec![0.5f32];
        end_quietly(&mut one, 1);
        assert_eq!(one, vec![0.5]);
    }

    #[test]
    fn a_wav_with_empty_bytes_after_its_format_is_read() {
        let folder = scratch("long format");
        let path = folder.join("C4.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for sample in [16384i16, -16384, 0, 8192] {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();

        // Four empty bytes more, as some recorders write.
        let mut bytes = fs::read(&path).unwrap();
        let (body, size) = wav_chunk(&bytes, b"fmt ").unwrap();
        bytes.splice(body + size..body + size, [0; 4]);
        bytes[body - 4..body].copy_from_slice(&(size as u32 + 4).to_le_bytes());
        assert!(hound::WavReader::new(bytes.as_slice()).is_err());
        fs::write(&path, &bytes).unwrap();
        let recording = decode_wav(&path).unwrap();
        assert_eq!(recording.frames, vec![0.5, -0.5, 0.0, 0.25]);

        // Half a file is refused, not read past its end.
        fs::write(&path, &bytes[..body + 6]).unwrap();
        assert!(decode_wav(&path).is_err());
    }

    #[test]
    fn a_loop_with_a_crossfade_goes_round_without_a_jump() {
        // Two different steady tones, so the loop's ends never match.
        let mut frames = sine(200.0, 24000);
        frames.extend(sine(331.0, 24000));
        let recording = Recording {
            channels: 1,
            rate: SAMPLE_RATE,
            frames,
            loop_points: None,
        };
        let region = Region {
            looping: Looping::Loops,
            loop_points: Some((12000, 40013)),
            loop_crossfade: 0.1,
            ..plain_region(PathBuf::new(), 0, 127, 60)
        };
        let zone = zone_of(&region, &recording);
        assert_eq!((zone.loop_start, zone.loop_end), (12000, 40013));
        // The frame before the loop's end runs on into its start as the
        // recording itself does there.
        let last = zone.frames[40012];
        assert!((last - recording.frames[11999]).abs() < 0.005, "{last}");
        // What comes before the blend is untouched.
        assert_eq!(zone.frames[..35212], recording.frames[..35212]);
        // Halfway through, two sounds that differ are as loud as before.
        let mut power = 0.0;
        for sample in &zone.frames[36400..38800] {
            power += sample * sample;
        }
        let loudness = (power / 2400.0).sqrt();
        assert!((loudness - 0.354).abs() < 0.04, "{loudness}");

        // Longer than what comes before the loop, it stops at the start.
        let early = Region {
            loop_points: Some((100, 40000)),
            loop_crossfade: 9.0,
            ..region
        };
        assert_eq!(zone_of(&early, &recording).loop_start, 100);
    }

    #[test]
    fn the_same_sound_blends_at_its_own_loudness() {
        // A tone whose loop is a whole number of its cycles: blending it
        // with itself changes nothing.
        let mut frames = sine(480.0, 10000);
        let before = frames.clone();
        blend_loop(&mut frames, 1, 4000, 9000, 1000);
        for (blended, plain) in frames.iter().zip(&before) {
            assert!((blended - plain).abs() < 0.001);
        }
    }

    #[test]
    fn a_wav_file_s_own_loop_is_read() {
        let folder = scratch("smpl");
        let path = folder.join("C4.wav");
        write_wav(&path, &sine(440.0, 1000));
        // A sampler chunk with one loop from frame 100 to 899.
        let mut chunk = vec![0u8; 36 + 24];
        chunk[28..32].copy_from_slice(&1u32.to_le_bytes());
        chunk[44..48].copy_from_slice(&100u32.to_le_bytes());
        chunk[48..52].copy_from_slice(&899u32.to_le_bytes());
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend(b"smpl");
        bytes.extend((chunk.len() as u32).to_le_bytes());
        bytes.extend(chunk);
        let riff_size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff_size.to_le_bytes());
        fs::write(&path, bytes).unwrap();

        assert_eq!(wav_loop(&fs::read(&path).unwrap()), Some((100, 900)));
        let instrument = read_instrument(&folder).unwrap();
        assert_eq!((instrument.zones[0].loop_start, instrument.zones[0].loop_end), (100, 900));
    }

    #[test]
    fn a_flac_file_is_read() {
        let folder = scratch("flac");
        fs::write(folder.join("A4.flac"), include_bytes!("test_data/a4.flac")).unwrap();
        let instrument = read_instrument(&folder).unwrap();
        let zone = &instrument.zones[0];
        assert_eq!(zone.root, 69);
        // A tenth of a second of 440 Hz, at 44,100 frames a second.
        assert_eq!(zone.frame_count(), 4800);
        let rises = rises(&zone.frames);
        assert!((43..=45).contains(&rises), "{rises} rises");
    }

    #[test]
    fn an_ogg_file_is_read() {
        let folder = scratch("ogg");
        fs::write(folder.join("A4.ogg"), include_bytes!("test_data/a4.ogg")).unwrap();
        let instrument = read_instrument(&folder).unwrap();
        let zone = &instrument.zones[0];
        assert_eq!(zone.root, 69);
        // Half a second of 440 Hz, at 44,100 frames a second. So short a file
        // can keep a few of the empty frames its last block was filled with.
        assert!((24000..24100).contains(&zone.frame_count()), "{}", zone.frame_count());
        let rises = rises(&zone.frames);
        assert!((218..=221).contains(&rises), "{rises} rises");
    }

    #[test]
    fn an_ogg_file_that_is_cut_short_or_no_ogg_never_crashes() {
        let folder = scratch("broken ogg");
        let whole = include_bytes!("test_data/a4.ogg");
        fs::write(folder.join("none.ogg"), b"").unwrap();
        fs::write(folder.join("words.ogg"), b"not a recording").unwrap();
        fs::write(folder.join("header.ogg"), &whole[..40]).unwrap();
        for name in ["none.ogg", "words.ogg", "header.ogg"] {
            let problem = decode(&folder.join(name)).unwrap_err();
            assert!(problem.contains("can't be read"), "{name}: {problem}");
        }
    }

    #[test]
    fn an_empty_or_missing_instrument_says_why() {
        let folder = scratch("empty");
        let empty = read_instrument(&folder);
        assert!(empty.unwrap_err().contains("no recordings"));
        let missing = read_named(&folder, "Nothing here");
        assert_eq!(missing.unwrap_err(), "there is no instrument called Nothing here");
    }

    #[test]
    fn an_instrument_put_away_still_plays_but_is_not_listed() {
        let jello = scratch("put-away");
        let folder = jello.join("Instruments");
        let archive = jello.join("Archive").join("Instruments");
        for place in [folder.join("Kept"), archive.join("Old"), archive.join("Kept")] {
            fs::create_dir_all(&place).unwrap();
        }
        write_wav(&archive.join("Old").join("c4.wav"), &sine(440.0, 480));

        assert_eq!(names_in(&folder), vec!["Kept"]);
        assert!(read_named(&folder, "Old").is_ok());
        assert_eq!(place_of(&folder, "Old"), archive.join("Old"));
        assert_eq!(place_of(&folder, "Kept"), folder.join("Kept"));
        assert_eq!(place_of(&folder, "Nowhere"), folder.join("Nowhere"));
    }

    #[test]
    fn the_test_instruments_are_listed_and_read_once() {
        use_test_folder();
        let names = list();
        assert!(names.contains(&String::from(TONE)));
        assert!(names.contains(&String::from(KIT)));
        let first = load(TONE).unwrap();
        let again = load(TONE).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(status(TONE), Status::Read);
        assert_eq!(first.zones.len(), 2);
    }
}
