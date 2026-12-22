// The starter instruments (docs/design.md#sampler): free recordings Jello
// can fetch into the Instruments folder, each only once the player asks
// for it on the screen. Nothing comes with Jello itself. A starter is one
// archive holding an SFZ file, a drum family's sixteen recordings, each
// saved under its pad's name with a kit.toml saying what the kit calls each
// pad (docs/design.md#drum-families), or a note map's recordings, kept
// beside the map (src/note_maps.rs).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands;
use crate::drums::{DRUM_PAD_COUNT, pad_named};
use crate::engine::{Kind, LOUDNESS_SHORTEST_MS, LoudnessEnvelope, Oscillator};
use crate::kit_file::{self, KitFile};
use crate::note_maps::{self, NoteMap};
use crate::presets;
use crate::roles::{Role, with_role_line};
use crate::sound_file::{Sound, text_of};
use crate::sound_packs;
use crate::sound_profile::SoundProfile;

// How often the screen hears how far a download has got.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

// The folder in Instruments a download is unpacked in before its
// instrument is moved out. Starting with a dot keeps it off the list.
const UNPACKING: &str = ".unpacking";

// The file an instrument keeps its credit in, beside its recordings.
const CREDITS_FILE: &str = "CREDITS.txt";

// How deep in an unpacked download to look for its SFZ file.
const DEEPEST_LOOK: usize = 4;

// The folder a note map's recordings are kept in, inside its instrument.
// Every map's first line of notes names it.
const SAMPLES: &str = "samples";

// How many recordings download at once.
const DOWNLOADS_AT_ONCE: &str = "16";

// curl's codes for a site that can't be found, reached or heard from.
const NO_CONNECTION: [&str; 8] = ["5", "6", "7", "28", "35", "52", "55", "56"];

// One starter instrument: what it is called once fetched, where it comes
// from, and whose it is.
#[derive(Clone, Copy)]
pub struct Starter {
    pub name: &'static str,
    source: Source,
    // Whether it plays notes or drums, for the screen.
    pub drums: bool,
    pub license: &'static str,
    pub credit: &'static str,
}

