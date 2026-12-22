// jello_jam (docs/design.md#ai-and-learning-rethought-2026-11-03): what the
// player just jammed. Jello records every press, so the agent can find the
// moments worth keeping, play one, or make it a layer or a section, and
// start the partner that trades phrases with the player.

use serde_json::{Value, json};

use crate::jam::{MOST_CANDIDATES, keep_moment, moments_of, phrase_of_moment};
use crate::phrases;
use crate::tools::{Studio, ToolAnswer, flag_argument, text_argument, to_json, whole_argument};

const ACTIONS: [&str; 4] = ["moments", "play", "keep", "partner"];

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_jam",
        "description": "What the player just jammed on the keys. moments: the phrases worth keeping from \
            their recent playing (played more than once, or ending on a long hold), up to 8, best \
            first, each with its notes and presses in ms. play: plays moment (from 1) on the keys \
            again. keep: writes moment as a new layer on the picked track, and with as section also \
            saves a section from the loop as it then plays. partner: with on true, Jello and the player \
            trade two-bar phrases over a click until on is false. moments must come first: play and keep \
            take its numbers.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ACTIONS},
                "moment": {"type": "integer"},
                "as": {"type": "string", "enum": ["loop", "section"]},
                "on": {"type": "boolean"},
            },
            "required": ["action"],
        },
    })
}

// jello_jam: the action in `arguments`.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let action = text_argument(arguments, "action")?;
    match action.as_str() {
        "moments" => {
            let presses = studio.composer.lock().unwrap().jam_presses_from(0);
            let moments = moments_of(&presses, MOST_CANDIDATES);
            studio.jam.lock().unwrap().moments = moments.clone();
            Ok(ToolAnswer::of(json!({"moments": to_json(&moments)}), Vec::new()))
        }
        "play" => {
            let place = moment_argument(arguments)?;
            let moment = studio.jam.lock().unwrap().moment(place)?;
            let played = phrases::play(studio, &phrase_of_moment(&moment))?;
            let line = format!("Played moment {} ({})", place + 1, moment.notes);
            Ok(ToolAnswer::of(json!({"stopped": played.stopped}), vec![line]))
        }
        "keep" => {
            let place = moment_argument(arguments)?;
            let moment = studio.jam.lock().unwrap().moment(place)?;
            let mut how = String::from("loop");
            if !arguments["as"].is_null() {
                how = text_argument(arguments, "as")?;
            }
            let mut composer = studio.composer.lock().unwrap();
            let mut engine = studio.engine.lock().unwrap();
            let line = keep_moment(&mut composer, &mut engine, &moment, &how)?;
            Ok(ToolAnswer::of(json!({"kept": line}), vec![line]))
        }
        "partner" => {
            let on = flag_argument(arguments, "on")?;
            studio.screen.set_partner(on)?;
            let mut line = "The partner stopped";
            if on {
                line = "The partner is playing";
            }
            Ok(ToolAnswer::of(json!({"partner": on}), vec![String::from(line)]))
        }
        _ => Err(format!("jello_jam has no action {action}: it has {}", ACTIONS.join(", "))),
    }
}

// The moment `arguments` number from 1, from 0.
fn moment_argument(arguments: &Value) -> Result<usize, String> {
    let moment = whole_argument(arguments, "moment")?;
    if moment < 1 {
        return Err(format!("moments count from 1, so there is no moment {moment}"));
    }
    Ok(moment as usize - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tools::testing::{TestStudio, json_text};

    #[test]
    fn a_phrase_the_player_repeats_is_found_and_kept_as_a_layer() {
        let test = TestStudio::new();
        // KeyM, Comma and Period play C4, E4 and G#4, twice in one rhythm.
        for _ in 0..2 {
            for key in ["KeyM", "Comma", "Period"] {
                test.hold(key, 60);
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let early = test.call("jello_jam", json!({"action": "keep", "moment": 1}));
        assert_eq!(early.text, "there is no moment 1");

        let found = json_text(&test.call("jello_jam", json!({"action": "moments"})));
        assert_eq!(found["moments"][0]["notes"], "C4 E4 G#4");
        let kept = test.call("jello_jam", json!({"action": "keep", "moment": 1, "as": "section"}));
        assert!(!kept.failed, "{}", kept.text);
        let (_, layers) = test.engine.lock().unwrap().loop_to_keep().unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(test.composer.lock().unwrap().sections().len(), 1);

        for arguments in [json!({"action": "keep", "moment": 0}), json!({"action": "keep"}), json!({"action": "dance"})] {
            assert!(test.call("jello_jam", arguments).failed);
        }
    }

    #[test]
    fn the_partner_starts_and_stops() {
        let test = TestStudio::new();
        test.call("jello_jam", json!({"action": "partner", "on": true}));
        test.call("jello_jam", json!({"action": "partner", "on": false}));
        assert_eq!(*test.partner.lock().unwrap(), vec![true, false]);
        assert!(test.call("jello_jam", json!({"action": "partner"})).failed);
    }
}
