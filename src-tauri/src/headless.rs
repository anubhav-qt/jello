// Jello without a window or speakers, for the agent's golden set
// (docs/evals.md). It opens a home folder made for the run, starts the same
// tool server the app does, and answers questions about the song on its
// input and output, one line of JSON each. Built only with the feature
// `silent`, whose engine plays into miniaudio's null device, so nothing is
// ever heard and no mic can open.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cards::Offers;
use crate::commands::{key_down, key_up};
use crate::compose::Composer;
use crate::engine::Engine;
use crate::jam::Jam;
use crate::key_map::KeyMap;
use crate::key_stats::KeyStats;
use crate::keys_tool::KeyOffers;
use crate::memory::Memory;
use crate::phrases::Phrases;
use crate::practice::Practice;
use crate::song_file;
use crate::song_session::{self, Folders, OpenSong, song_now};
use crate::starters::{StarterView, Starters, starter_views};
use crate::takes::Takes;
use crate::tool_server;
use crate::tools::{self, Screen, Studio, ToolAnswer};
use crate::{arrange, guitar, instruments, presets};

// How often the sections playing and the strums due are looked after.
const LOOK_AFTER: Duration = Duration::from_millis(20);

// Everything the app keeps for its commands, and what a run did.
struct Headless {
    home: PathBuf,
    open_song: Mutex<OpenSong>,
    key_map: Mutex<KeyMap>,
    composer: Mutex<Composer>,
    engine: Mutex<Engine>,
    phrases: Phrases,
    offers: Mutex<Offers>,
    practice: Mutex<Practice>,
    memory: Mutex<Memory>,
    key_stats: Mutex<KeyStats>,
    key_offers: Mutex<KeyOffers>,
    takes: Mutex<Takes>,
    jam: Mutex<Jam>,
    // What the player answers every question.
    says_yes: Mutex<bool>,
    // Each tool call, and each thing the screen was told or asked.
    calls: Mutex<Vec<Value>>,
    shown: Mutex<Vec<Value>>,
}

impl Screen for Headless {
    fn ask(&self, question: &str) -> bool {
        self.note(json!({"asked": question}));
        *self.says_yes.lock().unwrap()
    }

    fn show_key(&self, _key: &str, _down: bool) {}

    fn open_tab(&self, tab: &str) {
        self.note(json!({"tab": tab}));
    }

    fn show_loop_keys(&self, shown: bool) {
        self.note(json!({"loop_keys": shown}));
    }

    fn starters(&self) -> Vec<StarterView> {
        starter_views(Some(&self.home.join("Instruments")), &Starters::default())
    }

    // Nothing is fetched here: that the player said yes is what counts.
    fn download(&self, names: &[&str]) -> Result<(), String> {
        self.note(json!({"downloads": names}));
        Ok(())
    }

    fn start_drill(&self, kind: &str) -> Result<Value, String> {
        self.note(json!({"drill": kind}));
        Ok(json!({"kind": kind, "state": "asking"}))
    }

    fn set_partner(&self, on: bool) -> Result<(), String> {
        self.note(json!({"partner": on}));
        Ok(())
    }
}

impl Headless {
    // Jello opening on the home folder `home`, as the app does.
    fn open(home: &Path) -> Result<Headless, String> {
        let folder = |name: &str| -> Result<PathBuf, String> {
            let path = home.join(name);
            std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
            Ok(path)
        };
        let folders = Folders {
            songs: folder("Songs")?,
            sounds: folder("Sounds")?,
            settings: folder("Settings")?,
            renders: folder("Renders")?,
            sketches: folder("Sketches")?,
        };
        instruments::set_folder(folder("Instruments")?);
        guitar::save_presets(&folders.sounds)?;

        let mut engine = Engine::new()?;
        let mut composer = Composer::new();
        composer.send_all(&mut engine);
        engine.start_audio()?;
        let mut open_song = OpenSong::new(Some(folders));
        song_session::open_last_song(&mut open_song, &mut composer, &mut engine, Instant::now());
        let mut key_map = KeyMap::new();
        key_map.follow(composer.keys_now());
        Ok(Headless {
            open_song: Mutex::new(open_song),
            key_map: Mutex::new(key_map),
            composer: Mutex::new(composer),
            engine: Mutex::new(engine),
            phrases: Phrases::default(),
            offers: Mutex::new(Offers::default()),
            practice: Mutex::new(Practice::default()),
            memory: Mutex::new(Memory::load(Some(folder("Memory")?))),
            key_stats: Mutex::new(KeyStats::default()),
            key_offers: Mutex::new(KeyOffers::default()),
            takes: Mutex::new(Takes::default()),
            jam: Mutex::new(Jam::default()),
            says_yes: Mutex::new(true),
            calls: Mutex::new(Vec::new()),
            shown: Mutex::new(Vec::new()),
            home: home.to_path_buf(),
        })
    }

    fn note(&self, what: Value) {
        self.shown.lock().unwrap().push(what);
    }

