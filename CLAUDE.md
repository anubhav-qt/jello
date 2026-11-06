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
  `cargo test`; needs cmake for whisper.cpp).

## Status

- Built through roadmap step 5 ([details](docs/design.md)); Windows sound unheard;
  Produce is a dev panel. Fullscreen only (0039), panels fixed, no scroll bars;
  Sound and Mix hide the track row and record bar while open.
- Keys: bare arrows shift octaves; left Cmd+arrows edit sound values (left
  Alt Windows); Shift vibrato, Option glide (right Alt Windows), Space sustain
  pedal; F12 steps the wave in Sound. Left Cmd+1..9 picks or makes a track, +Return saves a
  section, +Delete removes the last; right Option jumps to the drums track.
- Agent (0041, 0050): one agent, no jobs, in the rail (`ui/AgentPanel.svelte`),
  model list with a thinking row (host `src-tauri/agent-host/host.mjs`);
  MCP tools in Rust (`tool_server.rs`, `tools.rs`, `listening.rs`); takes
  (`takes.rs`, right Cmd flips, Return keeps, Esc drops; `talk_key.rs` puts
  the app menu away while it is down), jam card (`jam.rs`),
  lesson and task cards, the path (`path.rs`, `path_tool.rs`, `TopicMap.svelte`),
  section practice (`practice_song.rs`, `PracticeLanes.svelte`), song skills
  (`song_skills.rs`), drills (`drills.rs`), jam partner (`jam_partner.rs`).
  [Decisions](docs/design.md#ai-and-learning-rethought-2026-11-03), [tasks](docs/tasks.md).
- Sampler (0044, 0048): `instruments.rs`, `drums.rs`, `starters.rs` (download
  only on click), `engine/src/sample_set.*`, `drum_kit.*`, `release_sounds.*`.
  Piano: 6 velocity layers picked by an oscillator's touch, release and pedal
  recordings, Grand Piano preset.
- Tracks and sections (0045): built. `tracks.rs`, `sections.rs`,
  `arrange.rs`, `automation.rs`; engine `tracks.*`, `sequencer.*`. Agent:
  `jello_tracks`, `jello_arrange`, `track` on the other tools.
- Mix (0046, step 6): engine slices 1 to 5 (`mixer.*`, `limiter.*`,
  `chain.*`, `effect.*`, `listener.*`, nine effects); slice 6's Rust built
  and tested, sound and Windows unchecked. Files: `effects.rs` (values),
  `mix.rs`, `mix_file.rs`, `mix_tool.rs` (`jello_mix`), `mix_automation.rs`,
  `loudness.rs` (LUFS, true peak). Backend gaps and decisions: [tasks](docs/tasks.md).
  Mix panel built (`ui/MixPanel.svelte`, `Mix*.svelte`, `ui/mix.ts`,
  `mix_commands.rs`, meters in `engine/src/meter.*`); driven and heard.
  [Mix design](docs/design.md#mix).
- Guitar (0049): no recordings; oscillator kind `string`
  (`engine/src/plucked_string.*`), amp per track (`engine/src/amp.*`, Amp page),
  `guitar.rs`. U I O P [ ] are strings, 1QAZ to 5TGB hold shapes per scale,
  songs can change them. J strums down, K up, by the song's gap (`strums.rs`,
  0 to 100 ms). Acoustic, electrics and strums approved by ear.
  [Design](docs/design.md#guitar).
- Song key mappings (0047): built, replacing the fixed layout. A key plays any
  note set; no scale means keys play nothing. `scales.rs`, `key_mapping.rs`,
  `key_stats.rs`, `key_optimizer.rs`, `keys_tool.rs` (`jello_keys`),
  `ui/KeysPage.svelte`, `ui/ScalePicker.svelte`. Tests use
  `KeyMap::with_test_layout()`. [Design](docs/design.md#song-key-mappings).
- Layers (0042): own lengths on a common cycle (`layer_cycles.rs`), 64 bars
  each, 16,384 notes.

## Repo layout

- `ui/`: webview UI (Svelte 5, TypeScript, Vite). Start page: `ui/Stage.svelte`.
- `src-tauri/`: Rust core (Tauri app, `tauri.conf.json`, capabilities).
- `engine/`: C++ engine. C API in `include/jello_engine.h`, built by
  `src-tauri/build.rs`. How it works: [docs/design.md](docs/design.md#engine).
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
