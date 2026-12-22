# Jello

Desktop synthesizer and music studio, computer keyboards only, no MIDI (0027).

## Stack

- **Webview UI** (TypeScript, Tauri 2): only draws and forwards laptop keys.
- **Rust core** (Tauri backend): commands, input, song files, scoring, file I/O.
- **C++ engine**: all sound, sequencer, instruments, effects, mixer and WAV.
- macOS and Windows. GPL-3.0, public: only GPL-3.0-compatible dependencies (0007).
- Run: `nvm use`, `npm install`, `npm run tauri dev` (restart it after
  `engine/` edits). Tests: `npm run check` (agent, UI and golden set tests, UI build,
  `cargo test`; needs cmake for whisper.cpp). Build the app: `npm run app`
  (carries its own Node and agent host, `tools/bundle-agent.mjs`).

## Status

- v1.0.0, built through step 5 ([details](docs/design.md)); Windows sound unheard; Produce hidden.
  Fullscreen only (0039), no scroll bars; Sound and Mix hide the track row and record bar.
- UI is icons, no helper text, no icon beside a word saying the same, nothing for decoration: `data-tip` hover labels (32 letters at most) plus `aria-label`; `ui/icons.ts`, `Icon.svelte`, `tip.ts`, `controls.css`. [Design](docs/design.md#icons-not-words-2026-12-22).
- Sketch tab (built): the sketch is a song in `Sketches/` swapped into the open-song slot; `sketch*.rs`, `roles.rs`, `ui/Sketch*.svelte`. [Design](docs/design.md#sketch-built-2026-11-12).
- Keys: bare arrows shift octaves; left Cmd+arrows edit sound values (left
  Alt Windows); Shift vibrato, Option glide (right Alt Windows), Space sustain
  pedal; F12 steps the wave in Sound. Left Cmd+1..9 picks or makes a track, +Return saves a
  section, +Delete removes the last; right Option jumps to the drums track (Caps Lock Windows).
- Agent (0041, 0050): one agent in the rail (`ui/AgentPanel.svelte`, host
  `src-tauri/agent-host/host.mjs`); 23 MCP tools in Rust (`tool_server.rs`, `tools.rs`, `*_tool.rs`,
  `listening.rs`), told to every agent by `tool_guide.md`; a new command needs a line in `tool_coverage.rs`.
  Golden set in `evals/` ([how](docs/evals.md)): add a case for every agent bug. Takes (`takes.rs`, `talk_key.rs`), jam
  (`jam.rs`, `jam_partner.rs`), the path (`path.rs`, `TopicMap.svelte`), section practice (`practice_song.rs`),
  `song_skills.rs`, `drills.rs`. [Decisions](docs/design.md#ai-and-learning-rethought-2026-11-03), [tasks](docs/tasks.md).
- Sampler (0044, 0048): `instruments.rs`, `drums.rs`, `starters.rs` (download on click), `note_maps.rs`
  + `src-tauri/note-maps/*.sfz` ([53 instruments](docs/design.md#note-maps), the unpicked in `archive/`), `kit_file.rs`; engine `sample_set.*`, `drum_kit.*`, `release_sounds.*`.
  [Drum families](docs/design.md#drum-families): one drums track each, Tab steps between them.
- Picking a sound: the Instruments page (`ui/SoundPicks.svelte`, `sound_picks.rs`), columns by feel (`feels.rs`: every new sound needs one), downloads in place. [Design](docs/design.md#instruments-page). 5 artist presets in `src-tauri/sounds/` (`sound_packs.rs`).
- Tracks and sections (0045): `tracks.rs`, `sections.rs`, `arrange.rs`, `automation.rs`; engine `tracks.*`, `sequencer.*`. Agent:
  `jello_tracks`, `jello_arrange`, `track` on the other tools. The lane's Keys
  switch lights the picked track's keys in the loop and while sections play.
- Mix (0046, step 6): engine `mixer.*`, `limiter.*`, `chain.*`, `effect.*`,
  `meter.*`, nine effects; Rust `effects.rs`, `mix.rs`, `mix_file.rs`,
  `mix_tool.rs`, `mix_automation.rs`, `loudness.rs`, `mix_commands.rs`; panel
  `ui/MixPanel.svelte`. Driven and heard. [Design](docs/design.md#mix).
- Guitar (0049): oscillator kind `string` (`plucked_string.*`), amp per track
  (`amp.*`), `guitar.rs`, `strums.rs`. U I O P [ ] are strings, 1QAZ to 5TGB
  hold shapes, J and K strum; looped strings slide on the loop's glide key. [Design](docs/design.md#guitar).
- Flute (0052): kind `flute` (`flute_tube.*`), `flute.rs`; Space blows, A to ; climb the scale, Q to P an octave up. [Design](docs/design.md#flute).
- Song key mappings (0047): built, replacing the fixed layout. A key plays any
  note set; no scale means keys play nothing. `scales.rs`, `key_mapping.rs`,
  `key_stats.rs`, `key_optimizer.rs`, `keys_tool.rs` (`jello_keys`),
  `ui/KeysPage.svelte`, `ui/ScalePicker.svelte`. Tests use
  `KeyMap::with_test_layout()`. [Design](docs/design.md#song-key-mappings).
- Vocals (0051, v1.5): engine `vocal_lane.*`, `pitch_*`, `autotune.*`
  (wrappers `engine/vocals.rs`). Rust built and tested: `vocal_track.rs` (song
  file), `vocal_takes.rs` (WAVs in `Songs/<song> Vocals/`), `vocal_session.rs`
  (a section loops, each pass a take), `line_up.rs`, `line_ups.rs`,
  `vocal_commands.rs`. Not built: lyrics, the screen; not heard on a mic yet.
  [Decisions](docs/design.md#vocal-decisions-2026-11-06).
- Layers (0042): own lengths on a common cycle (`layer_cycles.rs`), 64 bars each, 16,384 notes.

## Repo layout

- `ui/`: webview UI (Svelte 5, TypeScript, Vite). Start page: `ui/Stage.svelte`.
- `src-tauri/`: Rust core (Tauri app, `tauri.conf.json`, capabilities).
- `engine/`: C++ engine. C API in `include/jello_engine.h`, built by
  `src-tauri/build.rs`. How it works: [docs/design.md](docs/design.md#engine).
- `docs/media/`: README screenshot and the jellybean song video (icon cover).
- [docs/design.md](docs/design.md): design and roadmap; [docs/adr/](docs/adr/README.md): ADRs.
- No GitHub CI (Actions cost money, turned off): `npm run check` runs every
  check locally; run it before each push.
- `tools/jello-drive.swift`: drives the real app on macOS; build steps inside.

## Working rules

- Read [engineering rules](docs/engineering.md) before work; they are mandatory.
- Track active work and pending decisions in [tasks](docs/tasks.md).
- Discuss product and design decisions one topic at a time. Approved designs
  authorize their full implementation; do not reopen settled decisions.
- Keep code simple; use plain if/else and avoid multi-step one-liners.
- Check UI changes in the real app and test input edges. [Play mocks](docs/design.md#ui-design-process) keep the keyboard.
- Single-line conventional commits, no attribution and no em dash anywhere.
