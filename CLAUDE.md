# Jello

Jello is a desktop synthesizer and music studio, played on computer keyboards
only, no MIDI, so step 3 is dropped (0027). Later: vocals, learning, AI music.

## Stack

- **Webview UI** (TypeScript, Tauri 2): only draws and forwards laptop keys.
- **Rust core** (Tauri backend): commands, input, song files, scoring, file I/O.
- **C++ engine**: all sound, sequencer, instruments, effects, mixer and WAV.
- macOS and Windows from day one. GPL-3.0, public (anubhav-qt/jello): only
  GPL-3.0-compatible dependencies (ADR 0007).
- Run: `nvm use`, `npm install`, `npm run tauri dev` (restart it after
  `engine/` edits). Tests: `npm run check` (agent and UI tests, UI build,
  `cargo test`; needs cmake for whisper.cpp). Build the app: `npm run app`
  (carries its own Node and agent host, `tools/bundle-agent.mjs`).

## Status

- v1.0.0. Built through roadmap step 5 ([details](docs/design.md)); Windows sound unheard;
  Produce is hidden until designed. Fullscreen only (0039), panels fixed, no scroll bars;
  Sound and Mix hide the track row and record bar while open.
- Keys: bare arrows shift octaves; left Cmd+arrows edit sound values (left
  Alt Windows); Shift vibrato, Option glide (right Alt Windows), Space sustain
  pedal; F12 steps the wave in Sound. Left Cmd+1..9 picks or makes a track, +Return saves a
  section, +Delete removes the last; right Option jumps to the drums track (Caps Lock Windows).
- Agent (0041, 0050): one agent in the rail (`ui/AgentPanel.svelte`, host
  `src-tauri/agent-host/host.mjs`); MCP tools in Rust (`tool_server.rs`,
  `tools.rs`, `listening.rs`); takes (`takes.rs`, `talk_key.rs`), jam
  (`jam.rs`, `jam_partner.rs`), the path (`path.rs`, `TopicMap.svelte`), section
  practice (`practice_song.rs`), `song_skills.rs`, `drills.rs`.
  [Decisions](docs/design.md#ai-and-learning-rethought-2026-11-03), [tasks](docs/tasks.md).
- Sampler (0044, 0048): `instruments.rs`, `drums.rs`, `starters.rs` (download on click),
  `kit_file.rs` (kit.toml labels); engine `sample_set.*`, `drum_kit.*`, `release_sounds.*`.
  [Drum families](docs/design.md#drum-families): one drums track each, Tab steps between them.
- Sound packs: 15 artist presets in `src-tauri/sounds/` (`sound_packs.rs`).
- Tracks and sections (0045): built. `tracks.rs`, `sections.rs`,
  `arrange.rs`, `automation.rs`; engine `tracks.*`, `sequencer.*`. Agent:
  `jello_tracks`, `jello_arrange`, `track` on the other tools. The lane's Keys
  switch lights the picked track's keys in the loop and while sections play.
- Mix (0046, step 6): engine `mixer.*`, `limiter.*`, `chain.*`, `effect.*`,
  `meter.*`, nine effects; Rust `effects.rs`, `mix.rs`, `mix_file.rs`,
  `mix_tool.rs`, `mix_automation.rs`, `loudness.rs`, `mix_commands.rs`; panel
  `ui/MixPanel.svelte`. Driven and heard. [Design](docs/design.md#mix).
- Guitar (0049): oscillator kind `string` (`plucked_string.*`), amp per track
  (`amp.*`), `guitar.rs`, `strums.rs`. U I O P [ ] are strings, 1QAZ to 5TGB
  hold shapes, J and K strum; looped strings slide on the loop's glide key. [Design](docs/design.md#guitar).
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
- Layers (0042): own lengths on a common cycle (`layer_cycles.rs`), 64 bars
  each, 16,384 notes.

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
- Check UI changes in the real app and exercise controls and input edge cases.
- Single-line conventional commits, no attribution and no em dash anywhere.
