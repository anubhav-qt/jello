# Active tasks

## Play screen mockups (2026-12-22)

Choose a direction to refine from Ribbon, Roll and Deck. All three use the
current keyboard. The [design brief](design.md#ui-design-process) applies to
the mockups only. The shipping UI is unchanged.

## Order (2026-11-03)

1. **Mix UI.** Built 2026-11-03 (`ui/MixPanel.svelte` and the `Mix*`
   pages, `ui/mix.ts`, `src-tauri/src/mix_commands.rs`, engine meters in
   `engine/src/meter.*`). Checked in the real app with tools/jello-drive
   (add, reorder, on dot, remove, arrow keys, fader, + Bus, remove bus,
   every page, meters while playing). Full screen (2026-11-04): Sound and
   Mix hide the track row and the record bar while open, so every page
   fits. Driven with every edge case: EQ squares and bands, the shaper's
   points and its 16-point cap, delay tiles and its first echo square,
   reverb tiles and its gap square, bus and track rename (Escape only puts
   the name back). Heard 2026-11-04 on Racing Riff (track EQs, the Room
   reverb send, the master limiter): sounds good.
2. **Learning and composing, rethought.** Tutoring, composing through the
   agent harness, guided mode and everything about learning and using the
   instrument well. Nothing that exists now has to stay, its UI included.
   Designed one topic at a time; every decision is in
   [design](design.md#ai-and-learning-rethought-2026-11-03). Settled: takes
   (one per answer), the slim right rail, right Command keys (Windows key
   open), the jam card, the jam partner, practice with two hand lanes,
   skills from songs, taste drills, one agent, the learn switch, the path
   by song stages, lyrics now with vocals next, and tools do the work.
   References: full depth (stems, notes, sound matching). Shared library.
   The path shows as a stage strip on the tape (constant tape height).
   [ADR 0050](adr/0050-ai-and-learning-rethought.md). Building, piece by
   piece:
   - Built: the path (`path.rs`, `path_tool.rs` with `jello_path`; song
     file `learn` and `stages_done`; topics covered in
     Memory/topics.json), the stage strip and topic map on the tape
     (`ComposeTape.svelte`, `TopicMap.svelte`), the Learn switch (in the
     rail's header) and the Learn line the agent gets.
   - Built: the rail (one agent, no jobs, "Open now" lines), takes
     (`takes.rs`: flip, keep, drop, drop a part; right Cmd, Return, Esc),
     lesson and task cards, the jam card (`jam.rs`).
   - Built and tested (2026-11-04: tests, deliberate mistakes, driven in
     the real app; the AI's jam picks by tests only), not yet heard: the
     AI picking and naming jam moments (`jam.rs`, host `pickMoments`),
     practice from a section with two hand lanes (`practice_song.rs`,
     `PracticeLanes.svelte`, Practice buttons in section details,
     `RailPractice.svelte`, `jello_practice` action `section`), skills
     from songs (`song_skills.rs`, Memory page, look part `song_skills`),
     taste drills (`drills.rs`, `RailDrill.svelte`, while Learn is on:
     chord, interval, sound), the jam partner's call and answer
     (`jam_partner.rs`, `RailPartner.svelte`).
   - Built 2026-11-06: the jam partner loops every call and answer so far
     while the AI works, once past 8 bars. Driven in the app and heard (2026-11-06).
   - Next: the jam partner's groove that follows; the EQ and reference drills; the
     keyboard marking the next key in song practice. Lyrics and the
     reference card get mockups first.
   - Right Cmd puts the app menu away while down (`talk_key.rs`), so
     Cmd Q, W, H and M do nothing while talking. A take on a song you
     leave is kept, and follows the song if the AI renames it.
3. **Vocals (v1.5).** [ADR 0051](adr/0051-vocals.md): own voice first, a vocal
   track with a typed melody, lyrics typed as lines and split onto it, loop
   recording per section, live autotune to the melody with the raw voice kept.
   Engine built and tested (2026-11-06,
   [notes](design.md#vocals-in-the-engine-approved-and-built-2026-11-06)).
   Delay measured on the Mac's own speakers and mic (2026-11-10): 63 ms raw,
   83 ms with autotune; the built-in mic alone reports 31.5 ms, over the 20
   ms aim ([notes](design.md#vocals-in-the-engine-approved-and-built-2026-11-06)).
   Decided: tune on playback when the devices are too slow, live autotune
   only for fast mics. Rust side built and tested (2026-11-10,
   [notes](design.md#vocals-in-rust-built-2026-11-10)): song file, takes as
   WAVs, singing a looping section, line-up memory, Render WAV with takes,
   Bluetooth check, commands. Next: lyrics split onto the melody; the
   sing-along screen (board C); then sing on a real mic.
4. **v1 (2026-11-11).** Version 1.0.0, the window opens fullscreen, the
   built app carries the agent (`npm run app`), and three sound packs
   (YOASOBI, Pink Floyd, Arctic Monkeys), cut to five sounds by ear on
   2026-12-22. The agent rail opens in the built app
   (driven 2026-11-11). The Produce tab is hidden until it is designed. Icon: the jelly dome of dots
   (`src-tauri/icons/icon.svg`). The Mac build makes only the `.app`, no DMG.
   Strings in loops and sections slide on the loop's glide key (2026-11-12,
   tested, not heard yet). The song "jellybean" (guitar, piano, drums) is
   written as text in Songs; not heard yet.
5. **Sketch tab (2026-11-12).** Built and driven in the dev app: the sound
   column, the click phrase, the Story box (Speak, Split into parts through
   the agent), part cards, the tune strip, the Mix and sounds sharing the
   left column, and Open in Compose, dimmed while the sketch is empty
   ([design](design.md#sketch-built-2026-11-12)). Not heard yet: the
   phrases and flavors by ear. Not seen yet: the keys moving up when the
   looper lane shows. Open: the story lives only while the app is open (not
   in the sketch file).
6. **Flute (2026-11-26).** Built ([ADR 0052](adr/0052-the-keyboard-flute.md),
   [design](design.md#flute)) and driven in the real app: picking flute, every
   value at both ends, Space's "blow" label, A and Q while blowing, octave
   arrows. The kind tiles sit in one row of eight, and string and flute have
   no wave drawing, so their values fit the Sound panel (driven 2026-11-26).
   Heard 2026-11-26: rejected, it does not sound like a flute. Target: a
   bansuri. Measured: ours is far too bright (3rd to 10th harmonics only 11
   to 29 dB down, a real one 21 to 60), has too little breath, a flat pitch
   and instant note jumps. Tone changed (approved 2026-11-26): a cut that
   follows the note, louder hiss; it now measures close to the bansuri
   (clips in `Renders/Flute test/Darker tone`). Heard: too much noise and
   slurs that jump. Now Breath 0 means no noise (the start), and a slur
   always slides over the glide time (clips in `No noise, sliding slurs`),
   not heard yet. Next: the pitch waver, approved first.
7. **UI with icons, not words (2026-12-22).** Built and checked on every
   screen: icons with short hover labels, no helper text
   ([design](design.md#icons-not-words-2026-12-22)).
8. **Real instruments (2026-12-22).** Built: 53 instruments as
   [note maps](design.md#note-maps) that download on click, round robin and
   microphones in the sampler, touch and repeats on drum pads, phaser and
   flanger in Mix, and five artist sounds. Each was fetched from its real
   address, played through the engine and measured: tuning, loops, level and
   memory. The player heard clips of all 84 and the older ones and picked;
   the rest are in [the archive](../archive/README.md). Picking them is one
   page, by feel ([design](design.md#instruments-page)). Next: play them in
   Jello.
9. **One agent inside and out (2026-12-22).** Built and tested:
   `jello_batch`, notes read and edited, every sound by name, the
   whole of Jello by tool, one guide for every agent, adding to an answer
   while it works ([design](design.md#the-same-agent-inside-and-out-2026-12-22)),
   and a [golden set](evals.md). Next: the first paid round, Jello's own agent
   against Claude Code, then fix what it shows.
10. **Later:** Produce (after everything else is final), Windows checks, and the
   finish line song.

Heard and approved by ear: guitar presets (electrics too), guitar strums,
grand piano, song key mappings while playing, the Mix (Racing Riff,
2026-11-04) and the drum keys (2026-11-06).

## Learning: later

- A graded set of taste drills, easy to hard, beside the drills made from
  the player's songs ([design](design.md#ai-and-learning-rethought-2026-11-03)).
- A fixed curriculum (scales, chords, functions, cadences, modes and on),
  beside the path that follows each song's stages.

## Element: later

[Element](https://github.com/kushview/element) (GPL-3.0, JUCE) is a modular
plugin host we may borrow from. Reference only: JUCE stays out (ADR 0008)
and our own sound stays ours (ADR 0019).

- Third-party plugins (AU, VST3, CLAP): its hosting code as a guide; CLAP
  could use the MIT CLAP headers without JUCE.
- Free routing: its node graph and nested racks, beyond 8 slots per track.
- Lua scripting for our own effects.

## Guitar: known limits

Built ([ADR 0049](adr/0049-the-keyboard-guitar.md), [design](design.md#guitar)).

- Loops replay a string's move as a fresh pluck, and Compose doesn't time moves.
- Presets saved earlier stay as saved: remove one from the Sounds folder to get
  the new values.
- J strums down and K strums up the held shape (`strums.rs`), each string
  one strum gap after the last: 0 to 100 ms, 25 to start, the song's own
  (Keys page, Guitar side, or `jello_keys`). Heard and approved 2026-11-06.

## Grand piano: later

Built ([ADR 0048](adr/0048-the-grand-piano.md), [design](design.md#sampler)).

- A room reverb belongs to Mix; `jello_mix` can add one now.

## Drums

- Key layout redesigned (2026-11-05): each fast drum has two keys under each
  hand ([design](design.md#sampler)). Played and approved 2026-11-06.
- Next: mix Black Pearl by ear in Racing Rebuild (EQ, compression, room)
  before looking for another kit.
- Built 2026-11-12: drum families (Electronic, Big Drums, Taiko, Hand
  Drums beside Rock), each its own drums track, Tab steps between them,
  keys show each kit's labels ([design](design.md#drum-families)). Driven
  in the app; not heard yet: the player hears each family and decides.
- Fixed 2026-11-06: only a drums track shows the Drums page and takes a
  kit; an instrument track refuses one, so its sound is never dropped.

## Song key mappings: known limits

Built ([ADR 0047](adr/0047-song-key-mappings.md), [design](design.md#song-key-mappings)).

- The next-key marks cover the looper's picked track, not arrangement playback
  or further progression chords. Compose's now and next chord lights remain.
- A practice piece's note with no key on the mapping gets no mark.
- The mapping page edits the song's mappings, so Play's scale default has no
  page.
- Melody labels spell with sharps (D#4) beside chords in flats (Eb).

## Mix backend: left over

Built and committed (151f94c).

### Settled decisions

- Effect connections belong to the song Mix and survive sound preset loads.
  Tracks share their existing 8 LFOs and 64 connections with sound routing;
  buses and master have their own. Presets replace shared track LFO settings.
- Reject combined connection counts above 64 before any mutation. Preserve
  the current sound, Mix, engine state and playback on rejected changes.
- Connections with per-note or press-based LFOs remain saved but inactive;
  they reactivate when their source and scaling LFOs become compatible.
- Stop arrangement playback before changing occupied ordinary connection
  slots. Ordinary values, LFO edits and unchanged occupancy remain live.
- Bus removal stops arrangement playback first, deletes automation targeting
  that bus, and adjusts later `bus N` and track-scoped `send N` references.
  Invalid removal must not stop playback or mutate state.
- Fresh compressor, gate and filter effects initialize their selected
  listener immediately; later source changes retain the 10 ms fade.
- Temporary internal track IDs identify preview targets across selection
  and reindexing. These IDs are not persisted or sent to the engine.

### Next

- Once (2026-10-30), "Untitled" and "Untitled 4" ignored clicks and presses
  for about a minute after opening, with no message; not reproduced in 26
  more tries. If it returns, log `open_song` in Rust and `open` in
  `SongsPanel`.