// Where a starter's recordings come from.
#[derive(Clone, Copy)]
enum Source {
    // One archive, holding an SFZ file, and how big it is.
    Archive { url: &'static str, bytes: u64 },
    // A drum family's recordings, one per pad, each at its path after
    // `base`. The pads in `choked` share a choke group.
    Pads {
        base: &'static str,
        pads: &'static [PadSource; DRUM_PAD_COUNT],
        choked: &'static [&'static str],
    },
    // A note map and the recordings it plays.
    Map(&'static NoteMap),
}

// One pad's recording in a drum family: the pad, what the kit calls it,
// where the file is after the family's base address, and its size.
pub struct PadSource {
    pad: &'static str,
    label: &'static str,
    path: &'static str,
    bytes: u64,
}

const fn pad_source(pad: &'static str, label: &'static str, path: &'static str, bytes: u64) -> PadSource {
    PadSource {
        pad,
        label,
        path,
        bytes,
    }
}

impl Starter {
    // How many bytes its download is, all its files together.
    fn bytes(&self) -> u64 {
        match &self.source {
            Source::Archive { bytes, .. } => *bytes,
            Source::Pads { pads, .. } => {
                let mut total = 0;
                for pad in pads.iter() {
                    total += pad.bytes;
                }
                total
            }
            Source::Map(map) => {
                let mut total = 0;
                for archive in &map.archives {
                    total += archive.bytes;
                }
                if total > 0 {
                    return total;
                }
                for recording in &map.recordings {
                    total += recording.bytes;
                }
                total
            }
        }
    }
}

// The drum families (docs/design.md#drum-families). Each keeps the same
// finger habits: the deepest drum on the kick keys, the main crack on the
// snare keys, the fast tick on the hat keys, three tuned drums on the tom
// keys. Every file is an exact version, so its size stays true. The taiko
// hits are placed by how deep each one measured, lowest on the kick.
const ELECTRONIC_BASE: &str = "https://raw.githubusercontent.com/freepats/synthesizer-percussion/39bbabce8e0e10aa259d5d94fca329f668733185/samples/";
const ELECTRONIC: [PadSource; DRUM_PAD_COUNT] = [
    pad_source("kick", "kick", "Kick06.flac", 28623),
    pad_source("snare", "snare", "Snare09.flac", 34832),
    pad_source("rim", "claves", "Claves01.flac", 13921),
    pad_source("clap", "clap", "Clap01.flac", 64087),
    pad_source("closed hat", "closed hat", "ClosedHiHat01-01.flac", 27314),
    pad_source("pedal hat", "tight hat", "ClosedHiHat02-01.flac", 43566),
    pad_source("open hat", "open hat", "OpenHiHat02-01.flac", 53740),
    pad_source("low tom", "low tom", "LowTom02-01.flac", 35811),
    pad_source("mid tom", "mid tom", "MidTom02-01.flac", 36295),
    pad_source("high tom", "high tom", "HighTom02-01.flac", 36560),
    pad_source("crash", "cymbal", "Cymbal01-01.flac", 252975),
    pad_source("crash 2", "cymbal 2", "Cymbal02.flac", 213064),
    pad_source("ride", "shaker", "Shaker04.flac", 16197),
    pad_source("ride bell", "snare 2", "Snare14.flac", 45184),
    pad_source("china", "kick 2", "Kick04.flac", 17564),
    pad_source("tambourine", "long shaker", "ShakerLong01.flac", 28299),
];

const BIG_DRUMS_BASE: &str = "https://raw.githubusercontent.com/sgossner/VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e/";
const BIG_DRUMS: [PadSource; DRUM_PAD_COUNT] = [
    pad_source("kick", "bass drum", "Membranophones/Struck Membranophones/Bass Drum 2/bassdrum_hit_ff.wav", 2198042),
    pad_source("snare", "field snare", "Membranophones/Struck Membranophones/Snare Drum, Rope Tension/Low/RopeSnare_low_sn_Main_vl3_rr1.wav", 588662),
    pad_source("rim", "stick", "Membranophones/Struck Membranophones/Snare Drum, Rope Tension/RopeSnare_stick_Main_vl1_rr1.wav", 285098),
    pad_source("clap", "claps", "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav", 141974),
    pad_source("closed hat", "muted frame", "Membranophones/Struck Membranophones/Frame Drum/HDrumS_HitMuted_v3_rr1_Sum.wav", 173168),
    pad_source("pedal hat", "anvil", "Idiophones/Struck Idiophones/Anvil/Anvil_Hit1_v3_rr1_Mid.wav", 410320),
    pad_source("open hat", "frame drum", "Membranophones/Struck Membranophones/Frame Drum/HDrumL_Hit_v3_rr1_Sum.wav", 637712),
    pad_source("low tom", "low boom", "Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v7_rr1_Sum.wav", 1105152),
    pad_source("mid tom", "big tom", "Membranophones/Struck Membranophones/Tom 2/Mallet/TomL_HitM_v4_rr1_Mid.wav", 416188),
    pad_source("high tom", "tom", "Membranophones/Struck Membranophones/Tom 1/Mallet/TomH_HitM_v4_rr1_Mid.wav", 462416),
    pad_source("crash", "clash cymbals", "Idiophones/Struck Idiophones/Clash Cymbals 1/cymbal_crash1_ff2.wav", 2344542),
    pad_source("crash 2", "big cymbal", "Idiophones/Struck Idiophones/Suspended Cymbal 1/susCymb1_hit_fff1.wav", 2285114),
    pad_source("ride", "small frame", "Membranophones/Struck Membranophones/Frame Drum/HDrumS_Hit_v3_rr1_Sum.wav", 370992),
    pad_source("ride bell", "timpani", "Membranophones/Struck Membranophones/Timpani 1/Hit/Timpani3_Hit_v4_rr1_Sum.wav", 1813928),
    pad_source("china", "gong", "Idiophones/Struck Idiophones/Gong 1/gong_f.wav", 5433094),
    pad_source("tambourine", "sleigh bells", "Idiophones/Struck Idiophones/Sleigh Bells/Sleighbells_Hit_rr1_Mid.wav", 441104),
];

const TAIKO_BASE: &str = "https://raw.githubusercontent.com/floe-audio/Taiko-Drums/98b4bd1e35cebf0da9ed777aad3c1055e0024ff7/library/Samples/";
const TAIKO: [PadSource; DRUM_PAD_COUNT] = [
    pad_source("kick", "deep taiko", "Taiko Drum Hit 3-0.flac", 172719),
    pad_source("snare", "taiko hit", "Taiko Hit-0.flac", 74195),
    pad_source("rim", "rim", "Taiko Drum Sticks-0.flac", 214694),
    pad_source("clap", "short taiko", "Taiko C5.flac", 62925),
    pad_source("closed hat", "sticks", "Taiko Lt Sticks-0.flac", 61817),
    pad_source("pedal hat", "sticks 2", "Taiko Lt Sticks-2.flac", 77903),
    pad_source("open hat", "bright taiko", "taiko1-f2.flac", 113953),
    pad_source("low tom", "low taiko", "Taiko Drum 4-0.flac", 148119),
    pad_source("mid tom", "mid taiko", "Taiko Drum Hit 2-3.flac", 194993),
    pad_source("high tom", "high taiko", "Taiko Drum Hit 1-17.flac", 154326),
    pad_source("crash", "taiko crash", "Taiko Crash (Freeze)-2.flac", 94002),
    pad_source("crash 2", "long taiko", "Taiko Drum Hit 1-27.flac", 209210),
    pad_source("ride", "small taiko", "Taiko Drum 6-0.flac", 149321),
    pad_source("ride bell", "taiko 5", "Taiko Drum 5-0.flac", 139267),
    pad_source("china", "long taiko 2", "Taiko Drum Hit 2-5.flac", 211638),
    pad_source("tambourine", "single taiko", "taiko_single.flac", 121247),
];

const HAND_DRUMS_BASE: &str = "https://raw.githubusercontent.com/freepats/world-percussion/e54eb2912a0d6d4444ab205d52f778e27da0fc96/samples/";
const HAND_DRUMS: [PadSource; DRUM_PAD_COUNT] = [
    pad_source("kick", "cajon bass", "CajonFlamenco/106.flac", 36919),
    pad_source("snare", "cajon slap", "CajonFlamenco/217.flac", 35681),
    pad_source("rim", "claves", "Claves/01.flac", 45553),
    pad_source("clap", "hand clap", "HandClap/01_02.flac", 36466),
    pad_source("closed hat", "shaker", "EggShaker/fast_02.flac", 54801),
    pad_source("pedal hat", "muted bongo", "Bongos/2_08.flac", 30861),
    pad_source("open hat", "muted conga", "MutedConga/v1_02_01.flac", 24289),
    pad_source("low tom", "low conga", "LowConga/v4_01_01.flac", 32284),
    pad_source("mid tom", "conga", "Conga/v3_01_01.flac", 35422),
    pad_source("high tom", "high conga", "HighConga/v3_01_01.flac", 30463),
    pad_source("crash", "tambourine", "Tambourine/01_01.flac", 43679),
    pad_source("crash 2", "tambourine roll", "Tambourine/fast_03.wav", 13721),
    pad_source("ride", "high bongo", "Bongos/1_01.flac", 49247),
    pad_source("ride bell", "low bongo", "Bongos/2_10.flac", 45697),
    pad_source("china", "darbuka doom", "Darbuka/doom_01_01.flac", 55319),
    pad_source("tambourine", "darbuka tak", "Darbuka/tak_02_01.flac", 49634),
];

// The starters that aren't note maps.
const STARTERS: [Starter; 5] = [
    Starter {
        name: "AVL Black Pearl",
        source: Source::Archive {
            url: "https://www.bandshed.net/sounds/AVLDrumkits_SFZ/BLACK_PEARL_2023_repack.zip",
            bytes: 14_176_289,
        },
        drums: true,
        license: "CC BY-SA 3.0",
        credit: "Glen MacArthur, AVL Drumkits",
    },
    Starter {
        name: "Electronic Drums",
        source: Source::Pads {
            base: ELECTRONIC_BASE,
            pads: &ELECTRONIC,
            choked: &["closed hat", "pedal hat", "open hat"],
        },
        drums: true,
        license: "CC0 1.0",
        credit: "FreePats Synthesizer Percussion",
    },
    Starter {
        name: "Big Drums",
        source: Source::Pads {
            base: BIG_DRUMS_BASE,
            pads: &BIG_DRUMS,
            // The muted frame drum stops the open one ringing.
            choked: &["closed hat", "open hat"],
        },
        drums: true,
        license: "CC0 1.0",
        credit: "Versilian Community Sample Library, Sam Gossner",
    },
    Starter {
        name: "Taiko Drums",
        source: Source::Pads {
            base: TAIKO_BASE,
            pads: &TAIKO,
            choked: &[],
        },
        drums: true,
        license: "CC BY-SA 4.0",
        credit: "SCC Taiko Drums, S. Christian Collins, samples by Subaqueous",
    },
    Starter {
        name: "Hand Drums",
        source: Source::Pads {
            base: HAND_DRUMS_BASE,
            pads: &HAND_DRUMS,
            choked: &[],
        },
        drums: true,
        license: "CC0 1.0",
        credit: "FreePats World Percussion",
    },
];

// Every starter: these five, then the note maps.
pub fn all() -> &'static [Starter] {
    static ALL: OnceLock<Vec<Starter>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut starters = STARTERS.to_vec();
        for map in note_maps::all() {
            starters.push(starter_of(map));
        }
        starters
    })
}

fn starter_of(map: &'static NoteMap) -> Starter {
    Starter {
        name: map.name,
        source: Source::Map(map),
        drums: map.role == Role::Drums,
        license: map.license,
        credit: map.credit,
    }
}

// The starters asked for and not fetched yet, oldest first. They come one at
// a time: the first is downloading and the others wait.
#[derive(Default)]
pub struct Starters {
    asked: Vec<&'static str>,
}

