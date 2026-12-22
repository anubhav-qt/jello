// jello_vocals (docs/adr/0051-vocals.md): the vocal track and its takes, as
// the sing-along screen works them. Only the player opens the mic, so
// singing and lining the mic up stay theirs.

use serde_json::{Value, json};

use crate::arrange;
use crate::compose::Composer;
use crate::engine::TakeSound;
use crate::note_edits::number;
use crate::tools::{Studio, ToolAnswer, optional_count_argument, text_argument, to_json};
use crate::vocal_commands::{drop_take_on, keep_take_on, set_sound_on, set_track_on, view_of};
use crate::vocal_session;

const ACTIONS: [&str; 8] = ["look", "track", "sound", "take_sound", "keep", "drop", "play", "stop"];

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_vocals",
        "description": "The song's vocal track and the player's takes. look: the vocal track, how it \
            sounds, and each section's takes, which one is kept, and whether the player is singing. \
            track: makes track the vocal track (not a drums track), or with track null the song has \
            none; its layers are the melody the autotune follows and the guide the player hears. sound: \
            how takes sound, naming only what changes: strength (autotune, 0 to 1), speed_ms (0 snaps \
            to the note at once, as an effect; 50 to 200 sounds natural), raw (true for no autotune), \
            and guide (how loud the melody plays along while singing, 0 to 1). take_sound: the same \
            strength, speed_ms and raw for take alone, or with follow true, the track's again. keep: \
            the section plays take. drop: deletes take and its recording, after asking the player. play: \
            plays take's section once with it. stop: stops it. Singing and lining up the mic are the \
            player's own: the mic opens only by their hand.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ACTIONS},
                "track": {"type": ["integer", "null"]},
                "take": {"type": "integer"},
                "strength": {"type": "number"},
                "speed_ms": {"type": "number"},
                "raw": {"type": "boolean"},
                "guide": {"type": "number"},
                "follow": {"type": "boolean"},
            },
            "required": ["action"],
        },
    })
}

// jello_vocals: the action in `arguments`, answered with the vocal track.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let action = text_argument(arguments, "action")?;
    let mut lines = Vec::new();
    if action == "drop" {
        // Its recording is deleted for good, so the player decides, asked
        // with nothing locked.
        let take = take_argument(arguments)?;
        if studio.composer.lock().unwrap().vocal().is_none_or(|vocal| vocal.take(take).is_none()) {
            return Err(format!("there is no take {take}"));
        }
        if !studio.screen.ask(&format!("Delete vocal take {take} and its recording?")) {
            return Err(format!("the player said no, so take {take} stays"));
        }
    }

    let open = studio.open_song.lock().unwrap();
    let mut composer = studio.composer.lock().unwrap();
    let mut engine = studio.engine.lock().unwrap();
    match action.as_str() {
        "look" => {}
        "track" => {
            let track = optional_count_argument(arguments, "track")?.map(|track| track as usize);
            set_track_on(&mut composer, &mut engine, track)?;
            match track {
                Some(track) => lines.push(format!("Track {track} is the vocal track")),
                None => lines.push(String::from("No vocal track")),
            }
        }
        "sound" => {
            let Some(vocal) = composer.vocal() else {
                return Err(String::from("pick a vocal track first"));
            };
            let sound = sound_argument(arguments, vocal.sound)?;
            let guide = number(arguments, "guide")?.map_or(vocal.guide, |guide| guide as f32);
            set_sound_on(&mut composer, &mut engine, guide, sound)?;
            lines.push(format!("Vocals {}, guide {guide}", sound_words(sound)));
        }
        "take_sound" => {
            let take = take_argument(arguments)?;
            let sound = own_sound(&composer, arguments, take)?;
            let Some(vocal) = composer.vocal_mut() else {
                return Err(String::from("pick a vocal track first"));
            };
            vocal.set_take_sound(take, sound)?;
            match sound {
                Some(sound) => lines.push(format!("Take {take} {}", sound_words(sound))),
                None => lines.push(format!("Take {take} sounds as the track does")),
            }
        }
        "keep" => {
            let take = take_argument(arguments)?;
            keep_take_on(&open, &mut composer, &mut engine, take)?;
            lines.push(format!("Kept take {take}"));
        }
        "drop" => {
            let take = take_argument(arguments)?;
            drop_take_on(&open, &mut composer, &mut engine, take)?;
            lines.push(format!("Deleted take {take}"));
        }
        "play" => {
            let take = take_argument(arguments)?;
            let Some(folder) = open.vocals_folder() else {
                return Err(String::from("open or make a song first"));
            };
            vocal_session::play_take(&mut composer, &mut engine, &folder, take)?;
            lines.push(format!("Playing take {take}"));
        }
        "stop" => {
            arrange::stop(&mut composer, &mut engine);
            lines.push(String::from("Stopped the vocals"));
        }
        _ => return Err(format!("jello_vocals has no action {action}: it has {}", ACTIONS.join(", "))),
    }
    let state = look(&mut composer);
    Ok(ToolAnswer::of(state, lines))
}

// The vocal track as the screen shows it. The screen is told once why
// singing stopped, so looking here leaves that for it.
pub fn look(composer: &mut Composer) -> Value {
    let problem = composer.take_vocal_problem();
    composer.set_vocal_problem(problem.clone());
    let state = to_json(&view_of(composer));
    composer.set_vocal_problem(problem);
    state
}

