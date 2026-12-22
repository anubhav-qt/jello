// Everything a player can do on screen, an agent can do with a tool, or is
// left to the player on purpose (docs/design.md#the-whole-of-jello-by-tool).
// A new command in lib.rs fails the test here until it is given a tool or a
// reason.

use crate::tools;

// Where each command's work can be done by an agent: the tool's name.
const BY_TOOL: [(&str, &[&str]); 21] = [
    ("jello_look", &["sound_view", "key_layout", "compose_view", "sections_view", "song_list", "memory_view", "sketch_view"]),
    (
        "jello_sound",
        &[
            "switch_kind", "set_oscillator", "set_instrument", "set_filter", "set_filter_envelope", "set_unison", "set_amp",
            "set_loudness_envelope", "set_key_tracking", "set_tuning", "set_lfo", "set_connection",
            "set_vibrato_key_times", "set_glide_time",
        ],
    ),
    (
        "jello_sounds",
        &[
            "sound_picks", "pick_sound", "save_preset", "preset_name_problem", "mark_starting_preset", "list_instruments",
            "download_starter", "sketch_sounds", "pick_sketch_sound", "add_drums_track",
        ],
    ),
    ("jello_drums", &["set_drum_kit", "set_drum_pad"]),
    ("jello_play", &["play_note", "release_note", "release_all_notes", "press_key", "release_key", "sound_mapped_note"]),
    (
        "jello_looper",
        &["set_layer_volume", "set_layer_bars", "set_tempo", "pause_loop", "play_loop", "set_layer_playing"],
    ),
    (
        "jello_song",
        &[
            "open_song", "make_new_song", "rename_song", "song_name_problem", "edit_composition", "pick_key",
            "add_last_chord", "remove_last_chord", "play_chord_in_song", "play_song", "stop_song", "sketch_to_song",
            "render_wav",
        ],
    ),
    ("jello_tracks", &["pick_track", "rename_track", "set_track_volume", "remove_track"]),
    ("jello_arrange", &["edit_sections"]),
    (
        "jello_mix",
        &[
            "mix_view", "set_mix_effect", "move_mix_effect", "set_mix_effect_on", "set_mix_effect_value", "set_mix_pan",
            "set_mix_send", "set_bus_volume", "add_bus", "remove_bus", "rename_bus", "set_limiter", "set_sketch_flavor",
        ],
    ),
    ("jello_listen", &["mix_meters"]),
    (
        "jello_keys",
        &[
            "pick_play_scale", "pick_song_scale", "mapping_view", "set_key_notes", "set_key_locked", "set_guitar_strings",
            "set_strum_ms", "reset_keys", "use_key_offer", "shift_octave",
        ],
    ),
    (
        "jello_vocals",
        &[
            "vocal_view", "set_vocal_track", "set_vocal_sound", "set_vocal_take_sound", "keep_vocal_take",
            "drop_vocal_take", "play_vocal_take",
        ],
    ),
    ("jello_screen", &["open_sketch", "close_sketch", "keys_tab_changed", "loop_keys_shown", "show_loop_keys"]),
    ("jello_jam", &["jam_moments", "play_jam_moment", "keep_jam_moment", "start_partner", "stop_partner"]),
    (
        "jello_practice",
        &[
            "practice_view", "start_practice", "stop_practice", "practice_settings", "close_practice", "practice_section",
            "start_drill",
        ],
    ),
    ("jello_path", &["path_view", "set_learn"]),
    ("jello_memory", &["forget_memory"]),
    ("jello_notes", &[]),
    ("jello_theory", &[]),
    ("jello_batch", &[]),
];

// What stays the player's own, and why.
const THE_PLAYERS: [(&str, &[&str]); 7] = [
    (
        "The rail itself: its chats, model and sign-in.",
        &[
            "agent_status", "agent_say", "stop_agent", "agent_new_chat", "agent_chats", "agent_open_chat",
            "agent_pick_model", "agent_pick_thinking", "agent_sign_in", "agent_sign_in_answer", "agent_cancel_sign_in",
            "agent_attach", "agent_unattach",
        ],
    ),
    (
        "The player's say over what the agent did: its takes, offers and questions.",
        &[
            "answer_agent", "play_agent_option", "use_agent_option", "practice_agent_option", "take_starts", "take_ends",
            "change_agent_take", "open_take", "set_memory_ask_first", "try_key_offer", "stop_trying_keys",
        ],
    ),
    (
        "The microphone opens only by the player's hand.",
        &[
            "mic_inputs", "dictation_status", "download_dictation_model", "start_dictation", "stop_dictation", "start_hum",
            "stop_hum", "cancel_hum", "start_singing", "stop_singing", "line_up_vocals", "talk_key_down", "talk_key_up",
        ],
    ),
    ("The player's own answers to an ear drill.", &["hear_drill", "answer_drill", "check_drill", "end_drill"]),
    ("Asks the agent to name a jam's moments.", &["pick_jam_moments"]),
    ("Marks the coming keys as the song plays, by itself.", &["coming_keys"]),
    ("Opens a Finder window.", &["open_instruments_folder"]),
];

// The commands lib.rs hands the page, by name.
fn commands_of_the_page() -> Vec<&'static str> {
    let code = include_str!("lib.rs");
    let (_, rest) = code.split_once("generate_handler![").unwrap();
    let (listed, _) = rest.split_once(']').unwrap();
    let mut names = Vec::new();
    for path in listed.split(',') {
        let path = path.trim();
        if path.is_empty() {
            continue;
        }
        names.push(path.rsplit("::").next().unwrap());
    }
    names
}

#[test]
fn an_agent_can_do_all_a_player_can_or_there_is_a_reason() {
    let commands = commands_of_the_page();
    assert!(commands.len() > 100, "only {} commands were read", commands.len());
    let mut covered = Vec::new();
    for (_, names) in BY_TOOL.iter().chain(&THE_PLAYERS) {
        covered.extend(names.iter().copied());
    }
    for command in &commands {
        let times = covered.iter().filter(|name| *name == command).count();
        assert_eq!(times, 1, "{command} needs one tool, or one reason to be the player's own");
    }
    for name in &covered {
        assert!(commands.contains(name), "{name} is no command any more");
    }
}

#[test]
fn the_tools_named_are_ones_jello_has() {
    let names = tools::names();
    for (tool, _) in BY_TOOL {
        assert!(names.contains(&String::from(tool)), "there is no {tool}");
    }
}