impl Starters {
    // Asks for starter `name`, and says whether it is the only one, so whoever
    // asked has to fetch it. Asking twice changes nothing.
    fn ask(&mut self, name: &'static str) -> bool {
        if self.asked.contains(&name) {
            return false;
        }
        self.asked.push(name);
        self.asked.len() == 1
    }

    // Takes the first off the list, fetched or failed, and gives the next one
    // to fetch.
    fn next_after_first(&mut self) -> Option<&'static str> {
        self.asked.remove(0);
        self.asked.first().copied()
    }
}

// A starter as the screen shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StarterView {
    pub name: &'static str,
    pub megabytes: u64,
    pub drums: bool,
    license: &'static str,
    credit: &'static str,
    // True once its folder is in Instruments.
    pub fetched: bool,
    pub downloading: bool,
    // True while it waits for another one to finish downloading.
    pub waiting: bool,
}

pub fn starter_views(folder: Option<&Path>, starters: &Starters) -> Vec<StarterView> {
    let mut views = Vec::new();
    for starter in all() {
        let mut fetched = false;
        if let Some(folder) = folder {
            fetched = folder.join(starter.name).is_dir();
        }
        let downloading = starters.asked.first() == Some(&starter.name);
        views.push(StarterView {
            name: starter.name,
            megabytes: megabytes_of(starter.bytes()),
            drums: starter.drums,
            license: starter.license,
            credit: starter.credit,
            fetched,
            downloading,
            waiting: !downloading && starters.asked.contains(&starter.name),
        });
    }
    views
}

// Megabytes as the Download button says them, rounded up, so a small
// kit never says 0.
fn megabytes_of(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

fn starter_named(name: &str) -> Option<&'static Starter> {
    for starter in all() {
        if starter.name == name {
            return Some(starter);
        }
    }
    None
}

// How one download went, as the screen hears it ("starter-done").
#[derive(Clone, Serialize)]
struct StarterDone {
    name: &'static str,
    // Why it couldn't be fetched, or None.
    problem: Option<String>,
}

// Downloads starter `name` into the Instruments folder, telling the screen
// how far it has got ("starter-download") and how it went ("starter-done"),
// then unpacks it there. Asked for while another one is downloading, it
// waits its turn. Only the player starts this: with a click on the starter,
// or with a Yes to the agent asking for it (src/sounds_tool.rs).
#[tauri::command(async)]
pub fn download_starter(app: AppHandle, name: String) -> Result<(), String> {
    let Some(starter) = starter_named(&name) else {
        return Err(format!("there is no starter instrument called {name}"));
    };
    let folder = commands::instruments_folder(&app)?;
    if folder.join(starter.name).is_dir() {
        return Ok(());
    }
    let starters = app.state::<Mutex<Starters>>();
    let fetches_it = starters.lock().unwrap().ask(starter.name);
    let _ = app.emit("instruments-changed", ());
    if !fetches_it {
        return Ok(());
    }

    let mut next = Some(starter.name);
    while let Some(starter) = next.and_then(starter_named) {
        let result = fetch(&app, starter, &folder);
        next = starters.lock().unwrap().next_after_first();
        let done = StarterDone {
            name: starter.name,
            problem: result.err(),
        };
        let _ = app.emit("starter-done", done);
        let _ = app.emit("instruments-changed", ());
    }
    Ok(())
}

fn fetch(app: &AppHandle, starter: &Starter, folder: &Path) -> Result<(), String> {
    let progress = |received: u64| tell_progress(app, starter, received);
    match &starter.source {
        Source::Archive { url, bytes } => {
            fetch_archive(starter, url, *bytes, folder, &progress)?;
        }
        Source::Pads { base, pads, choked } => {
            fetch_pads(starter, base, pads, choked, folder, &progress)?;
        }
        Source::Map(map) => {
            fetch_map(starter, map, map.from, folder, &progress)?;
        }
    }

    // An instrument that won't come with its preset still plays.
    if let Ok(sounds) = commands::sounds_folder(app) {
        let _ = save_preset_of(starter, &sounds);
        let _ = sound_packs::save_presets(&sounds, folder);
    }
    Ok(())
}

// The unpacking folder in `folder`, made new and empty.
fn fresh_unpacking(folder: &Path) -> Result<PathBuf, String> {
    let unpacking = folder.join(UNPACKING);
    let _ = fs::remove_dir_all(&unpacking);
    fs::create_dir_all(&unpacking).map_err(|error| format!("the Instruments folder couldn't be made: {error}"))?;
    Ok(unpacking)
}

// Downloads the archive at `url`, `bytes` long, unpacks it and keeps the
// folder holding its SFZ file as starter `starter` in `folder`.
fn fetch_archive(starter: &Starter, url: &str, bytes: u64, folder: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    let unpacking = fresh_unpacking(folder)?;
    let archive = unpacking.join(archive_name(url));
    let whole = Download {
        url: String::from(url),
        file: archive.clone(),
        bytes,
    };
    let result = download_all(&[whole], starter.name, progress);
    let result = result.and_then(|_| unpack(&archive, &unpacking));
    let result = result.and_then(|_| keep_instrument(starter, &unpacking, folder));
    let _ = fs::remove_dir_all(&unpacking);
    result
}

// Makes `starter`'s folder with `make`, then keeps it in `folder`. If
// anything goes wrong, nothing is kept.
fn make_and_keep(starter: &Starter, folder: &Path, make: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let unpacking = fresh_unpacking(folder)?;
    let made = unpacking.join(starter.name);
    let result = make(&made);
    let result = result.and_then(|_| fs::rename(&made, folder.join(starter.name)).map_err(|error| not_kept(starter, error)));
    let _ = fs::remove_dir_all(&unpacking);
    result?;
    kit_file::forget_all();
    Ok(())
}

fn not_kept(starter: &Starter, error: std::io::Error) -> String {
    format!("{} couldn't be kept: {error}", starter.name)
}

// Downloads each of a drum family's `pads` from after `base`, saved under
// its pad's name, then writes the kit's kit.toml and credits, and keeps
// the kit as starter `starter` in `folder`. A file that fails or comes
// short keeps nothing.
fn fetch_pads(
    starter: &Starter,
    base: &str,
    pads: &[PadSource; DRUM_PAD_COUNT],
    choked: &[&str],
    folder: &Path,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    make_and_keep(starter, folder, |kit| {
        let mut downloads = Vec::new();
        for pad in pads {
            downloads.push(Download {
                url: format!("{base}{}", url_path(pad.path)),
                file: kit.join(pad_file_name(pad)),
                bytes: pad.bytes,
            });
        }
        fs::create_dir_all(kit).map_err(|error| not_kept(starter, error))?;
        download_all(&downloads, starter.name, progress)?;
        write_beside(starter, kit, kit_file::FILE_NAME, &kit_file_of(starter, pads, choked).text())?;
        write_beside(starter, kit, CREDITS_FILE, &credits_of(starter, base, pads))
    })
}