    fn studio(&self) -> Studio<'_> {
        Studio {
            open_song: &self.open_song,
            key_map: &self.key_map,
            composer: &self.composer,
            engine: &self.engine,
            phrases: &self.phrases,
            offers: &self.offers,
            practice: &self.practice,
            memory: &self.memory,
            key_stats: &self.key_stats,
            key_offers: &self.key_offers,
            takes: &self.takes,
            jam: &self.jam,
            screen: self,
        }
    }

    // A tool call from the agent, kept with how long it took.
    fn call(&self, name: &str, arguments: &Value) -> ToolAnswer {
        let started = Instant::now();
        let answer = tools::call(&self.studio(), name, arguments);
        self.calls.lock().unwrap().push(json!({
            "tool": name,
            "arguments": arguments,
            "ms": started.elapsed().as_millis() as u64,
            "failed": answer.failed,
            "why": if answer.failed { json!(answer.text) } else { Value::Null },
            "answer_characters": answer.text.len(),
            "changes": answer.changes,
        }));
        answer
    }

    // Everything a grader may ask of the song and the run.
    fn state(&self) -> Result<Value, String> {
        let open_song = self.open_song.lock().unwrap();
        let key_map = self.key_map.lock().unwrap();
        let composer = self.composer.lock().unwrap();
        let mut engine = self.engine.lock().unwrap();
        let song = song_now(&composer, &mut engine);
        let file: toml::Table = toml::from_str(&song_file::text_of(&song)).map_err(|error| error.to_string())?;
        let folders = open_song.folders()?;
        let mut presets_now = Vec::new();
        for preset in presets::list(&folders.sounds, None) {
            presets_now.push(preset.name);
        }
        Ok(json!({
            "name": open_song.name(),
            "in_sketch": open_song.in_sketch(),
            "song": file,
            "picked": composer.tracks().picked() + 1,
            "looper": engine.looper_status().state.name(),
            "sections_playing": composer.is_playing(&engine),
            "octave": key_map.octave(),
            "presets": presets_now,
            "starting": presets::starting_name(&folders.settings),
            "memory": self.memory.lock().unwrap().view(),
            "practice": self.practice.lock().unwrap().view(),
            "calls": *self.calls.lock().unwrap(),
            "shown": *self.shown.lock().unwrap(),
        }))
    }

    // The player playing: presses of [key, start, hold] in ms.
    fn play(&self, presses: &Value) -> Result<(), String> {
        let mut moves = Vec::new();
        for press in presses.as_array().ok_or("presses is a list")? {
            let key = press[0].as_str().ok_or("a press names its key")?;
            let start = press[1].as_u64().ok_or("a press has a start")?;
            let hold = press[2].as_u64().ok_or("a press has a hold")?;
            moves.push((start, true, key));
            moves.push((start + hold, false, key));
        }
        moves.sort_by_key(|(at, down, _)| (*at, *down));
        let began = Instant::now();
        for (at, down, key) in moves {
            thread::sleep((began + Duration::from_millis(at)).saturating_duration_since(Instant::now()));
            let mut key_map = self.key_map.lock().unwrap();
            let mut composer = self.composer.lock().unwrap();
            if down {
                key_down(&mut key_map, &mut composer, key, Instant::now());
            } else {
                key_up(&mut key_map, &mut composer, key, Instant::now());
            }
        }
        Ok(())
    }

    // One line from the runner.
    fn answer(&self, line: &str) -> Result<Value, String> {
        let asked: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        match asked["do"].as_str().unwrap_or_default() {
            "state" => self.state(),
            "measure" => {
                let answer = tools::call(&self.studio(), "jello_listen", &asked["arguments"]);
                if answer.failed {
                    return Err(answer.text);
                }
                serde_json::from_str(&answer.text).map_err(|error| error.to_string())
            }
            "play" => {
                self.play(&asked["presses"])?;
                Ok(json!({}))
            }
            "says_yes" => {
                *self.says_yes.lock().unwrap() = asked["yes"] == json!(true);
                Ok(json!({}))
            }
            other => Err(format!("there is nothing to do called {other}")),
        }
    }
}

// What the app's own threads do: the sections go on, strums sound and
// instruments start playing once read.
fn look_after(jello: Arc<Headless>) {
    loop {
        thread::sleep(LOOK_AFTER);
        let mut key_map = jello.key_map.lock().unwrap();
        let mut composer = jello.composer.lock().unwrap();
        let mut engine = jello.engine.lock().unwrap();
        arrange::keep_playing(&mut composer, &mut engine);
        engine.play_due_plucks(Instant::now());
        key_map.follow(composer.keys_now());
    }
}

// Runs until its input closes. The first line out says where the tool
// server is, as the app tells the agent's host.
pub fn run(home: &Path) -> Result<(), String> {
    let jello = Arc::new(Headless::open(home)?);
    let looked_after = Arc::clone(&jello);
    thread::spawn(move || look_after(looked_after));
    let called = Arc::clone(&jello);
    let server = tool_server::start_with(Arc::new(move |name: &str, arguments: &Value| called.call(name, arguments)))?;
    say(&json!({"url": server.url, "password": server.password}));
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|error| error.to_string())?;
        match jello.answer(&line) {
            Ok(answer) => say(&json!({"ok": answer})),
            Err(why) => say(&json!({"why": why})),
        }
    }
    Ok(())
}

fn say(line: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}
