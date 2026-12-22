// jello_batch (docs/design.md#many-edits-in-one-call): many tool calls in
// one, done in order. An agent waits far longer between its calls than any
// call takes, so a song built in one batch comes seconds later, not minutes.
//
// It stops at the first step that fails. The steps before it stay done, and
// the answer says which step to go on from, so only the rest is sent again.

use serde_json::{Value, json};

use crate::tools::{self, Studio, ToolAnswer};

// The most steps in one batch.
const MOST_STEPS: usize = 250;

// These draw a card in the agent's reply, one a call, or are a batch.
const ON_THEIR_OWN: [&str; 3] = ["jello_batch", "jello_show", "jello_options"];

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_batch",
        "description": "Does many tool calls in one, in order: use it whenever a request takes more than \
            one change, since one batch is far faster than call after call. steps: [{tool, arguments}], \
            1 to 250, each as that tool takes them. A step sees what the steps before it did: make a \
            track, set its sound, write its notes and add it to a section in one batch (a track just \
            made is the picked one, so its number can be left out). Finish with a jello_look or \
            jello_listen step to check the result. It stops at the first step that fails: the steps \
            before it stay done, and the answer says why it failed and which step to go on from. Answers \
            with what each step changed, and the whole answer of steps that only read. Not for \
            jello_show, jello_options or another batch.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "steps": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "tool": {"type": "string"},
                            "arguments": {"type": "object"},
                        },
                        "required": ["tool", "arguments"],
                    },
                },
            },
            "required": ["steps"],
        },
    })
}

// One step: a tool's name and what to call it with.
struct Step {
    tool: String,
    arguments: Value,
}

// jello_batch: does `arguments`' steps in order. Every step is read before
// the first one is done, so a badly written batch changes nothing.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let steps = steps_of(arguments)?;
    let count = steps.len();
    let mut done = Vec::new();
    let mut changes = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let number = index + 1;
        let answer = tools::call(studio, &step.tool, &step.arguments);
        if answer.failed {
            return Ok(stopped_at(number, count, step, &answer.text, done, changes));
        }
        done.push(step_json(number, step, &answer));
        changes.extend(answer.changes);
    }
    let state = json!({"done": count, "of": count, "steps": done});
    Ok(ToolAnswer::of(state, changes))
}

fn steps_of(arguments: &Value) -> Result<Vec<Step>, String> {
    let example = "[{\"tool\": \"jello_tracks\", \"arguments\": {\"action\": \"make\"}}]";
    let Some(listed) = arguments["steps"].as_array() else {
        return Err(format!("steps is needed: a list like {example}"));
    };
    if listed.is_empty() || listed.len() > MOST_STEPS {
        return Err(format!("a batch has 1 to {MOST_STEPS} steps, not {}", listed.len()));
    }
    let known = tools::names();
    let mut steps = Vec::new();
    for (index, listed_step) in listed.iter().enumerate() {
        let place = format!("step {}", index + 1);
        let Some(tool) = listed_step["tool"].as_str() else {
            return Err(format!("{place} needs its tool, by name, as in {example}. Nothing was done."));
        };
        if ON_THEIR_OWN.contains(&tool) {
            return Err(format!("{place}: call {tool} on its own, not in a batch. Nothing was done."));
        }
        if !known.iter().any(|name| name == tool) {
            return Err(format!("{place}: Jello has no tool called {tool}. Nothing was done."));
        }
        let mut arguments = listed_step["arguments"].clone();
        if arguments.is_null() {
            arguments = json!({});
        }
        if !arguments.is_object() {
            return Err(format!("{place}: arguments is an object, as in {example}. Nothing was done."));
        }
        steps.push(Step {
            tool: String::from(tool),
            arguments,
        });
    }
    Ok(steps)
}

// What a done step tells the agent: its changes, or, for one that only
// reads, all it answered.
fn step_json(number: usize, step: &Step, answer: &ToolAnswer) -> Value {
    if tools::changes_something(&step.tool) && !answer.changes.is_empty() {
        return json!({"step": number, "changed": answer.changes});
    }
    let read = serde_json::from_str(&answer.text).unwrap_or_else(|_| json!(answer.text));
    json!({"step": number, "tool": step.tool, "answer": read})
}

