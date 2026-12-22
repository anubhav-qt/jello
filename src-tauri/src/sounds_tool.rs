// jello_sounds (docs/design.md#every-sound-by-name): every sound Jello has,
// by name: presets in Music/Jello/Sounds, instruments and drum kits in
// Music/Jello/Instruments, and the free recordings the player can still
// download. The agent puts one on a track, saves the track's sound as a
// preset, and asks the player before anything is downloaded.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::commands::follow_picked_track;
use crate::compose::Composer;
use crate::engine::Engine;
use crate::feels::feel_of;
use crate::instruments;
use crate::presets;
use crate::roles::{self, Role, SketchSound};
use crate::sketch_tracks::{Made, add_track};
use crate::song_session::Folders;
use crate::sound_changes;
use crate::sound_picks::play_on_picked_track;
use crate::sound_profile::SoundProfile;
use crate::starters::StarterView;
use crate::tools::{
    Studio, ToolAnswer, optional_flag_argument, optional_text_argument, pick_again, pick_named_track, text_argument,
};

const ACTIONS: [&str; 5] = ["list", "use", "save", "starting", "ask_download"];

// The most downloads one question asks for.
const MOST_DOWNLOADS: usize = 12;

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_sounds",
        "description": "Every sound Jello has, by name: presets, sampled instruments (pianos, strings, \
            brass, basses, winds, tuned percussion) and drum kits. list: the sounds ready to play, by \
            the part of a band they play (keys, pads, leads, bass, guitar, drums), each with how it feels \
            (deep, warm, dreamy, breathy, bold, bright, plucky, sparkly, punchy, or yours for the \
            player's own), and to_download: the free recordings the player hasn't fetched, by feel, with \
            their megabytes. search narrows it by name, part or feel, like \"piano\" or \"warm\". use: puts sound name on track (from 1, by default the picked one), keeping the \
            track's notes and mix, or with new: true on a new track, which is then picked. A kit goes on \
            a drums track, everything else on an instrument track. Shape it further with jello_sound. \
            save: saves the picked track's sound as preset name; saving over one that exists asks the \
            player first. starting: makes preset name the sound new songs start on, or with no name \
            unmarks it; this always asks the player first. ask_download: asks the player whether to \
            download names, from to_download, and starts it on a Yes; list shows them once they are \
            there. A player's No changes nothing.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ACTIONS},
                "name": {"type": "string"},
                "track": {"type": "integer"},
                "new": {"type": "boolean"},
                "search": {"type": "string"},
                "names": {"type": "array", "items": {"type": "string"}},
            },
            "required": ["action"],
        },
    })
}

// jello_sounds: the action in `arguments`. Asking the player happens with
// nothing locked, so Jello keeps playing while the question waits.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let action = text_argument(arguments, "action")?;
    let folders = studio.open_song.lock().unwrap().folders()?;
    match action.as_str() {
        "list" => {
            let search = optional_text_argument(arguments, "search")?;
            Ok(ToolAnswer::of(listed(studio, &folders, search.as_deref()), Vec::new()))
        }
        "use" => use_sound(studio, &folders, arguments),
        "save" => save(studio, &folders, arguments),
        "starting" => mark_starting(studio, &folders, arguments),
        "ask_download" => ask_download(studio, arguments),
        _ => Err(format!("jello_sounds has no action {action}: it has {}", ACTIONS.join(", "))),
    }
}

// Every sound ready to play: each readable preset, then every instrument
// and kit, even one a preset plays already.
fn ready_sounds(sounds: &Path) -> Vec<SketchSound> {
    let mut ready = Vec::new();
    for sound in roles::sketch_sounds(sounds, None) {
        ready.push(sound);
    }
    if let Some(folder) = instruments::folder() {
        // With no folder of presets, none hides the instrument it plays.
        let no_presets = folder.join(".no-presets");
        ready.extend(roles::sketch_sounds(&no_presets, Some(&folder)));
    }
    ready
}

