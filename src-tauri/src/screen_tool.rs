// jello_screen (docs/design.md#the-whole-of-jello-by-tool): the page the
// player sees. Sketch is a song of its own, so opening it sets the song
// aside, and leaving it opens the song again (src/sketch.rs).

use serde_json::{Value, json};

use crate::commands::LOOP_KEYS;
use crate::presets;
use crate::sketch;
use crate::tools::{Studio, ToolAnswer, optional_text_argument};

// The pages, as the tabs at the top name them (ui/tabs.ts).
const TABS: [&str; 3] = ["play", "sketch", "compose"];

// The tool as MCP's tools/list describes it.
pub fn description() -> Value {
    json!({
        "name": "jello_screen",
        "description": "What the player sees. tab: opens that page: play (free playing and practice), \
            sketch (a sketchpad of its own: opening it sets the song aside, and opening another page \
            brings the song back) or compose (the song: tracks, loop, sections). Every tool works on \
            what is open, so open sketch to work on the sketch; jello_song's sketch_to_song makes it a \
            song. loop_keys: whether the keyboard lights the keys the picked track's loop presses. Move \
            the player only when they asked, or when the work is on another page. Answers with whether \
            the sketch is open.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "tab": {"type": "string", "enum": TABS},
                "loop_keys": {"type": "boolean"},
            },
        },
    })
}

// jello_screen: shows what `arguments` ask for.
pub fn answer(studio: &Studio, arguments: &Value) -> Result<ToolAnswer, String> {
    let tab = optional_text_argument(arguments, "tab")?;
    let loop_keys = arguments["loop_keys"].as_bool();
    if !arguments["loop_keys"].is_null() && loop_keys.is_none() {
        return Err(String::from("loop_keys is true or false"));
    }
    if tab.is_none() && loop_keys.is_none() {
        return Err(String::from("tab or loop_keys is needed"));
    }
    let mut lines = Vec::new();
    if let Some(tab) = &tab {
        open_tab(studio, tab)?;
        lines.push(format!("Opened {tab}"));
    }
    if let Some(shown) = loop_keys {
        let settings = studio.open_song.lock().unwrap().folders()?.settings;
        let mut word = "off";
        if shown {
            word = "on";
        }
        presets::set_setting(&settings, LOOP_KEYS, Some(word))?;
        studio.screen.show_loop_keys(shown);
        lines.push(format!("Loop keys {word}"));
    }
    let in_sketch = studio.open_song.lock().unwrap().in_sketch();
    Ok(ToolAnswer::of(json!({"in_sketch": in_sketch}), lines))
}

fn open_tab(studio: &Studio, tab: &str) -> Result<(), String> {
    if !TABS.contains(&tab) {
        return Err(format!("tab is one of {}, not {tab}", TABS.join(", ")));
    }
    {
        let mut open = studio.open_song.lock().unwrap();
        let mut composer = studio.composer.lock().unwrap();
        let mut engine = studio.engine.lock().unwrap();
        let mut takes = studio.takes.lock().unwrap();
        if tab == "sketch" {
            sketch::open_on(&mut open, &mut composer, &mut engine, &mut takes)?;
        } else {
            sketch::close_on(&mut open, &mut composer, &mut engine, &mut takes)?;
        }
    }
    studio.screen.open_tab(tab);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tools::testing::{TestStudio, folders_for, json_text};

    #[test]
    fn the_sketch_opens_becomes_a_song_and_the_song_comes_back() {
        let test = TestStudio::with_folders(Some(folders_for("screen-sketch")));
        let made = test.call(
            "jello_batch",
            json!({"steps": [
                {"tool": "jello_song", "arguments": {"action": "new"}},
                {"tool": "jello_song", "arguments": {"action": "rename", "name": "Mine"}},
                {"tool": "jello_looper", "arguments": {"action": "tempo", "tempo": 77}},
            ]}),
        );
        assert!(!made.failed, "{}", made.text);

        let sketch = test.call("jello_screen", json!({"tab": "sketch"}));
        assert_eq!(json_text(&sketch)["in_sketch"], true);
        assert_ne!(test.composer.lock().unwrap().tempo(), 77);
        let empty = test.call("jello_song", json!({"action": "sketch_to_song"}));
        assert!(empty.text.starts_with("the sketch is empty"), "{}", empty.text);

        // Leaving opens the song again, as it was.
        test.call("jello_screen", json!({"tab": "compose"}));
        assert_eq!(test.open_song.lock().unwrap().name(), "Mine");
        assert_eq!(test.composer.lock().unwrap().tempo(), 77);
        assert_eq!(*test.tabs.lock().unwrap(), vec![String::from("sketch"), String::from("compose")]);

        test.call("jello_screen", json!({"tab": "sketch"}));
        test.call("jello_notes", json!({"notes": [["C4", 0, 1]]}));
        let made = test.call("jello_song", json!({"action": "sketch_to_song"}));
        assert!(!made.failed, "{}", made.text);
        assert_eq!(test.tabs.lock().unwrap().last().unwrap(), "compose");
        assert!(!test.open_song.lock().unwrap().in_sketch());
        assert_ne!(test.open_song.lock().unwrap().name(), "Mine");
        let (_, layers) = test.engine.lock().unwrap().loop_to_keep().unwrap();
        assert_eq!(layers.len(), 1);
        let again = test.call("jello_song", json!({"action": "sketch_to_song"}));
        assert_eq!(again.text, "no sketch is open");
    }

    #[test]
    fn the_loop_s_keys_are_kept_lit_or_not() {
        let test = TestStudio::with_folders(Some(folders_for("screen-keys")));
        let answer = test.call("jello_screen", json!({"loop_keys": false}));
        assert_eq!(answer.changes, vec![String::from("Loop keys off")]);
        let settings = test.open_song.lock().unwrap().folders().unwrap().settings;
        assert_eq!(presets::setting(&settings, LOOP_KEYS).as_deref(), Some("off"));
        for arguments in [json!({}), json!({"tab": "mix"}), json!({"loop_keys": "yes"})] {
            assert!(test.call("jello_screen", arguments).failed);
        }
    }
}