// The answer of a batch that stopped at step `number`. It failed, but keeps
// the changes of the steps before, for the screen.
fn stopped_at(
    number: usize,
    count: usize,
    step: &Step,
    why: &str,
    done: Vec<Value>,
    changes: Vec<String>,
) -> ToolAnswer {
    let mut kept = String::from("No step was done.");
    if number > 1 {
        kept = format!("Steps 1 to {} are done and stay.", number - 1);
    }
    let state = json!({
        "stopped_at": number,
        "tool": step.tool,
        "why": why,
        "go_on": format!("{kept} Fix step {number} and send steps {number} to {count} again."),
        "steps": done,
    });
    let mut answer = ToolAnswer::of(state, changes);
    answer.failed = true;
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tools::testing::{TestStudio, json_text};

    fn step(tool: &str, arguments: Value) -> Value {
        json!({"tool": tool, "arguments": arguments})
    }

    #[test]
    fn a_song_s_first_part_is_made_in_one_batch() {
        let test = TestStudio::new();
        let answer = test.call("jello_batch", json!({"steps": [
            step("jello_looper", json!({"action": "tempo", "tempo": 100})),
            step("jello_tracks", json!({"action": "make", "drums": true})),
            step("jello_notes", json!({"bars": 2, "grid": {"step": 0.5, "lines": {"kick": "x...", "snare": "..x."}}})),
            step("jello_tracks", json!({"action": "make"})),
            step("jello_sound", json!({"changes": {"filter": {"cutoff_hz": 800}}})),
            step("jello_notes", json!({"notes": [["C2", 0, 4], ["G2", 4, 4]]})),
            step("jello_arrange", json!({"action": "save"})),
            step("jello_look", json!({"parts": ["tracks"]})),
        ]}));
        assert!(!answer.failed, "{}", answer.text);
        let state = json_text(&answer);
        assert_eq!(state["done"], 8);
        assert_eq!(state["steps"][0]["changed"][0], "Tempo 120 -> 100 bpm");
        // Each step worked on the track the one before it made.
        let tracks = &state["steps"][7]["answer"]["tracks"]["tracks"];
        assert_eq!(tracks[1]["drums"], true);
        assert_eq!(tracks[1]["layers"], 1);
        assert_eq!(tracks[2]["layers"], 1);
        assert_eq!(answer.changes.len(), 7);
        assert_eq!(test.composer.lock().unwrap().sections().len(), 1);
    }

    #[test]
    fn it_stops_at_the_step_that_fails_and_says_how_to_go_on() {
        let test = TestStudio::new();
        let answer = test.call("jello_batch", json!({"steps": [
            step("jello_looper", json!({"action": "tempo", "tempo": 90})),
            step("jello_looper", json!({"action": "tempo", "tempo": 900})),
            step("jello_looper", json!({"action": "tempo", "tempo": 100})),
        ]}));
        assert!(answer.failed);
        let state = json_text(&answer);
        assert_eq!(state["stopped_at"], 2);
        assert_eq!(state["why"], "tempo is 40 to 240 beats per minute, not 900");
        assert_eq!(
            state["go_on"],
            "Steps 1 to 1 are done and stay. Fix step 2 and send steps 2 to 3 again."
        );
        // What was done still reaches the screen.
        assert_eq!(answer.changes, vec![String::from("Tempo 120 -> 90 bpm")]);
        assert_eq!(test.composer.lock().unwrap().tempo(), 90);
    }

    #[test]
    fn a_batch_written_wrong_does_nothing() {
        let test = TestStudio::new();
        let good = step("jello_looper", json!({"action": "tempo", "tempo": 90}));
        for (bad, why) in [
            (json!({"arguments": {}}), "step 2 needs its tool"),
            (step("jello_dance", json!({})), "step 2: Jello has no tool called jello_dance"),
            (step("jello_batch", json!({"steps": []})), "step 2: call jello_batch on its own"),
            (step("jello_options", json!({})), "step 2: call jello_options on its own"),
            (step("jello_look", json!([1])), "step 2: arguments is an object"),
        ] {
            let answer = test.call("jello_batch", json!({"steps": [good, bad]}));
            assert!(answer.failed);
            assert!(answer.text.starts_with(why), "{}", answer.text);
            assert_eq!(test.composer.lock().unwrap().tempo(), 120);
        }
        for steps in [json!(null), json!([]), json!(vec![good.clone(); MOST_STEPS + 1])] {
            assert!(test.call("jello_batch", json!({"steps": steps})).failed);
        }
        assert_eq!(test.composer.lock().unwrap().tempo(), 120);
    }

    #[test]
    fn hundreds_of_steps_lose_nothing() {
        let test = TestStudio::new();
        let mut steps = Vec::new();
        for number in 0..MOST_STEPS {
            steps.push(step("jello_sound", json!({"changes": {"filter": {"cutoff_hz": 500 + number}}})));
        }
        let answer = test.call("jello_batch", json!({"steps": steps}));
        assert!(!answer.failed, "{}", answer.text);
        assert_eq!(test.engine.lock().unwrap().dropped_messages(), 0);
        let cutoff = test.composer.lock().unwrap().sound_profile().filter().cutoff_hz;
        assert_eq!(cutoff, 749.0);
    }
}