// The sounds whose name, part or feel holds `search`, or all of them.
fn listed(studio: &Studio, folders: &Folders, search: Option<&str>) -> Value {
    let search = search.unwrap_or_default().trim().to_lowercase();
    let mut ready = Map::new();
    for sound in ready_sounds(&folders.sounds) {
        let role = role_word(sound.role);
        let feel = feel_of(&sound.name).word();
        if !has_word(&[&sound.name, role, feel], &search) {
            continue;
        }
        push_to(&mut ready, role, json!([sound.name, feel]));
    }
    let mut to_download = Map::new();
    for starter in studio.screen.starters() {
        let feel = feel_of(starter.name).word();
        if starter.fetched || !has_word(&[starter.name, feel], &search) {
            continue;
        }
        push_to(&mut to_download, feel, json!([starter.name, starter.megabytes]));
    }
    let composer = studio.composer.lock().unwrap();
    json!({
        "ready": ready,
        "to_download": to_download,
        "starting": presets::starting_name(&folders.settings),
        "sounds_like": composer.lit_preset(),
    })
}

fn has_word(texts: &[&str], search: &str) -> bool {
    for text in texts {
        if text.to_lowercase().contains(search) {
            return true;
        }
    }
    false
}

fn push_to(groups: &mut Map<String, Value>, group: &str, row: Value) {
    let rows = groups.entry(group).or_insert_with(|| json!([]));
    if let Some(rows) = rows.as_array_mut() {
        rows.push(row);
    }
}

fn role_word(role: Role) -> &'static str {
    if role == Role::Drums {
        return "drums";
    }
    role.word()
}

// The sound called `name`, in any case.
fn sound_named(folders: &Folders, name: &str) -> Result<SketchSound, String> {
    for sound in ready_sounds(&folders.sounds) {
        if sound.name.to_lowercase() == name.trim().to_lowercase() {
            return Ok(sound);
        }
    }
    Err(format!("there is no sound called {name} ready to play: list shows them all"))
}

fn made_of(folders: &Folders, sound: &SketchSound) -> Result<Made, String> {
    if !sound.instrument {
        let preset = presets::read(&folders.sounds, &sound.name, &SoundProfile::new())?;
        return Ok(Made::Preset(preset));
    }
    if sound.role == Role::Drums {
        return Ok(Made::Kit);
    }
    Ok(Made::Instrument)
}

fn use_sound(studio: &Studio, folders: &Folders, arguments: &Value) -> Result<ToolAnswer, String> {
    let sound = sound_named(folders, &text_argument(arguments, "name")?)?;
    let made = made_of(folders, &sound)?;
    let on_new_track = optional_flag_argument(arguments, "new")?;

    let mut key_map = studio.key_map.lock().unwrap();
    let mut composer = studio.composer.lock().unwrap();
    let mut engine = studio.engine.lock().unwrap();
    let lines;
    let track;
    if on_new_track {
        add_track(&mut composer, &mut engine, &sound.name, &made)?;
        track = composer.tracks().picked() + 1;
        lines = vec![format!("Made track {track} playing {}", sound.name)];
    } else {
        let picked = pick_named_track(&mut composer, &mut engine, arguments)?;
        track = composer.tracks().picked() + 1;
        let put = put_on_picked(&mut composer, &mut engine, &sound.name, &made);
        pick_again(&mut composer, &mut engine, picked);
        lines = put?;
    }
    follow_picked_track(&mut key_map, &composer);
    let kept = &composer.tracks().list()[track - 1];
    let state = json!({
        "track": track,
        "name": kept.name(track),
        "drums": kept.is_drums(),
        "sound": sound.name,
        "changed": lines,
    });
    Ok(ToolAnswer::of(state, lines))
}

// Puts sound `name`, made of `made`, on the picked track.
fn put_on_picked(composer: &mut Composer, engine: &mut Engine, name: &str, made: &Made) -> Result<Vec<String>, String> {
    let track = composer.tracks().picked() + 1;
    let has_drums = composer.tracks().picked_track().is_drums();
    if let Made::Kit = made {
        if !has_drums {
            return Err(format!("{name} is a drum kit and track {track} plays notes: use it with new: true"));
        }
        play_on_picked_track(composer, engine, name, made)?;
        return Ok(vec![format!("Track {track} plays {name}")]);
    }
    if has_drums {
        return Err(format!("{name} plays notes and track {track} is a drums track: use it with new: true"));
    }
    let before = composer.sound_profile().sound();
    let mut line = format!("Track {track} plays {name}");
    if let Made::Preset(_) = made {
        line = format!("Loaded preset {name}");
    }
    play_on_picked_track(composer, engine, name, made)?;
    let mut lines = vec![line];
    lines.extend(sound_changes::change_lines(&before, &composer.sound_profile().sound()));
    Ok(lines)
}