// Downloads every recording note map `map` plays from after `from`, then
// writes the map, its credits and a drum kit's kit.toml beside them, and
// keeps it all as starter `starter` in `folder`. A file that fails or
// comes short keeps nothing.
fn fetch_map(starter: &Starter, map: &NoteMap, from: &str, folder: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    make_and_keep(starter, folder, |made| {
        let samples = made.join(SAMPLES);
        fs::create_dir_all(&samples).map_err(|error| not_kept(starter, error))?;
        if map.archives.is_empty() {
            download_recordings(starter, map, from, &samples, progress)?;
        } else {
            take_from_archives(starter, map, &samples, progress)?;
        }
        write_beside(starter, made, &format!("{}.sfz", starter.name), map.text)?;
        write_beside(starter, made, CREDITS_FILE, &map_credits_of(starter, map))?;
        if starter.drums {
            write_beside(starter, made, kit_file::FILE_NAME, &mapped_kit_file_of(starter, map).text())?;
        }
        Ok(())
    })
}

// Downloads every recording of note map `map`, each from its path after
// `from`, into `samples`.
fn download_recordings(starter: &Starter, map: &NoteMap, from: &str, samples: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    let mut downloads = Vec::new();
    for recording in &map.recordings {
        downloads.push(Download {
            url: format!("{from}{}", url_path(recording.path)),
            file: samples.join(recording.file_name()),
            bytes: recording.bytes,
        });
    }
    download_all(&downloads, starter.name, progress)
}

// Downloads the archives of note map `map` and moves the recordings it plays
// out of them into `samples`.
fn take_from_archives(starter: &Starter, map: &NoteMap, samples: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    let unpacked = samples.with_file_name("unpacked");
    fs::create_dir_all(&unpacked).map_err(|error| not_kept(starter, error))?;
    let mut downloads = Vec::new();
    for archive in &map.archives {
        downloads.push(Download {
            url: String::from(archive.url),
            file: unpacked.join(archive_name(archive.url)),
            bytes: archive.bytes,
        });
    }
    download_all(&downloads, starter.name, progress)?;
    for download in &downloads {
        unpack(&download.file, &unpacked)?;
    }
    for recording in &map.recordings {
        let from = unpacked.join(recording.path);
        if received_of(&from) != recording.bytes {
            return Err(format!("{} didn't come whole, so it wasn't kept", starter.name));
        }
        fs::rename(&from, samples.join(recording.file_name())).map_err(|error| not_kept(starter, error))?;
    }
    fs::remove_dir_all(&unpacked).map_err(|error| not_kept(starter, error))
}

// Writes `text` as the file called `name` in `made`, the folder of
// `starter`.
fn write_beside(starter: &Starter, made: &Path, name: &str, text: &str) -> Result<(), String> {
    fs::write(made.join(name), text).map_err(|error| not_kept(starter, error))
}

// `path` as it goes in an address: each space written %20 and each "#",
// which note names have, %23.
fn url_path(path: &str) -> String {
    path.replace(' ', "%20").replace('#', "%23")
}

// The name pad `pad`'s recording is saved under, like "closed hat.flac",
// so the instrument reader knows which pad it is.
fn pad_file_name(pad: &PadSource) -> String {
    let mut extension = String::from("wav");
    if let Some((_, last)) = pad.path.rsplit_once('.') {
        extension = last.to_lowercase();
    }
    format!("{}.{extension}", pad.pad)
}

// What a drum family's kit.toml says: each pad's label, the `choked` pads
// in one choke group and the rest in none, and whose the recordings are.
fn kit_file_of(starter: &Starter, pads: &[PadSource; DRUM_PAD_COUNT], choked: &[&str]) -> KitFile {
    let mut kit = KitFile::plain();
    kit.groups = [0; DRUM_PAD_COUNT];
    for source in pads {
        if let Some(pad) = pad_named(source.pad) {
            kit.labels[pad] = String::from(source.label);
        }
    }
    for name in choked {
        if let Some(pad) = pad_named(name) {
            kit.groups[pad] = 1;
        }
    }
    kit.credit = Some(String::from(starter.credit));
    kit.license = Some(String::from(starter.license));
    kit
}

// What the kit.toml of a kit made from note map `map` says: the pads it
// calls by another name, and whose the recordings are. Its hats choke as a
// new song's do.
fn mapped_kit_file_of(starter: &Starter, map: &NoteMap) -> KitFile {
    let mut kit = KitFile::plain();
    for (pad_name, label) in &map.labels {
        if let Some(pad) = pad_named(pad_name) {
            kit.labels[pad] = String::from(*label);
        }
    }
    kit.credit = Some(String::from(starter.credit));
    kit.license = Some(String::from(starter.license));
    kit
}

// The start of a CREDITS.txt: whose the recordings are, their license and
// where they came from, as the licenses ask.
fn credits_start(starter: &Starter, from: &str) -> String {
    let mut text = String::new();
    text.push_str(&format!("{}\n\n", starter.name));
    text.push_str(&format!("Recordings: {}\n", starter.credit));
    text.push_str(&format!("License: {}\n", starter.license));
    text.push_str(&format!("From: {from}\n\n"));
    text
}

// A drum family's CREDITS.txt, saying where each pad's file came from.
fn credits_of(starter: &Starter, base: &str, pads: &[PadSource; DRUM_PAD_COUNT]) -> String {
    let mut text = credits_start(starter, base);
    text.push_str("Jello saved each file under its pad's name and changed nothing else.\n\n");
    for pad in pads {
        text.push_str(&format!("{}: {}\n", pad_file_name(pad), pad.path));
    }
    text
}

// A note map's CREDITS.txt, saying where each recording came from.
fn map_credits_of(starter: &Starter, map: &NoteMap) -> String {
    let mut text = credits_start(starter, map.from);
    text.push_str("The recordings are unchanged. Jello's own SFZ file says how they play.\n\n");
    for recording in &map.recordings {
        text.push_str(&format!("{}\n", recording.path));
    }
    text
}

// Saves the preset `starter` comes with in `folder`: only a place to start
// from, every value of it the song's own to change once loaded. A drum kit
// has none: a drums track plays it as it is.
fn save_preset_of(starter: &Starter, folder: &Path) -> Result<(), String> {
    if starter.drums {
        return Ok(());
    }
    if let Source::Map(map) = &starter.source {
        save_preset(folder, map.name, starter.name, (map.attack_ms, map.release_ms), map.role)?;
    }
    Ok(())
}

// Saves preset `name` in `folder`, playing `instrument` as recorded, coming
// in and fading out over the two times in `ms`, unless the player already
// has one called that.
fn save_preset(folder: &Path, name: &str, instrument: &str, ms: (u32, u32), role: Role) -> Result<(), String> {
    for preset in presets::list(folder, None) {
        if preset.name.to_lowercase() == name.to_lowercase() {
            return Ok(());
        }
    }
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let text = with_role_line(&text_of(&recorded_sound(instrument, ms)), role);
    fs::write(folder.join(format!("{name}.sound")), text).map_err(|error| error.to_string())
}