fn take_argument(arguments: &Value) -> Result<u32, String> {
    match optional_count_argument(arguments, "take")? {
        Some(take) => Ok(take),
        None => Err(String::from("take is needed: look numbers each section's takes")),
    }
}

// `before` with the parts of it `arguments` name changed.
fn sound_argument(arguments: &Value, before: TakeSound) -> Result<TakeSound, String> {
    let mut sound = before;
    if let Some(strength) = number(arguments, "strength")? {
        sound.strength = strength as f32;
    }
    if let Some(speed_ms) = number(arguments, "speed_ms")? {
        sound.speed_ms = speed_ms as f32;
    }
    if !arguments["raw"].is_null() {
        let Some(raw) = arguments["raw"].as_bool() else {
            return Err(String::from("raw is true or false"));
        };
        sound.raw = raw;
    }
    Ok(sound)
}

// Take `take`'s own sound as `arguments` ask, or None to follow the track's.
fn own_sound(composer: &Composer, arguments: &Value, take: u32) -> Result<Option<TakeSound>, String> {
    if arguments["follow"] == json!(true) {
        return Ok(None);
    }
    let Some(vocal) = composer.vocal() else {
        return Err(String::from("pick a vocal track first"));
    };
    let Some(found) = vocal.take(take) else {
        return Err(format!("there is no take {take}"));
    };
    let sound = sound_argument(arguments, vocal.sound_of(found))?;
    Ok(Some(sound))
}

fn sound_words(sound: TakeSound) -> String {
    if sound.raw {
        return String::from("raw");
    }
    format!("tuned at strength {}, {} ms", sound.strength, sound.speed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tools::testing::{TestStudio, folders_for, json_text};

    // A studio with a vocal track holding one take of its one section.
    fn with_a_take(label: &str) -> TestStudio {
        let test = TestStudio::with_folders(Some(folders_for(label)));
        for (name, arguments) in [
            ("jello_song", json!({"action": "new"})),
            ("jello_arrange", json!({"action": "add", "name": "Verse", "bars": 2})),
            ("jello_vocals", json!({"action": "track", "track": 1})),
        ] {
            let answer = test.call(name, arguments);
            assert!(!answer.failed, "{}", answer.text);
        }
        let mut composer = test.composer.lock().unwrap();
        composer.vocal_mut().unwrap().add_take(1, "Verse").unwrap();
        drop(composer);
        test
    }

    #[test]
    fn the_vocal_track_is_picked_tuned_and_let_go() {
        let test = with_a_take("vocals-track");
        let answer = test.call("jello_vocals", json!({"action": "sound", "strength": 1, "speed_ms": 0}));
        assert_eq!(answer.changes, vec![String::from("Vocals tuned at strength 1, 0 ms, guide 0.3")]);
        let state = json_text(&answer);
        assert_eq!(state["track"], 1);
        assert_eq!(state["sound"]["strength"], 1.0);
        assert_eq!(state["sections"][0]["takes"][0]["number"], 1);

        let wrong = test.call("jello_vocals", json!({"action": "sound", "strength": 2}));
        assert!(wrong.failed);
        let none = test.call("jello_vocals", json!({"action": "track", "track": null}));
        assert_eq!(json_text(&none)["track"], Value::Null);
        assert!(test.call("jello_vocals", json!({"action": "sound", "raw": true})).failed);
    }

    #[test]
    fn a_take_has_its_own_sound_until_it_follows_the_track_s() {
        let test = with_a_take("vocals-own");
        let own = test.call("jello_vocals", json!({"action": "take_sound", "take": 1, "raw": true}));
        assert_eq!(json_text(&own)["sections"][0]["takes"][0]["sound"]["raw"], true);
        let follows = test.call("jello_vocals", json!({"action": "take_sound", "take": 1, "follow": true}));
        assert_eq!(json_text(&follows)["sections"][0]["takes"][0]["sound"], Value::Null);
        for arguments in [json!({"action": "take_sound"}), json!({"action": "take_sound", "take": 9, "raw": true})] {
            assert!(test.call("jello_vocals", arguments).failed);
        }
    }

    #[test]
    fn a_take_is_deleted_only_on_a_yes() {
        let mut test = with_a_take("vocals-drop");
        test.says_yes = false;
        let kept = test.call("jello_vocals", json!({"action": "drop", "take": 1}));
        assert_eq!(kept.text, "the player said no, so take 1 stays");
        assert!(test.composer.lock().unwrap().vocal().unwrap().take(1).is_some());
        // A take that isn't there asks nothing.
        assert_eq!(test.call("jello_vocals", json!({"action": "drop", "take": 5})).text, "there is no take 5");
        assert_eq!(test.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn looking_leaves_the_screen_its_problem() {
        let test = with_a_take("vocals-look");
        test.composer.lock().unwrap().set_vocal_problem(Some(String::from("the mic went away")));
        for _ in 0..2 {
            let state = json_text(&test.call("jello_vocals", json!({"action": "look"})));
            assert_eq!(state["problem"], "the mic went away");
        }
    }
}