fn save(studio: &Studio, folders: &Folders, arguments: &Value) -> Result<ToolAnswer, String> {
    let name = text_argument(arguments, "name")?;
    if let Some(problem) = presets::name_problem(&name) {
        return Err(problem);
    }
    let mut taken = None;
    for preset in &presets::list(&folders.sounds, None) {
        if preset.name.to_lowercase() == name.to_lowercase() {
            taken = Some(preset.name.clone());
        }
    }
    if let Some(taken) = taken {
        if !studio.screen.ask(&format!("Save the song's sound over preset {taken}?")) {
            return Err(format!("the player said no, so preset {taken} stays as it was"));
        }
    }
    let mut composer = studio.composer.lock().unwrap();
    let sound = composer.sound_profile().sound();
    let saved = presets::save(&folders.sounds, &name, &sound)?;
    composer.saved_as_preset(&saved);
    let line = format!("Saved preset {saved}");
    Ok(ToolAnswer::of(json!({"saved": saved, "sounds_like": composer.lit_preset()}), vec![line]))
}

fn mark_starting(studio: &Studio, folders: &Folders, arguments: &Value) -> Result<ToolAnswer, String> {
    let name = optional_text_argument(arguments, "name")?;
    let question = match &name {
        Some(name) => format!("Make preset {name} the sound every new song starts on?"),
        None => String::from("Let new songs start on Jello's own sound again?"),
    };
    if !studio.screen.ask(&question) {
        return Err(String::from("the player said no, so the starting sound stays"));
    }
    presets::mark_starting(&folders.settings, name.as_deref())?;
    let line = match &name {
        Some(name) => format!("Starting sound {name}"),
        None => String::from("No starting sound"),
    };
    let state = json!({"starting": presets::starting_name(&folders.settings)});
    Ok(ToolAnswer::of(state, vec![line]))
}

// Asks the player to download the starters named, and starts it on a Yes.
// Nothing is ever downloaded without one.
fn ask_download(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let wanted = "names is needed: 1 to 12 sounds from to_download, like [\"Upright Bass\"]";
    let Some(listed) = arguments["names"].as_array() else {
        return Err(String::from(wanted));
    };
    if listed.is_empty() || listed.len() > MOST_DOWNLOADS {
        return Err(String::from(wanted));
    }
    let starters = studio.screen.starters();
    let mut names = Vec::new();
    let mut megabytes = 0;
    for name in listed {
        let starter = starter_named(&starters, name.as_str().unwrap_or_default())?;
        if starter.fetched {
            return Err(format!("{} is here already: use it", starter.name));
        }
        if starter.downloading || starter.waiting {
            return Err(format!("{} is on its way already: list shows it once it is ready", starter.name));
        }
        if !names.contains(&starter.name) {
            names.push(starter.name);
            megabytes += starter.megabytes;
        }
    }
    let question = format!("Download {} ({megabytes} MB)?", names.join(", "));
    if !studio.screen.ask(&question) {
        return Err(String::from("the player said no, so nothing is downloaded"));
    }
    studio.screen.download(&names)?;
    let line = format!("Downloading {}", names.join(", "));
    let state = json!({"downloading": names, "megabytes": megabytes, "next": "list shows each one once it is ready"});
    Ok(ToolAnswer::of(state, vec![line]))
}