// A sound playing `instrument` as recorded, each note coming in over the
// attack and fading over the release once its key comes up.
fn recorded_sound(instrument: &str, (attack_ms, release_ms): (u32, u32)) -> Sound {
    let mut sound = SoundProfile::new().sound();
    sound.oscillators[0] = Oscillator {
        kind: Kind::Sample,
        ..sound.oscillators[0]
    };
    sound.instruments[0] = Some(String::from(instrument));
    sound.loudness_envelope = LoudnessEnvelope {
        attack_ms,
        decay_ms: LOUDNESS_SHORTEST_MS,
        sustain: 100,
        release_ms,
    };
    sound
}

// The download's file name: the last part of its address.
fn archive_name(url: &str) -> String {
    let mut name = "download";
    if let Some(last) = url.rsplit('/').next() {
        name = last;
    }
    String::from(name)
}

// One file to download: its address, where to save it and how big it is.
struct Download {
    url: String,
    file: PathBuf,
    bytes: u64,
}

// Downloads every one of `downloads` with curl, several at once, telling
// `progress` how many bytes have come in all every so often. Fails unless
// each came whole; `name` is what the words of a failure call them.
fn download_all(downloads: &[Download], name: &str, progress: &dyn Fn(u64)) -> Result<(), String> {
    // curl comes with macOS and Windows.
    let mut curl = crate::quiet::command("curl")
        .args(["--location", "--fail", "--fail-early", "--silent", "--show-error", "--retry", "3"])
        .args(["--parallel", "--parallel-max", DOWNLOADS_AT_ONCE, "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("the download couldn't start: {error}"))?;
    // curl reads the whole list before it starts. Closing it, as this drops
    // it, ends the list.
    if let Some(mut list) = curl.stdin.take() {
        let _ = list.write_all(curl_list_of(downloads).as_bytes());
    }
    let mut told = Instant::now();
    let status = loop {
        if let Some(status) = curl.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if told.elapsed() >= PROGRESS_EVERY {
            progress(received_in_all(downloads));
            told = Instant::now();
        }
        thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        let mut said = String::new();
        if let Some(mut errors) = curl.stderr.take() {
            let _ = errors.read_to_string(&mut said);
        }
        return Err(format!("{name} couldn't download: {}", curl_problem(&said)));
    }
    for download in downloads {
        if received_of(&download.file) != download.bytes {
            return Err(format!("{name} didn't come whole, so it wasn't kept"));
        }
    }
    progress(received_in_all(downloads));
    Ok(())
}

// Why curl failed, in a few words, from all it `said`. It says a line for
// every file, "curl: (7) Failed to connect", and the first is the cause: it
// stops the others itself.
fn curl_problem(said: &str) -> String {
    for line in said.lines() {
        let Some((code, words)) = line.strip_prefix("curl: (").and_then(|rest| rest.split_once(") ")) else {
            continue;
        };
        if NO_CONNECTION.contains(&code) {
            return String::from("no connection");
        }
        return String::from(words.trim());
    }
    String::from(said.trim())
}

// `downloads` as curl reads them from its config: each address, and the
// file it goes in.
fn curl_list_of(downloads: &[Download]) -> String {
    let mut list = String::new();
    for download in downloads {
        list.push_str(&format!("url = {}\n", curl_quoted(&download.url)));
        list.push_str(&format!("output = {}\n", curl_quoted(&download.file.to_string_lossy())));
    }
    list
}

// `text` in the quotes a curl config takes, where a "\", as in a Windows
// path, is written twice.
fn curl_quoted(text: &str) -> String {
    let safe = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{safe}\"")
}

fn received_in_all(downloads: &[Download]) -> u64 {
    let mut received = 0;
    for download in downloads {
        received += received_of(&download.file);
    }
    received
}

fn received_of(archive: &Path) -> u64 {
    match fs::metadata(archive) {
        Ok(file) => file.len(),
        Err(_) => 0,
    }
}

fn tell_progress(app: &AppHandle, starter: &Starter, received: u64) {
    let progress = json!({ "name": starter.name, "received": received, "total": starter.bytes() });
    let _ = app.emit("starter-download", progress);
}

// Unpacks `archive` into `into` with tar, which comes with macOS and
// Windows and reads both .zip and .tar.gz. It refuses any file that would
// land outside `into`.
fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let output = crate::quiet::command("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| format!("the download couldn't be unpacked: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("the download couldn't be unpacked: {}", said.trim()));
    }
    let _ = fs::remove_file(archive);
    Ok(())
}

// Moves the folder holding the unpacked SFZ file into Instruments, named
// for the starter, with any license or readme from the folders above it.
fn keep_instrument(starter: &Starter, unpacking: &Path, folder: &Path) -> Result<(), String> {
    let Some(found) = folder_with_sfz(unpacking, 0) else {
        return Err(format!("{} came without an SFZ file Jello can read", starter.name));
    };
    let mut above = found.parent();
    while let Some(parent) = above {
        if !parent.starts_with(unpacking) {
            break;
        }
        copy_notes(parent, &found);
        above = parent.parent();
    }
    let kept = folder.join(starter.name);
    fs::rename(&found, &kept).map_err(|error| format!("{} couldn't be kept: {error}", starter.name))?;
    Ok(())
}

// The first folder, looking level by level from `folder` down, that holds
// an SFZ file, or None.
fn folder_with_sfz(folder: &Path, depth: usize) -> Option<PathBuf> {
    let mut inside = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            inside.push(path);
            continue;
        }
        let extension = path.extension().map(|text| text.to_string_lossy().to_lowercase());
        if extension.as_deref() == Some("sfz") {
            return Some(folder.to_path_buf());
        }
    }
    if depth >= DEEPEST_LOOK {
        return None;
    }
    inside.sort();
    for path in inside {
        if let Some(found) = folder_with_sfz(&path, depth + 1) {
            return Some(found);
        }
    }
    None
}