fn starter_named<'a>(starters: &'a [StarterView], name: &str) -> Result<&'a StarterView, String> {
    for starter in starters {
        if starter.name.to_lowercase() == name.trim().to_lowercase() {
            return Ok(starter);
        }
    }
    Err(format!("there is nothing called {name} to download: to_download in list names them all"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::instruments::testing::{FAMILY, PIANO, use_test_folder};
    use crate::tools::testing::{TestStudio, folders_for, json_text};

    fn studio(label: &str) -> TestStudio {
        use_test_folder();
        TestStudio::with_folders(Some(folders_for(label)))
    }

    #[test]
    fn every_sound_is_listed_by_the_part_it_plays() {
        let test = studio("sounds-list");
        test.call("jello_sounds", json!({"action": "save", "name": "Deep bass"}));
        let all = json_text(&test.call("jello_sounds", json!({"action": "list"})));
        assert_eq!(all["ready"]["bass"], json!([["Deep bass", "yours"]]));
        assert!(all["ready"]["drums"].as_array().unwrap().contains(&json!([FAMILY, "yours"])));
        assert!(all["ready"]["keys"].as_array().unwrap().contains(&json!([PIANO, "yours"])));
        assert_eq!(all["sounds_like"], "Deep bass");
        // Every starter waits to be downloaded, with its size.
        let mut waiting = 0;
        for alike in all["to_download"].as_object().unwrap().values() {
            waiting += alike.as_array().unwrap().len();
        }
        assert_eq!(waiting, crate::starters::all().len());

        let found = json_text(&test.call("jello_sounds", json!({"action": "list", "search": "DEEP"})));
        assert_eq!(found["ready"], json!({"bass": [["Deep bass", "yours"]]}));
        // A feel finds what feels so, as on the Instruments page.
        let warm = json_text(&test.call("jello_sounds", json!({"action": "list", "search": "warm"})));
        let feels: Vec<&String> = warm["to_download"].as_object().unwrap().keys().collect();
        assert_eq!(feels, vec!["warm"]);
    }

    #[test]
    fn a_sound_goes_on_a_track_or_a_new_one() {
        let test = studio("sounds-use");
        let answer = test.call("jello_sounds", json!({"action": "use", "name": "test PIANO"}));
        assert!(!answer.failed, "{}", answer.text);
        assert_eq!(answer.changes[0], format!("Track 1 plays {PIANO}"));
        let sound = test.composer.lock().unwrap().sound_profile().sound();
        assert_eq!(sound.instruments[0], Some(String::from(PIANO)));

        let kit = test.call("jello_sounds", json!({"action": "use", "name": FAMILY}));
        assert!(kit.text.contains("use it with new: true"), "{}", kit.text);
        let made = test.call("jello_sounds", json!({"action": "use", "name": FAMILY, "new": true}));
        assert_eq!(made.changes, vec![format!("Made track 2 playing {FAMILY}")]);
        assert_eq!(json_text(&made)["drums"], true);
        assert!(test.key_map.lock().unwrap().drum_mode());

        // On a drums track a kit brings which of its pads stop each other.
        test.call("jello_tracks", json!({"action": "make", "drums": true}));
        let put = test.call("jello_sounds", json!({"action": "use", "name": FAMILY}));
        assert!(!put.failed, "{}", put.text);
        assert_eq!(test.composer.lock().unwrap().drums().pads[0].group, 2);
        test.call("jello_tracks", json!({"action": "pick", "track": 2}));

        // Named by its track, the picked one stays picked.
        let back = test.call("jello_sounds", json!({"action": "use", "name": PIANO}));
        assert!(back.text.contains("track 2 is a drums track"), "{}", back.text);
        let named = test.call("jello_sounds", json!({"action": "use", "name": PIANO, "track": 1}));
        assert!(!named.failed, "{}", named.text);
        assert_eq!(test.composer.lock().unwrap().tracks().picked(), 1);

        let unknown = test.call("jello_sounds", json!({"action": "use", "name": "Kazoo"}));
        assert!(unknown.text.starts_with("there is no sound called Kazoo"), "{}", unknown.text);
    }

    #[test]
    fn nothing_is_downloaded_without_a_yes() {
        let mut test = studio("sounds-download");
        let name = crate::starters::all()[0].name;
        test.says_yes = false;
        let refused = test.call("jello_sounds", json!({"action": "ask_download", "names": [name]}));
        assert_eq!(refused.text, "the player said no, so nothing is downloaded");
        assert!(test.downloads.lock().unwrap().is_empty());

        test.says_yes = true;
        let started = test.call("jello_sounds", json!({"action": "ask_download", "names": [name, name]}));
        assert!(!started.failed, "{}", started.text);
        assert_eq!(*test.downloads.lock().unwrap(), vec![String::from(name)]);
        let asked = test.asked.lock().unwrap().clone();
        assert!(asked[1].starts_with(&format!("Download {name} (")), "{}", asked[1]);

        for names in [json!(null), json!([]), json!(["Kazoo"]), json!([3])] {
            assert!(test.call("jello_sounds", json!({"action": "ask_download", "names": names})).failed);
        }
        assert_eq!(test.asked.lock().unwrap().len(), 2);
    }
}