// Copies each license or readme file in `from` into `into`, so the
// instrument keeps who made it and on what terms.
fn copy_notes(from: &Path, into: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let is_note = name.contains("licen") || name.contains("readme") || name.contains("copying");
        if is_note {
            let _ = fs::copy(&path, into.join(entry.file_name()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::test_folder;

    #[test]
    fn a_preset_plays_its_instrument_as_recorded_and_never_replaces_the_player_s() {
        let folder = test_folder("piano").join("made if missing");
        save_preset(&folder, "Grand Piano", "A piano", (30, 400), Role::Keys).unwrap();
        let new_song = SoundProfile::new();
        let sound = presets::read(&folder, "Grand Piano", &new_song).unwrap();
        assert_eq!(sound.oscillators[0].kind, Kind::Sample);
        assert_eq!(sound.oscillators[0].level, 100);
        assert_eq!(sound.instruments[0].as_deref(), Some("A piano"));
        assert_eq!(sound.loudness_envelope.attack_ms, 30);
        assert_eq!(sound.loudness_envelope.sustain, 100);
        assert_eq!(sound.loudness_envelope.release_ms, 400);
        let text = fs::read_to_string(folder.join("Grand Piano.sound")).unwrap();
        assert_eq!(crate::roles::written_role(&text), Some(Role::Keys));

        save_preset(&folder, "GRAND piano", "Another piano", (1, 20), Role::Bass).unwrap();
        assert_eq!(presets::list(&folder, None).len(), 1);
        let sound = presets::read(&folder, "Grand Piano", &new_song).unwrap();
        assert_eq!(sound.instruments[0].as_deref(), Some("A piano"));
    }

    // A folder of its own in the temp folder, emptied first.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("jello-starters-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_instrument_is_the_folder_its_sfz_is_in_with_its_license() {
        let unpacking = scratch("found");
        let inner = unpacking.join("Kit 2023").join("SFZ");
        fs::create_dir_all(&inner).unwrap();
        fs::write(unpacking.join("Kit 2023").join("LICENSE.txt"), "CC BY-SA 3.0").unwrap();
        fs::write(inner.join("kit.sfz"), "<region> sample=kick.wav").unwrap();
        let instruments = scratch("kept");

        keep_instrument(starter_named("AVL Black Pearl").unwrap(), &unpacking, &instruments).unwrap();
        let kept = instruments.join("AVL Black Pearl");
        assert!(kept.join("kit.sfz").is_file());
        assert!(kept.join("LICENSE.txt").is_file());
    }

    #[test]
    fn a_download_without_an_sfz_is_not_kept() {
        let unpacking = scratch("empty");
        fs::write(unpacking.join("readme.txt"), "nothing here").unwrap();
        let instruments = scratch("none kept");
        let result = keep_instrument(starter_named("AVL Black Pearl").unwrap(), &unpacking, &instruments);
        assert!(result.is_err());
        assert!(!instruments.join("AVL Black Pearl").exists());
    }

    #[test]
    fn a_zip_unpacks_with_tar() {
        // tar comes with macOS and Windows, and Jello unpacks every starter
        // with it.
        let folder = scratch("zip");
        let source = folder.join("Drums");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("drums.sfz"), "<region> sample=kick.wav").unwrap();
        let archive = folder.join("drums.zip");
        let made = std::process::Command::new("tar")
            .arg("-a")
            .arg("-cf")
            .arg(&archive)
            .arg("-C")
            .arg(&folder)
            .arg("Drums")
            .status()
            .unwrap();
        assert!(made.success());
        let into = folder.join("into");
        fs::create_dir_all(&into).unwrap();

        unpack(&archive, &into).unwrap();
        assert!(into.join("Drums").join("drums.sfz").is_file());
        assert!(!archive.exists());
    }

    // The drum families, with their sources.
    fn families() -> Vec<(&'static Starter, &'static [PadSource; DRUM_PAD_COUNT], &'static [&'static str])> {
        let mut found = Vec::new();
        for starter in &STARTERS {
            if let Source::Pads { pads, choked, .. } = &starter.source {
                found.push((starter, *pads, *choked));
            }
        }
        found
    }

    #[test]
    fn every_drum_family_fills_each_pad_once_with_a_label_that_fits() {
        assert_eq!(families().len(), 4);
        for (starter, pads, choked) in families() {
            assert!(starter.drums);
            let mut filled = [false; DRUM_PAD_COUNT];
            for source in pads {
                let pad = pad_named(source.pad).unwrap();
                assert!(!filled[pad], "{} fills {} twice", starter.name, source.pad);
                filled[pad] = true;
                assert_eq!(kit_file::shown_text(source.label, kit_file::MOST_LABEL_CHARS).as_deref(), Some(source.label));
                assert!(source.bytes > 0);
                // Only spaces need writing another way in an address.
                for odd in ['#', '?', '%', '"'] {
                    assert!(!source.path.contains(odd), "{}", source.path);
                }
                let extension = pad_file_name(source).rsplit_once('.').unwrap().1.to_string();
                assert!(extension == "wav" || extension == "flac");
            }
            for name in choked {
                assert!(pad_named(name).is_some());
            }
        }
    }

    #[test]
    fn a_family_s_size_is_all_its_files_together() {
        let (taiko, pads, _) = families()[2];
        assert_eq!(taiko.name, "Taiko Drums");
        let mut total = 0;
        for pad in pads {
            total += pad.bytes;
        }
        assert_eq!(taiko.bytes(), total);
        assert_eq!(taiko.bytes(), 2_200_329);
        assert_eq!(megabytes_of(620_036), 1);
        assert_eq!(megabytes_of(2_000_000), 2);
        assert_eq!(megabytes_of(0), 0);
        assert_eq!(url_path("Bass Drum 2/hit ff.wav"), "Bass%20Drum%202/hit%20ff.wav");
    }

    // A drum family whose sixteen recordings are short WAVs in `source`,
    // named with spaces and odd case, as the real ones are.
    fn local_family(source: &Path) -> &'static [PadSource; DRUM_PAD_COUNT] {
        let mut pads = Vec::new();
        for (place, pad) in crate::drums::PAD_NAMES.iter().enumerate() {
            let name = format!("Hit {place} Of Mine.WAV");
            // Stereo: left and right take turns.
            let samples = vec![0.25; 2 * (64 + place * 8)];
            crate::wav::write_wav(&source.join(&name), &samples, 48000).unwrap();
            let bytes = fs::metadata(source.join(&name)).unwrap().len();
            let path: &'static str = Box::leak(name.into_boxed_str());
            let label: &'static str = Box::leak(format!("drum {place}").into_boxed_str());
            pads.push(pad_source(pad, label, path, bytes));
        }
        let pads: [PadSource; DRUM_PAD_COUNT] = pads.try_into().ok().unwrap();
        Box::leak(Box::new(pads))
    }

    fn base_of(source: &Path) -> String {
        format!("file://{}/", url_path(&source.to_string_lossy()))
    }

    #[test]
    fn a_drum_family_is_kept_whole_named_by_pad_and_plays_as_a_kit() {
        let source = scratch("family source");
        let pads = local_family(&source);
        let instruments = scratch("family kept");
        let starter = starter_named("Taiko Drums").unwrap();
        let heard = Mutex::new(Vec::new());
        let progress = |received: u64| heard.lock().unwrap().push(received);

        fetch_pads(starter, &base_of(&source), pads, &["open hat", "crash"], &instruments, &progress).unwrap();
        let kept = instruments.join(starter.name);
        assert!(kept.join("kick.wav").is_file());
        assert!(kept.join("closed hat.wav").is_file());
        assert!(kept.join(CREDITS_FILE).is_file());
        assert!(!instruments.join(UNPACKING).exists());

        let kit = kit_file::read(&kept);
        assert_eq!(kit.labels[0], "drum 0");
        assert_eq!(kit.labels[15], "drum 15");
        assert_eq!(kit.groups[pad_named("open hat").unwrap()], 1);
        assert_eq!(kit.groups[pad_named("crash").unwrap()], 1);
        assert_eq!(kit.groups[pad_named("closed hat").unwrap()], 0);
        assert_eq!(kit.license.as_deref(), Some("CC BY-SA 4.0"));
        let credits = fs::read_to_string(kept.join(CREDITS_FILE)).unwrap();
        assert!(credits.contains("S. Christian Collins"));
        assert!(credits.contains("kick.wav: Hit 0 Of Mine.WAV"));

        // Every pad plays its own recording.
        let instrument = crate::instruments::read_instrument(&kept).unwrap();
        for pad in 0..DRUM_PAD_COUNT {
            let note = crate::drums::gm_notes_of(pad)[0];
            let zones = instrument.zones_on(note);
            assert_eq!(zones.len(), 1);
            assert_eq!(zones[0].frame_count(), (64 + pad * 8) as u64);
        }

        // The last progress heard is the whole kit.
        let mut total = 0;
        for pad in pads {
            total += pad.bytes;
        }
        assert_eq!(heard.lock().unwrap().last().copied(), Some(total));
    }

    #[test]
    fn a_drum_family_with_a_file_short_or_missing_keeps_nothing() {
        let source = scratch("family short");
        let pads = local_family(&source);
        let instruments = scratch("family short kept");
        let starter = starter_named("Big Drums").unwrap();

        // The tenth file comes a byte short.
        let tenth = source.join(pads[9].path);
        let whole = fs::read(&tenth).unwrap();
        fs::write(&tenth, &whole[..whole.len() - 1]).unwrap();
        let result = fetch_pads(starter, &base_of(&source), pads, &[], &instruments, &|_| {});
        assert_eq!(result, Err(String::from("Big Drums didn't come whole, so it wasn't kept")));
        assert!(!instruments.join(starter.name).exists());
        assert!(!instruments.join(UNPACKING).exists());

        // The last file is missing.
        fs::write(&tenth, &whole).unwrap();
        fs::remove_file(source.join(pads[15].path)).unwrap();
        let result = fetch_pads(starter, &base_of(&source), pads, &[], &instruments, &|_| {});
        assert!(result.unwrap_err().starts_with("Big Drums couldn't download"));
        assert!(!instruments.join(starter.name).exists());
        assert!(!instruments.join(UNPACKING).exists());

        // Nothing answers at the address, for any of the files.
        let result = fetch_pads(starter, "http://127.0.0.1:9/", pads, &[], &instruments, &|_| {});
        assert_eq!(result, Err(String::from("Big Drums couldn't download: no connection")));
        assert!(!instruments.join(UNPACKING).exists());
    }

    #[test]
    fn a_failed_download_says_why_in_a_few_words() {
        for (said, words) in [
            (
                "curl: (7) Failed to connect to a.net port 443\ncurl: (42) Transfer aborted due to critical error\n",
                "no connection",
            ),
            ("curl: (6) Could not resolve host: a.net\n", "no connection"),
            ("Warning: slow\ncurl: (22) The requested URL returned error: 404\n", "The requested URL returned error: 404"),
            ("something else\n", "something else"),
            ("", ""),
        ] {
            assert_eq!(curl_problem(said), words);
        }
    }

    #[test]
    fn starters_asked_for_together_come_one_after_another() {
        let mut starters = Starters::default();
        assert!(starters.ask("Harp"));
        assert!(!starters.ask("Sitar"));
        assert!(!starters.ask("Tuba"));
        assert!(!starters.ask("Harp"));
        assert!(!starters.ask("Sitar"));

        let folder = scratch("asked");
        fs::create_dir_all(folder.join("Kalimba")).unwrap();
        let now = |starters: &Starters| {
            let mut words = Vec::new();
            for view in starter_views(Some(&folder), starters) {
                if view.downloading {
                    words.push(format!("{} downloading", view.name));
                }
                if view.waiting {
                    words.push(format!("{} waiting", view.name));
                }
                assert_eq!(view.fetched, view.name == "Kalimba");
            }
            words
        };
        assert_eq!(now(&starters), vec!["Tuba waiting", "Harp downloading", "Sitar waiting"]);

        assert_eq!(starters.next_after_first(), Some("Sitar"));
        assert_eq!(now(&starters), vec!["Tuba waiting", "Sitar downloading"]);
        assert!(!starters.ask("Harp"));
        assert_eq!(starters.next_after_first(), Some("Tuba"));
        assert_eq!(starters.next_after_first(), Some("Harp"));
        assert_eq!(starters.next_after_first(), None);
        assert!(now(&starters).is_empty());
        assert!(starters.ask("Tuba"));
    }

    #[test]
    fn every_starter_has_its_own_name_and_a_download_name() {
        for (place, starter) in all().iter().enumerate() {
            assert!(starter.bytes() > 0);
            for other in &all()[place + 1..] {
                assert_ne!(starter.name.to_lowercase(), other.name.to_lowercase());
            }
        }
        assert_eq!(archive_name("https://a.net/kits/BLACK_PEARL_2023_repack.zip"), "BLACK_PEARL_2023_repack.zip");
        assert!(starter_named("Steinway Grand").is_some());
        assert!(starter_named("Salamander Grand Piano").is_none());
        assert!(starter_named("Cowbell").is_none());
    }

    // A note map of its own, whose recordings are short WAVs in `source`.
    fn local_map(source: &Path, drums: bool) -> &'static NoteMap {
        fs::create_dir_all(source.join("Low Notes")).unwrap();
        let mut recordings = Vec::new();
        let mut notes = String::from("<control> default_path=samples/\n");
        for (place, path) in ["Low Notes/C#2 soft.wav", "D3.wav"].iter().enumerate() {
            let samples = vec![0.25; 2 * (64 + place * 8)];
            crate::wav::write_wav(&source.join(path), &samples, 48000).unwrap();
            let bytes = fs::metadata(source.join(path)).unwrap().len();
            let recording = note_maps::MapRecording { bytes, path };
            notes.push_str(&format!("<region> sample={} key={}\n", recording.file_name(), 36 + place * 2));
            recordings.push(recording);
        }
        let mut role = Role::Bass;
        if drums {
            role = Role::Drums;
        }
        Box::leak(Box::new(NoteMap {
            name: "My Map",
            role,
            license: "CC BY 4.0",
            credit: "A Player",
            from: "https://a.net/",
            archives: Vec::new(),
            attack_ms: LOUDNESS_SHORTEST_MS,
            release_ms: 120,
            labels: vec![("kick", "boom")],
            recordings,
            text: Box::leak(notes.into_boxed_str()),
        }))
    }

    #[test]
    fn a_note_map_is_kept_with_its_recordings_and_plays() {
        let source = scratch("map source");
        let instruments = scratch("map kept");
        let map = local_map(&source, false);
        let starter = starter_of(map);
        let heard = Mutex::new(Vec::new());
        let progress = |received: u64| heard.lock().unwrap().push(received);

        fetch_map(&starter, map, &base_of(&source), &instruments, &progress).unwrap();
        let kept = instruments.join("My Map");
        assert!(kept.join(SAMPLES).join("C#2 soft.wav").is_file());
        assert_eq!(fs::read_to_string(kept.join("My Map.sfz")).unwrap(), map.text);
        assert!(!kept.join(kit_file::FILE_NAME).exists());
        assert!(!instruments.join(UNPACKING).exists());
        let credits = fs::read_to_string(kept.join(CREDITS_FILE)).unwrap();
        assert!(credits.contains("Recordings: A Player\nLicense: CC BY 4.0\nFrom: https://a.net/\n"));
        assert!(credits.contains("Low Notes/C#2 soft.wav\nD3.wav\n"));
        assert_eq!(heard.lock().unwrap().last().copied(), Some(starter.bytes()));

        let instrument = crate::instruments::read_instrument(&kept).unwrap();
        assert_eq!(instrument.zones_on(36)[0].frame_count(), 64);
        assert_eq!(instrument.zones_on(38)[0].frame_count(), 72);

        // Its preset has the map's release and role.
        let sounds = test_folder("map preset");
        save_preset_of(&starter, &sounds).unwrap();
        let sound = presets::read(&sounds, "My Map", &SoundProfile::new()).unwrap();
        assert_eq!(sound.instruments[0].as_deref(), Some("My Map"));
        assert_eq!(sound.loudness_envelope.release_ms, 120);
        let text = fs::read_to_string(sounds.join("My Map.sound")).unwrap();
        assert_eq!(crate::roles::written_role(&text), Some(Role::Bass));
    }

    // Note map `map`, written out again.
    fn copy_of(map: &NoteMap) -> NoteMap {
        let mut archives = Vec::new();
        for archive in &map.archives {
            archives.push(note_maps::MapArchive { ..*archive });
        }
        let mut recordings = Vec::new();
        for recording in &map.recordings {
            recordings.push(note_maps::MapRecording { ..*recording });
        }
        NoteMap {
            archives,
            recordings,
            labels: map.labels.clone(),
            ..*map
        }
    }

    #[test]
    fn a_note_map_takes_its_recordings_out_of_its_archives() {
        let source = scratch("map packed source");
        let instruments = scratch("map packed kept");
        let packed = scratch("map packed");
        let plain = local_map(&source, false);
        // Each recording in an archive of its own.
        let mut archives = Vec::new();
        for (name, path) in [("low.zip", "Low Notes"), ("high.zip", "D3.wav")] {
            let archive = packed.join(name);
            let made = std::process::Command::new("tar")
                .args(["-a", "-cf"])
                .arg(&archive)
                .arg("-C")
                .arg(&source)
                .arg(path)
                .status()
                .unwrap();
            assert!(made.success());
            archives.push(note_maps::MapArchive {
                bytes: fs::metadata(&archive).unwrap().len(),
                url: Box::leak(format!("file://{}", url_path(&archive.to_string_lossy())).into_boxed_str()),
            });
        }
        let whole = archives[0].bytes + archives[1].bytes;
        let mut recordings = Vec::new();
        for recording in &plain.recordings {
            recordings.push(note_maps::MapRecording { ..*recording });
        }
        let mut map = NoteMap {
            archives,
            labels: Vec::new(),
            recordings,
            ..*plain
        };

        // A recording of another size than the map says keeps nothing.
        map.recordings[0].bytes += 1;
        let wrong: &'static NoteMap = Box::leak(Box::new(copy_of(&map)));
        let problem = fetch_map(&starter_of(wrong), wrong, wrong.from, &instruments, &|_| {}).unwrap_err();
        assert!(problem.contains("didn't come whole"), "{problem}");
        assert!(!instruments.join("My Map").exists());

        map.recordings[0].bytes -= 1;
        let map: &'static NoteMap = Box::leak(Box::new(map));
        let starter = starter_of(map);
        assert_eq!(starter.bytes(), whole);
        fetch_map(&starter, map, map.from, &instruments, &|_| {}).unwrap();
        let kept = instruments.join("My Map");
        assert!(kept.join(SAMPLES).join("C#2 soft.wav").is_file());
        assert!(!kept.join("unpacked").exists());
        assert_eq!(crate::instruments::read_instrument(&kept).unwrap().zones.len(), 2);
    }

    #[test]
    fn a_kit_s_note_map_says_what_it_calls_its_pads_and_saves_no_preset() {
        let source = scratch("map kit source");
        let instruments = scratch("map kit kept");
        let map = local_map(&source, true);
        let starter = starter_of(map);
        fetch_map(&starter, map, &base_of(&source), &instruments, &|_| {}).unwrap();
        let kit = kit_file::read(&instruments.join("My Map"));
        assert_eq!(kit.labels[pad_named("kick").unwrap()], "boom");
        assert_eq!(kit.labels[pad_named("snare").unwrap()], "snare");
        assert_eq!(kit.groups, KitFile::plain().groups);
        assert_eq!(kit.credit.as_deref(), Some("A Player"));

        let sounds = test_folder("map kit preset");
        save_preset_of(&starter, &sounds).unwrap();
        assert!(presets::list(&sounds, None).is_empty());
    }

    #[test]
    fn a_note_map_with_a_recording_short_keeps_nothing() {
        let source = scratch("map short source");
        let instruments = scratch("map short kept");
        let map = local_map(&source, false);
        let starter = starter_of(map);
        let last = source.join("D3.wav");
        let whole = fs::read(&last).unwrap();
        fs::write(&last, &whole[1..]).unwrap();
        let result = fetch_map(&starter, map, &base_of(&source), &instruments, &|_| {});
        assert_eq!(result, Err(String::from("My Map didn't come whole, so it wasn't kept")));
        assert!(!instruments.join("My Map").exists());
        assert!(!instruments.join(UNPACKING).exists());
    }

    #[test]
    fn a_windows_path_is_written_twice_slashed_for_curl() {
        assert_eq!(curl_quoted("C:\\My \"Music\""), "\"C:\\\\My \\\"Music\\\"\"");
        let downloads = [Download {
            url: String::from("https://a.net/a"),
            file: PathBuf::from("/tmp/a b"),
            bytes: 1,
        }];
        assert_eq!(curl_list_of(&downloads), "url = \"https://a.net/a\"\noutput = \"/tmp/a b\"\n");
    }

    // Fetches every note map from its real address into the folder
    // JELLO_INSTRUMENTS names, and its preset into JELLO_SOUNDS, leaving
    // the ones already there. It takes gigabytes, so it only runs when
    // asked, to check that every recording is still where its map says.
    #[test]
    #[ignore = "downloads every note map"]
    fn every_note_map_fetches_from_its_real_address() {
        let instruments = PathBuf::from(std::env::var("JELLO_INSTRUMENTS").unwrap());
        let sounds = PathBuf::from(std::env::var("JELLO_SOUNDS").unwrap());
        let mut problems = Vec::new();
        for map in note_maps::all() {
            let starter = starter_of(map);
            if !instruments.join(map.name).exists() {
                let begun = Instant::now();
                match fetch_map(&starter, map, map.from, &instruments, &|_| {}) {
                    Ok(()) => println!("{}: {} MB in {:?}", map.name, megabytes_of(starter.bytes()), begun.elapsed()),
                    Err(problem) => problems.push(problem),
                }
            }
            if let Err(problem) = save_preset_of(&starter, &sounds) {
                problems.push(problem);
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
