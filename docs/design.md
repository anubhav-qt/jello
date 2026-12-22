# Jello design

This is the living design for Jello. Decisions that are settled also have an
ADR in [adr/](adr/README.md). When this file and an ADR disagree, the ADR wins
and this file should be fixed.

## Current workspace and tutor (2026-10-23)

[0039](adr/0039-fullscreen-guided-workspace.md) supersedes the older fixed,
centered layout descriptions below. Panels fill the available workspace;
the compact keyboard and looper remain visible beneath it. Keys, Sound, Mix
and Render WAV share the top action row in every mode, each a squircle icon
with no outline, lit faintly under the pointer and in lavender while its
panel is open (2026-11-15), named on hover
([icons](#icons-not-words-2026-12-22)); F12 steps oscillator 1's kind. The
agent's button, Jello AI, is the same kind of icon. The agent's button at the right end of the
tabs is named for its job, Tutor in Play, Composer in Compose and Producer
in Produce, one width in every tab; only Play's opens a panel until the
agent's panel is built, so it is dimmed in the other two. Escape dismisses
Sound or Songs before reaching the looper. Panel frames stay fixed, with
overflow scrolling inside their content areas and no visible scrollbars.
Tutor's header and input stay in place while messages scroll independently
of Practice. Sound tabs and Compose's progression stay in place too.

- Notes: 24 distinct melody pitches, G#3 through G5 at octave zero. Quote,
  left/right brackets and backslash complete the range. The 24 chord keys
  retain the left-hand layout. F12 changes the first oscillator's wave.
- Bare arrows transpose every mapped note and chord for future presses:
  up +1, down -1, right +2, left -2 octaves, with whole-layout limits -4 to +4.
  Repeats are ignored for octave changes. Shift persists after the arrow is
  released. Held notes and existing recordings retain their original pitch.
  Shifted chord roots are stored as optional `root_note` in song files;
  older files remain readable. Left Shift is still vibrato. Glide uses left
  Option on Mac and right Alt on Windows.
- Sound editing: click a value, then use left Command + arrows (left Alt on
  Windows). Left/right edit by one step; up/down by ten, including repeats.
  Bare arrows always transpose, even with a sound value picked. Pointer
  controls remain available. Typing fields retain their cursor arrow keys.
- Compose preserves the key-fit outlines and saved-song next-chord squares.
  Numbered keys show live next chords after every chord played, or after an
  explicit history selection. Dots show compatible chords sharing tones;
  the Next line says why the chord numbered 1 follows. Playing another
  chord returns to live following. Holding chords still fills their melody notes.
- Every melody press refreshes three nearby in-key targets, favoring short
  steps and nearby reference-chord tones. Suggestions are possibilities,
  never blocked notes. Key fit and held-chord highlighting remain visible.
- Tried chords keep their original press lengths in session history. Click
  a try to guide from it (again to follow playing), or its + to add it to
  the progression. Click a progression block to hear it, then move it
  left/right, remove it, or let go of it with Done. Return
  still appends the last played chord; Backspace removes the last song chord.
  History and lessons reset on app restart; only chosen song content saves.

[0040](adr/0040-play-tutor-on-pi.md) brings a pi-backed Tutor into Play. Open
Tutor in the mode row. The agent has `jello_context` and `jello_exercise` tools:
context includes the current map, song guidance, tempo and last 256 performance
presses with measured timestamps and held lengths. An exercise has 1 to 16
validated playable keys with their actual notes. Jello highlights the current
step, counts ordered exact pitch matches and other presses, and sends these
observations when the user asks for feedback. A changed octave is detected.
The tutor uses model-authored explanations and tasks; pitch measurement is
local and deterministic. It does not listen to audio or edit songs yet.
Tutor replies and exercise descriptions render Markdown paragraphs, emphasis,
lists, code and tables through Marked and DOMPurify. Only text-formatting HTML
and safe link attributes survive sanitization; model HTML cannot add controls,
images, styles or scripts. New replies scroll the message area to the end.

Development: `nvm use`, `npm ci`, `npx pi`, then `/login` to connect a model.
Tutor uses the pi model configured there, with optional model and executable
fields under Model connection. No credential is entered into the webview.
Packaged apps currently require Node 22.19+ and globally installed
`@earendil-works/pi-coding-agent@1.4.0`, or an explicit pi executable/CLI JS
path. `JELLO_NODE` can select Node when the app's PATH differs from a terminal.
Requests run away from the audio mutex, accept cancellation, and time out
at two minutes. Missing login or runtime produces an explicit error.
Codex OAuth and a real GPT-6.1 Sol lesson with observation and exercise tool
calls have been verified locally. Future work: bundle the runtime and provider
sign-in, extend the harness to song editing/render/listen tools, and check
teaching quality over complete practice sessions.

Checks: `npm run check` (agent and UI tests, the UI build, `cargo test`).
Native macOS checks use `tools/build/jello-drive`; its `combo cmd up` command
also tests modifier shortcuts. Windows native shortcut behavior still needs
a Windows run; `npm run check` there tests the shared mapping and tutor tools.

## Vision

The dream: release a track that sounds incredible, and when someone asks
which DAW and synths made it, answer "I made the software. The synths, the
studio, the whole thing. It's called Jello."

Jello is a desktop synthesizer and music studio with four long-term goals:

1. **Make real music.** Production-grade songs, ready to release, at the
   level of the user's references: YOASOBI, Ado, Pink Floyd, Massive Attack,
   Radiohead.
2. **Sound like no one else.** Jello grows around the user's artistic
   instincts: instruments and workflows that exist nowhere else, used to
   develop a sound that is distinctly theirs.
3. **Learn to play.** A follow-along mode that trains both hands to play in
   sync. Sync is the goal; speed is secondary.
4. **Make music with AI.** An AI can drive Jello from outside (MCP server) or
   from inside (an in-app harness), and write songs as code.

## Roadmap

### v1: the instrument and studio

1. **Skeleton.** Tauri app, Rust calls C++, C++ plays a test tone through the
   speakers and renders it to a WAV file. Builds on macOS and Windows.
2. **Laptop synth.** Play notes and chords with the current computer keyboard
   layout, with all 24 major and minor chords on keys of their own
   ([ADR 0020](adr/0020-every-chord-on-its-own-key.md)). On-screen
   piano. Custom and guided mapping setup remain optional.
3. **MIDI keyboard input.** Dropped: Jello is played on computer keyboards
   only ([ADR 0027](adr/0027-computer-keyboards-only.md)).
4. **Sound.** A deep synth and a sampler (for piano and drums), all our own
   code, with no guitar
   ([ADR 0019](adr/0019-instruments-built-from-scratch-no-guitar.md)).
   Started with a low-pass filter on every voice, with its own envelope
   ([ADR 0028](adr/0028-a-low-pass-filter.md)), then unison: up to 7
   detuned copies of each note's wave, which makes the saw a supersaw
   ([ADR 0029](adr/0029-unison.md)). Both belong to each song, in its own
   sound profile ([ADR 0030](adr/0030-a-sound-profile-per-song.md)), along
   with its loudness envelope, key tracking and tuning, and the song keeps
   its own tempo. Then 8 LFOs and a routing list of 64 connections that
   can move every sound setting
   ([ADR 0031](adr/0031-lfos-and-a-routing-list.md)), with left Shift as
   the vibrato key ([ADR 0032](adr/0032-the-vibrato-key.md)); see
   [Engine](#engine). The sound panel in Compose sets the profile
   ([ADR 0033](adr/0033-the-sound-panel.md)); it replaced the dev panel,
   and every other placeholder screen goes the same way. Then 3
   oscillators per note, each a sine, triangle, square, saw or noise with
   its own level and tuning
   ([ADR 0035](adr/0035-oscillators-with-kinds.md)). Then four filter
   types, a width for the square (a pulse) and glide on a held left
   Option ([ADR 0036](adr/0036-glide.md)). Then presets: a song's whole
   sound saved by name, and a starting sound for new songs
   ([ADR 0037](adr/0037-presets.md)). Then the sampler: a sample kind
   that plays recorded instruments, and a drum kit on the letters in drum
   mode ([ADR 0044](adr/0044-the-sampler.md), [Sampler](#sampler)).
5. **Arrange.** Tracks, sequencer, piano roll, recording from the keyboard,
   tempo and key changes, the text song format. Guided composing came
   early: the Compose tab already builds a progression with guidance
   ([ADR 0017](adr/0017-guided-compose.md)), which ranks the best next
   chords ([ADR 0034](adr/0034-best-next-chords.md)), and lights the
   song's chords on the same keyboard as it plays back. See
   [chord guidance](#chord-guidance). Song files came early too: every
   song saves itself as text as it changes
   ([ADR 0038](adr/0038-song-files.md)); see [song files](#song-files).
   Tracks and sections are designed
   ([ADR 0045](adr/0045-tracks-and-sections.md),
   [Tracks and sections](#tracks-and-sections)).
6. **Mix.** Mixer, effects, sidechain, automation, master limiter, WAV export.

**Finish line:** a full YOASOBI-style instrumental made entirely in Jello and
exported as a WAV file.

The system check (see [Performance](#performance-and-system-check)) grows
together with the engine.

#### Step 2 slices

Step 2 is built in slices. Each one is explained and approved before it is
written, then tested and explained again. The engine tests render notes
without speakers and check pitch, envelope timing, exact silence after
release, no jumps when a voice is stolen, and never going above 1.0.

1. **Design written down.** [ADR 0009](adr/0009-how-notes-become-sound.md).
   Done.
2. **One note.** The mailbox, the envelope and one voice playing triangle,
   with the velocity curve and the voice level. The C API gains note on,
   note off and all notes off; Rust gains `play_note`, `release_note` and
   `release_all_notes`. The test tone goes away: Render WAV saves a held
   middle C to `Music/Jello/test-note.wav`, and the dev panel gets a button
   that plays middle C while it is held. Done. (Render WAV now renders the
   song; see [tracks and sections](#tracks-and-sections).)
3. **64 voices** (32 until [ADR 0048](adr/0048-the-grand-piano.md)). Finding a free voice, stealing, reusing a ringing note's
   voice, and the soft clip. The C API and the dev panel stay the same, so
   only the tests play chords until slice 5. Done.
4. **Four waves.** Sine, square and saw join triangle, with PolyBLEP, the
   wave trims and the wave switch. The triangle's corners are rounded off
   too, and a voice taken over on a new wave glides across instead of
   clicking. The C API gains set wave and Rust gains `switch_wave`; the dev
   panel stays the same until slice 5. Done.
5. **Play from the laptop.** The webview forwards keys, the Rust key map
   plays the default preset (the accordion grid) and the backtick key (`` ` ``) switches waves.
   Rust gains `press_key`, `release_key`, `current_wave` and `key_layout`,
   and `release_all_notes` also forgets which keys are held. The dev panel
   is replaced by the Stage start page ([ADR 0010](adr/0010-stage-look-for-the-start-page.md)),
   which draws the laptop keyboard with each key's note and lights held
   keys. Then tune by ear: the voice level and release stay as they were,
   square and saw go 2 dB quieter, and held notes stay at full volume
   instead of dipping. Done.

After the slices: the frontend framework is Svelte 5
([ADR 0011](adr/0011-svelte-5-for-the-ui.md)), and the Stage page has moved
to it. The default layout now plays chords with the left hand and the
melody with the right ([ADR 0012](adr/0012-chords-left-melody-right.md)). Keep
that layout for now instead of spending more time redesigning it. Later,
chord guidance highlights what to try or play next on these familiar typing
keys ([ADR 0013](adr/0013-highlight-next-chords-on-the-existing-layout.md)).
The on-screen piano is still planned; custom mapping is optional.

Then, ahead of step 5: Space and right Shift give the chord keys minor and
sharp chords ([ADR 0015](adr/0015-minor-on-space-sharp-on-right-shift.md)),
the top bar gets Play, Compose and Produce tabs
([ADR 0016](adr/0016-play-compose-and-produce-tabs.md)), and Compose gets
guided mode ([ADR 0017](adr/0017-guided-compose.md)). Compose and Produce
are dev panels until they are designed, and the guidance outlines on the
chord keys are a stand-in too.

Asked for after playing it (2026-10-20), each to be designed and approved
in turn:
1. Every chord on its own key, instead of holding Space or right Shift
   ([ADR 0020](adr/0020-every-chord-on-its-own-key.md)). Done.
2. Guidance that changes after each chord is added, to what fits best next.
   Done: rules in [ADR 0034](adr/0034-best-next-chords.md), look in
   [chord guidance](#chord-guidance).
3. Guidance on the melody keys too. Done
   ([ADR 0023](adr/0023-guidance-on-the-melody-keys.md)); see
   [chord guidance](#chord-guidance).
4. Shift as a looper: the first press records, the next loops it. Designed
   in [ADR 0021](adr/0021-a-looper-on-a-beat.md): loops follow a beat, and
   recorded notes snap to it. See [Looper](#looper). All four slices are
   done, with layers ([ADR 0026](adr/0026-layers.md)) last. Its look
   ([ADR 0024](adr/0024-the-looper-s-look.md)) is built, with the lane
   redesigned in [ADR 0025](adr/0025-the-looper-s-lane-as-wide-as-the-keyboard.md):
   as wide as the keyboard, with the snap switch and a box per layer.

### v1.5: vocals

Audio tracks, importing and recording vocals, a vocal effects chain, live
pitch correction and hum-to-notes. See [Vocals](#vocals-v15).

### v2: learning

Follow-along mode, levels, AI-generated exercises, note-by-note vocal editing.
See [Learning mode](#learning-mode-v2).

### v3: AI composer

MCP server, in-app AI harness on a fork of pi
([ADR 0018](adr/0018-ai-harness-on-a-fork-of-pi.md)), AI voice conversion.
See [AI](#ai-v3).

### After v1, in any order

- **Artist sound studies.** Pick one reference artist, build the modules that
  sound needs, make a track in that style.
- **No guitars for now.** Guitarless music is the trademark
  ([ADR 0019](adr/0019-instruments-built-from-scratch-no-guitar.md)).
- **Third-party plugins (AU/VST3).** Maybe, but never as the way Jello gets
  its sound (ADR 0019). A big feature on its own.

## Architecture

```text
   UI (webview)        scripts / AI (later)
          \                  /
           v                v
   COMMANDS (Rust): every action has a name
           |
   PROJECT (Rust): the song as text, compiled to timed events
           |  C API
   ENGINE (C++): sequencer, instruments, effects, mixer, speakers or WAV
```

| Layer | Does | Never does |
|---|---|---|
| Webview (TypeScript) | Draws, forwards laptop keys | Music logic, timing |
| Rust core | Commands, input router, song files, follow-along clock and scoring, system check, file I/O | Per-sample audio work |
| C++ engine | Sequencer (sample-accurate), instruments, effects, mixer, audio out, offline render | Parsing files, scoring |

### Rules

1. The live path (key or MIDI to sound) never waits on the webview.
   MIDI enters in Rust and goes straight to C++.
2. The audio callback never locks, allocates memory, logs or waits. Events
   reach it through a lock-free queue.
3. Every input (laptop keys, MIDI, AI) becomes the same note event, so nothing
   downstream knows where a note came from.
4. Every action is a named command, defined once, used by the UI, the MCP
   server and the in-app AI.
5. Songs are readable text files that compile into music.
6. Offline rendering is deterministic: the same song file always gives the
   same audio.
7. The Rust to C++ boundary is a small, plain C API.

## Engine

How the C++ engine is built today. It grows with each step. Step 2 (notes,
voices, waves) is designed in [ADR 0009](adr/0009-how-notes-become-sound.md)
and being built.

- **C API:** `engine/include/jello_engine.h` is the only thing Rust sees:
  create, destroy, start and stop audio, note on, note off, all notes off,
  set oscillator (with its width), start click, stop click, set tempo, press looper, clear
  loop, set snap, looper status (with its place), next loop change, plan
  loop, play song, stop song, song position, set filter (with its type),
  set filter envelope, set unison, set loudness envelope, set key tracking,
  set tuning, set LFO, set connection, set vibrato key times, set vibrato
  key, set glide key, set glide time, sample rate, render.
- **Files:**
  - `engine.cpp`: the C API and all device code.
  - `mailbox.h`: carries messages from one thread to another without
    locks. One carries note, oscillator, click, tempo, looper, snap, song,
    sound, LFO, connection, vibrato key and glide key messages to the
    audio thread;
    another
    carries the loop's changes back to Rust.
    Sending says whether the message got in, and the sender can ask how
    much room is left.
  - `conductor.*`: runs everything the audio thread does, like an
    orchestra's conductor who keeps the beat and cues the players. It goes
    through each chunk of sound sample by sample. On the chunk's first
    sample the looper acts first (a beat, a loop note), and then every
    waiting message, passing notes on to the synth and the looper. So a
    note played on the very sample recording starts is recorded. Then the
    song player moves on to its next chord if one is due. When the looper
    or the song player starts or ends a note mid-chunk, the synth first
    renders the stretch up to that sample. The mixer (`mixer.*`) renders
    the tracks and buses; last, the conductor adds the click on top and
    puts the sum through the master limiter (`limiter.*`), the last step
    before the speakers.
  - `synth.*`: the instrument. It adds up its voices, picks the voice for
    each new note, and remembers the oscillators, filter envelope and
    unison new notes play. It holds the routing list and works it out every 32
    samples (see LFOs and the routing list below), and each player's
    melody for the glide key (see [Glide](#glide)). It adds into the
    chunk instead of overwriting it, so the conductor can render it in
    pieces.
  - `looper.*`: records live notes and plays the loop back on the beat
    (see [Looper](#looper)).
  - `snap.*`: works out where each time around plays a loop's notes, as
    played or moved to the nearest half beat (see
    [Looper](#looper)). The looper and the C API both use it.
  - `song_player.*`: plays Compose's song
    ([ADR 0022](adr/0022-compose-as-a-tape.md)): a queue of up to 512
    chords of up to 4 notes, each played for its own length in samples,
    back to back, ignoring the beat. A chord lets go of its notes before the
    next one starts, so a note the two share plays again. Rust sends a
    stop, every chord and a play together, or nothing if the mailbox lacks
    room for all of them, so a song never plays in part. It tells Rust how
    far into the song it is; a play still on its way counts as its very
    start, and a stop on its way as stopped.
  - `clock.*`: keeps the beat for the [looper](#looper). It counts every
    sample the engine makes, and knows which sample each beat starts on.
  - `click.*`: the click, a short tick on every beat while it is on, or
    while the looper counts in or records.
  - `voice.*`: plays one note on its 3 oscillators, by up to 7 copies of
    them, in stereo (see Oscillators and Unison below). The trims, the
    oscillators' levels, the velocity curve and the voice level set how loud
    it is. It knows who started its note: the player (live), the looper or
    the song player, and for the looper, which layer. A loop note also plays
    at its layer's volume (see [Looper](#looper)). Everything a note starts
    with and keeps until it ends comes in one `NoteSound`: its oscillators,
    loudness envelope, filter envelope, key tracking, copies and tuning. The
    synth keeps one for new notes, and each setter changes its part.
  - `oscillator.*`: the oscillators' kinds, settings and ranges, and where
    a new song's start.
  - `wave.*`: the four wave shapes, with their jumps and corners rounded
    off, the square's width, and the trims that make them equally loud.
  - `noise.*`: white noise, a new random height every sample, and its trim.
  - `unison.h`: unison's controls and their ranges.
  - `stereo.h`: one moment of sound for both speakers.
  - `filter.*`: each voice's filter, one per speaker, its four types, its
    filter envelope, and the glides that keep a moved control from
    clicking (see Filter below).
  - `envelope.*`: a note's loudness over time: a rise (attack), a dip to
    the held level (decay, sustain) and a fade out after letting go
    (release). Each song sets its own stages (see Sound profile below). The
    filter envelope is one too, with stages of its own.
  - `lfo.*`: the LFOs' settings and shapes, and the random heights.
  - `routing.*`: the routing list, and everything notes share: the shared
    LFOs, each player's vibrato key and key presses.
  - `miniaudio.cpp` and `miniaudio_settings.h`: the audio library
    ([ADR 0008](adr/0008-miniaudio-for-audio-devices.md)).
- **Build:** `src-tauri/build.rs` compiles the engine as C++17 with the `cc`
  crate, so one Rust build builds everything.
- **Sound format:** the engine always runs at 48,000 samples per second,
  stereo, 32-bit float. miniaudio converts if the speakers run at another
  rate.
- **Threads:** the OS calls the engine on its audio thread every few
  milliseconds. Other threads reach it only through the mailbox, a lock-free
  queue with 1024 slots that it empties at the start of each chunk. When the
  mailbox is full, new messages are dropped and counted. Big bursts, like
  opening a song, call `make_room` between batches and report any loss. Only
  one thread may send at a time (Rust keeps the engine behind a lock), and the
  audio thread never locks or waits.
- **Voices:** 32, made once when the engine is created. A new note takes the
  voice still ringing that same note from the same source (live, loop or
  song), or else a free voice. When all 32 are
  busy, it takes over the quietest voice fading out, or else the note held
  the longest. Every key press gets the next number from a counter, which is
  how the engine knows which note is oldest. A voice stops on the sample it
  falls silent, so the point in its wave where its next note starts never
  depends on how the sound was split into chunks.
- **Oscillators** ([ADR 0035](adr/0035-oscillators-with-kinds.md)): every
  note is played by 3 oscillators, added up before the filter. Each has a
  kind, a level from 0 to 100%, a width that only the square hears (see
  [Pulse width](#pulse-width)), and a tuning from the note: up to 3
  octaves, 12 half steps and 100 cents either way, added up in cents.
  - The kinds are sine, triangle, square, saw and noise, in that order, so
    the routing list steps through them round and round. Later kinds, like
    wavetables, come after noise.
  - A copy's oscillators all start their cycles together when the engine
    starts, so like waves at the same pitch add up instead of cancelling:
    two halves of a triangle are exactly one whole.
  - An oscillator at 0% is skipped, and its level glides in straight lines
    like the other live settings. A new engine plays oscillator 1 as a
    triangle at 100% and the other two as silent triangles, all on the
    note, so it sounds exactly as one wave did, sample for sample.
  - A change only reaches notes started after it: each voice keeps the
    oscillators its note started with. A voice taken over on new kinds
    glides across with the gap, like any other takeover.
  - The C API ignores an index or value out of range; Rust brings its own
    within them.
- **Noise:** a new random height every sample, spread evenly from -1 to 1,
  so every pitch at once: a hiss. It has no pitch, so an oscillator's
  tuning does nothing to it. Its heights come from SplitMix64 (the same
  mixing step as the LFOs' random heights), started from the note's press
  number, the copy and the oscillator. So every render sounds the same, and
  no two copies or oscillators hiss alike: 7 copies, turned down by √7,
  stay as loud as one, and spread makes the hiss wide. Its RMS is the
  triangle's already, so its trim is 1, a starting value to tune by ear.
- **Waves:** sine, triangle, square and saw. All four go from -1 to 1 and
  start each cycle rising from zero, so they line up.
  - The square and saw jump, and the triangle has corners. Played as they
    are, their harmonics too high for the sample rate would fold back down
    as stray, off-key tones (aliasing), worst on high notes. So the samples
    on each side of a jump are bent (PolyBLEP), and so are those on each
    side of a corner (PolyBLAMP). At A7, every stray tone below 5,000 Hz is
    at least 1,800 times quieter than the note.
  - Trims make every wave as loud as the triangle, measured by RMS (the
    square root of the average squared height): sine 0.8165, triangle 1,
    square 0.5774, saw 1. Starting values, to be tuned by ear.
- **Unison** ([ADR 0029](adr/0029-unison.md)): every note is played by 1 to
  7 copies of its oscillators at once, each tuned a little apart and placed
  between the speakers. They drift in and out of step, which makes the
  sound thick and shimmering. A saw in unison is the supersaw.
  - The copies sit evenly from -1 to 1: copy i of n at 2i / (n - 1) - 1,
    and a lone copy at 0, right on the note and in the middle.
  - Detune, from 0 to 50 cents (hundredths of a half step), tunes each
    copy its place times the detune away from the note: the lowest copy
    the detune below, the highest as far above.
  - Spread, from 0 to 100%, pans each copy its place times the spread
    toward a speaker: the lowest left, the highest right. Its left side
    gets √(1 - pan) and its right √(1 + pan), so the two squared always
    add up to 2: a copy is as loud wherever it sits, and in the middle
    each side gets exactly 1, as a voice did before unison.
  - Their sum is turned down by 1 / √copies. Copies that drift apart add
    up like unrelated sounds, so a note stays about as loud: 7 copies at
    20 or 50 cents are within 1% of one. At 0 detune they never drift,
    and partly cancel where they started: 7 copies are then about 6 dB
    quieter than one.
  - 7 copies can peak at about 2.6 times one copy's height (√7), so loud
    chords in unison reach the limiter sooner.
  - When the engine starts, each voice's copies start a step of 0.618 of
    a cycle (the golden ratio's share) apart, wrapped back into one cycle,
    so they never start lined up as one loud wave. Copy 0 starts at 0, so
    a lone copy starts where a voice always did. Each copy then runs on
    from wherever it is, so every note starts a little differently.
  - Each voice is stereo now. Each side goes through a filter of its own,
    moved together, and the gap that keeps a takeover from clicking is
    worked out for each side.
  - A change reaches the notes started after it, like the oscillators: a
    held note keeps its copies. A note that takes over a sounding voice
    gets the new copies and glides across with the gap.
  - A new engine starts at 1 copy, which is off, with detune 20 and spread
    100% waiting: notes sound exactly as before, sample for sample. Values
    outside their ranges are ignored by the C API and brought within them
    by Rust.
- **Filter** ([ADR 0028](adr/0028-a-low-pass-filter.md)): every voice puts
  its wave through a filter of its own, before the loudness envelope, so a
  quiet note is filtered just like a loud one: a low-pass, high-pass,
  band-pass or notch, the song's own (see [Filter types](#filter-types)).
  It is a
  state variable filter, 12 dB per octave, built the zero-delay-feedback
  way from Andrew Simper's published math (Cytomic), so it stays steady
  even when its cutoff moves on every sample.
  - The cutoff control sets middle C's cutoff, from 20 Hz to 20,000 Hz.
    Every other note's follows it by the song's key tracking, from 0 to
    100%: at 100%, where a new song starts, an octave higher for each
    octave up, so every note is equally bright; at 0%, every note has
    middle C's cutoff, so higher notes sound darker. A note keeps the key
    tracking it started with. Cutoffs move in octaves, not Hz, and never
    go past 21,600 Hz (0.45 of the sample rate), where the math stops
    behaving.
  - At its type's open end, 20,000 Hz for a low-pass and 20 Hz for a
    high-pass, the filter is open: the wave skips it and comes out
    exactly as it went in. A band-pass or notch is never open. The filter still runs underneath, so closing it
    mid-note starts it from where the wave is. Closing and opening fade
    between the two over 20 ms.
  - Resonance goes from 0 to 100%, squared on the way, so Q goes from
    0.7071 (no bump) to 10 (a strong peak). Squaring keeps the first half
    gentle.
  - Cutoff and resonance are live: every voice, even one sounding, glides
    to a moved value in a straight line over 20 ms, so a jump never
    clicks.
  - The filter envelope opens the cutoff by its amount, from 0 to 8
    octaves, at its peak, then falls to its sustain, a share of the
    amount, and closes over its release after letting go. Each stage takes
    0 to 10,000 ms. A note keeps the envelope it started with.
  - A note on a silent voice starts right at its own cutoff, with nothing
    left over from the voice's last note. A note that takes over a
    sounding voice keeps its filter's memory and glides from the old
    note's cutoff to its own, so it never clicks.
  - A new engine starts as an open low-pass, with resonance 0 and an
    envelope amount of 0 (attack 5 ms, decay 300 ms, sustain 0, release 300 ms), so it sounds
    exactly as before the filter. Values outside their ranges are ignored
    by the C API and brought within them by Rust.
- **LFOs and the routing list**
  ([ADR 0031](adr/0031-lfos-and-a-routing-list.md)): every song has 8 LFOs
  (low frequency oscillators: slow waves) and a routing list of 64
  connections, which say what moves what.
  - Shapes, each from -1 to 1 (-100% to 100% on the screen): sine,
    triangle, square, saw up, saw down, random steps (a new random height
    each cycle, held), smooth random (gliding from one to the next in half
    a cosine) and steps (up to 32 heights you set, one after another).
  - Per note, every note starts its own copy as it starts, at the LFO's
    start point plus a random share of its spread. Shared, one runs for
    every note: in Hz from the engine's start; in beats from beat 1 when
    the click or the looper starts the beat, gliding there over 20 ms,
    and lined up again on every beat after. "Once" runs a per-note LFO one
    cycle, then holds it where it ended, like an extra envelope.
  - Speed in Hz (0.01 to 100), in beats a cycle (1/16 to 128, at the song's
    tempo, the beat running or not), or in key presses a cycle (1 to 32):
    each press moves on a step, and notes starting on the same sample are
    one press, so a chord is one. Each player counts its own presses: live
    play, the song (from 0 each time it plays) and each loop layer. Shared
    in presses, every note of that player slides to the press's step over
    the smoothing's share of a beat.
  - Delay and fade-in, 0 to 10,000 ms (0 to 128 beats in beats): the LFO
    waits, then grows to its full size in a straight line. Smoothing, 0 to
    100%, is the share of the time between jumps spent sliding instead; it
    only touches the square, both saws, random steps and steps.
  - Random heights come from SplitMix64 on the note's press number, the
    LFO's number and the cycle, so each note and each LFO moves its own way,
    and the same notes always give the same samples.
  - A connection has a source, a target, a signed amount in the target's own
    unit, both ways (from minus the amount to the amount) or one way (from 0
    to the amount), snap (pitches only, the note's and each oscillator's:
    whole half steps, sliding between them) and an optional second source it
    is scaled by, read one way. Sources: the 8 LFOs, the vibrato key, the
    note's height (-1 five octaves below middle C, 1 five above), a random
    number per note, and where the loudness and filter envelopes are. The
    envelopes are read as each 32 samples start, so their moves come 32
    samples late.
  - Targets, live while a note sounds: pitch (cents, up to 4,800 either
    way), loudness (only down; -100% is silence), pan, cutoff (octaves, up
    to 10), resonance, key tracking, detune (cents, up to 50), spread, both
    sustains, the filter envelope's amount (octaves, up to 8), the
    filter's type (whole steps round low-pass, high-pass, band-pass and
    notch, up to 3), each LFO's speed (octaves, up to 14), each
    oscillator's level, each oscillator's pitch (cents, up to 4,800 either
    way) and each oscillator's width (percent, up to 90). Read once as each
    note starts: each oscillator's kind (steps round sine, triangle,
    square, saw and noise, up to 4), the copies (up to 6), the six
    envelope times and the glide time (octaves of time, up to 14). Moves on one
    target add up, and the sum is kept within the setting's range. A
    connection moving the cutoff brings an open filter in.
  - Every 32 samples, counted from the engine's first, each sounding voice
    works out its moves and heads to them in straight lines, so a render
    is the same in any chunk size. A note starts right where its moves put
    it. A shared LFO's speed is moved only by shared LFOs, with no fade-in,
    since every note shares it.
  - A changed LFO or connection reaches notes already sounding from the
    next 32 samples on. A shared LFO glides from where it was over 20 ms,
    so it never clicks; one that only now becomes shared starts where the
    change puts it.
  - A new engine's LFOs (each a per-note sine at 5.5 Hz, spread 100%,
    smoothed 10%) and connections (none) move nothing. Values outside
    their ranges are ignored by the C API and brought within them by Rust,
    in `modulation.rs`, which also names every shape, speed, source and
    target for the screen and song files.
  - The sound panel's LFOs and Connections pages set them through
    `set_lfo` and `set_connection`, and its Notes page sets the vibrato
    key's times through `set_vibrato_key_times`.
- **Vibrato key** ([ADR 0032](adr/0032-the-vibrato-key.md)): left Shift.
  Held, it rises from 0 to 1 in a straight line over its rise time; let
  go, it falls back over its fall time, each 0 to 10,000 ms, the song's
  own (0 jumps). Each player has its own: live play, the song (always up
  until step 5) and each loop layer, so it only moves that player's notes.
  The looper records its presses as notes on pitch 128, one past the
  highest, and plays them back on the layer's own key. The glide key is
  built the same way, on pitch 129 (see [Glide](#glide)). Letting go of every
  note, as when the window loses focus, or removing a layer lets go of its
  key too.
- **Sound profile** ([ADR 0030](adr/0030-a-sound-profile-per-song.md)):
  how a song's notes sound belongs to the song, so no setting is tuned to
  one value for every song. Its sound profile
  (`src-tauri/src/sound_profile.rs`) holds the oscillators, the loudness
  envelope, the filter and filter envelope, key tracking, unison, tuning,
  the LFOs, the routing list, the vibrato key's times and the glide time,
  and the song in
  Compose
  (`compose.rs`) holds the profile.
  - Every change, from the sound panel or the backslash key, goes to the
    profile, which sends it on to the engine and keeps it as the engine
    sent it, with values outside their ranges brought within them. Rust's
    engine wrapper keeps no sound of its own, and the screen reads the
    sound from the profile.
  - As the app starts, the song sends its tempo and its whole profile,
    before the first note: 84 messages, which arrive in order.
  - A new song starts where a new engine does: one triangle oscillator at
    full level with the other two silent, every width at 50%, a 5 ms attack
    held at the full peak with a 300 ms release, an open low-pass, no
    filter envelope, full key tracking, 1 copy, a 100 ms glide, A4 at
    440 Hz and 120 beats per minute. It also has vibrato ready: its first connection moves the
    pitch 25 cents either way with LFO 1, scaled by the vibrato key, which
    rises and falls over 250 ms. With the key up, it sounds exactly like a
    new engine. It is only a starting point.
  - The loudness envelope's attack, decay and release each take 1 to
    10,000 ms; at 0 ms a stage would jump the loudness in one sample, which
    clicks. Its sustain goes from 0 to 100% of the peak. Tuning sets A4's
    pitch from 415 to 466 Hz, about a half step either way (further is a
    key change), and every other note keeps its distance from A4. Both, and
    key tracking, reach the notes started after a change, like the
    oscillators: a held note keeps its own.
  - The song keeps its tempo too, though it is not sound: `-` and `=` change
    the song's tempo, which goes on to the engine, and the song keeps the
    tempo the engine plays, so while the looper is busy it stays put.
  - Some values stay the same for every song, since they are about how the
    engine works, not how a song sounds: the 5 ms takeover gap, the 10 ms
    volume ease, the 20 ms filter glide, the wave and noise trims, where the
    copies start, the 64 voices, 48 kHz, the filter's limits and the click.
    The voice level became each track's volume in step 5, and the soft
    clip the master limiter in step 6 ([Mix](#mix-in-the-engine)).
  - Play plays the open song's profile. Song files keep it
    ([song files](#song-files)); copying a profile from another song and a
    profile per track come in step 5.
- **The sound panel** ([ADR 0033](adr/0033-the-sound-panel.md)): in
  Compose, the Sound button opens it over the tape, with pages for the
  oscillators, the notes, the filter, the LFOs and the connections. Every
  change goes to the song's sound profile and its readouts show Rust's
  answer. The song saves it ([song files](#song-files)); a new song
  starts at 1 copy, A4 at 440 Hz, with the filter open, unless a starting
  sound is marked. See [Sound panel](#sound-panel).
- **No clicks:** a new song's notes fade in over 5 ms and out over 300 ms,
  and no stage is shorter than 1 ms. A note that
  takes over a busy voice picks up from wherever that voice's wave and
  loudness were, so the sound never jumps. If the new note plays another
  wave, that wave starts at a different height. The gap between them is
  added back and shrinks to nothing over 5 ms, so the sound glides across.
  A silent voice has nothing to glide from, so it gets no gap.
- **The beat:** at the song's tempo, from 40 to 240 beats per minute; a new
  song starts at 120. A beat lasts
  a minute divided by the tempo, so 24,000 samples at 120. Each beat's start
  is worked out from the sample its tempo started on, rounded down to a
  whole sample, instead of adding up beat lengths, so the beat never drifts.
  A new tempo starts with the next beat, so the beat playing keeps its
  length. Every bar has 4 beats.
- **The click:** while it is on, a tick starts on the exact sample of each
  beat, wherever that falls in a chunk. A tick is a sine wave that starts
  from zero at 0.25 and halves in loudness every 4 ms, then stops after
  40 ms. Beat 1 of each bar ticks at A6 (1,760 Hz) and the others at A5
  (880 Hz). It is not one of the 64 voices, so it never takes a note's
  voice. Starting the click begins a new bar, starting it while it is on
  does nothing, and stopping it lets a sounding tick ring out. Kept by ear
  as they first were (2026-10-20).
- **Limiter:** after the tracks, buses and click are added up, the master
  limiter holds them under its ceiling, -1 dB to start, so the sound never
  clips; quieter sound passes unchanged. It replaced the soft clip in step
  6 ([Mix](#mix-in-the-engine)).
- **Offline render:** Rust makes a second engine with no speakers and calls
  render, the same code the speakers hear, except that its limiter looks
  1 ms ahead (`Engine::for_render`, then `trim_lookahead` once it starts).
  Rust writes 32-bit float WAV files (`hound` crate) to `Music/Jello/`.
- **Rust side:** `src-tauri/src/engine.rs` is the safe wrapper,
  `commands.rs` holds the commands, `key_map.rs` turns laptop keys into
  notes, `sound_profile.rs` holds a song's sound, `modulation.rs` the LFOs
  and connections, `wav.rs` writes files.
- **Tests:** `cargo test` in `src-tauri/` renders notes silently and checks
  pitch, the envelope's timing and levels, the velocity curve, that a chord
  is its notes added up, exact silence after letting go, which voice a new
  note takes and that taking it never clicks, the limiter holding its
  ceiling and never going above 1.0, that values MIDI never sends are ignored, the
  mailbox size, and that the same notes always give the same samples. For
  the waves, they check each one's harmonics, that on an A7 stray tones
  below 5,000 Hz stay at least 1,000 times quieter than the note, that all
  four line up and are equally loud, that a switch only changes new notes,
  and that a voice taken over on a new wave glides across without a click.
  For the oscillators, they check that a new engine plays one triangle,
  that each oscillator plays its own distance from the note, that they add
  up at their levels, that a silent one changes not a single sample, that
  noise has no pitch, is as loud as the triangle and never hisses alike
  twice yet sounds the same on every render, that three oscillators glide
  across to three others without a click, that snap rounds an
  oscillator's pitch, and odd values, Rust's edges and all.
  For the click, they check that ticks start on exactly the right samples
  however the sound is asked for, that beat 1 ticks higher, how a tick
  fades and stops, that after 1,000 beats at 115 the beat is still on the
  exact sample, that a new tempo starts on the next beat, the slowest and
  fastest tempos, starting and stopping, that the click takes no voice, and
  that notes and click together stay below 1.0.
  For the looper, most tests play the same music twice: once through the
  looper, and once by hand, with each loop note played live on the exact
  sample the loop should play it. The two must match sample for sample.
  They cover the count-in, closing early, late and right on a bar line, the
  1-bar minimum, notes held across the close, quick and repeated notes, a
  note on the sample recording starts, 60 times around at 115 BPM with no
  drift, 7 ms chunks, Esc, the tempo lock, a full loop of 4,096 notes, loop
  and live notes never cutting each other off, and losing focus.
  The song player tests do the same: a song must match its chords played
  by hand on the exact samples, in one chunk and in odd-sized ones. They
  cover a 2,000 ms chord letting go on sample 96,000, shared notes playing
  again, 0 ms chords, stopping, playing again, live and song notes never
  cutting each other off, the looper never recording the song, Esc leaving
  it playing, where the song is, 512 chords and no more, a song refused
  whole when the mailbox lacks room (and the playhead staying on the song
  playing), and odd chords refused.
  For the filter, they check that an open filter leaves every sample as it
  was, that each harmonic of a saw comes through as much as the analog
  filter's math says (within 1%), 12 dB quieter an octave up, that key
  tracking makes A3, A4 and A5 equally bright, that A7's cutoff at 7040 Hz
  lands right on its pitch, the boost at the cutoff for
  each resonance, the 20 ms glide on notes already sounding, a full sweep
  with no click, full resonance staying steady and below 1.0 with all 32
  voices, the extremes staying finite and ending in exact silence, a note
  on a silent voice starting right at its cutoff, a takeover with no click,
  the same samples in any chunk size, the filter envelope's attack, decay,
  sustain and release, that a held note keeps its envelope, and odd values.
  For unison, they check that 1 copy ignores detune and spread, that 2
  copies fully apart play the detune below on the left and above on the
  right, that 7 copies sit evenly apart in pitch and between the speakers,
  that with no spread both speakers play the same, that each side of 2
  copies fully apart is a lone copy through its own filter, that copies
  never start lined up, that 7 copies are as loud as 1 within 1 dB, a
  takeover with no click, that the filter closes on both sides and opening
  leaves both as they were, that a silent voice keeps nothing of its last
  note's filter on either side, that a layer's volume turns down both
  speakers, that a held note keeps its copies while the next note gets the
  new ones, the same samples in any chunk size, and odd values.
  For the sound profile, they check that a new song starts where a new
  engine does and sounds just like one, that switching steps the first
  oscillator through the kinds in order and the engine plays the one it
  lands on, that setting an oscillator plays it, that the profile
  keeps values as the engine sent them, that every change reaches the
  engine, that sending a profile sends every part (leaving any one out
  changes the sound), and that the backslash key switches the first
  oscillator's kind.
  For the loudness envelope, key tracking and tuning, they check every
  sample of a shaped note through all four stages against the envelope's
  math, that a held note keeps its envelope and its pitch while the next
  note gets the new ones, how far A4's cutoff follows middle C's at 100,
  50 and 0% key tracking, that tuning moves every note with A4, odd values,
  Rust's ranges, and that a new engine starts where a new song does. For
  the song's tempo, they check that `-` and `=` step by 5 and stop at 40
  and 240, that the song keeps the tempo the engine plays while the looper
  locks it, and that sending the song sends its tempo and sound profile.
  For LFOs and the routing list, most tests compare A4 moved by a
  connection with A4 alone: a note turned down is exactly the note times
  its gain, so every sample is checked against the gain the LFO's drawing
  says, in straight lines between each 32 samples. They cover each of the
  8 LFOs, every shape as drawn, smoothing, random steps and smooth random,
  random heights the same every render but different per note and per LFO,
  per note against shared, spread, delay and fade-in, once, speeds in
  beats and at another tempo, a shared LFO lining up with beat 1 and every
  beat after a tempo change, even partway through a block, presses (a
  chord is one, shared ones sliding, the song counting from its start),
  pitch in cents, loudness and pan, every live target against the same
  setting set directly, every target read at a note's start sample for
  sample and with no fade-in, LFO speeds, every other source, the vibrato
  key's rise and fall, scaled by, moves adding up, the pitch's limit,
  snap, the song and the loop each on its own key, the loop playing the
  key back sample for sample, losing focus, a changed LFO reaching
  sounding notes and a shared one gliding, moves of nothing changing no
  sample, the busiest list never blowing up, any chunk size, odd values,
  Rust's ranges matching the engine's edge for edge, and a new engine
  starting where Rust says. The sound profile tests add a new song's
  vibrato, measured cycle by cycle, and the commands tests left Shift,
  left Control, left Option, the names the screen reads and the lane
  leaving out both keys' presses.
  The key map tests check the melody keys finger by finger and each chord,
  that other keys do nothing, that left Option holds the glide key until
  it is let go, and that letting go always stops the notes a
  key started, even after the layout changes, except a note another held
  key still plays. Tests never open speakers.
  For the pulse width, the filter types and glide, see their own parts
  below.

### Pulse width

The square has a width: how much of each cycle it spends up, from 5% to
95% of the cycle. At 50% it is the square it always was, sample for sample;
narrower or wider it is a pulse, thinner and more nasal. It is each
oscillator's own, the song's, and starts at 50%.

- Only the square hears it. Sine, triangle, saw and noise ignore it, so the
  screen dims it for them.
- The square rises at the cycle's start and falls at the width. Both jumps
  are rounded off with PolyBLEP, so a thin pulse stays as clean on high
  notes as the square.
- The wave is moved down by `2 * width - 1`, so it is balanced on the
  middle line at every width and never pushes the speakers one way.
- It keeps the square's trim, so narrower pulses are naturally quieter:
  their RMS is `2 * sqrt(width * (1 - width))` of the square's. A 25% pulse
  is about 1.2 dB quieter and a 5% pulse about 7 dB quieter. The trim is a
  starting value, to be tuned by ear.
- A change reaches notes started after it, like the rest of an oscillator.
  A connection to "osc N width" moves it live, in percent, while a note
  sounds, so an LFO gives pulse width modulation (a slow, chorus-like
  sweep). The move is kept within 5% and 95%.
- The C API ignores a width outside 5% to 95%; Rust brings it within them.
- Tests check each width's harmonics against the pulse's math (a 25% pulse
  has no 4th, 8th or 12th harmonic), that a 5% pulse stays balanced, that
  narrower pulses are quieter by the formula, that thin pulses on A7 keep
  stray tones quiet (so the fall is rounded off at the width), that only
  the square hears it, that a change reaches only new notes, and that the
  routing list moves it live, matching the width set directly.

### Filter types

The filter has four types, each 12 dB per octave, taken from the state
variable filter's own parts, so one filter runs whatever the type:

- **Low-pass** ("takes the top off"): the low part. Open at 20,000 Hz.
- **High-pass** ("takes the bottom off"): the high part. Open at 20 Hz.
- **Band-pass** ("keeps one band"): the band part as it is, so it peaks at
  Q at the cutoff: resonance makes the band narrower and louder. Never open.
- **Notch** ("cuts one band out"): the low and high parts added, so it
  takes out the cutoff and keeps the rest; resonance makes the notch
  narrower. Never open.

How the types behave:

- The type is the song's own, and a new song starts on low-pass, so it
  sounds as before. Picking a type never moves the cutoff or resonance.
- It is live: changing it reaches notes already sounding, fading from the
  old type to the new one over 20 ms, so it never clicks. Opening and
  closing fade over the same 20 ms.
- A connection to "filter type" moves it in whole steps round the four
  types (up to 3), with the same fade.
- Key tracking, the filter envelope and the cutoff's connections work the
  same for every type. A connection moving the cutoff brings an open
  filter in, at either end.
- The C API ignores a type that is not one of the four; Rust names them
  "low-pass", "high-pass", "band-pass" and "notch", and refuses any other
  name.
- Tests check each type's curve against the analog filter's math, the
  boost or notch at the cutoff for each resonance, each type open only at
  its own end, the 20 ms fade on notes already sounding, no click going
  through every type, and the routing list stepping the type round both
  ways.

### Glide

[ADR 0036](adr/0036-glide.md): hold left Option (left Alt on Windows) and
each melody note slides to its pitch from the last one, instead of
jumping.

- **Melody notes.** A note started on its own is a melody note. Notes that
  start together are a chord, and a chord never glides. So the engine can
  tell, a note started while its player holds the glide key waits until
  every note of its moment has come in, then starts on the same sample it
  would have anyway.
- **Bend or slide in.** If the last melody key is still held, its voice
  bends to the new note: one note, no new attack. If it was let go, the new
  note starts with its own attack and slides in from the last note's
  pitch, from wherever that one was along its own slide.
- **Coming back.** Held keys come back: let go of the newest key and the
  voice bends back to the newest one still held, gliding while the glide
  key is held and jumping once it is let go. A note let go meanwhile no
  longer comes back.
- **Time.** Each glide moves in a straight line through the cents and takes
  the song's glide time whatever the distance: 0 to 10,000 ms, 100 ms in a
  new song (0 jumps). A connection to "glide time" moves it in octaves of
  time, read as each glide starts. The filter's key tracking follows the
  gliding pitch.
- **Players.** Each player glides on its own: live play, the song and each
  loop layer, each with its own key and melody. The looper records the key
  as notes on pitch 129, like the vibrato key's 128, and the lane leaves
  them out. Letting go of every note, or removing a layer, lets go of its
  key and forgets its melody.
- **Keys.** Option/Alt is no longer a shortcut key in Jello: it no longer
  blocks keys or lets go of every note. Right Option still plays nothing.
- Tests check the bend with the key held, the slide in after letting go,
  bending back (gliding with the key held, jumping without), the same time
  whatever the distance, 0 ms jumping on one voice, the cutoff following
  the glide, chords never gliding, notes jumping as before without the key,
  the routing list moving the time, letting go of everything, odd times,
  and a loop playing its own glide key back.

### Sampler

[ADR 0044](adr/0044-the-sampler.md): recordings played as an oscillator's
sixth kind, and a drum kit beside the synth.

- **Instruments.** Folders in Music/Jello/Instruments, each one
  instrument: an SFZ file, or WAV, FLAC and OGG files named by note (C4.wav,
  F#2.flac) or by drum (kick.wav, closed hat.wav). Of SFZ Jello reads
  regions, groups, masters, globals, control's default_path and offsets,
  #define, #include (anywhere on a line, beside the file or the first SFZ
  file), keys, pitch_keycenter, tune, transpose, volume, amplitude, loops,
  velocities, locc and hicc at the control heading's values, a lead-in on a
  controller labelled "offset", releases with rt_decay and amp_veltrack, and
  the pedal's on_locc64 sounds. It keeps at most 6 velocity layers of each
  note, spread evenly and meeting with no gaps, leaving out one that starts no
  harder than the one before, and a keyswitch's default. An SFZ drum kit's
  notes are matched to pads by the General MIDI drum map. Rust
  (`instruments.rs`) reads every recording on a thread per core, turns it into
  48 kHz, cuts one-shots at 15 seconds with a 1 second fade, and makes each
  instrument as loud as the others by its velocity 80 notes. A one-shot cut
  off while it still sounds fades over its last quarter, and what comes after a
  loop isn't kept. Every engine shares the one read. OGG is read with lewton
  (MIT or Apache 2.0).
- **Round robin.** Up to 6 recordings of one note at one touch are kept
  (`seq_position` and `lorand`) and take turns, on notes and on drum pads, so a
  note played again isn't the very same sound. The turns count from the start of a
  render, so a render is the same every time.
- **Microphones.** One hit recorded by several microphones is mixed into one
  recording as it is read, each at its own volume, so it costs one voice.
- **Memory.** Zones that play the same frames share them. A loop's crossfade
  is baked in as the instrument is read.
- **Loading.** Picking an instrument never holds up the keys: until it is
  ready the oscillator stays silent and the screen says "loading". Once
  read, the live engine gets it (`send_loaded_instruments`) and the screen
  hears `instruments-changed`. One that can't be read says why, and
  picking it again tries again. Instruments no oscillator or kit uses are
  freed as the song saves. The engine keeps up to 32 sets.
- **Sample kind.** Plays its instrument's zone for the note through the
  whole voice: tuning, filter, envelopes, LFOs, unison, glide and vibrato,
  layered with waves on the other oscillators. A held note loops where the
  recording says; otherwise it plays to its end. The song file keeps each
  oscillator's `instrument` by name and its `touch`.
- **Touch.** How hard a sample's keys are struck, 1 to 127, in the Width
  field's place on the Oscillators page: which recording plays, read as the
  note starts. Laptop keys can't feel it, so it is set on the sound; 80 in a
  new song ([ADR 0048](adr/0048-the-grand-piano.md)).
- **Pedal.** Space, or the Pedal lamp on the transport, holds the sustain
  pedal, on any sound: a note whose key comes up rings on until it goes up, and
  one played again restarts on its own voice. It belongs to the track it was
  pressed on. Letting go of every note lifts it. The looper records it as pitch
  146, song files write it as "pedal", and the lane leaves it out. Going down
  and up, it plays the instrument's pedal recordings by turns, the last one
  fading out in 100 ms.
- **Release recordings.** A key coming up with no pedal, or the pedal lifting
  off it, plays every release zone for its note and touch
  (`release_sounds.*`), up to 64 at once. Each is quieter the longer the note
  rang (rt_decay) and for a softer touch (amp_veltrack), and is skipped under
  -60 dB. They and the pedal's skip the filter and the envelope.
- **Drums.** A kit with 16 voices of its own, so drums and chords play
  together. Pads: kick, snare, rim, clap, closed hat, pedal hat, open hat,
  low tom, mid tom, high tom, crash, crash 2, ride, ride bell, china and
  tambourine. Each has a level, a tuning of -12 to 12 half steps, a pan and
  a choke group (0 none, 1 to 4); a hit cuts off the others sounding in its
  group, and a new song puts the hats in one. Hits play once to their end
  whatever the key does. They are notes 130 to 145, after the vibrato and
  glide keys, so the looper records and snaps them, and song files write
  them by pad name, with the kit and pads under `[drums]`.
- **Drum mode.** Right Option (Caps Lock on Windows) switches the number
  row, the letters and Space to drums and back; DRUMS shows in the top bar
  and each key shows its drum. Each drum played fast has two keys under each
  hand, side by side, so four fingers can roll it: index and middle play
  the ride (3 4, 7 8), closed hat (E R, U I), snare (D F, J K) and kick
  (C V, M comma, and Space for the thumbs); ring and little fingers play the
  toms, high to low down the rows (Q W, O P; A S, L ;; Z X, . /). The inner
  index keys hit one drum each per hand: open hat T Y, rim G H, clap B N,
  ride bell 5 6. Crash 1, china 2, tambourine 9, crash 2 0, pedal hat '.
  The other keys (vibrato, glide, looper, arrows) keep working.
- **Starters.** Nothing comes with Jello. The
  [Instruments page](#instruments-page) offers free starters by feel, each
  fetched only by a click on its own tile, which says its size. Most are [note maps](#note-maps). The first was AVL Black Pearl
  (14 MB, CC BY-SA 3.0, Glen MacArthur) on the Drums page. `starters.rs` fetches with curl, checks the
  size, unpacks with tar (both come with macOS and Windows) and keeps the
  folder holding the SFZ file with its license.
- **Screens.** A sample oscillator shows its instrument in the drawing's
  place; clicking it lists the instruments over that oscillator, with
  None, the starters and Open Instruments folder, until one is picked. The
  Drums page has the kit's list, the 16 pads and the open pad's level, half
  steps, pan and group.
- **Agent.** `jello_sound` takes `"kind": "sample"` and an `instrument`;
  `jello_drums` picks the kit and sets pads by name; `jello_notes` writes
  drums by pad name; `jello_look` reads "drums" and "instruments". The
  agent never downloads: the player clicks.
- **Todo.** Half pedal, sympathetic resonance, a routing target
  for touch, slicing loops, recording from the mic, and the memory doubling:
  Rust and C++ each keep a copy of every recording, so the piano holds about
  1.8 GB.
- Tests check SFZ and named-file reading, other rates, stereo, FLAC and
  loops, the voice playing a sample at pitch, tuned and layered with
  waves, one-shots, choke groups, drums with notes, the looper recording
  hits, freeing unused instruments, drum mode's keys, song files keeping
  drums by name and the kit and pads within their ranges, the agent's
  drum changes and refusals, unpacking a starter, the pedal holding and
  lifting notes, its recordings, the looper keeping it, which voice a new note
  takes, touch picking the recording, release recordings fading and waiting for
  the pedal, thinning layers and the piano's preset.

#### Note maps

Built 2026-12-22, heard only by measuring so far. A note map is how Jello
knows an instrument it doesn't carry: one SFZ file in `src-tauri/note-maps`,
built into the app (`note_maps.rs`), written for Jello rather than copied.

- **What it says.** Its first lines give the name, role, license and
  credit, where the recordings are, and each recording's size. The rest is a
  region per recording: its keys and touches, measured tuning, a volume that
  evens the notes out, its true start, and its loop.
- **Where from.** Either one address every path comes after, pinned to a
  commit where there is one, or whole archives the paths are inside. The app
  checks every size and keeps all or nothing. A preset called the same is
  saved with it, coming in and fading as the map says.
- **What is there.** 53 instruments, picked by ear by the
  player from 84 on 2026-12-22, each with a license that
  allows music for sale (CC0, CC BY or public domain); the
  [sources](real-instruments.md#sources) are listed. The drum maps carry up to
  4 touches and 4 repeats a pad. The guitars stay engine-built.
- **The archive.** What the player didn't pick is kept, but not in Jello: 31
  maps and 26 pack sounds in [archive](../archive/README.md), and 34
  instruments and their presets in `Music/Jello/Archive`. Nothing lists them,
  but a song that plays one still finds it there (`place_of` in
  `instruments.rs`), like the Salamander Grand Piano in jellybean.
- **The choir** leaves its loudest takes out: opera voices, up to three quarters of a half step apart.
- **Adding one.** Write the SFZ file, name it in `TEXTS` and its feel in
  `feels.rs`, and run the tests; they check every line. The ignored test
  `every_note_map_fetches_from_its_real_address` downloads each for real into
  the folders `JELLO_INSTRUMENTS` and `JELLO_SOUNDS` name.

#### Drum families

Built 2026-11-12. Five families play on the same drum keys: Rock (AVL Black
Pearl), Electronic, Big Drums, Taiko and Hand Drums. Each keeps the finger
habits: the deepest drum on the kick keys, the main crack on the snare keys,
the fast tick on the hat keys, tuned drums on the tom keys.

- **A family is a drums track.** Each has its own kit, loops, volume and
  effects, so no engine change and no new notes. "+ track" beside a fetched
  kit on the Drums page adds a drums track playing it, with the kit's choke
  groups, and picks it; at nine tracks it says none can be made. Picking a
  kit for the open track works as before and keeps its pads.
- **Tab** (drum mode only, `KeyRole::NextDrums`, `Tracks::next_drums`)
  picks the song's next drums track, wrapping round. With one drums track it
  moves nothing and the top bar says how to add one. Right Option still
  jumps to drums and back. The Sound button shows the drums track's kit.
- **`kit.toml`** (`kit_file.rs`), optional, beside a kit's files: `credit`,
  `license`, `[labels]` (pad name to the drum it really is, 24 characters at
  most) and `[groups]` (pad name to choke group 0 to 4). A missing file,
  pad or wrong value falls back to the pad's own name and a new song's
  groups. A player's own kit works the same way.
- **Labels** show on the keys and the Drums page pads. `jello_look` lists
  each pad's label, and `jello_drums` and `jello_notes` take a pad's name or
  its label in the track's kit. `jello_tracks` makes a drums track with a
  `kit`. Song files still write hits by pad name, so old songs open
  unchanged and a groove plays on any kit.
- **File starters** (`starters.rs`): each family downloads as 16 files from
  its source on GitHub, pinned to a commit, each size checked and saved as
  `<pad>.<ext>`, then `kit.toml` and `CREDITS.txt` are written and the
  folder moved in. All or nothing: a short file keeps nothing.

| Family | Source | License | Size |
| --- | --- | --- | --- |
| Electronic | FreePats Synthesizer Percussion | CC0 | 1.1 MB |
| Big Drums | Versilian VCSL (Sam Gossner) | CC0 | 19 MB |
| Taiko | SCC Taiko Drums (S. Christian Collins, samples by Subaqueous) | CC BY-SA 4.0 | 2.2 MB |
| Hand Drums | FreePats World Percussion | CC0 | 0.7 MB |

Which file sits on which pad is in `starters.rs`; Taiko's pads were placed
by measuring each hit, lowest on the kick keys. Not found with a clear free
license: dhol, Chinese drums, a real 808 or 909. The played kits came
later as [note maps](#note-maps). Limits: these five have one recording per pad (no layers, no round robin), 16 voices per kit, so long
big-drum tails can cut the oldest hit, and each family uses one of the nine
tracks. Not heard in Jello yet.

### Guitar

Guitars play on laptop keys with no recordings
([ADR 0049](adr/0049-the-keyboard-guitar.md)).

- **The string.** Oscillator kind `string` (`engine/src/plucked_string.*`): a
  pluck runs round a delay line and loses a little each trip, so its pitch can
  bend under vibrato and glide. Decay, tone, pick, pickup and body are each the
  song's own. A pickup reads the line at a second place; body adds three
  resonances at 105, 210 and 420 Hz. A voice ends once its strings ring away.
  A pickup's coil darkens what it hears, by pickup tone.
- **The amp** (`engine/src/amp.*`, the sound panel's Amp page). A track's notes
  are added up, then go through two preamp stages that bend them, so a chord's
  strings break up against each other. Then come bass, middle, treble and
  presence, a speaker that takes off the harsh top, and volume. More gain turns
  itself down to stay about as loud. Off, which is how every sound starts, it
  leaves the sound untouched. Its knobs are the song's own, under `[amp]`.
- **Guitars.** Acoustic Guitar uses body and no amp. Electric Clean, Crunch,
  Lead and Metal each set their own pickup place, coil and amp, from a bright
  neck pickup through a clean amp to a thin bridge pickup through a scooped,
  full-gain one. All are only places to start.
- **Keys.** A track whose sound plays a string turns the keys into a guitar.
  U I O P [ ] are the strings, ] the thinnest. The 20 keys from 1QAZ to 5TGB
  each hold a shape, and with none held the strings play open. Bare arrows
  shift octaves. Space stops every string, and plucks are softer while it is
  held.
- **Ringing.** A string rings after its key comes up, until it is plucked on
  another note, a palm stops it, or it rings away. Only a string's own next
  note replaces it, so a chord change leaves every other string ringing.
- **The left hand on ringing strings.** A left-hand key gives each ringing
  string its note in the new shape with nothing plucked: what is left of the
  string's wave is stretched to the new note, as loud and as bright as it was
  (`PluckedString::jump`). A string on the same note, or one the shape leaves
  silent, is untouched. Letting go of a shape with an older one still held moves
  back to it. Letting go of the last one moves nothing, so changing chords never
  passes through the open strings; the next pluck or shape decides.
- **Strums.** J strums the held shape down, low E first, and K strums it up.
  The first string sounds at once and each next one waits the song's strum
  gap: 0 to 100 ms, 25 to start, kept with the mapping as `guitar_strum_ms`
  (the Play tab uses the song's gap too). The waiting plucks sit in
  `src-tauri/src/strums.rs`; a thread plays the due ones every 2 ms, each on
  the track it was strummed on. A string, a shape or the palm plays what is left
  of a strum at once, so strings never sound out of
  turn. Compose hears a strum as the chord of its notes. J and K show their
  way only while some string plays.
- **Glide.** The glide key slides a string's own move, or a pluck leaving another
  note on that string. A string never slides from another string's note.
- **Loops.** The looper records a move as one note ending and the next starting,
  and Compose only hears plucks. A loop or a section keeps notes, not strings,
  so its string notes slide by the melody's rule ([Glide](#glide)) while its own
  glide key is held (2026-11-12): a note started on its own bends the note still
  held with nothing plucked, or is plucked and slides in from the last one's
  pitch. So a recorded move plays back as a pluck that slides in, and a song
  written as text can slide a guitar. Live strings keep their own rule above.
- **Shapes.** Each scale has a default (`src-tauri/src/guitar.rs`). Its open
  strings tune down to its notes from E2 A2 D3 G3 B3 E4. The number row walks
  every string up the scale, QWERT holds its major chords, ASDFG its minor
  chords and ZXCVB its sevenths, the best under the index finger. Chords are
  barre shapes with the root on the low E or the A.
- **Songs.** `[keys]` and `[section.keys]` write `guitar_open` and
  `guitar = [ {key, name, strings} ]` and `guitar_strum_ms`. `jello_keys` and
  the Keys page's Guitar side change any shape, open string or the strum gap.
- Tests check tuning, ringing away, pluck hardness, stopping, glide, every
  scale's shapes, keys, palm and strums, a looped string bending, sliding in and
  never sliding a chord, song files keeping a guitar, every amp knob,
  and each electric differing from the others at about the acoustic's level.

### Flute

A flute plays on laptop keys with no recordings, following a real flute
([ADR 0052](adr/0052-the-keyboard-flute.md)). Settled with the user and
built on 2026-11-26; driven in the real app, not heard yet.

- **Not a game sound.** Listeners hear Jello's made-up sounds as an old game's
  music: one wave, the same every time, starting at once. The flute is air in a
  tube instead, with breath noise, a soft start, vibrato that breathes and a
  little drift, so no two notes match.
- **Keys.** A track whose sound plays a flute turns the keys into a flute.
  Space is the breath; the pedal is gone on that track. A S D F G H J K L ;
  climb the song's scale one step a key from its home note in octave 4, and
  Q to P play the key under each an octave up, like blowing harder. Bare arrows
  shift octaves. With no scale, the keys play nothing.
- **Breath.** A note key alone makes no sound; it is a finger on the flute.
  Space blows the note the newest held key gives. A key pressed while blowing
  slurs: the breath goes on and only the note changes. Letting go of the newest
  key goes back to the one still held. Lifting Space ends the note; blowing
  again tongues a fresh one.
- **The open note.** Blowing with no note key plays the scale step above ;,
  thin and airy, like a real flute's
  open C sharp. A move between two keys gets 40 ms before the open note sounds,
  so a quick finger change never blips through it.
- **One note at a time.** A flute track is mono: a note starting while its
  player's flute still sounds slurs into it, so loops and sections play slurs
  back as slurs and a note started after a gap is tongued.
- **The engine.** Oscillator kind `flute`
  (`engine/src/flute_tube.*`): a delay line one period long is the tube; a
  shorter one is the jet of air across the mouth hole, bent by a soft curve,
  which is what makes the tube sing. Breath pressure, not a volume envelope,
  drives it, so the start has a short breathy "chiff" before the tone settles.
  Breath noise rides on the pressure, a slow random drift keeps it alive, and
  vibrato comes from the breath (louder and softer, a little pitch), fading in
  after the note starts. A slur always slides the tube to its new length over
  the track's glide time (100 ms to start), glide key or not, as a player's
  fingers bend one note into the next (2026-11-26: a slur over a few ms
  sounded like a new note). The open note blows with more air and less tone.
- **Tone, matched to a bansuri (2026-11-26).** The first clips were too
  bright. The target is the bansuri in the Mahabharat Krishna flute theme,
  measured on a held note in 60 ms windows (long windows hide harmonics
  whenever the pitch moves): 2nd and 3rd harmonics about 17 dB under the
  1st, 4th and 5th about 33, 6th and up about 40. The tube now goes through
  a gentle cut that follows the note (1.25 to 5 times its pitch by Tone, 2.5
  at the middle), outside the tube so the tuning holds; the breath's hiss
  sits beside it unsoftened and louder. Heard 2026-11-26: too noisy, so
  every noise (the hiss, the breath in the tube, the chiff's burst) is now
  scaled by Breath, 0 means none at all, and a new flute starts at 0. At the middle tone it measures 2nd
  -20, 3rd -15, 4th and 5th -28, 6th to 10th -36 to -43, against -19, -10,
  -20, -16 and -21 to -26 before. Next: the pitch. The bansuri bends into
  notes from about a half step and wavers 15 to 30 cents; ours wavers 3.
- **Settings.** Each song's own, on the oscillator in Sound: Breath (air
  noise, none at 0), Tone (dark wood to bright metal), Chiff (how slow a
  tongued start is, breathy as far as Breath is), Vibrato depth, and its Speed from 3 to 8 Hz, kept in tenths.
  No flute presets yet.
- **Code.** Engine `flute_tube.*`; Rust `flute.rs` (the keys, the hands, the
  40 ms open note), flute mode in `key_map.rs`, `play_flute` in
  `commands.rs`; UI `SoundOscillators.svelte`, Space's "blow" label in
  `keyboard.ts` and `Key.svelte`.

## Input

### Computer keyboard

The fixed layout below is history: [song key mappings](#song-key-mappings)
replaced it, and only the non-note keys still work this way.

Keep the existing layout as the default. The player already knows where the
typing keys are; [chord guidance](#chord-guidance) will show which ones to
try or play next without requiring a new layout to memorize.

Two optional mapping setup modes are still planned. Both produce the same
thing: a table from a physical key to an action. Guided mapping setup is
custom setup where the app picks the next note to assign. This is separate
from guided composing, which suggests chords while playing.

**Fully custom.** Press a key, it shows on screen ("Q"), then click the piano
key on screen it should play. A key can also be a control: octave up or down,
sustain, change sound, start or stop the song. Music software calls this
"MIDI learn"; the same feature later maps knobs and pads on MIDI controllers.

**Guided mapping setup.** The user picks:

- which keys: white, black, or all keys in order
- direction: low to high, or high to low
- the starting key, by clicking it on the on-screen piano (default: a C, so
  white keys give the C major scale)

Then each key press gets the next note. Details:

- Black keys default to line up with the white key mapping: the first black
  key above the lowest white key (or below the highest, going down).
- Each note plays as it is assigned, so mistakes are easy to hear.
- Done and Undo are on-screen buttons, so every keyboard key stays assignable.
- Pressing an already used key is ignored, with a hint ("Q already plays D4").

**Keyboard rules:**

- Store keys by physical position (`event.code`). Show the label the user saw.
- Ignore auto-repeat (`event.repeat`).
- Release every note when the window loses focus, and forget which keys were
  held.
- Block right Option/Alt, Cmd/Win, Fn and Caps Lock (Caps Lock is drum mode
  on Windows). Tab and left
  Control play chords like any other key, Space holds the sustain pedal
  ([ADR 0048](adr/0048-the-grand-piano.md)), left Shift holds the vibrato
  key and left Option (left Alt on Windows) holds the glide key. While Cmd
  is held, no key plays, so shortcuts like Cmd+Q still work. Pressing Cmd
  also releases every note, because a Mac may never report a key let go
  while Cmd is held. Control and Option/Alt are no shortcut keys in Jello
  ([ADR 0032](adr/0032-the-vibrato-key.md),
  [ADR 0036](adr/0036-glide.md)). Mac brightness and volume keys never
  reach the app.
- Keys pressed without Cmd belong to Jello. The webview's
  own reactions to them are turned off, so the Mac never beeps, Space and
  Enter never press a button, and Tab never moves the focus.
- Mappings are saved as named presets. A default preset ships, with the
  hands split like on an accordion
  ([ADR 0012](adr/0012-chords-left-melody-right.md)):
  - **Left hand, chords** ([ADR 0020](adr/0020-every-chord-on-its-own-key.md)).
    All 24 major and minor chords, each on a key of its own, with roots from
    C3 to B3. A chord is one key, so ghosting never drops part of it, and no
    key changes what another plays.
    - Each letter key from A to G plays the major chord with its name (C
      plays C3 E3 G3). In touch typing, all seven are left-hand keys.
    - Each minor chord sits next to its major: one key to the left (Cm on
      X, Dm on S, Em on W, Bm on V), or one key up where that key already
      plays a chord (Am on Q, Fm on R, Gm on T).
    - The major chords on the piano's five black keys run low to high on
      the number row, the way the black keys sit above the white keys: 1
      to 5 play C#, Eb, F#, Ab and Bb.
    - Their minor chords go around the left edge, low to high: `` ` `` (top
      left) C#m, Tab Ebm, left Control (bottom left) F#m, Z G#m and Space
      (thumb) Bbm. F#m was on left Shift until it became the vibrato key
      ([ADR 0032](adr/0032-the-vibrato-key.md)).
    - With no song key, chords take the names chord charts use most: C#,
      Eb, F#, Ab and Bb, and C#m, Ebm, F#m, G#m and Bbm. Compose spells them
      for the song's key.
    - Before ADR 0020, holding Space played minor chords and holding right
      Shift raised the root a half step
      ([ADR 0015](adr/0015-minor-on-space-sharp-on-right-shift.md)).
  - **Right hand, melody.** Each finger plays a column of four keys, from
    the bottom row up to the number row, each a half step above the one
    below it, and the next finger's column carries on from there. The keys
    play G#3 to D#5 (N is G#3, M is middle C), one fixed note each. An
    octave is always the same row, three fingers over (M to /). The keys
    past the pinky play nothing yet.
  - A note that a chord and a melody key both play keeps sounding until
    every key playing it is let go. The backslash key (`\`) steps the song's
    first oscillator to its next kind, and left Shift, held, brings in
    whatever the song connects to the vibrato key: vibrato in a new song.
    Left Option, held, makes melody notes glide (see [Glide](#glide)).
    Right Shift runs the [looper](#looper) and Esc removes a layer from it.
    `-` slows the beat down by 5 and `=` speeds it up by 5. Cmd and right
    Option play nothing, saved for layer keys that will switch whole
    mappings.
  - Before ADR 0012, the default was the accordion grid: three keys per
    finger on both hands, C3 to B4, laid out like a chromatic button
    accordion's note buttons.
- Laptop keyboards drop some 3+ key chords (ghosting). Mechanical keyboards
  with NKRO do not.

### Song key mappings

Built ([ADR 0047](adr/0047-song-key-mappings.md)). Code: `scales.rs`,
`key_mapping.rs`, `key_stats.rs`, `key_optimizer.rs`, `keys_tool.rs`,
`ui/KeysPage.svelte`, `ui/ScalePicker.svelte`. Keys follow a section only while
the arrangement plays it; opening a section on the page doesn't switch them.
The agent reaches mappings through one tool of its own, `jello_keys`.

**What other tools do.**

| Tool | Mapping | Song-specific? |
|---|---|---|
| [Melody Explorer](https://store.steampowered.com/app/4947600/Melody_Explorer_Demo/) | Keys follow the scale and triad: left to right 1st, 3rd, 5th, then tensions. Shift gives chromatic rows, Alt a piano. 46 scales in the full version. Its exact key table is not published. | No |
| [QwertyZen](https://qwertyzen.com/) | "Any musical scale", key table not published. Plays along with MIDI files. | No |
| [KeyScale](https://www.renoise.com/tools/keyscale) | Shortcuts move a note by scale degree. No note sits on a set key. | No |
| [aQWERTYon](https://www.ethanhein.com/wp/2016/inside-the-aqwertyon/) | Rows start on degrees 1, 3, 5 and 1 up, so each column is a chord. Every key fits the scale. A blues mode repeats the scale in octaves for melody. | No |
| [US 6,444,888](https://patents.google.com/patent/US6444888) (expired) | Tonic triad on the home row, then notes by how often they are used, then by how often they combine with those. | No |
| [US 2013/0157761](https://patents.google.com/patent/US20130157761A1/en) (abandoned) | Each song segment gets its own 3 to 11 keys, unused pitches are left off, and lit keys prompt the player. Comfort is mentioned only in passing. | Yes, but no optimizing |

Patent statuses are as Google Patents lists them, not legal conclusions.

**What notes real music uses.**

- Rock melodies, the ten most common note sets across 105 of 194 songs
  ([Temperley and de Clercq 2013](https://www.midside.com/publications/temperley_declercq_2013.pdf),
  table 4). Outside the major scale, b3 appears in 69 of those songs, b7 in
  54, #4 in 25, b6 in 5 and b2 in none. The major scale alone is 24 songs;
  1 2 b3 3 4 5 6 b7 is second with 18.
- That paper's two melody profiles: in its major one, the major pentatonic
  (1 2 3 5 6) leads. In its minor one, b7 beats 7 and 6 beats b6, unlike
  classical minor. The tonic triad is most common in both.
- [Kostka-Payne classical profile](https://raw.githubusercontent.com/CPJKU/partitura/main/partitura/utils/globals.py):
  in major, the outside notes are b6 .104, #4 .096, b3 .082, b2 .060, b7
  .057. In minor, 7 .330, b7 .133, b5 .105, 6 .067, 3 .049, b2 .048.
- [Blues](https://en.wikipedia.org/wiki/Blues_scale) adds b3 to the major
  pentatonic and b5 to the minor. [Bebop](https://en.wikipedia.org/wiki/Bebop_scale)
  adds a passing tone so chord tones land on the beat.
- Gaps: no corpus here covers electronic, hip-hop or Indian music, and only
  major and minor have numbers. Every other scale below rests on theory.

**Notes per scale (approved 2026-10-30).** Core is the scale; color is what works anyway.
A song that needs a left-out note gets it through its own mapping.

| Scale | Core | Color | Left out |
|---|---|---|---|
| Major | 1 2 3 4 5 6 7 | b3 b7 b5 | b2 b6 |
| Minor (today's, with both sevenths) | 1 2 b3 4 5 b6 b7 7 | 6 b5 | b2 3 |
| Dorian | 1 2 b3 4 5 6 b7 | 3 7 b5 | b2 b6 |
| Mixolydian | 1 2 3 4 5 6 b7 | 7 b3 b5 | b2 b6 |
| Lydian | 1 2 3 #4 5 6 7 | 4 b7 b3 | b2 b6 |
| Harmonic minor | 1 2 b3 4 5 b6 7 | b7 6 b5 | b2 3 |
| Melodic minor | 1 2 b3 4 5 6 7 | b7 b6 b5 | b2 3 |
| Phrygian | 1 b2 b3 4 5 b6 b7 | 3 b5 | 2 6 7 |
| Major pentatonic | 1 2 3 5 6 | b3 4 b7 | b2 b5 b6 7 |
| Minor pentatonic | 1 b3 4 5 b7 | b5 2 6 | b2 3 b6 7 |
| Blues | 1 b3 4 b5 5 b7 | 3 6 2 | b2 b6 7 |

Close calls: b6 in major (classical's top outside note, rare in rock melody,
and the Ab chord still has a key) and 3 in minor (common in rock, rarest in
classical, and the harshest clash over a minor tonic).

**First melody shape, on paper only, tuned by ear once playable.** Corpus-backed best notes go under
resting fingers, leftover keys repeat them in octaves as decided, and color
notes sit on the upper row, placed so a note and the note it resolves to
never share a finger.

| Row | C major | A minor |
|---|---|---|
| Number 6 7 8 9 0 | A4 C5 D5 E5 G5 | G4 A4 C5 D5 E5 |
| Upper Y U I O P | F#4 Eb4 F4 B3 Bb3 | F#4 Eb4 F4 B3 G#3 |
| Upper end [ ] \ | C5 D5 E5 | A4 C5 D5 |
| Home H J K L ; ' | A3 C4 D4 E4 G4 A4 | G3 A3 C4 D4 E4 G4 |
| Bottom N M , . / | A2 C3 D3 E3 G3 | G2 A2 C3 D3 E3 |

**The song optimizer.** Same-finger pairs, stretches and travel come from
keyboard-layout analyzers
([Kühlmak](https://github.com/fxkuehl/kuehlmak), MIT, simulated annealing,
with a soft pull towards a reference layout). They score text, so Jello
scores note pairs and chord changes instead. The rules are only the start:
Jello measures the player's time and misses between each key pair, kept on
their machine, and the score follows that.

**Next-key marks.** Compose and practice light the next key, melody too, and
the ones after it. Play has no song to look ahead in, so it stays unguided.

### Chord guidance

[ADR 0013](adr/0013-highlight-next-chords-on-the-existing-layout.md) set the
goal; [ADR 0017](adr/0017-guided-compose.md) is how Compose does it now.

- **Compose, guided.** Pick the song's key first, from all 24 (the 12 major
  keys, then the 12 minor keys, each spelled the usual way: Db major, not
  C# major). Trying a chord only plays it. Return adds the chord played
  last to the progression and Delete takes the last one off. Picking
  another key keeps the chords and renames them for the new key.
- **Four levels** ([ADR 0034](adr/0034-best-next-chords.md)). Best next:
  up to three chords that follow the song's last chord well (below). Then
  how the chord the key would play right now fits the key: in the key (its
  own chords), or outside it but able to work, for a named reason. The rest
  are outside and dimmed, but still play. Every chord key shows its level,
  since each plays one chord. A best next chord is always in the key or can
  work, never outside. Before ADR 0034, guidance followed the key only.
- **Major keys** (C major in brackets). In the key: home (C), the soft two
  (Dm), three (Em), four (F), five (G) and the sad six (Am). Can work:
  lead-ins that pull toward a chord of the key the way the five pulls home
  (D to G, E to Am, A to Dm, B to Em), and chords borrowed from the twin
  minor key (Fm, Eb, Ab, Bb). The key's own diminished chord (Bdim) is left
  out, since the chord keys play none. 6 in the key, 8 can work.
- **Minor keys** (A minor). In the key: home (Am), its bright side (C), Dm,
  the soft five (Em), the major five (E, which minor-key songs use so often
  that it counts as their own), F and G. Can work: home turned major (A), a
  major four (D), a lead-in to the five (B), and the dramatic flat two (Bb).
  7 in the key, 4 can work.
- **Names follow the key.** A chord's letter is counted from the key's home
  note, so G major's borrowed chord is Eb, not D#, and B major's lead-in is
  A#. White keys always keep their own letter (E, never Fb). Chords
  outside the key are spelled the way the key spells its black keys.
- **Reasons.** Each chord gets one plain sentence, naming the chords it
  means: "Tension that pulls back home to C." The tape's Trying shows it
  for the chord tried last.
- **Best next** ([ADR 0034](adr/0034-best-next-chords.md), approved
  2026-10-22). After each chord added to the song, guidance ranks what
  comes next from the song's last chord only: up to three chords, strongest
  first, each with its own reason. Trying a chord never changes the
  ranking; adding or deleting one does. Before the first chord it shows the
  best starts, and after a chord outside the key, home. Strongest means
  strongest pull: the counts decide, and where they are close or missing,
  a root falling a fifth or rising a step comes first, and so does the
  order of jobs (away, then tension, then home). Trying shows the best-next
  reason for a chord that is one, and the key's reason otherwise. The look
  is below the tables. Major keys (C major):

  | After | Best next | Why |
  |---|---|---|
  | Nothing yet | C, F, Am | home is the usual start; F starts away, as the royal road does; Am starts on the sad side |
  | C | F, G, Am | the most common move away from home; tension that wants to come back; the sad side |
  | Dm | G, C, F | falls a fifth to the tension chord; straight back home; climbs and stays soft |
  | Em | Am, F | the end of the royal road; steps up (93% of songs go to one of these) |
  | F | C, G, Fm | home, the most common move of all; tension, the royal road's next step; F turns minor, as in "Creep" |
  | G | C, Am, F | settles the pull home; a surprise landing, as in the four chords of pop; steps down, the rock move |
  | Am | F, Dm, G | the most common move after Am; falls a fifth, round the circle to C; steps down toward home |
  | D, E, A, B | G, Am, Dm, Em | each lead-in falls a fifth to the chord it leads into |
  | Fm | C, G | a tender way home; on to the tension chord |
  | Eb | Ab, F, C | falls a fifth, staying in the borrowed colors; back in the key; home |
  | Ab | Bb, C | a heroic climb on to C; straight home, big and warm |
  | Bb | C, F, Ab | steps up home, the rock ending; falls a fifth; steps down, darker |
  | Outside the key | C | going home settles it |

  Fm after F comes from theory: the counts below treat F and Fm as one
  chord. After G, Am comes before F by pull, though rock uses F more. Minor
  keys (A minor), ordered by pull and jobs, since the counts are mostly of
  major-key songs:

  | After | Best next | Why |
  |---|---|---|
  | Nothing yet | Am, F | home is the usual start; many minor-key pop songs start on F |
  | Am | F, Dm, G | the loop Am F C G; falls a fifth, darker still; steps down, starting Am G F E |
  | C | F, Am, G | falls a fifth; back home, as in "Eye in the Sky"; on round the loop |
  | Dm | E, G, Am | away, then the strongest tension; falls a fifth; straight home, as in "The Chain" |
  | Em | Am, F | falls a fifth home, gently; steps up |
  | E | Am, F | the strongest pull home; a surprise landing instead |
  | F | G, C, E | the climb F G Am, and the royal road's next step; round the loop; slips down to the tension chord |
  | G | Am, C, Em | steps up home, the rock ending; falls a fifth to the bright side; the royal road F G Em Am |
  | A | Dm | A major is Dm's own five |
  | D | Am, E, G | back home, the sway of "Breathe"; up to the tension chord; falls a fifth |
  | B | E | falls a fifth to the tension chord |
  | Bb | E, Am | down to the tension chord; slides a half step down home |
  | Outside the key | Am | going home settles it |

  After G in a minor key, Em (the royal road) was picked over F (Am G F
  E). In a major key, G does not light Em, since its pull home is stronger.
- **The look** (built 2026-10-22). Each chord key draws its level in its
  own note color. Best next: the key lights up, the strongest most, with
  three squares in its top right corner lit like signal bars (three for
  the strongest, one for the third). In the key: a solid outline. Can
  work: a dashed outline. Outside: dimmed. A best next key keeps its
  outline, so it still shows how it fits. Trying reads like "Am in the
  key, best next." and then the best-next reason.
- **Melody keys** ([ADR 0023](adr/0023-guidance-on-the-melody-keys.md)).
  Guided quietly, with no outline, so the chord keys' outlines still stand
  out. A melody key whose note is outside the key dims, and still plays. A
  major key has 7 notes (C D E F G A B in C major). A minor key has 8: its
  own 7 and the raised note below home (G# in A minor), which its major
  five (E) is built on, so the melody keys agree with the chord keys.
  While chord keys are held, the melody keys that play those chords' notes
  fill with their color, even outside the key, since a chord's own notes
  always sound right over it: G# fills while E is held in C major. The fill
  comes and goes at once. In Compose all guidance changes at once with no
  fade, and a let-go key fades out in 0.5 s instead of Play's 0.9 s, so its
  fade is never mistaken for guidance. Holding a melody key fills nothing. Play shows none of this.
- **While the song plays** (built 2026-10-22, ahead of step 5). The song
  already says what comes next. The key for the chord playing glows as if
  held, and the key for the chord after it fills up from the bottom in its
  color, with a bright edge on top, full as that chord starts. The last
  chord fills nothing, and neither does a chord clicked on the tape, since
  it plays alone. Best next waits until the song stops; the outlines stay.
  Rust finds the keys that play each chord (`now_keys` and
  `next_keys` on the playhead), so chords played together would light
  together; today a song plays one chord at a time.
- Highlights point at what a key already plays; they never change it. Music
  decisions stay in Rust (`src-tauri/src/harmony.rs`, `compose.rs`); the
  UI only draws them.
- Sources the rules lean on: the borrowed chords most used in major keys
  are bVI, bVII and iv, then bIII
  ([fachords](https://www.fachords.com/modal-interchanges/),
  [Violet Recording](https://violetrecording.com/borrowed-chords-explained/));
  V of V is the most common lead-in
  ([Wikipedia](https://en.wikipedia.org/wiki/Secondary_chord)); minor keys
  often swap in the major five
  ([Hooktheory](https://www.hooktheory.com/blog/minor-chord-progressions/));
  a major four in minor is the Dorian sound, and a major home is a
  Picardy third
  ([Secrets of Songwriting](https://www.secretsofsongwriting.com/?p=2334)).
  Best next leans on the jobs of chords
  ([Open Music Theory](https://viva.pressbooks.pub/openmusictheory/chapter/intro-to-harmony/)),
  chord-to-chord counts and root motions in 100 rock songs
  ([de Clercq and Temperley 2011](https://rockcorpus.midside.com/2011_paper/declercq_temperley_2011.pdf),
  Tables 3, 6 and 7), Em going to Am or F 93% of the time
  ([Hooktheory](https://www.hooktheory.com/blog/i-analyzed-the-chords-of-1300-popular-songs-for-patterns-this-is-what-i-found/)),
  the chords minor-key songs use most
  ([Hooktheory](https://www.hooktheory.com/blog/minor-chord-progressions/)),
  J-pop's royal road
  ([Wikipedia](https://en.wikipedia.org/wiki/Royal_road_progression)), the
  four chords of pop
  ([Wikipedia](https://en.wikipedia.org/wiki/I%E2%80%93V%E2%80%93vi%E2%80%93IV_progression))
  and the Andalusian cadence
  ([Wikipedia](https://en.wikipedia.org/wiki/Andalusian_cadence)).

### MIDI keyboard

Dropped ([ADR 0027](adr/0027-computer-keyboards-only.md)): Jello is played
on the laptop's and the desktop's computer keyboards only. Every note plays
at one loudness, since typing keys have no velocity.

## Looper

Pointer recording and independent layer lengths extend this design in
[ADR 0042](adr/0042-independent-layer-lengths.md). The transport offers
record/finish, a free or fixed capture duration, exact tempo, vibrato and
glide holds, and export of one common cycle as WAV (up to 60 seconds).
It is one dark panel of segments under the track row, both as wide as the
keys and sized in em from `--u` so they scale with them (2026-10-25,
mockup A): values in white Doto digits stepped with ‹ ›, the tempo typed
too (`DigitField.svelte`), vibrato and glide as lamps lit lavender.
Each lane has an editable length of 1 to 64 bars. Changing it restarts
playback. Original patterns stay in song files; `layer_cycles.rs` expands
only playback onto their common cycle, within the existing 4096-note limit.
Older files without layer lengths retain their shared-cycle behavior.


Right Shift records what the player plays and repeats it, so they can loop
chords and play a melody over them
([ADR 0021](adr/0021-a-looper-on-a-beat.md)). It works in every tab.

- **The beat:** 120 beats per minute (BPM) to start. `-` slows it by 5 and
  `=` speeds it up by 5. A bar has 4 beats for now; other bar sizes, like a
  waltz's 3, can come later. The tempo is locked from the first press until
  the loop is cleared.
- **Presses:**
  1. The first press counts in: one bar of 4 clicks to feel the tempo.
     Recording then starts on beat 1, with the click still playing.
  2. The second press closes the loop at the nearest bar line, so pressing
     a little early or late both work. A loop is at least 1 bar. It repeats
     without the click, because the loop keeps the beat, and the player can
     play live over it.
  3. The third press records a new layer on top while the loop plays
     ([ADR 0026](adr/0026-layers.md)): the click comes back and the layer
     records round and round. Notes played in one time around play from
     the next. The fourth press stops adding. Each later pair of presses
     adds another layer.
  - A loop holds at most 8 layers. A ninth press says "8 layers is the
    most, Esc removes one", and a layer stopped with nothing played is
    dropped with "Nothing played, no layer added".
  - Esc removes one layer. With two layers or more it waits half a second:
    a number from 1 to 8 on the number row picks the layer that goes,
    instead of playing its chord or note. With no number, or on a second
    Esc, the newest goes: the layer being recorded if there is one. A
    number with no layer says "There is no layer 5" and removes nothing.
    With fewer than two layers Esc acts at once: it cancels the count-in or
    the recording, or clears a loop of one layer and unlocks the tempo.
    The other layers play on, each with its own voices and volume, and
    their numbers close up.
  - Each layer has a volume from 0 to 100, set by its knob on screen. Live
    notes always play as loud as played.
- **The click:** our own code, a short tick that is higher on beat 1. It
  plays during the count-in and while recording the loop or a layer, and
  is off while the loop only plays. Its sound was kept by ear as it first
  was.
- **Snap to beat:** recorded notes move to the nearest half beat (an eighth
  note), so small timing slips disappear. A "snap to beat" toggle turns it
  on and off, and it is on by default. Choosing another grid can come later.
  - A note's start and end both snap, and a note lasts at least half a
    beat.
  - A first note a little after beat 1 moves back to beat 1. A note pressed
    up to a quarter beat before recording starts still counts, as beat 1,
    and keeps how long it was held, even with snap off.
  - A note within a quarter beat of the loop's end moves round to the next
    beat 1, for half a beat.
  - A note ends no later than the next press of the same key, so two
    presses of one key never cut each other off: the synth plays a key on
    one voice. This holds with snap off too, for a note played early and
    pressed again.
  - The loop keeps every note as it was played and snaps it as it plays
    back. So the toggle also changes a loop already recorded: off plays
    the player's own timing, on snaps it again. It changes a loop already
    playing right away: the loop's notes stop, and those that should be
    sounding start again, so a note sounding across the switch starts over
    once. It is on when the app starts and stays as set from loop to loop.
  - Live sound is never moved: a note can't sound before its key is
    pressed, and holding it back would make the keys feel slow. So the
    first time through sounds as played, and every repeat is on the beat.
  - The same toggle will cover every later way of recording, such as
    recording into Produce.
- **Inside the engine:**
  - A loop is a list of notes, not sound: each note's pitch, and the sample
    it started and ended on, counted from the loop's start. Beats follow
    from the tempo, so the AI harness
    ([ADR 0018](adr/0018-ai-harness-on-a-fork-of-pi.md)) can read loops as
    music later. The vibrato key's presses are notes too, on pitch 128, so
    they are recorded, snapped and played back like any note
    ([ADR 0032](adr/0032-the-vibrato-key.md)); the lane leaves them out
    until its design says how to draw them.
  - A clock counts samples on the audio thread. The memory for a loop is
    set aside when the engine is created, so recording never asks for more
    mid-sound.
  - Loop notes play at their exact sample, not at the start of the chunk of
    sound they fall in.
  - Loop notes and live notes stay apart: a note the loop plays and the same
    note played live never cut each other off. A note still held when the
    loop closes, or when a layer stops, is let go at the loop's end, so
    nothing keeps ringing.
  - Right Shift, `-`, `=` and Esc are key actions in the Rust key map, which
    call new commands and new C API functions.
  - The engine ignores a new tempo while the looper is busy. Rust doesn't
    even send one then: it counts the looper messages still on their way,
    so a press the engine hasn't acted on yet already locks the tempo.
  - A loop holds up to 4,096 notes. Past that, new notes still sound live
    but aren't recorded.
  - Layers share those 4,096 notes, one stretch after another, with the
    layer being recorded last. Each layer also has a slot from 0 to 7 that
    keeps its voices and volume, so removing a layer closes up the notes
    but never moves another layer's sound. The C API gains
    `jello_engine_remove_layer` and `jello_engine_set_layer_volume`.
  - While a layer records, its plan is worked out again at the start of
    each time around if new notes came in, so they play from the next one.
  - A layer's volume scales its notes, those already sounding too. A
    change eases in over 10 ms in a straight line, so it never clicks; a
    voice that is silent starts right at its volume.
  - Esc's half second is kept in Rust. Every command that shows the looper
    first checks whether it is up, so the newest layer goes at most 50 ms
    late.
  - The plan: the looper keeps the notes as played, and works out where
    each time around plays them (`plan_loop` in `snap.cpp`) when the loop
    closes and whenever the switch flips. Playback goes through the plan's
    starts in order and its ends in order. Notes moved round to beat 1 go
    first, and notes starting together go by their end, pitch and
    velocity, so the plan never depends on the order they were played in.
    The ends are sorted, since a chord held under a quicker note ends
    after it, and snapping can change their order too. Sorting works in
    place, so the audio thread asks for no memory.
  - Half beats are worked out from the beat's two numbers, a minute's
    samples and the tempo, and each starts on the whole sample before. So
    the last one never falls after the loop's end.
  - Recording starts exactly one bar after the count-in's first beat, since
    the tempo is locked, so the looper knows when from the first press and
    can record notes played just before. A note's end is its start plus how
    long its key was held.
  - A note pressed again while held, say by a second chord key, is recorded
    as an end and a fresh start, which sounds the same.
  - Losing focus lets go of live notes only; the loop plays on.
- **Delay:** the player plays along with what they hear, so a loop recorded
  over Bluetooth headphones lands late. Snapping hides small delays, but
  Bluetooth's are often bigger than a quarter beat, so notes would snap to
  the half beat after. Built-in speakers or wired headphones keep loops
  tight. Moving recorded notes earlier by the measured delay can come later.
- **On screen** ([ADR 0024](adr/0024-the-looper-s-look.md), lane
  redesigned in [ADR 0025](adr/0025-the-looper-s-lane-as-wide-as-the-keyboard.md),
  layers in [ADR 0026](adr/0026-layers.md)): built. It shows in every tab,
  in two places: right Shift (`ui/LooperFace.svelte`) and the lane
  (`ui/LooperLane.svelte`).
  - Right Shift says what the looper is doing. Four beat lights: the beat
    now is lit, and during the count-in the beats already counted stay half
    lit. Beside them, a short state: "looper", "count 3", "rec 2",
    "2 bars", "layer 2" or "paused", with a red square while recording. A 3 px bar along the key's bottom edge fills as the loop
    goes round: red while recording and lavender while looping. While the
    first loop is recorded its length isn't known yet, so the bar fills
    once per bar. The bar never crosses the key's text.
  - A lane under the keyboard draws the loop. It is as wide as the keys
    themselves, and as tall as the room under the keyboard less 10 px above
    and below: 52 px in the 1100x720 window.
    - Ready: no lane at all. Nothing shows under the keyboard, not even
      snap or the tempo, until the first press of Right Shift (since
      2026-10-23).
    - Count-in: a big 1 2 3 4 spread across the box, lit one per beat.
    - Recording: the box is dashed and marked out in 4 bars, and fills
      red up to the playhead. The bar being recorded shows at the right
      end.
    - Looping: one box per layer, with its knob on its left. Each note is
      a row of dots in its note color, low notes at the bottom of its box,
      and bar lines split the box. Each box has its own playhead; the
      layers are one length, so the playheads move together. The loop's
      length shows at the right end.
    - Boxes sit side by side: one fills the lane, and up to four share its
      width. From the fifth on, four sit on a level and the levels share
      the lane's height: two levels of about 24 px, for the 8 layers a
      loop can hold.
    - A layer being recorded is a dashed red box after the others, spread
      over the loop's length, and fills red up to its red playhead.
    - Each knob is a ring of 9 dots, 22 px across (20 px once boxes
      stack), with the layer's number in the middle. The dots light up to
      its volume. Dragging up turns it up, 100 px from 0 to 100; two
      fingers on the trackpad turn it too, and a double click sets it back
      to full. While it turns it glows, follows the hand rather than
      Rust's answer, and the right end shows "Vol 2" and its volume, until
      a moment after it stops. Holding it never takes the focus, so keys
      still play. Notes dim with their layer's volume but never quite
      vanish, and at 0 the number dims.
    - While Esc waits, every knob's number lights, the box that goes turns
      dashed red, and the right end says "Remove layer 3".
    - The snap switch sits at the right end, under the loop's length,
      styled like the Sound button's wave: "Snap", then "on" in lavender
      or "off" in grey.
      It is always shown, so snap can be set before recording, and a click
      changes a playing loop at once. A key for it may come later.
  - Messages are typed out in the top bar, after the title, with the
    blinking cursor as before. A long one wraps onto a second line inside
    the top bar, and past that is cut short. They never squeeze the
    buttons.
  - Where the beat is: after each chunk of sound the engine shares how
    many samples into the count-in, the recording or the repeat playing
    now the looper is, next to its state. Rust turns that into beats at
    the tempo (`beats_in`). Rust reads the two one after the other, so
    right as the loop closes it can see the new state with the old place;
    every change is on a bar line, so the place within the bar is the same
    either way, and while looping Rust wraps it into the loop's length.
  - The loop's notes: the looper sends Rust each change to them through a
    second mailbox, the other way from the first: a note started, a note
    ended, the loop closed and kept only its first notes, the loop was
    cleared, or a layer started, stopped, was dropped or was removed. Each
    change says which layer. Rust applies them in order to its own copy
    each time the page asks, and sends the notes in beats. The mailbox
    holds 4,096 changes; Rust empties it every 50 ms while the looper is
    busy, so it never fills.
  - While looping, Rust asks the engine where each time around plays the
    notes (`jello_engine_plan_loop`, the same function the looper plays
    by) and sends those, so the lane draws every note where it is heard.
    While recording, it sends them as played.
  - The page asks Rust again every 50 ms while the looper is busy. In
    between, like the tape's playhead, it counts on from Rust's last answer
    by its own clock every frame, at the tempo. It also starts the loop
    over by itself, and holds the count-in on beat 4 until Rust says
    recording has started.
  - Esc says "clear" while there is something to clear. `-` and `=` say
    "slower" and "faster".
  - The snap switch: Rust has a `switch_snap` command and says whether snap
    is on (`snap`). A click on the switch sends `switch_snap` and draws
    Rust's answer.
- **Built in slices,** each explained and approved before it is written:
  1. The clock and the click. Done, and the tick was kept by ear as it
     first was. Right Shift turned the click on and off until slice 2.
  2. Record and loop, and Esc. Done.
  3. Snap to beat and its switch. Done, with the lane rebuilt to ADR 0025.
  4. Layers, with Esc removing one layer and a volume knob on each
     ([ADR 0026](adr/0026-layers.md)). Done.
  5. Play and pause, for song files
     ([ADR 0038](adr/0038-song-files.md)). Done: see
     [play and pause](#play-and-pause).
  Each slice adds its own placeholders.

## Tracks and sections

[ADR 0045](adr/0045-tracks-and-sections.md): several instruments in one
song, and the song built from sections in order. Roadmap step 5.

- **Tracks.** A song has up to 9. A track is an instrument: one sound of
  its own, either a whole sound profile (oscillators, sample instruments,
  filter, envelopes, LFOs, connections, glide) or a drum kit with its
  pads, and a volume from 0 to 100. A track with a kit is a drums track.
  Its name follows its sound (a preset's or an instrument's name), or
  "Track 3" with nothing better, and can be renamed. The Sound panel
  edits the picked track's sound.
- **Picking and making.** Left Cmd and 1 to 9 (left Alt on Windows) picks
  that track. With no such track, it makes the next one, in the marked
  starting sound, and picks it: numbers never leave gaps, so left Cmd + 7
  with two tracks makes track 3. A new song starts with track 1. Clicking
  a tile in the track row picks it too. Notes held while the track changes
  finish on their old track. Removing a track is done on screen.
- **Drum mode follows the track.** Picking a drums track switches the
  letters to drums; picking another switches them back. Right Option
  (Caps Lock on Windows) jumps to the drums track used last, and again
  back to the track it came from. DRUMS shows in the top bar while a drums
  track is picked. Drums never take a section's key shift.
- **Layers.** Each track holds up to 8 loop layers, which play in its
  sound. Right Shift records on the picked track; Esc, and Esc with a
  number, removes the picked track's layers. There is one loop for the
  song: one tempo and one count-in, and every layer keeps its own length
  ([ADR 0042](adr/0042-independent-layer-lengths.md)). The looper lane
  shows the picked track's layers.
- **Sections.** A section is a named set of layers that play together,
  across every track, for a number of bars, starting at one time around
  the loop. It has its own tempo (the song's to start) and key shift, from
  12 half steps down to 12 up (0 to start). Its details name the key it
  plays in with the shift (C major shifted 2 up plays in D major); the
  progression's chord names stay in the song's key. Left Cmd + Return (left Alt + Return on Windows) saves the layers playing
  now as a new section at the end, "Section 1" and so on, and the sections
  lane's button does the same. Left Cmd + Delete removes the last section.
- **Arrangement.** The song is its sections in order, and one section can
  be used more than once, so changing a layer changes every use. Playing
  the arrangement plays the sections in turn; the looper still jams as
  before. Clicking a section turns its layers on in the looper, at its
  tempo, to change it, and its details save it again. Its key shift and
  automation are heard when it plays as a section. While the arrangement
  plays the loop is put away, since both use the same layer slots, and it
  comes back paused once the arrangement stops.
- **Keys light as it plays (2026-11-12).** With the lane's Keys switch on,
  the keyboard lights the picked track's keys as its loop plays, and as the
  sections play too: the lane stays up while they play so the switch is
  there, and picking another track lights that one. Notes that start
  together light the key that plays them all, or else each note's own key;
  a note no key plays now lights nothing. Rust sends the presses sounding
  now (`song_presses`, `Player::presses_at` in `arrange.rs`).
- **Automation.** A section can move any number of values, each from a
  start to an end in a straight line across the section: a track's volume,
  any of its sound settings, or the tempo. The same start and end holds a
  value for the section. LFOs and connections move a value from where
  automation puts it. After the section, the value goes back to the
  track's own. Mixer values join in step 6; curves are a todo.
- **Compose screen.** Under the progression lane, a sections lane: one
  block per use of a section, in order, with its name, bars, and tempo or
  key shift when they differ, and a play button for the arrangement. With
  a dashed plus after the last block saves the loop as a section, off while
  there is no loop. Clicking a section opens its details in a rail on the
  left (2026-12-22):
  each track with its layers on or off, its bars, tempo and key shift, and
  its automation; clicking it again, or Esc, brings them back. The lane reorders, reuses and
  removes sections by clicking, like the progression's blocks. Just above
  Record loop, the track row: a numbered tile per track with its name, the
  picked one lavender, a drums track showing its kit, and a faint x that
  removes it (none on the only track, dimmed while recording); at its
  right end the picked track's volume (white dots, click or drag in 5%
  steps, or type the number). Tiles shrink and cut long names with 9
  tracks.
- **Agent.** `jello_tracks` makes (an instrument or drums track), picks,
  names, sets the volume of and removes tracks. `jello_arrange` takes the
  same edits as the lane and details (save, save again, open, rename,
  bars, tempo, key shift, layer, automate, stop automating, move, use
  again, remove a use, play, stop). `jello_sound`, `jello_drums`,
  `jello_looper` and `jello_notes` take a track number, the picked track
  when left out, and leave the pick as it was; pressing keys records on
  the picked track only. `jello_look` has `tracks` (each with its name,
  kit, volume and layer count) and `sections`. Undo keeps the song file's
  text, so tracks and sections come back too.
- **Song files.** The one-sound format is dropped, not converted (only a
  sample song used it). After the single values and `chords`, `picked` is
  the picked track's number and `[loop]` keeps `bars`. Each track is a
  `[[track]]` with `name`, `volume`, its sound under `[track.sound]` or its
  kit under `[track.drums]`, and its layers as `[[track.layer]]`, written
  as layers are now. Each section is a `[[section]]` with `name`, `bars`,
  `tempo`, `key_shift`, a `layers` list of `{ track = 1, layer = 2 }`
  pairs, and an `automation` list of entries like
  `{ track = 1, value = "filter cutoff_hz", from = 200, to = 8000 }`.
  Values are named as `jello_sound` names them in its answers ("volume",
  "glide_ms", "lfo 1 depth"), and the tempo is
  `{ track = 0, value = "tempo", ... }`. A track also keeps `preset`, the
  preset its sound came from. `arrangement` lists the sections' names in
  order, so names are unique.
- **Rust.** `tracks.rs` keeps the tracks, the picked one and the drums
  track used last; each track has its own sound profile. Keys: left Cmd
  with a number, Return and Delete, and right Option jumping. `arrange.rs`
  turns the arrangement into timed engine messages: each section's layers
  expanded on their cycles (`layer_cycles.rs`), shifted by its key, timed
  by its tempo and tempo automation in samples, and each automated value
  sent as a step every 10 ms, which the engine's existing glides smooth.
  Render WAV, the one WAV button (since 2026-10-25), renders the
  arrangement to Music/Jello/Renders, or with no sections one cycle of the
  loop with every track; with neither it says "record a loop or save a
  section first". The transport's Export WAV and the middle C test tone
  are gone; the transport keeps that room free for more lamps like Vibrato
  and Glide.
  Both renders first throw away 20 ms of silence, so track volumes have
  eased to where they were set and a muted track is never heard.

### Tracks in the engine

Approved.

- **Tracks.** The conductor holds 9 tracks, made when the engine is made,
  so the audio thread never allocates. A track is a `Synth` as now: 32
  voices, its sound, its routing list and LFOs, and its drum kit, which
  only a drums track uses. So 288 voices exist; a silent voice costs
  nothing. Each track has a volume that eases over 10 ms, so it never
  clicks.
- **Messages carry a track.** Every note and sound message, and every C
  API function that sends one, gains a track number from 0 to 8. Rust
  sends live notes to the picked track. A track number out of range is
  ignored, like other values today.
- **Mixing.** Each track renders into its own buffer, set aside when the
  engine is made, is turned up or down by its volume and added to the
  sum. The click goes on top. Step 6's mixer took this over
  ([Mix](#mix-in-the-engine)).
- **The looper.** A layer belongs to a track and plays on that track's
  synth, in a slot of its own there (0 to 7), so up to 72 layers. Each
  live note says its track, so a layer records the notes of the track it
  was started on. Removing, volumes and playing go by track and layer.
  The loop holds 16,384 notes, and its mailboxes grow to match, as does
  `layer_cycles.rs`'s limit.
- **The sequencer** (`sequencer.*`, new): plays timed messages, each an
  ordinary engine message with the sample it is due on. Rust keeps it
  about 2 seconds ahead through a mailbox of 8,192, so a song of any
  length never needs all its notes in memory at once. The conductor plays
  each message on its exact sample, rendering up to it first, as it does
  for loop notes. It tells Rust how far it has played, like the song
  player. An offline render is fed the same way between its chunks, so
  the same song always gives the same audio.
- **The song player** for Compose's progression stays as it is.

### Build slices

1. The engine's tracks: track numbers on every message, 9 synths, track
   volumes, the looper's layers by track. One track shows, so everything
   works as today.
2. Tracks in Rust, keys and the song file, drum mode following the track,
   the track row, and the Sound panel per track.
3. The sequencer, and `arrange.rs` playing an arrangement.
4. Sections: saving, the sections lane and details, tempo, key shift and
   automation, and Render WAV of the arrangement.
5. `jello_tracks`, `jello_arrange`, and track numbers on the other tools.

All five are built. Todo: moving the tempo slider while the arrangement
plays isn't handled yet.

Tests check that tracks never hear each other's notes or sounds, track
volumes, layers by track, the sequencer playing messages on their samples
and the same audio twice, the arrangement's timing across tempo changes and
ramps, key shifts skipping drums, automation steps, the song file keeping
every track and section, and the keys.

## Mix

[ADR 0046](adr/0046-the-mix.md). Roadmap step 6. The C++ design and the
Mix panel's mockups come next, each approved before it is built.

- **A track's effects.** Each track has up to 8 effect slots. Any effect
  goes in any slot, in any order, and one kind can be used twice. The
  sound runs through the slots from the top down. Decided 2026-10-25.
- **Send buses.** A song has up to 4 buses, shared effects such as one
  reverb for every track. Each bus has the same 8 free slots as a track.
  Each track sends 0 to 100% of its sound to each bus, after its volume,
  so a quieter track sends less. A new song has no buses. Decided
  2026-10-25.
- **The master.** Every track and bus meets in the master, which has its
  own 8 free slots and then a limiter that is always last and cannot be
  removed. It replaces the soft clip, so the sound still never clips. Each
  song sets the limiter's input boost and ceiling; a new song starts at a
  -1 dB ceiling with no boost. Decided 2026-10-25.
- **Sidechain.** Any effect that reacts to loudness (compressor, gate,
  dynamic EQ, the filter's envelope follower) can listen to another track
  or a bus, as it sounds after that source's effects, instead of its own
  input. A track never listens to itself, and loops are refused. Decided
  2026-10-25.
- **First effects.** v1 builds a core set: EQ, compressor, gate,
  saturation, chorus, delay, reverb, filter and volume shaper, plus the
  master's limiter. The rest of the catalog comes in later batches, one
  artist's sound at a time. Decided 2026-10-25.
- **What moves effects.** A track's effect settings are targets of its own
  LFOs and connections. Each bus and the master get 8 LFOs and a routing
  list of their own. Section automation reaches every effect setting.
  Decided 2026-10-25.
- **Screen.** A Mix button beside Sound in Compose opens a Mix panel in
  the tape's slot, like the Sound panel; the keyboard stays. While Sound
  or Mix is open the track row and the record bar step aside, so the panel
  fits a laptop screen (picked 2026-11-04). Its look gets
  a few mockups first. Decided 2026-10-25. Frame picked 2026-11-03: levels
  and one strip. On the left, every track, bus and the master as a thin
  strip with its meter, volume and pan; a click picks one, as left Cmd and
  a number pick a track. In the middle, the picked strip's 8 slots, top to
  bottom. On the right, the open effect in the Sound panel's look. Turned
  down: a board of every strip whose effect replaces it, and one strip at a
  time with buses and master as tabs. The chain's last row, Out (picked
  2026-11-03), is where the sound leaves: it reads the volume, pan and
  sends, and a click opens them on the right in an effect's place. A bus's
  Out holds its volume and pan, the master's its limiter. Turned down:
  pan and sends always under the chain, which leaves no room for 4 buses.
  Effect pages, each in the Sound panel's look (a drawing with squares to
  drag, dot rows, arrow keys). Approved 2026-11-03, dynamics: the
  compressor draws input against output with a square at the threshold
  and a meter of how far it turns down; the gate draws the drop by its
  range below the threshold, with a dot when open; the master's Out
  draws the last 4 s of peaks against the limiter's ceiling, with what it
  cut faint, and reads loudness in LUFS and true peak. Approved
  2026-11-03, tone: the EQ draws its curve from 20 Hz to 20 kHz with a
  numbered square per band, and tiles 1 to 8 under it pick a band (dim
  when off); the filter draws its curve with one square for cutoff and
  resonance and a faint curve where loudness takes it; saturation draws
  input against output, bending harder with drive, and its output is
  either matched to the input's loudness or set. Approved 2026-11-03,
  time and movement: the chorus draws one wobbling line per copy; the
  delay draws its echoes as bars bouncing between left and right, each
  quieter, with a square on the first; the reverb draws the gap before
  the room answers and the tail dying away, with Room, Hall and Plate
  as starting points and Freeze; the volume shaper draws volume over its
  cycle with squares to drag, a click on the line adds one (up to 16)
  and a double click removes one. Built 2026-11-03
  (`ui/MixPanel.svelte`).
- **Agent.** One `jello_mix` tool edits slots, buses, sends, sidechain
  and the master, like `jello_sound` for sound. Listening gains loudness
  in LUFS and true peak. Decided 2026-10-25.

### Mix in the engine

Designed in three parts, each approved before the next: the structure, each
effect's settings, then what moves them and the C API.

**Part 1: the structure.** Approved 2026-10-25.

- **Chains.** A chain is 8 slots, each empty or holding one effect, and
  the sound goes through the slots in order; an empty slot passes it on
  untouched. There are 14 chains: one per track (9), one per bus (4) and
  the master's. All are made when the engine is made.
- **Effects are made off the audio thread.** A delay or a reverb needs
  memory for its echoes, too much to set aside for all 112 slots. So
  putting an effect in a slot makes it on the thread that sends the
  message, and the message carries it to the audio thread, which swaps it
  in. The effect it replaces goes back through a mailbox of its own, and
  the sending thread frees it on its next call. The audio thread still
  never allocates or frees.
- **A track's strip.** Each track renders into its own buffer as now,
  then: its chain, its volume (easing over 10 ms as now), and a new pan,
  from fully left to fully right, at equal loudness (a sound panned to
  one side keeps its loudness). Then it is added to the master's input,
  and to each bus's input at its send, from 0 to 1, which eases like the
  volume. Sends come after the volume and pan.
- **A bus's strip.** The sum of what the tracks send it goes through its
  chain, then a volume and a pan of its own, and into the master's input.
- **Sidechain order.** A chain that listens to another hears that
  source's sound after its chain and strip, from the same stretch of
  samples, so it never lags. So the engine runs the chains in an order
  where every source comes first. Rust works the order out, refuses
  loops, and sends it; a track may listen to tracks, a bus to tracks and
  to buses before it in the order, and the master to anything.
- **The master.** Its input goes through its chain. The click is added
  next, then the limiter, which takes the soft clip's place as the last
  step before the speakers or the WAV. So the click never clips either.
- **No delay on tracks.** No track or bus effect may hold the sound back
  (no lookahead), so tracks never drift apart and live keys stay instant.
  Only the master's limiter looks ahead, by 1 ms, and only in WAV renders,
  which trim that 1 ms off; live it catches peaks at once, so every sound
  stays on its exact sample. Decided 2026-10-25.
- **Cost.** A chain with nothing in it costs nothing, and a silent track
  still runs its effects, so reverb and delay tails ring out. The system
  check grows to time a full mix.

**Part 2: each effect's settings.** Approved 2026-10-25.

Every effect has an on switch (off passes the sound untouched, crossfading
over 10 ms) and its settings below, each a number in a range. A newly
placed effect starts where it changes little, so you hear it come in as
you turn it up; delay, reverb and chorus start fully wet on a bus and at
30% elsewhere. These are starting points only: every value is the song's.
"Listens to" is the sidechain: its own input, a track or a bus.

- **EQ.** 8 bands. Each: on, shape (low cut, low shelf, bell, high
  shelf, high cut, notch), frequency (20 Hz to 20 kHz), gain (-24 to
  24 dB, for shelves and bells), width (Q, 0.1 to 18; for cuts, the slope:
  12, 24 or 48 dB an octave). Then an output gain, -24 to 24 dB. Starts
  with every band off.
- **Compressor.** Threshold (-60 to 0 dB), ratio (1:1 to 20:1, then
  limit), attack (0.1 to 100 ms), release (5 to 2,000 ms), knee (0 to
  24 dB, how gently it starts), makeup gain (0 to 24 dB), mix (0 to 100%:
  under 100% is parallel compression), listens to, and a low cut on what
  it listens to (20 to 500 Hz) so deep bass doesn't make it pump. Starts
  at 0 dB threshold, doing nothing.
- **Gate.** Threshold (-80 to 0 dB), range (how far down it closes, 0 dB
  to silent), attack (0.1 to 50 ms), hold (0 to 500 ms), release (5 to
  2,000 ms), listens to. Starts at -80 dB, always open.
- **Saturation.** Drive (0 to 36 dB), curve (soft like tape, warm like a
  tube, hard clip, or fold, which folds peaks back for a buzzy sound),
  tone (darker to brighter after it), output (-24 to 24 dB, or matched to
  the input's loudness), mix. Worked out at 4 times the sample rate so
  the added harmonics never fold back as harsh tones (aliasing). Starts at
  0 dB drive.
- **Chorus.** Copies (1 to 4), speed (0.01 to 10 Hz, or a cycle of 1/16 to
  32 beats), depth (0 to 100%), delay (1 to 40 ms; short with feedback is
  a flanger), feedback (0 to 95%), spread (how wide the copies sit, 0 to
  100%), mix.
- **Phaser** (2026-12-22). 2 to 12 stages, every two carving one notch; speed
  as the chorus's; depth (all of it is two octaves either way), center (50 Hz
  to 10 kHz), feedback (0 to 95%), spread, mix. Starts at 4 stages, 0.5 Hz,
  half deep, 800 Hz and half mixed, on a bus too, where the notches are
  deepest.
- **Flanger** (2026-12-22). Speed as the chorus's, depth, delay (0.1 to 20 ms),
  feedback (-95 to 95%, hollow below 0), through zero, spread, mix. Through
  zero makes the dry sound as late as the middle of the swing, so the copy
  overtakes it as two tape machines do: the one setting that breaks "no
  delay on tracks", by at most 20 ms and only when switched on. Starts at
  0.2 Hz, 70% deep, 3 ms, 30% feedback and half mixed.
- **Delay.** Time for left and right, each 1 to 8,000 ms or 1/16 to 16
  beats (dotted and triplet values too), linked or apart; ping-pong;
  feedback (0 to 100%); low cut and high cut on the repeats (each repeat
  gets darker or thinner); wobble (tape wow, depth and speed); grit
  (saturation on the repeats, 0 to 100%); duck (the repeats quieten while
  the dry sound plays, 0 to 100%); mix. Never longer than 8 s, so a slow
  tempo in beats stops there.
- **Reverb.** One algorithm (a feedback delay network: many delays
  feeding each other, the usual way to build a room). Size (0 to 100%),
  decay (0.1 to 30 s), pre-delay (0 to 500 ms, the gap before the room
  answers), damping (high cut on the tail, 1 to 20 kHz), low cut (20 to
  1,000 Hz), diffusion (how fast echoes smear into a wash, 0 to 100%),
  modulation (slow wobble in the tail for a lush sound, 0 to 100%), width
  (0 to 100%), freeze (holds the tail forever), mix. Room, hall and plate
  are starting points of these; spring and shimmer come in a later batch.
- **Filter.** Type (low-pass, high-pass, band-pass, notch), slope (12 or
  24 dB an octave), cutoff (20 Hz to 20 kHz), resonance (0 to 1), drive (0
  to 100%), and an envelope follower: amount (-8 to 8 octaves, how far
  loudness opens or closes the cutoff), attack, release, listens to. Then
  mix. LFOs move it through connections (part 3). Starts open.
- **Volume shaper.** A volume curve repeating every 1/16 to 16 beats, on
  the beat: up to 16 points, each with a place in the cycle, a level (0 to
  100%) and a bend into the next (-1 to 1), then depth (0 to 100%, how
  much of the curve is heard). Starts as the classic pump: down at each
  beat, back up by half way, at 0% depth.
- **Limiter** (master only, always last). Input boost (0 to 24 dB),
  ceiling (-12 to 0 dB), release (1 to 1,000 ms). In WAV renders it looks
  1 ms ahead; live it turns down at once. It checks peaks at 4 times the
  sample rate, so even the peaks between
  samples stay under the ceiling (true peak). Starts at no boost, -1 dB,
  100 ms.

The compressor, gate and limiter report how far they turn the sound down,
for meters on the Mix panel.

**Part 3: what moves them, and the C API.** Approved 2026-10-25.

- **Chains by number.** 0 to 8 are the tracks, 9 to 12 the buses and 13
  the master.
- **Gliding values.** Every number an effect has glides to a new value
  over 20 ms, so automation's 10 ms steps and the LFOs' 32-sample moves
  never crackle. A delay's time slides like tape over 100 ms (the repeats
  bend in pitch, as on a real tape delay), and a reverb's size over
  200 ms. Choices (a shape, a curve, a type) and switches move in whole
  steps, crossfading over 10 ms.
- **LFOs and connections.** A new target, "effect", with a slot and one of
  that effect's values, moved by an amount in the value's own units. Only
  LFOs that run for every note (in Hz or beats) move effects, since an
  effect hears all notes at once; other sources on an effect do nothing,
  and the panel won't offer them. A track's effects use the track's own 8
  LFOs and 64 connections. Each bus and the master get their own, sent
  with chain numbers 9 to 13 in the same LFO and connection functions.
- **Automation.** Effect values, pan, sends, a bus's volume and pan, and
  the limiter join what a section can automate, sent as steps every 10 ms
  as now.
- **The C API**, alongside the existing functions:
  - `set_effect(chain, slot, kind)`: puts a new effect, at its starting
    values, or none, in a slot. It is made on the calling thread, and
    returns false and sends nothing if the mailbox is full. Effects it
    replaced are freed on later calls.
  - `move_effect(chain, from, to)`: moves a slot's effect, tail and all,
    shifting the slots between.
  - `set_effect_on(chain, slot, on)` and `set_effect_value(chain, slot,
    value, number)`, with the values named per effect
    (`JELLO_EQ_BAND_1_FREQUENCY` and so on). "Listens to" is a value too.
  - `set_track_pan(track, pan)`, `set_send(track, bus, amount)`,
    `set_bus_volume(bus, volume)`, `set_bus_pan(bus, pan)`,
    `set_limiter(boost, ceiling, release)`.
  - `set_chain_order(order)`: the order the chains run in, for
    sidechains.
  - `gain_reduction(chain, slot)`: how far that effect, or the limiter,
    turned the sound down in the last chunk, in dB.
  - Out-of-range numbers are ignored, as now. Every value, pan, send,
    volume and on switch can be timed for the sequencer; placing, moving
    and ordering effects never are.
- **Build slices**, each listened to by you before the next:
  1. The structure: pan, sends, buses and the limiter in place of the
     soft clip (`mixer.*`, `limiter.*`). Built 2026-10-25. Chains,
     placing and freeing effects come with the first effects in slice 2,
     and chain order with sidechain in slice 3, so each is tested with
     something real. Renders for listening use the lookahead too, so the
     agent measures what the WAV holds.
  2. EQ, filter and saturation. Built 2026-10-25: chains (`chain.*`),
     effects made off the audio thread and freed by the sender
     (`effect.*`), `eq.*` on `biquad.*`, `filter_effect.*` on the voices'
     state variable filter, and `saturation.*`. An EQ band's width and
     slope are two values (`JELLO_EQ_BAND_WIDTH`, `JELLO_EQ_BAND_SLOPE`),
     the panel shows one by shape. Saturation's 4x runs through Butterworth
     filters (IIR), so it holds nothing back. Placing an effect swaps it in
     at once; to remove one without a jump, switch it off first.
     Todo from listening: a new effect glides from its starting values to
     the ones set right after, and matched saturation's loudness meters
     start empty, so its first 300 ms wobble. An effect that has not
     played yet should jump straight to its values, and match should start
     even. Fold at high drive makes tones too high for 4x, which fold back
     as metallic noise; try more oversampling for fold.
  3. Compressor, gate and volume shaper, with sidechain. Built
     2026-10-26: `compressor.*`, `gate.*`, `volume_shaper.*`, and
     `listener.*` for "listens to". The compressor reads peaks after its
     low cut, holds the reduction at each peak, lets it fall over the
     release and follows it over the attack; its ratio's limit is the
     number 0, and a new one is 4:1, 10 ms, 100 ms, no knee. The gate opens
     and closes in straight lines, never closes at its lowest threshold, is
     silent at its lowest range (-80 dB, read as 80 dB down), and starts at
     1 ms, 20 ms hold, 100 ms. The volume shaper's values are numbered like
     the EQ's (point * 3 + place, level or bend, then cycle, depth and how
     many points); a bend b turns a share t of a segment into t to the
     power 8^-b; a place under the one before counts as that one; the
     volume heard moves all the way in 1 ms at the fastest, so steps never
     click; the cycle changes in a step. "Listens to" is -1 for its own
     input or a chain's number, and the filter's is its value 9; the
     engine refuses a chain itself, the master, and a bus for a track.
     `set_chain_order(order, 13)` takes the tracks first; a source that
     runs later is heard as silence. `gain_reduction(chain, slot)` reads
     the compressor and gate. Rust works out the order, refusing loops,
     with `mix.rs` in slice 6.
  4. Chorus, delay and reverb. Built 2026-10-26: `chorus.*`, `delay.*`,
     `reverb.*`, all reading `delay_line.*`, which reads between samples
     on a 4-point Hermite curve. `make_effect` now knows whether the
     chain is a bus, so these start fully wet there and at 30% elsewhere
     (`JELLO_EFFECT_START_MIX_PERCENT`). The chorus reads one line of
     both speakers together; each copy's lateness swings by the depth's
     share of the delay, at most 90%, a sine either at its speed or on
     the beat (`JELLO_CHORUS_ON_BEAT` with a cycle in beats); copies sit
     at equal loudness across the spread and are evened out by how many
     play. A new chorus is 2 copies, 0.8 Hz, 0.25 deep, 7 ms, fully
     spread. The delay has a time a side in ms and in beats, one switch
     for which is heard (`JELLO_DELAY_ON_BEAT`), and starts at half a
     beat, linked, 35% feedback. Its first piece starts right on its
     times; after that a time slides there over 100 ms. The cuts, then
     grit, are on every echo, so each repeat goes through them again;
     wobble only ever makes echoes later (up to 5 ms); duck follows the
     dry sound's peaks (5 ms up, 250 ms down) and ducks fully at -24 dB;
     past 2.0 what goes round is rounded off, so full feedback never runs
     away. The reverb: 8 delays from 53.1 to 97.3 ms at full size and 15%
     of that at none, mixed by a Hadamard matrix; each loses its share of
     60 dB per time round; damping is a one-pole high cut per delay; 4
     all-passes a side for diffusion (up to 0.7); modulation swings each
     delay up to 0.8 ms at its own slow speed; the low cut is on what
     comes out. A new reverb is half size, 1.5 s, 8 kHz damping, 0.7
     diffusion, 0.3 modulation, full width.
  5. LFOs, connections and automation on effects. Built 2026-10-26: the
     target `JELLO_TARGET_EFFECT` with a slot and a value in
     `JelloConnection`, any amount up to 20,000 in the value's units.
     `Routing` works out each connection's move every 32 samples, only
     from shared LFOs in Hz or beats (scaled by one too, or not at all);
     the mixer now renders in pieces that end on those samples and moves
     each chain's effects where a piece starts a block. Each effect gives
     its values' ranges (`ValueRange`, which now also checks them) and
     what each is set to (`Effect::value`); the chain keeps those as the
     base, adds the moves, keeps them in range, rounds whole ones, and
     sets them back once no longer moved. "Listens to", slopes and a
     compressor at its limit never move. A new effect in a moved slot is
     moved too; a moved effect leaves its moves in the slot. Each bus and
     the master have their own `Routing`, sent with chain numbers 9 to
     13 to `set_lfo` and `set_connection`. Automation needed nothing new:
     every effect value was already timed.
  6. Rust, the song file, `jello_mix`, and loudness and true peak in
     listening. Built 2026-10-27; effect modulation extended 2026-10-30:
     - `effects.rs` copies each effect's values from the engine: number,
       word, range and start. Shares are written in percent, choices as
       words ("low-shelf", "tape"), switches as true or false, a
       compressor at its limit as "limit", and "listens to" as "own",
       "track 2" or "bus 1".
     - `mix.rs` keeps the song's mix (a strip per track: pan, sends,
       slots; the buses; the master's slots and limiter) and sends every
       change on. It checks "listens to" (a track hears only tracks, a
       bus tracks and buses, the master anything, and never a loop) and
       works out the chain order. Removing a track or bus moves the later
       ones down and points their listeners along; one that heard the
       removed one hears its own input again. A new effect sends only
       the values that differ from its start, so the mailbox never
       fills.
     - The song file (`mix_file.rs`): see [song files](#song-files).
     - `jello_mix` (`mix_tool.rs`): look, describe, effect, move, on,
       set, pan, send, add_bus, remove_bus, name_bus, bus_volume and
       limiter, plus lfo, connect and disconnect for effect movement.
       A set checks every value first and refuses them all if
       one is wrong. `jello_look` gains a `mix` part.
     - Effect connections belong to the song's mix, not to presets. A
       track shares its 8 sound LFOs and 64 routing slots with its effects;
       a bus and the master each have 8 LFOs and 64 slots of their own.
       A preset replaces the track's LFO settings while preserving effect
       connections. If the preset's sound connections and those effects
       would exceed 64 slots, it is refused before anything changes.
       Ordinary sound connections keep their indices; effect connections
       fill the unused indices in order. A connection with a source still
       occupies its slot even when its amount is zero. If its source or
       scaling LFO becomes per-note or runs in presses, the connection stays
       saved but is inactive until that LFO is shared in Hz or beats again.
       Mix inspection gives the reason while it is inactive.
       Effect connection amounts use the target's usual units, with percent
       values expressed in percentage points. The song keeps native engine
       amounts; inspection uses the current slot's value and reports the
       native amount if the slot has no movable target. Replacing an effect
       can therefore change the displayed unit while leaving the amount sent
       to the engine unchanged.
       An edit or preset that changes which ordinary connection slots are
       occupied checks the combined limit, then stops a playing arrangement
       before applying the change. Edits that keep the same occupied slots
       leave the arrangement playing.
     - Listening (`loudness.rs`): `lufs`, integrated as BS.1770-4 and EBU
       R 128 measure it (K-weighting, 400 ms blocks every 100 ms, gates at
       -70 LUFS and 10 LU below), and `true_peak_db`, read at 4 times the
       sample rate through a 12-tap windowed sinc. `limiter_reached`
       uses the song's own ceiling.
     - Section automation (`mix_automation.rs`) moves a track's "pan",
       "send 1" and "effect 2 mix", and with no track, like the tempo,
       "bus 1 volume", "bus 1 pan", "bus 1 effect 1 decay_s", "master
       effect 1 mix" and "limiter boost_db". Effect values move in the
       units the file writes; switches, choices, slopes and "listens to"
       don't move.
     - Todo: Removing a bus doesn't yet
       renumber section automation that names a later bus. A fresh
       compressor, gate or filter now settles its listener on the selected
       source; its targeted regression checks pass.

     Then the Mix panel, after its mockups.
- **Tests** check that empty chains leave the sound as it was, that the
  limiter never passes its ceiling, peaks between samples included, that
  a sidechain hears its source from the same samples, that replaced
  effects are freed, that the same song renders the same audio twice, and
  each effect against what it should measure: an EQ band's gain at its
  frequency, a compressor's gain reduction at its ratio, a delay's echo on
  its exact sample, a reverb's decay time, a gate closing.

### Effects catalog

Research from 2026-10-25 on what effects exist, as the menu the slots can
draw from. Which ones v1 builds is a later decision. Every effect is our
own code ([ADR 0019](adr/0019-instruments-built-from-scratch-no-guitar.md));
other programs are only for ideas.

- **EQ and filters** (shape which pitches are loud).
  - Parametric EQ: bands that raise or cut around a frequency (bell),
    everything above or below one (shelf), or remove the lows or highs
    (cut). The effect used most in mixing.
  - Graphic EQ: many fixed bands, each a slider.
  - Dynamic EQ: a band that only cuts when its frequencies get too loud.
  - Mid/side EQ: separate EQ for the middle and the sides of the stereo
    picture.
  - Filter: the synth's filter types as an effect, moved by an LFO or by
    how loud the sound is (an envelope follower, which turns loudness into
    a moving value).
  - Comb filter: very short repeats that give a metallic, tuned ring.
- **Dynamics** (control loud and quiet).
  - Compressor: turns the sound down when it goes over a threshold, so
    loud and quiet moments sit closer together. A sidechain input lets
    another track's sound drive it (the kick ducking the bass).
  - Glue (bus) compressor: a gentle compressor on a group of tracks so
    they sound like one.
  - Parallel compression: a heavily squashed copy mixed under the dry
    sound, for punch that keeps its hits (used on Ado-style rock).
  - Multiband compressor: compresses lows, mids and highs separately. Its
    upward and downward "OTT" setting, popular in EDM, makes quiet details
    loud and flat sounds lively.
  - Limiter: a hard ceiling the sound never passes; the master's last step.
  - Gate and expander: silence or lower the sound below a threshold.
  - Transient shaper: turns up or down just the attack (the first hit) or
    the sustain (what follows), without a threshold.
  - Volume shaper: a drawn volume curve repeating each beat, the simplest
    way to the "pumping" sidechain sound.
- **Distortion and colour** (add harmonics, warmth or grit).
  - Saturation: soft, warm overdrive like tape or tubes.
  - Overdrive, distortion and fuzz: from crunchy to fully broken up.
  - Waveshaper: bends the wave by a drawn curve.
  - Bitcrusher and downsampler: fewer bits and a lower sample rate, for
    lo-fi digital grit (Massive Attack's dusty textures).
  - Tape: saturation plus wow and flutter (slow and fast pitch wobble)
    and hiss.
  - Vinyl: crackle and record-player wear.
  - Exciter: adds high harmonics so a sound reads brighter without EQ.
- **Modulation** (movement by a fast, repeating change).
  - Chorus and ensemble: slightly delayed, wobbling copies that thicken a
    sound; the classic partner of a supersaw.
  - Flanger: a very short sweeping delay, the "jet plane" whoosh.
  - Phaser: sweeping notches in the sound, a softer swirl.
  - Tremolo and auto pan: volume or left and right position moved by an
    LFO.
  - Vibrato: pitch moved by an LFO.
  - Rotary speaker: the spinning organ speaker (Pink Floyd's organ).
  - Ring modulator and frequency shifter: metallic, bell-like or
    inharmonic tones.
- **Time and space** (echoes and rooms).
  - Delay: repeats, synced to the beat or in ms; stereo and ping-pong
    (repeats bouncing between the speakers).
  - Tape and dub delay: echoes that darken, wobble and break up as they
    repeat (Pink Floyd, Massive Attack).
  - Filter delay: separate delays for the lows, mids and highs.
  - Reverb: the sound of a space. Room, hall, plate (a bright metal sheet)
    and spring (the twangy kind in amps).
  - Shimmer reverb: a reverb whose tail rises an octave, angelic pads.
  - Gated reverb: a big reverb cut off sharply, the 80s drum sound.
  - Convolution reverb: plays back a recording of a real space. Needs
    recordings (impulse responses) we make or may use.
- **Pitch and spectral** (change pitch or the sound's makeup).
  - Pitch shifter and harmonizer: the sound moved in pitch, or extra
    copies at chosen intervals.
  - Vocoder: one sound's shape on another's tone, the robot voice
    (Radiohead).
  - Resonator: tuned strings or objects that ring along with the sound.
  - Granular delay: the sound cut into tiny grains, each delayed and
    pitched, for clouds and textures.
  - Spectral freeze: holds one moment of the sound as an endless drone.
- **Glitch and rhythm**.
  - Stutter and beat repeat: a slice repeated in time with the beat.
  - Reverse: plays a slice backwards.
  - Tape stop: the sound slowing to a halt, or starting up.
  - Trance gate: the sound chopped on and off in a beat pattern.
- **Stereo and utility**.
  - Pan and balance, stereo width, mid/side, bass mono (lows kept in the
    middle), gain, phase flip, and Haas (a tiny delay on one side for
    width).
- **Meters** (measure, change nothing): loudness in LUFS, true peak,
  spectrum, stereo correlation (whether the two sides cancel in mono).

What the artists need, from [Sound](#sound): YOASOBI's pumping mix is
sidechain plus chorus on bright supersaws and a limiter; Ado needs
distortion and parallel compression; Pink Floyd tape delay, long reverbs
and a rotary speaker; Massive Attack lo-fi and dub delay; Radiohead
stutter, reverse, vocoder and granular.

A common master chain: corrective EQ, glue compression, tone EQ, width,
then the limiter, with meters after it. Streaming targets are about
-14 LUFS with true peak at or below -1 dB.

Sources: the Ableton Live 12 audio effect reference, the Bitwig and Surge
XT manuals, Vital's effect list, and mixing and mastering guides (Native
Instruments, Sage Audio, eMastered, Slate Digital).

## Sound

Jello is a flexible toolbox, not a genre machine: any instrument, any chain
of effects, anything can modulate or automate anything. Each artist's sound
becomes presets and templates built on top.

| Artist | Signature sound | What Jello needs |
|---|---|---|
| YOASOBI | Bright layered synths, piano, pumping mix | Supersaw, sampled piano, sidechain |
| Ado | Explosive vocals, fast rock arrangements, heavy distortion | Distortion, parallel compression, vocal doubling and harmonies, fast tempo and key changes |
| Pink Floyd | Spacey synths, repeating synth patterns, long echoes, organ, sound-effect loops, long songs | Analog-style synth with a step sequencer, tape delay, long reverbs, organ with a rotary speaker effect, loop playback |
| Massive Attack | Slow heavy beats, deep sub bass, dark dusty textures, dub echoes | Sampler that slices loops, swing, lo-fi effects, dub delay |
| Radiohead | Glitchy electronics, odd time signatures, processed vocals, gliding leads | Granular synth, stutter and reverse effects, vocoder, odd meters, glide, flexible modulation |

**v1 sound set:** subtractive synth (stacked detuned oscillators for supersaw,
filters, envelopes, LFOs, presets), sampler, EQ, compressor, reverb, delay,
saturation, sidechain, master limiter. Everything else arrives through the
artist sound studies.

Sampling other people's records is a copyright problem for anything published.
Use our own recordings or licensed sample packs.

### Presets

[ADR 0037](adr/0037-presets.md): a song's whole sound, saved by name.

- **Files.** `Music/Jello/Sounds/<name>.sound`, TOML, written by
  `src-tauri/src/sound_file.rs`: `tuning_hz` and `glide_ms`, then 3
  `[[oscillators]]`, `[loudness]`, `[filter]` (with `key_tracking`),
  `[filter_envelope]`, `[unison]`, `[vibrato_key]`, 8 `[[lfos]]` with all
  32 steps, and a `[[connections]]` for each one in use. Choices are words,
  the names the UI shows. Saving then reading gives back exactly the same
  sound.
- **Reading.** Starts from a new song's sound and takes what the text gives.
  Left out, the wrong sort, or an unknown word: a new song's value. Unknown
  names: skipped. Counts below 0 read as 0, fractions round. Out of range:
  kept until the song takes the sound, when the engine brings them in, as
  with any change. Each new connection entry includes its 1-based `index`,
  preserving gaps; older entries without it use their readable row's order.
  Mixed indexed and unindexed entries use the same fallback and conflicting
  or out-of-range indices are refused. Connections whose source or target
  Jello does not know are left out, and none listed means none. Text that
  is not TOML can't be read.
- **Sound packs (2026-12-22).** Jello comes with the 5 presets the player
  picked by ear from 31: YOASOBI Grand and Keys, Pink Floyd Organ and Bass,
  and Tame Impala Keys. The rest are in `archive/sounds`. Each is a plain `.sound` file in `src-tauri/sounds/`,
  built into the app by `src-tauri/src/sound_packs.rs` and saved into the
  Sounds folder at start unless the player has a preset of that name. A
  preset is one track's sound, so echoes and reverb stay in Mix. Tests
  check every value is in range and every connection reads.
- **Names.** Spaces at the ends are left off. Letters, numbers, spaces, `-`
  and `_`, 1 to 40 of them; never CON, PRN, AUX, NUL, COM1 to 9 or LPT1
  to 9 in any case. Saving under a name that differs only in case replaces
  that preset and keeps its name.
- **Page.** The [Instruments page](#instruments-page) shows them beside the
  recordings. The one the song sounds exactly like is lit: Compose remembers
  the profile right after loading or saving and compares
  (`Composer::lit_preset`), so changing a value back lights it again.
- **Typing.** While a text field has the focus, keys go to it and play
  nothing (`ui/main.ts`). Esc and Return leave the field. Let-gos still
  reach Rust, which ignores keys that started nothing.
- **Starting sound.** `starting_sound = "<name>"` in `settings.toml` in
  Jello's settings folder (on a Mac, `~/Library/Application
  Support/com.jello.app`). Each new song takes that preset as it is made
  ([song files](#song-files)); with none marked, or it gone or unreadable,
  it keeps a new song's sound. If the folders can't be found, Jello still
  opens.
- **Commands.** `save_preset`, `preset_name_problem` and
  `mark_starting_preset`; the files themselves in
  `src-tauri/src/presets.rs`. `SoundView.preset` names the lit tile.
- **Later.** Renaming and removing on the page. Song files write their
  sound the same way, under `[sound]`.
- Tests check the round trip, taking a sound setting every part of the
  song's, words in the text, only used connections written, missing, wrong-sort, unknown and out-of-range values, unknown
  connections moving up, the 64 limit, broken text, allowed and refused
  names, saving, listing order, hidden and other files, replacing in another
  case, unreadable files, names reaching outside the folder, the starting
  mark (one at a time, other settings kept, broken settings), the lit tile
  and its name reaching the screen, and the starting sound reaching the engine, or a new song's when its
  preset is gone, unreadable or unmarked.

### Instruments page

Built 2026-12-22: one place to pick any sound, `ui/SoundPicks.svelte`, the
sound panel's first page and the one it opens on.

- **Grouped by feel.** Ten columns side by side, all in view: deep, warm,
  dreamy, breathy, bold, bright, plucky, sparkly, punchy (the drums) and
  yours. `feels.rs` names the sounds of each. The order runs from dark to
  bright, by how sharp each one measured. A name it doesn't know is the
  player's own, under yours.
- **A tile each.** Saved sounds, kits and starters, and an instrument from the
  folder only when no saved sound has its name (`sound_picks.rs`).
- **A click plays it** on the picked track. Drums can't play on a notes track
  or notes on a drums track, so then it picks the track already called that,
  or makes one. A kit brings its choke groups, unless the player changed them.
- **Download in place.** A starter not fetched yet is dashed, in the place it
  will have. A click fetches it and the tile fills from the left; more clicked
  meanwhile wait their turn (`Starters` in `starters.rs`). Once there it is a
  tile like any other: a click picks it. Its size, license and credit show on
  hover. If it fails, the top bar says why in a few words, like "no
  connection", and the tile waits for another click.
- **Lit** is what the picked track plays (`ui/sound-picks.ts`). It breathes
  while it loads and turns red, saying why, when it can't be read. A file that
  is no sound file is dimmed.
- **Star.** On hover, it makes a saved sound the one new songs start with;
  again unmarks it.
- **Yours.** The first tile takes a name and saves the song's sound under it,
  replacing one called the same, and shows Rust's reason when a name is
  refused. The folder icon opens the Instruments folder.
- **The small lists** over an oscillator and on the Drums page use the same
  feels as words along the top (`ui/SoundInstruments.svelte`). The Drums page
  has only punchy and yours.
- **Commands.** `sound_picks`, `pick_sound`, `list_instruments`,
  `download_starter`; events `starter-download`, `starter-done` and
  `instruments-changed`.

## Song files

[ADR 0038](adr/0038-song-files.md): every song is a text file, saved as it
changes.

- **Files.** `Music/Jello/Songs/<name>.song`, TOML, written by
  `src-tauri/src/song_file.rs`. Single values first: `key` ("A minor",
  left out until one is picked), `tempo`, `snap` and `preset` (the preset
  the sound came from, if any). Then `chords`, one a line, like
  `{ chord = "Am", held_ms = 1250 }`, named for the key (Db in Db major,
  C# with no key) and read in either spelling, roots C3 to B3. Then
  `[loop]` with `bars`, and a `[[loop.layer]]` for each layer, oldest
  first, with `volume`, `playing` and its `notes`, like
  `{ note = "E4", start = 0, end = 0.5 }` in beats from the loop's start
  to a millionth, or "vibrato key" and "glide key" for those keys'
  presses. Then the sound, a preset's text, under `[sound]`
  ([presets](#presets)). Saving then reading gives back exactly the same
  song, and a loop opens on the very samples it was saved on. Since
  tracks, the sound and the layers belong to each `[[track]]`, and
  sections follow ([tracks and sections](#tracks-and-sections)).
- **Mix** (`src-tauri/src/mix_file.rs`, [Mix](#mix)). Each `[[track]]`
  says its `pan` and, with buses, `sends = [30, 0]`, one per bus; its
  effects follow its sound under `[[track.effect]]`. Each bus is a
  `[[bus]]` with `name`, `volume`, `pan` and `[[bus.effect]]`, and
  `[master]` holds `boost_db`, `ceiling_db`, `release_ms` and
  `[[master.effect]]`. An effect says `slot` (1 to 8), `kind` and `on`,
  then only the values that differ from a new one's. Reading keeps pan,
  sends and volumes in range, drops sends to buses the song lacks, skips
  effects with no slot, a used slot or an unknown kind, and makes a
  listener that may not listen, or would loop, hear its own input.
  Each place's `[[effect_link]]` groups hold a source, slot, numeric value,
  amount, direction and scaling source. Buses and master also hold
  their own `[[lfos]]` groups when changed. Invalid modulation or a track
  with more than 64 combined connections refuses the song before opening.
  Drum tracks keep their shared LFOs and ordinary sound connections under
  `[track.routing]`; older drum tracks without it use a new song's routing.
- **Reading.** Like a preset's. Left out or the wrong sort: a new song's
  value. A chord or note Jello can't read, or one that ends before it
  starts, is skipped, and so is a layer left with no notes. The tempo is
  kept from 40 to 240, a volume to 100; the first 8 layers of each track
  and 16,384 notes are kept. A loop needs bars and a layer with a note. Text that is not
  TOML can't be read.
- **Saving.** By looking, not by being told (`src-tauri/src/song_session.rs`):
  every 250 ms Jello writes the song out as text, and once that text has
  stayed the same for a second and differs from the one saved last, it is
  saved. So every change is caught, whatever command made it. A chord or
  loop note still held, and a layer still being recorded, are left out
  until let go. The text goes to a hidden `.<name>.song.saving` first,
  which then takes the song file's place, so a crash never leaves half a
  song. The song is saved once more as Jello quits. If the engine refused
  an opened song's loop, the file is kept as it is.
- **Songs.** A new song is "Untitled 1", or the lowest free number,
  ignoring case, with no key, chords or loop, a new song's tempo, snap on
  and the starting sound. Its file is written at once. Opening, making or
  renaming a song saves the open one first. `last_song` in `settings.toml`
  remembers the song open, and Jello opens it again as it starts, or a new
  one if it is gone or can't be read. Names follow a preset's rules, and no
  two songs share one in any case; a song may change the case of its own.
- **Opening.** Everything is replaced: Compose takes the key, chords,
  tempo and sound, and the engine the loop and snap. The preset's tile
  lights again only if the sound still matches that preset. Audio starts
  as a song opens, so the engine takes the loop in at once.
- **The loop in the engine.** `jello_engine_load_loop` takes the loop's
  notes as samples at the song's tempo through a mailbox of their own
  (4,096 notes), then one message loads them all, paused, in the audio
  thread. A loop that doesn't fit, or is out of order or range, is
  refused whole. Each loaded note carries a velocity
  (`JelloLoadedNote.velocity`), the laptop's. Rust keeps the loop as
  loading until the engine says `JELLO_LOOP_LOADED`, and saves from that
  copy meanwhile.
- **Locks.** Commands lock the open song, the key map, Compose and the
  engine, in that order, so two can never wait on each other.
- **Title and panel.** The top bar shows the song's name in its middle.
  Clicking it opens the Songs panel (`ui/SongsPanel.svelte`) in the tape's
  place, from any tab, and lights the name; the sound panel and the Songs
  panel close each other, and another tab closes it. Tiles sorted by name:
  a dashed new song first, the open song lit, a file that can't be read
  dimmed. Clicking a song opens it, then the page asks again for the sound and
  Compose. The open song's pencil renames it in place: Return keeps the name,
  Escape puts it back, and a refused name shows Rust's reason. The panel lists the folder again each time it
  opens.
- **Commands.** `song_list`, `open_song`, `make_new_song`, `rename_song`
  and `song_name_problem`; the files themselves in `src-tauri/src/songs.rs`.
- **Later.** Removing songs in the panel; songs are removed in the folder
  for now.
- Tests check the round trip, words in the text, either spelling, every
  key and chord name, missing, wrong-sort and out-of-range values, the
  8-layer and 4,096-note limits, broken text, saving and listing, hidden
  and other files, names reaching outside the folder, new names, renaming
  in any case, the last song, saving after a second and again after
  another change, opening exactly as left, opening saving the open song
  first, unreadable songs, launching, the lit preset, held chords and
  layers being recorded left out, a new song forgetting the loop and snap,
  a refused loop never saved over, and the engine's loading, pausing and
  playing: an opened loop's volumes, paused layers and tempo heard as
  saved, full volume whatever came before, a paused loop kept, a paused
  layer let go at once, and a new loop heard where a paused layer was.

### Play and pause

Each layer's knob has a play and pause button under it, and the lane's
right end a button for the whole loop, beside Snap.

- A paused layer is silent while the others play on, keeps its volume, and
  its notes are drawn dim. Played again while the loop plays, the notes
  that should be sounding start at once, like the snap switch.
- Pausing the loop stops every note, and a layer being recorded stops
  first, as the second press would. The loop waits at its start: playing
  it, or right Shift, starts it from beat 1 on a new bar. While paused the
  lane says "Paused" and how many bars, the playhead is hidden, and right
  Shift says "loop paused".
- An opened loop comes in paused, with each layer playing or not as saved.
- The tempo stays locked while there is a loop, paused or not.
- The engine's looper has a `paused` state (`JELLO_LOOPER_PAUSED`), with
  `jello_engine_pause_loop`, `jello_engine_play_loop` and
  `jello_engine_set_layer_playing`; Rust's commands are `pause_loop`,
  `play_loop` and `set_layer_playing`, and each layer in `LooperView` says
  whether it is `playing`.

## Vocals (v1.5)

Audio tracks hold audio clips instead of notes.

1. **Import first.** A singer may record elsewhere and send files. Drop in a
   WAV, place it anywhere, trim, fade.
2. **Record.** Needs a mic and an audio interface. Compensate for latency so
   takes line up. Keep multiple takes and combine the best parts.
3. **Vocal chain.** EQ, compression, de-essing, reverb, delay.
4. **Live pitch correction.** Detect the pitch, snap it to the song's key,
   shift it in real time. Gentle for smoothing, hard for the robotic effect.
5. **Hum to notes.** The same pitch detector turns humming into notes.

Later: note-by-note editing like Melodyne (v2, one of the hardest problems in
the project) and AI voice conversion on the GPU (v3, only with voice models
we have rights to).

### Vocal decisions (2026-11-06)

Settled one topic at a time; each replaces what it covers above.

- **The player's own voice first.** Sung into the mic, recorded on a vocal
  track, corrected by autotune, with lyrics shown to sing from. A computer
  voice singing typed lyrics is later and reuses the same lyrics.
- **Autotune live, changeable later.** The player hears the corrected voice
  while singing. The raw voice is always recorded too, so afterwards the
  correction can be changed, turned back to raw, or changed for only some
  sections.
- **Autotune follows the song's melody.** The voice is pulled to the written
  melody notes; where there is no melody, to the nearest note of the scale.
- **The melody is played on the vocal track.** The player types the tune on
  the keys first; the vocal track keeps those notes as a quiet guide, the
  autotune's target and the notes the lyrics sit on. One track holds the
  tune, the words and the voice.
- **Lyrics are typed as lines; Jello splits them.** Jello breaks each line
  into syllables (CMU pronouncing dictionary) and puts one on each melody
  note, stressed syllables on strong beats; the player fixes any wrong spot.
- **Recording loops a section.** The player picks a section; it plays round
  and round and each pass is a new take. The best take is kept per section.
- **The screen: sing-along** (board C of
  [the mockups](https://claude.ai/artifact/D1XTWkQWMwo9EFAX7zojuB)). Picking
  a vocal track puts it in the tape's place: the current lyric line big,
  lit syllable by syllable as the loop plays, the next line smaller below,
  and the voice as a thin line against the melody's notes. The pass number,
  the mic level and the autotune strength with Tuned or Raw sit on top; the
  sections with their takes run along the bottom. Clicking a word edits the
  lyric. The keyboard stays below and types the melody.

### Vocals in the engine (approved and built 2026-11-06)

The engine half is built and tested through the C API from Rust
(`src-tauri/src/engine/vocals.rs`). Nothing is heard on a real mic yet. The
Rust side is in [Vocals in Rust](#vocals-in-rust-built-2026-11-10).

1. **The vocal track.** One of the nine tracks, set by
   `jello_engine_set_vocal_track`; one per song. Its synth plays the typed
   melody as the guide, turned down to the guide level (0 to 1, 0.3 to
   start). `VocalLane` (`engine/src/vocal_lane.*`) adds the voice into that
   track before its chain, so volume, pan, effects and sends work on it. The
   melody note is the synth's newest held note (`Synth::melody_hz`).
2. **The mic reaches the speakers.** The mic callback also writes a second
   ring (`live`) that the lane reads each chunk. It keeps a 256 sample
   cushion (about 5 ms); when the clocks drift it plays one sample twice or
   blends one away, and far behind it skips to fresh sound.
   `jello_engine_set_chunk_frames` asks both devices for small chunks.
3. **Pitch finding** (`engine/src/pitch_tracker.*`): YIN at half the rate,
   80 to 1000 Hz, a look every 128 samples, quiet under -45 dB is no note.
4. **The target** (`engine/src/autotune.*`): the melody note in the octave
   nearest the voice; with none, the nearest note of the scale (12 bits, C
   first); with neither, no bend. Strength 0 to 1, speed 0 to 500 ms.
5. **Pitch shifting** (`engine/src/pitch_shifter.*`): PSOLA, pieces two
   cycles long on the voice's pulses, an octave either way, notes under 100
   Hz and unpitched sounds pass through. It holds everything back a fixed
   976 samples (two cycles of 100 Hz and 16), 20.3 ms at 48 kHz. Hearing
   raw skips that delay.
6. **Recording.** While recording, the raw live voice, silence included,
   goes into a `sung` ring on the song's own samples;
   `jello_engine_vocal_recording_from` says the sample it started on. Rust
   reads it with `jello_engine_read_sung`.
7. **Takes.** Rust hands in a take's samples (`jello_engine_add_take`, 64 at
   most); the audio thread finds it by number and it is freed only two
   chunks after being forgotten (`jello_engine_tidy_takes`). A take plays
   from any sample, bent again each time by its own strength and speed, or
   raw; the recording is never changed.
8. **Line-up.** `jello_engine_start_line_up` plays a 50 ms sweep (500 Hz to
   8 kHz) 50 ms later on the vocal track and keeps what the mic hears for
   half a second; `src-tauri/src/line_up.rs` finds the sweep in it by its
   shape. `jello_engine_set_vocal_heard(false)` keeps the voice out of the
   speakers (still recorded and tracked), so a line-up on speakers can't howl.
9. **Delay, measured on the Mac's own speakers and mic (2026-11-10).** The
   by-hand test howled (speakers feed the mic), so the sweep's first
   arrival was found in what it kept: 63 ms with 128 sample chunks, 85 ms
   with the devices' own chunks, raw; autotune adds 20.3 ms. The Mac
   reports 16.6 ms fixed for its speakers and 31.5 ms for its mic, so
   about 48 ms is hardware and 15 ms ours. The built-in mic alone is over
   the 20 ms aim. Not measured: wired headphones, an outside mic.
   **Decided 2026-11-10: tune on playback.** When the devices are too slow,
   the player sings to the guide without hearing the voice through Jello,
   and autotune is applied when the take plays back. Live autotune stays
   for fast mics.
10. **Bluetooth.** `jello_engine_output_device` and `_input_device` name the
   open speakers and mic and say whether either is Bluetooth (CoreAudio
   transport type; Windows always says no for now).

### Vocals in Rust (built 2026-11-10)

Built and tested, with no screen yet (board C comes next).

- **Song file** (`vocal_track.rs`): `[vocal]` names the track (never
  drums), guide level, strength, speed, raw, and each take: number,
  section, kept, its own bend if any. 256 takes a song at most. A renamed
  section's takes follow it; a removed section's leave the song (their files
  stay). Removing the vocal track removes the vocal.
- **Takes on disk** (`vocal_takes.rs`): `Songs/<song> Vocals/<number>.wav`,
  mono 32-bit float, the raw voice only. The folder follows a song rename.
  A new number is past both the song's and the folder's, so no file is
  written over.
- **Singing** (`vocal_session.rs`): the section loops (as many passes as the
  song has room for), recording starts on its first sample, and every whole
  pass is cut a round trip late into a take. A pass quieter than -50 dB
  makes none; a half pass at the stop is let go. A section's first take is
  kept and loaded into the engine. Stopping the arrangement, opening or
  making a song and editing sections all finish the singing first.
- **Line-up memory** (`line_ups.rs`): `Line-ups.toml` in the settings
  folder keeps the round trip for each speakers and mic pair (32 pairs).
  Singing is refused until the pair in use is lined up.
- **Hearing while singing**: round trip plus autotune's 20.3 ms under 20 ms
  is heard tuned; round trip alone under 20 ms is heard raw; else unheard
  and tuned on playback. Autotune alone is over 20 ms, so tuned live needs
  a lower latency shifter first.
- **Playback and Render WAV**: each section plays its kept take, bent by its
  own or the track's settings; opening a song loads its kept takes. Render
  WAV reads them from the Vocals folder. The engine reads a take ahead by
  the shifter's delay, so it plays on time (tested within 2 samples).
- **Commands** (`vocal_commands.rs`): `vocal_view`, `set_vocal_track`,
  `set_vocal_sound`, `set_vocal_take_sound`, `keep_vocal_take`,
  `drop_vocal_take` (deletes the file), `play_vocal_take`, `start_singing`,
  `stop_singing`, `line_up_vocals` (answers with a `vocal-line-up` event).
  The tick sends `vocal-takes` and `vocal-problem`.
- Not checked yet: a real Bluetooth device, singing on a real mic.

## AI and learning, rethought (2026-11-03)

Task 2 in [tasks](tasks.md): the AI and learning are redesigned one topic at
a time. Each decision here replaces what it covers in the sections below
(Learning mode, AI, the agent harness and the agent mode); the tool server,
`jello_listen`, scoring, `jello_theory`, memory, skills, hum, dictation and
attachments stay underneath.

- **Takes, not replies.** Whatever the AI makes lands as a draft take on the
  thing it changes (a section on the tape, a sound, a chain), drawn dashed
  lavender. The player compares it with their own, keeps it or drops it.
  This replaces Undo per reply.
- **Where it lives: a slim rail on the right** (picked 2026-11-03 from
  [three placements](https://claude.ai/artifact/62LZiAuS9BAD1CkHkx7UJ8),
  board C). About 360 px at fullscreen, beside the tape and the keyboard,
  which move left of center. Header: Jello AI, the model, Chats, New. Under
  it, past exchanges, newest at the bottom: what was asked (dim), one line
  of answer, and a chip naming the take and its state (open in lavender,
  kept or dropped dim); the open take shows its keys. At the bottom, the
  input box with Type, Speak and Hum. It replaces the agent column and the
  job named button: one agent, no Tutor, Composer or Producer.
- **One take per answer** (2026-11-03). Everything one answer changes,
  across the tape, Sound and Mix, is one take, kept or dropped together.
  In the rail a click drops one part of it.
- **Keys** (2026-11-03). Hold right Command to talk (dictation into the
  rail); tap it to flip between the player's version and the take, which
  stays flipped until the next tap. While a take is open, Return keeps it
  and Esc drops it; with none open they do their usual jobs. While talking,
  Jello blocks Command shortcuts (like Command Q) and lets go of held notes,
  since macOS can drop key-ups while Command is down. macOS sends those
  shortcuts to the app menu before the page sees them, so the menu is put
  away while the key is down (`talk_key.rs`). A take on a song you leave
  stays, and follows a rename. Windows has no free
  modifier left on every keyboard: its key is picked later.
- **Never lose an idea: who picks** (2026-11-03). Jello records every
  press. After a jam, Rust measures candidates (phrases played again in
  about the same rhythm, held or looped moments); the AI chooses the 2 or
  3 worth keeping from them and names each in a line. Without a model,
  the card shows Jello's top three by measure.
- **The jam card shows after a pause** (2026-11-03): about 10 s with no
  press, quietly in the rail, with no sound and without taking any key.
- **Keeping a moment: clicks in the rail** (2026-11-03). Each moment on
  the card has Play, Loop (a new loop layer) and Section (a new section)
  buttons; no keys.
- **Jam partner: the AI makes each answer** (2026-11-03), not a Rust
  generator. A model takes seconds, so the answer cannot start on the next
  bar.
- **The wait** (2026-11-03). At first the jam takes turns: after the
  player's 2 bars the beat pauses, and when the answer is ready it counts
  in a bar and plays. Once there is enough material that repeating it won't
  feel like repetition, the beat keeps going instead: everything so far
  loops until the answer is ready and comes in on the next phrase line.
  Jello switches at 8 bars: two rounds of call and answer.
- **The groove that follows** (2026-11-03). The AI writes a groove (like
  drums and bass) under the player and, from what they played, rewrites it
  every 8 bars; each new version comes in on the next 8 bar line.
- **Practicing your own songs: one track** (2026-11-03). Any section
  becomes a practice piece: the player picks a track and plays its presses
  as recorded, scored per hand (left and right halves of the keyboard),
  while Jello plays the other tracks. A two-hand reduction of a whole
  section by the AI can come later as another kind of piece.
- **The skill record: skills from songs** (2026-11-03). Jello names
  what each practiced bar needs, measured from its notes (like "chord
  change on the and", "left hand holds while the right moves", "run of
  sixteenths"); each skill gets its own level from the tries, and new
  ones appear only when a song needs something new. A general list like
  today's stays too: each song skill sits under one of the seven areas
  (technique, rhythm, harmony, ear, improvising, pieces, writing), whose
  levels come from their skills.
- **The practice screen: two hand lanes** (2026-11-03, board A of
  [the mockups](https://claude.ai/artifact/6AcaTqshSGLXUMQ597CcnP)). In
  the tape's place: a head row (section, track, the tempo ladder with the
  current step lavender, tries and clean tries in a row, the loop), a bar
  ruler, then a lane per hand moving past a white now line. Each note is a
  block with its key letter and, under it, what it plays in that note's
  color; once played it says how many ms late or "missed" (dashed). Each
  lane's label shows that hand's hits and average offset. The hard bar is
  framed lavender as the loop; the bars after it stay dim until it is
  clean. The keyboard marks the next key (numbered 1) and outlines the
  ones after it. Tries, coaching and the bar's skill (ten dots, its area,
  the song and bar it came from) are lines in the rail.
- **Taste drills: targets from the player's songs** (2026-11-03). Drills
  run in the real Sound and Mix panels: match a target sound until it
  measures close, name the chord, hear which EQ band moved, match a
  reference track's balance. Targets come from the player's own presets,
  progressions, mixes and attached references. A graded set, easy to
  hard, is a todo for later.
- **Answering ear drills: both ways** (2026-11-03). The player answers
  a chord, interval or phrase drill either by playing it back on the keys
  (Jello checks the notes; a right chord key shows its name) or by
  picking one of 3 or 4 answers in the rail. The EQ drill is answered by
  picking the band in Mix.
- **One agent, no jobs** (2026-11-03). No Tutor, Composer or Producer:
  one set of instructions, and each request carries what is open (the
  tab, Sound or Mix and its page, the picked track and section). It acts
  there first. When an answer changes something not open, the screen
  stays put: the take lands there, the rail chip names where ("Mix ·
  Drums"), a click on the chip opens it, and right Command still flips
  what is heard.
- **Tools do the work** (2026-11-03, the player's rule for the harness).
  Every tool answers with very detailed state, and as much as possible is
  code in the tool: the model calls it with only the thing to change, and
  the tool works out and sets everything else. The agent has complete
  understanding and control of every setting. Even a vague request, like a
  Pink Floyd song's name, works: the tool fetches the song (yt-dlp, run as
  a separate program like FFmpeg), measures and learns from its audio, and
  tweaks the settings toward it. Designed as its own topic after the path.
- **The learning path: song stages** (2026-11-03). Each song walks the
  stages idea, motif, chords, form, arrangement, lyrics, singing, mix and
  render. At each stage a short lesson teaches the theory that stage needs
  (like functions and cadences at chords), heard and played on the song
  and compared with the player's references. A map of every topic shows
  what is covered and what is left. A fixed curriculum is a todo for later.
- **The learn switch** (2026-11-03). A switch per song in the rail. On:
  the AI answers with hints, checks and short lessons, and makes a take
  only when told to do it. Off: it makes takes as usual.
- **Lyrics now, vocals next** (2026-11-03). Lyrics need no engine work:
  words placed syllable by syllable on melody notes, saved in the song
  file; stress and rhyme from the CMU pronouncing dictionary; a Rust
  `jello_lyrics` tool fits words so stressed syllables land on strong
  beats. Singing needs vocals (v1.5): audio tracks holding clips, mic
  recording aligned for latency, takes to combine, a vocal chain with a
  de-esser, later live pitch correction; singing is scored with the hum's
  pitch detection. Vocals become the next roadmap step after this
  redesign, with its own ADR and C++ design.
- **References from a song's name: full depth** (2026-11-03). Personal,
  local use. yt-dlp fetches the song; Jello measures the whole mix (tempo,
  key, chords, form, loudness, band balance), splits it into stems
  (vocals, drums, bass, other) with Demucs (MIT; its model, about 300 MB,
  downloads once after asking), writes out each part's notes, and matches
  a Jello sound to a stem by rendering and comparing tries until it
  measures close. Splitting takes a minute or two per song.
- **References live in a shared library** (2026-11-03):
  Music/Jello/References. Each fetched song is split and measured once;
  any song can point to it, and the path compares against it.
- **Where the path shows: a stage strip on the tape** (2026-11-03, board
  C of [the mockups](https://claude.ai/artifact/1WNXn4kg5KbwKHvc9mnp2n)).
  With Learn on, the tape's top gets "Path · song name" and a strip of the
  song's nine stages (done white, current lavender, Singing dashed until
  vocals exist). The tape keeps one constant height with Learn on or off;
  blank room at its bottom is fine. The lesson (text, chord cards, a
  reference line), its task and the tries are lines in the rail, the
  task's keys marked on the keyboard. Clicking the strip opens the topic
  map (Theory, Composition, Lyrics, Finishing) in the tape's place.
- **How the path is kept** (built 2026-11-03,
  [ADR 0050](adr/0050-ai-and-learning-rethought.md)). A song file holds
  `learn` and `stages_done`; the current stage is the first not done, and
  Singing is never current until vocals exist. The strip is one row
  labeled Path, like the tape's other rows, so the tape's rows still fit;
  what the song has for a stage (notes, chords, sections, tracks) is its
  hover text. The song's name is already in the top bar. Covered topics belong to the player,
  across songs, in Music/Jello/Memory/topics.json; each topic is taught at
  one stage, and the first one not covered at the current stage is the one
  being learned now. The agent reads and marks all of it with
  `jello_path`, and each message says when Learn changed ("Learn is on for
  this song."). Esc closes the topic map before Sound or Mix.
- **How takes are kept** (built 2026-11-03, `src-tauri/src/takes.rs`).
  Rust keeps two copies of the song as file text: the player's, from before
  the answer, and the take, from after it. Flipping keeps the side being
  left up to date, so the player's own edits on either side stay. A take
  names its parts by comparing the two: Tape (chords, loop, sections,
  arrangement, tempo), Sound (key, scale, keys, tracks) and Mix. Dropping
  a part puts the player's version of it into the take. Learn and the
  stages are never part of a take. A new answer keeps the open take. An
  answer that changed nothing makes no take. Using an option from a card
  is a take too. The tape is outlined dashed lavender while a take that
  changed it is on screen.
- **What is open, for the agent** (built 2026-11-03). Each message carries
  the UI's words for what is open (tab, Sound, Mix or Songs panel, the
  picked track, the section playing); the host puts "Open now: ..." in
  front when it changes.
- **Lessons and tasks in the rail** (built 2026-11-03): `jello_show` cards
  `lesson` (a topic of the path, a text, chords with roles and numerals, a
  reference line) and `task` (what to play, keys marked on the keyboard).
- **The jam card** (built 2026-11-03, `src-tauri/src/jam.rs`). Rust
  measures the presses since the last card: phrases of 3 to 8 presses
  played again with the same notes in about the same rhythm (each gap
  within 30% or 80 ms), and phrases of 3 or more presses ending on a hold
  of 1.2 s or more. The best three, never sharing a press, show after
  10 s with no press. Section saves a new section from the loop as it
  plays once the moment is a layer. After the pause Rust sends up to 8
  candidates to the model outside the chat; it picks and names up to
  three, and the card shows Jello's own until it answers.
- **Practicing a section** (built 2026-11-03, `practice_song.rs`). Each
  track that plays in a section has a Practice button in its details, and
  `jello_practice` has action `section`. Keys left of Y, H and N (and
  left modifiers) are the left hand. The ladder starts at 70% of the
  section's tempo in three steps, 2 clean tries a step; after a try that
  isn't clean the hardest bar loops until it is clean twice. Like the
  arrangement, it puts the loop away while it plays, so the ladder can set
  the tempo, and gives it back paused. It plays in the section's key
  shift, drums apart: the keyboard moves by it while practice plays, so
  the same keys play the moved notes. Notes no key plays now are left
  out, and the rail says how many.
- **Taste drills** (built 2026-11-03, `drills.rs`). In the rail while
  Learn is on. Chord: one of the song's held chords. Interval: two notes
  in a row from the loop's instrument layers. Answered by four choices or
  by playing back (checked 0.9 s after the last key goes up); three wrong
  tries light the answer. Sound: another preset, heard on the picked track
  and measured against it (brightness, bands, loudness), close at 85%.
- **Jam partner** (built 2026-11-03, `jam_partner.rs`). A bar of count
  in, then a 2 bar call; the call goes to the model in words and its
  answer (a note per line) plays on the live voices. Turns until 8 bars,
  then the click keeps going and answers come in on the next phrase
  line. Two silent calls, a missing agent or 30 s without an answer stop
  it. While it waits after 8 bars, every call and answer so far loops on
  the phrase lines, picking up where the last wait left off (2026-11-06).
  The groove comes next.
- **Next:** lyrics and references (mockups first). The test pass is done
  (2026-11-04); the sound of drills and the partner is not yet heard.
  The Windows talk key is still open.

## Learning mode (v2)

The Tutor takes this mode over ([the agent mode](#the-agent-mode)).

Falling notes on screen, colored by hand, with the keys lighting up.

| Level | Two-hand skill | Example material |
|---|---|---|
| Beginner | One hand at a time, then hands taking turns | 5-finger melodies, white keys only |
| Basic | Hands together: same rhythm, or left hand holding long notes | Folk tunes over long bass notes |
| Intermediate | Left hand keeps a steady pattern while the right hand plays a different rhythm | Sonatina style: broken chords, waltz bass |
| Advanced | Two independent lines, syncopation, chords in both hands | Bach inventions, ragtime, pop arrangements |
| Master | Full independence: 3+ voices, 2-against-3 rhythms, hand crossings | Fugues, Chopin-level pieces |

- **Sync is measured.** The song knows which hand each note belongs to, so
  matching played notes gives per-hand timing ("left hand 60ms late").
- **Together window.** The main difficulty knob: how far apart notes that
  should sound at once may land (about 150ms at Basic, 40ms at Master).
  Tempo rises only after accuracy and sync are solid.
- **Practice tools:** wait mode (only moves on when both hands land together),
  hands separate (the app plays the other hand), loop a few bars with gradual
  speed-up.
- **Timing:** one master clock in Rust, input timestamped where it arrives,
  latency calibration like rhythm games.
- **Content:** exercises generated by AI, plus MIDI files of public-domain
  pieces. MIDI files are messy: hands may share a track, tempo maps must be
  read, timing may not be quantized.
- It is played on the computer keyboard
  ([ADR 0027](adr/0027-computer-keyboards-only.md)), so only offer pieces
  whose notes fit the layout's range and whose chords the keyboard can read
  at once.

## AI (v3)

```text
 Jello UI      in-app AI panel      MCP server (Claude, other agents)
     \               |                   /
      +--------------+------------------+
                     v
           COMMANDS (one list, defined once)
```

- The AI uses commands, never clicks the UI.
- The AI can "play keys" as one more input source.
- The AI writes songs as text (the song format), and later as scripts that
  generate it.
- Offline render lets the AI render a song, check it (loudness, clipping) and
  try again.
- The in-app harness is a fork of pi's coding agent
  ([ADR 0018](adr/0018-ai-harness-on-a-fork-of-pi.md)), set up the way
  PDE's Seelie is. It helps compose along the way, and turns the user's
  trial-and-error sketch (key, progression, loops) into the final song as
  code: write, render a draft, listen, fix, render the final.
- How the harness reaches models: pi's own sign-in, inside the agent panel
  (see [the agent harness](#the-agent-harness)). A local model on the GPU
  is a later option. Whether a model can hear renders needs a test first.
- **Todo: the harness gives each song its starting sound.** Every sound
  setting is the song's own ([ADR 0030](adr/0030-a-sound-profile-per-song.md)),
  so the harness can help set them as a song begins:
  - **Starting a song by talking.** The user explains the song they have in
    mind, and the harness sets its first sound profile (oscillators, filter,
    unison and whatever comes next) from that. It is only a starting point:
    the user changes it from there.
  - **Voice mode in Compose.** The user sings or hums the idea of a tune.
    The harness plays it back a few different ways, each its own reading
    of what was meant, so the user can pick the closest and say what to
    change, by voice, until it is what they were trying to make.

### The agent harness

[ADR 0041](adr/0041-one-agent-for-every-mode.md), accepted 2026-10-23. It
comes before the sampler, and replaces the Tutor of
[ADR 0040](adr/0040-play-tutor-on-pi.md).

- **One agent, three jobs.** Tutor in Play, Composer in Compose, Producer
  in Produce. The tools and the conversation are the same in every mode;
  only the instructions change. Switching tabs keeps the conversation and
  adds a line like "Now Composer". The conversation lasts for the session.
- **One tool server in Rust.** It runs the same code as the UI's commands,
  so a new command reaches the agent too. It listens on this machine only,
  behind a private password made at launch, and has no shell or file tools.
  Outside agents like Claude can connect to the same server later.
- **Tools grouped by area.** Each answers with the fresh state of its area.
  A refused value says why and what is allowed, like "cutoff is 20 to
  20000 Hz".

  | Tool | Does |
  |---|---|
  | `jello_look` | Reads any parts: sound, keys, song, looper, Compose, recent presses, songs, tracks, sections, mix, vocals |
  | `jello_sound` | Changes any sound values, naming only what changes; Jello fills in the rest |
  | `jello_play` | Plays a timed phrase of key presses |
  | `jello_looper` | Records, stops, pauses, plays, snap, tempo, each layer's volume and pause, clears a layer |
  | `jello_song` | Key, adding, moving and removing chords, play and stop, open, make and rename songs |
  | `jello_sounds` | Every preset, instrument and kit ([below](#every-sound-by-name)); was `jello_presets` |
  | `jello_drums` | Picks the drum kit and sets each pad ([sampler](#sampler)) |
  | `jello_practice` | Sets an exercise that Jello highlights and checks |
  | `jello_listen` | Renders silently and measures it |

  These were the first. There are 23 now
  ([all of them](#the-whole-of-jello-by-tool)).
- **Playing.** A phrase is a list of presses, each with a start and a hold,
  in beats (following the song's tempo) or milliseconds. Each press names a
  key ("KeyC") or a note ("E4"); for a note Jello finds the key that plays
  it at the current octave, or says there is none. Rust presses and lets go
  on time through the same path as the player's keys, so keys light, the
  looper records, and Compose and the recent presses follow. Left Shift and
  left Option work like any key. A phrase lasts at most 60 seconds, one at
  a time; the tool answers when it ends, with what was played and what the
  looper caught. The player's keys keep working meanwhile. Escape or the
  panel's Stop ends a phrase and lets go of everything it holds.
- **Acting freely, with Undo.** The agent changes anything the player can
  without asking. It asks in the panel only to save over an existing preset
  or to change the starting sound. Before each reply, Jello keeps the whole
  song as its file text; that reply's Undo puts it back, and the song saves.
  The last 20 replies keep their copies for the session. Undo also takes back
  the player's own changes made during that reply. Every tool call shows as
  a line under its reply, like "Filter cutoff 1200 -> 800 Hz".
- **Listening by measuring.** `jello_listen` builds a second engine without
  speakers (`Engine::for_render()`, never `start_audio()`) holding the song's
  sound, chords and loop, and renders the loop, the chords or a phrase it is
  thinking of playing. It answers, for the whole render and beat by beat,
  with loudness in dB, peak and whether the limiter's ceiling was reached,
  brightness in Hz, the share of lows, mids and highs, the left and right
  width, and silences or notes ringing on. It can also save the render as
  a WAV in Music/Jello/Renders. Live sound is never touched. No new C++.
- **The panel.** One panel docked as a column on the right of the workspace
  in every mode; Play's readout, Compose's tape, Sound and Songs stay to its
  left, the keyboard and looper below. The button at the right end of the
  tabs opens it and shows the job's name, one width in every tab. Top to bottom: Tutor's practice
  card when set, the messages in Markdown, each reply's change lines and
  Undo, then [the input box](#the-input-box). Return sends;
  Escape leaves the field. Escape closes the panel after Sound and Songs,
  before it can remove a loop layer.
- **Shipping and sign-in.** Jello carries its own Node 22 and pi 1.4.0 (both
  MIT) on macOS and Windows, about 100 MB installed. A small Node agent host
  uses pi's SDK to keep the session running, swap the job's instructions,
  and connect to the tool server. The first time the panel opens it shows
  Sign in: pick a provider, then sign in through the browser or paste an
  API key (`ModelRuntime.login`). Three providers come first: Anthropic
  (Claude Pro or Max sign-in), OpenAI (Sign in with ChatGPT) and Google (an
  AI Studio API key); the rest sit under More providers. Google's
  Antigravity sign-in is left out: pi dropped it in 0.71.0 and Google bans
  accounts that use it from other tools. pi keeps the login in Jello's settings
  folder, readable by the user's account only, apart from a terminal pi
  login; the webview never sees the token. A model picker sits in the
  panel's corner. Development uses the same host with the project's
  `node_modules`.
- **Built so far (2026-10-23):** the tool server in `src-tauri/src/tool_server.rs`
  (MCP over streamable HTTP at `127.0.0.1:<free port>/mcp`, a bearer
  password, no Origin header allowed), and `jello_look`, `jello_sound`,
  `jello_play`, `jello_looper`, `jello_song` and `jello_presets` in
  `tools.rs`, `phrases.rs` and `sound_changes.rs`. The UI hears
  `agent-acted` (a tool's change lines), `agent-asks` (a question, answered
  with `answer_agent`) and `agent-key` (a phrase's key down or up); Stop
  and Escape call `stop_agent`. `pi mcp list` connects and lists the tools.
- **Undo, built:** `undo.rs`. The panel calls `agent_reply_starts` as the
  player sends a message and gets the reply's number; `undo_agent_reply`
  with that number puts the song back (`song_session::put_back_song`),
  saves it, and answers with the replies still undoable. Undoing a reply
  takes back every later one too, and is refused while a phrase plays. A
  song made or renamed during the reply stays in the Songs folder; Undo
  reopens the song that was open before it. Presets and the starting
  sound are not part of the song, so Undo leaves them.
- **Listening, built:** `jello_listen` in `listening.rs`, measures in
  `measures.rs`. It renders the loop once through, the song's chords or a
  phrase, the last two optionally over the loop, then rings out in 50 ms
  steps until silent (at most 10 s). A phrase plays on a copy of the keys,
  where the wave, looper and tempo keys do nothing. Brightness is the
  spectral centroid from a 2048-point FFT with a Hann window; the bands
  split at 250 Hz and 4000 Hz; width is the side's share of the power;
  silences are stretches of 0.2 s or more below -60 dB. Renders save to
  Music/Jello/Renders and never over an existing one. The answer is plain
  JSON; nothing live changes, so the UI isn't told.
- **Later:** real listening, once a test shows a model can hear a WAV;
  a picture of the sound over time. Saved chats, memory and the rest of
  the mode are in [the agent mode](#the-agent-mode).

### The same agent inside and out (2026-12-22)

Claude Code on Jello's tools did better than Jello's own agent on the same
tools. Saved chats showed why: 376 turns of the model took 4,360 s, and all
the tools together 158 s. The agent made one small edit a turn, so a song
took 50 turns; the outside agent wrote itself a script and sent whole
batches. Both now get the same tools, the same guide and the same batch, and
a [golden set](evals.md) measures one against the other.

- **One guide.** `src-tauri/src/tool_guide.md` says how to work with the
  tools. The tool server tells it to every agent that connects (MCP's
  `instructions`), and the rail's host puts the same text in its prompt.
  `instructions.mjs` keeps only what is the rail's own: takes, cards,
  lessons and how to talk with the player.
- **Calls in order.** pi runs the calls of one message all at once, so notes
  could be written before their track was made. Tools that change something
  now run in their turn; ones that only read still run together.
- **Ready for the next call.** A tool answers once the looper has taken its
  change in, so a call right after it finds the layer just written.
- **Say more while it works.** Return during an answer adds to that answer:
  the agent reads it before its next step, in the same take. If the answer
  ended first, the words go back in the box. Stop takes Send's place, so it
  ignores clicks for half a second after a message: the second click of a
  double click must not stop what the first one sent.

#### Many edits in one call

`jello_batch` (`batch_tool.rs`) does up to 250 tool calls in order. Every
step is read before the first is done, so a badly written batch changes
nothing. It stops at the first step that fails: the ones before it stay done,
and the answer says why and which step to go on from. Cards and options stay
calls of their own, since each draws one card in the reply.

#### The whole of Jello by tool

Everything a player can do on screen, an agent can do with a tool, or it is
the player's own on purpose: the rail itself, keeping and dropping takes, the
microphone, answers to an ear drill. `tool_coverage.rs` lists every command
the page can send with its tool or its reason, and a new command fails the
test there until it has one.

| Tool | New or grown |
|---|---|
| `jello_batch` | many calls in one |
| `jello_sounds` | every preset, instrument and kit by name |
| `jello_notes` | reads and edits notes, not only writes them |
| `jello_arrange` | `set` and `order` change a section or the whole order at once; `automate` takes points |
| `jello_listen` | a section, the whole song, each track alone |
| `jello_vocals` | the vocal track, its autotune, its takes |
| `jello_jam` | the moments worth keeping from a jam, and the partner |
| `jello_screen` | which page is open, and the loop's keys lit |
| `jello_looper` | `layer_bars`; `tempo` with notes there |
| `jello_song` | `export` to WAV, `sketch_to_song` |
| `jello_keys` | the Play tab's scale, the octave, saving the better mapping |
| `jello_practice` | starts an ear drill |

- **Tempo with a loop.** The player's tempo keys stay locked while there is a
  loop ([looper](#looper)). For the agent the loop opens again at the new
  tempo with every note on its beat (`song_session::change_tempo`), and goes
  on playing if it was. While the looper records it is refused.
- **Curves.** A section's move can go through points, `[beat, value]`, up to
  64, in straight lines; two on one beat jump. The song file keeps them as
  `points = [[4.0, 800.0]]`. The tempo still moves in one line.
- **Listening** measures by the beat, or by the bar past 32 beats, so an
  answer stays short. `by_track` measures each track alone, to balance them.

#### Every sound by name

`jello_sounds` (`sounds_tool.rs`) lists what is ready to play and what could
be downloaded, puts a sound on a track or a new one, saves a preset and marks
the starting sound. It never downloads by itself: `ask_download` asks the
player in the rail, and only a Yes starts it. Each sound comes with the feel
its column has on the [Instruments page](#instruments-page), a search finds
feels too, and a sound is put on a track the way a click there does it.

#### Finer notes

`jello_notes` (`note_tool.rs`, `note_edits.rs`) works on notes the way a
player edits them.

- **Written short:** `["E4", 0, 1]`, or a grid for drums and steady parts,
  `{"step": 0.25, "lines": {"kick": "x...x..."}}`, where x plays, - holds on
  and . rests. `repeat_every` repeats a pattern until the bars are full.
- **Chords** take an octave, an inversion, a bass note ("C/E") and a strum.
- **Picked by** beat (`from`, `to`) and pitch (`only`), then changed, removed
  or copied to another track.
- **Reshaped:** half steps, steps along the song's scale, quantize, swing,
  shift, humanize, hold. In minor a scale step counts one seventh, the
  natural one, so a third above F is A. A shift that would push a note out of
  the layer is refused.
- Drums written on a track with no kit come back with `silent`, saying so.

### The agent mode

[ADR 0043](adr/0043-the-agent-mode.md), accepted 2026-10-24. It builds on
the harness above. The mockups are a canvas of eight boards
([claude.ai](https://claude.ai/artifact/KsFj5fjmTrKsbMSkqxv8AF)): the Tutor
working, practice, asking for a sound, the Composer's options, chats and
memory, attachments and dictation, the hum modal and three readings of a
hum. Every board keeps the whole keyboard, the bar above it at the keys'
width (Record, bars, tempo, Click, octave dots, Vibrato, Glide, a level
meter, Export WAV) and the looper lane. Text on buttons is white; lavender
marks only what is selected, open or live.

#### In the built app (2026-11-11)

- A built Jello carries its own Node and the agent host, because an app
  opened from the Finder can't find the shell's Node. `npm run app` runs
  `tools/bundle-agent.mjs`, which copies the Node running it, `host.mjs`,
  `instructions.mjs` and every package pi needs into
  `src-tauri/agent-bundle/` (not in git), then `tauri build` with
  `src-tauri/tauri.bundle.conf.json` puts that folder in the app's
  resources as `agent/`. `agent.rs` uses it in release builds; development
  builds keep the repo's host and the Node on the PATH. `JELLO_NODE` picks
  another Node in both. Node is MIT licensed (ADR 0007).

#### Watching it work

- The Node agent host passes on pi's events as they happen, one JSON line
  each, and Rust sends them to the panel as `agent-step`. The panel draws
  every step as a row, live; there is no one-line status.
- Each tool draws itself. Looking at presses shows them as a strip with the
  gaps marked ("+120 ms gap"). A sound change shows the old drawing dashed
  under the new one, with old and new values. Playing shows the phrase on
  a lane with a playhead, and the keys light on the real keyboard. Listening
  shows the meters. Setting practice shows the exercise's tiles. Saving a
  memory shows its note.
- Thinking shows as one row, "Thought for 2 s", which opens to the text.
- Marks on the keyboard say who plays what: the agent's presses (lavender,
  numbered, now), the player's next key (outlined), the ones after it
  (dim numbers) and the ones done.
- Stop, or Escape, ends the run and any phrase it plays.

#### Showing instead of telling

- A reply is mostly Jello's own screens, with one or two short sentences
  beside them. Markdown stays for longer explanations the player asks for.
- `jello_show` puts a card in the reply. Its kinds: keys (marks on the real
  keyboard), lane (notes over beats, in one or more parts), progression
  (chords with their numbers in the key), compare (takes or options side by
  side with their measures), chart (a skill or measure over time) and sound
  (a sound's drawing). Jello checks every card's fields and refuses a wrong
  one like any value.
- `jello_options` offers 2 to 4 choices, of chords, a melody or a sound.
  Each gets Play and Use; Use puts it in the song, with Undo. A sound Play
  restores the original track after previewing, even if the player selects
  another track or removes an earlier one. Each open track has a temporary
  identity for this purpose; it is not saved to the song. If the original
  track is removed, its replacement is left alone.

#### Chats, caching and memory

- **Chats.** pi saves every chat as a JSONL session, with `sessionDir` set
  to Music/Jello/Chats. Attachments and hums go in a folder beside the
  chat. Each chat knows the song it began on and the jobs it went through.
  The Chats page lists them by day with search, a letter for each job and
  the song's name; opening one carries on where it stopped.
- **Caching.** pi's `cacheRetention: "long"` where the provider has it. The
  start of the prompt never changes inside a chat: the tools, then all
  three jobs' instructions together, then the memory as it was when the
  chat began. Switching tabs adds a message naming the job instead of
  changing the instructions, so the cache holds. The panel shows how much
  of the last request came from the cache.
- **Memory.** `jello_memory` remembers, changes and forgets notes. A note
  is a habit, a taste, something the player knows, a goal or what to do
  next, with the chat it came from and its date. Notes are saved in
  Music/Jello/Memory/notes.json. The agent saves them on its own; a switch
  on the Memory page makes it ask first. The player can forget any note.
  New notes reach the next chat, which keeps the cache.
- **Skills are measured, not guessed.** Rust keeps every practice try's
  result in Music/Jello/Memory/practice.jsonl and works out each skill's
  level (ten dots) and its trend. The agent reads them with `jello_look`
  (`skills` and `memory`).

#### The Tutor, to mastery

The Tutor takes over [Learning mode](#learning-mode-v2): its levels, from
Beginner to Master, are the Tutor's path, in seven areas.

| Area | Up to master | Jello measures |
|---|---|---|
| Technique | Even runs, holds, legato and staccato (smooth or short, set by how long a key is held, since keys have no velocity), trills, grace notes, octave moves with the arrows inside a phrase | Timing offset and spread, hold accuracy, evenness |
| Rhythm | Subdivisions, triplets, swing (long-short eighths), syncopation, polyrhythms (two pulses at once, like 3 against 2), odd meters like 7/8 | Offset per beat and per hand, swing ratio |
| Harmony | Inversions, voicings, sevenths and ninths (a chord key plus melody keys, or melody keys alone), secondary dominants (a chord borrowed to lead hard into the next), borrowed chords, changing key | Right notes held together, voice leading (how far each note moves to the next chord) |
| Ear | Intervals, chord qualities, progressions and melodies that Jello plays and the player plays back | Right notes, tries needed |
| Improvising | Over a loop: chord tones on strong beats, scales and modes, motifs, call and response | Chord tones on strong beats, notes in key, rhythmic variety, motif repeats |
| Pieces | Long two-handed pieces in sections, up to full hand independence where the layout fits | Per section and per hand, the together window |
| Writing | Reading and writing progressions and melodies, with the Composer | |

- **`jello_theory`** answers music theory exactly, from Rust, growing out
  of `harmony.rs`: the chord any notes make, chords as numbers in a key,
  scales and modes and their notes, intervals, how far each voice moves
  between two chords, and which keys play something at the current octave.
  The model asks it instead of counting half steps itself.
- **`jello_practice`** sets a piece. A piece has parts (left hand, right
  hand, or Jello's own accompaniment), each a list of notes or chord keys
  with a start in beats (fractions like 1/3 for triplets), a hold and an
  optional octave move before it; named sections; up to 64 bars and 2048
  notes. Settings: tempo, swing, count in, click, wait mode (it waits for
  the right notes), loop a section, a tempo ladder (faster by a step after
  a few clean tries), and hands separate (Jello plays the other part).
  Besides playing along: ear (Jello plays, the player answers), improvise
  (a loop plays and the rules are checked) and from memory (the lane hides
  after one listen).
- **Scoring in Rust.** Each press is matched to the nearest note of its
  part inside a window: hit, missed or extra, how many ms early or late,
  and how much of the hold was held. Each try sums these up, with the
  together window for notes both hands play at once. The window is the
  difficulty: about 150 ms at Beginner, 40 ms at Master. With "Coach after
  every try" on, each try goes to the agent by itself.
- **The keyboard's limits.** 24 melody notes and 24 chord keys of three
  notes. Long pieces use octave moves as steps; the Tutor picks or arranges
  pieces that fit and draws what it changed (dashed notes moved an octave).
  Richer left-hand chords need layer keys (an open question).

#### The Composer, to release grade

- **Now.** Progressions, melodies, loop layers and the whole sound profile.
  `jello_options` for choices, and `jello_notes` writes a layer's notes
  directly, at exact times and any pitch, not only what the keys reach.
- **Release grade needs the engine to grow.** Each piece is a roadmap step
  with its own ADR and an approved C++ design, and each gives the Composer
  a tool:
  1. Drums and sampled instruments (step 4, the sampler): built, with
     `jello_drums` ([ADR 0044](adr/0044-the-sampler.md)).
  2. Tracks and arrangement (step 5): several instruments with sounds of
     their own, sections like verse and chorus, and automation (values
     that move over the song). Tools like `jello_tracks`, `jello_arrange`.
  3. Effects and the mix (step 6): EQ, compression, reverb, delay, chorus,
     saturation, sends, sidechain and a master limiter. A tool like
     `jello_mix`.
  4. Listening grows with them: loudness in LUFS (the loudness streaming
     services measure), true peak, each track's spectrum, masking (two
     parts fighting over the same frequencies) and a comparison with a
     reference track the player attaches.
- **The way to a finished song.** Talk or hum, choose among options, build
  the arrangement section by section, render, measure, fix, until the
  measures meet the targets (like -14 LUFS, no clipping, bands close to the
  reference). Then the player listens and decides.
- Until steps 4 to 6 exist, the Composer is only as good as one synth and
  the looper allow.

#### The input box

Picked from four mockups on 2026-10-25 (layout D,
[canvas](https://claude.ai/artifact/T8taspEjURiSsXFoLdmMbH)).

- One framed box at the bottom of the panel. On top, three tabs: Type,
  Speak and Hum, the open one lit lavender. Under them the files waiting
  to go, a row each with an x, then what the tab shows, then the message.
- Under the box: Attach, the model (its list opens upward) and Send, which
  turns into Stop (Escape) while the agent works. The model list starts with
  a Thinking row of the levels that model has (Off to Max); the pick is kept
  in `jello-agent.json` with the model, and the button shows it in short
  words (GPT-6.1 Sol · Med). The instructions (`instructions.mjs`) carry the
  player's working style; facts about the player stay in Memory, on the Mac. The header keeps only
  Chats, Memory and New.
- **Type** is the message field. Return sends, Shift+Return starts a line.
- **Speak** opens with the mic off; only its Start button turns the mic
  on (asking first, the first time, to download the speech model; after
  the download it waits for Start again). Seven bars show the mic's level;
  the words fill the message, which is read-only meanwhile. Done, or
  another tab, keeps the words and opens Type to edit them; Return or Send
  sends them once the last words are in.
- **Hum** holds the whole hum, Ready to Done, inside the box; the mic
  turns on only at its Start. While it
  counts in, listens or reads, Type and Speak wait. Once read, the roll and
  the key guess show, the message becomes "Describe it" with the vibe
  words under it, and Send sends the hum with it. Removing the hummed tune
  from the files ends the hum.
- Send works once: a quick second click or Return does nothing until the
  run starts.

#### Attachments

- The paperclip, or a drop on the panel. pi sends only text and images, so
  Jello turns each file into those first and shows a card of what it took
  before sending:
  - An image goes as it is, scaled to the provider's limit.
  - A PDF goes as each page's picture and its text, up to 20 pages, read
    with pdfium through `pdfium-render`. The pdfium library is loaded from
    `pdfium` in Jello's settings folder, `JELLO_PDFIUM`, or the system's.
  - A video goes as 12 frames plus measures of its sound: tempo, key,
    loudness, brightness, and the melody's notes when one is clear.
  - An audio file, like a reference track, goes as measures only.
  - A text file goes as its words, up to 40,000 characters.
- FFmpeg decodes video and audio as a separate program (Homebrew's, or
  `JELLO_FFMPEG` and `JELLO_FFPROBE`), so its GPL build is fine and nothing
  links to it. Licenses: pdfium (BSD style), `pdfium-render` (MIT or
  Apache-2.0); all fit GPL-3.0.
- Up to 8 files wait at once (`attachments.rs`). Sent files are copied into
  the folder beside the chat, up to 200 MB each.

#### Voice

- **Mic.** The C++ engine opens the input device through miniaudio, as a
  second device beside the output, mono at the engine's rate, only while
  something listens. The mic's audio thread writes into `CaptureRing`
  (`engine/src/capture.*`): lock-free, one writer and one reader, about 21
  s of room. When the reader falls that far behind, the newest sound is
  dropped and counted, since only the reader moves where reading starts.
  `mic.rs` takes it out every 50 ms, keeps at most 120 s and sends the
  level to the screen. The system asks for the mic the first time
  (`Info.plist`); in development macOS asks for the app that started
  `tauri dev`. The mic is not yet aligned for input latency.
- **Dictation.** whisper.cpp (MIT) turns speech into words on the computer,
  through `whisper-rs` (`dictation.rs`), at 16 kHz with a prompt of music
  words. Its model, `ggml-base.en.bin` (148 MB), downloads once from
  Hugging Face after asking, through curl, and its SHA-256 is checked. Words
  appear in the message about every second, on the input box's Speak tab;
  Return sends; 60 s at most. The
  audio is never sent. Building it needs cmake.
- **Hum.** The input box's Hum tab goes Ready, Count in, Listening, Done. The player picks
  the count in, the click, a set or free tempo and the mic, and sees its
  level. Pitch detection (YIN) runs in Rust beside `measures.rs`; a note is
  a stretch of steady pitch, and the tempo and key are estimated. Below:
  "Describe it" (the message itself) and vibe buttons. Send gives
  the agent the notes, their times, the estimates and the words, never the
  audio. The Composer answers with three readings: as sung, on the beat,
  and with chords, each with Play, Use and Practice. The Tutor can take a
  hum too, to learn to play it. The recording saves with the chat.
- **Hum as built** (`hum.rs`, `pitch.rs`): the count in is 0 to 2 bars at
  the song's tempo; the click can stop after it. The reading drops the count
  in, keeps 60 s, saves a 16 kHz WAV and attaches "Hummed tune" with the
  tempo, a key guess and every note in seconds and in beats. The panel
  draws the notes in their colors. A melody option's Practice sets it as a
  practice piece: notes for the right hand, chords for the left.

#### Build order

Each step is explained and gets a yes before its code, then is checked in
the real app.

1. The Node agent host and the panel: pi's SDK session, live steps, Stop,
   sign-in and the model picker. It replaced 0040's Tutor, which is gone.
2. Saved chats and caching.
3. Cards: `jello_show`, sound change drawings, `jello_options`,
   `jello_notes`.
4. `jello_theory`.
5. `jello_practice`: pieces, scoring, the practice screen, coaching after
   every try.
6. Memory and skills.
7. Attachments.
8. Mic capture (C++ design first) and dictation.
9. Humming and its three readings. Steps 1 to 9 are built.
10. Release grade: roadmap steps 4 to 6, each with its own ADR.

The Producer is designed after these, asking first.

## Sketch (built 2026-11-12)

A new tab between Play and Compose: Play, Sketch, Compose. Sketch shows
every sound Jello has, lets the player hear each one, describe a song, and
have the agent make its first version. Decided one topic at a time:

- **No song needed.** Sketch opens without a song and never touches the open
  one. Once the player is satisfied, Open in Compose makes a new song
  through the harness and opens it in Compose.
- **A click on a sound** plays a short phrase that suits it (a bass line for
  a bass, chords for keys, a beat for a kit) in the picked scale and octave.
  The sound stays picked, and the typing keys play it until another is
  picked.
- **Describing.** First one big narration, typed or spoken. The agent splits
  it into part cards (Intro, Verse, Chorus and so on), each with its bars,
  its sounds and its words. Each part can then be played, edited and
  removed, and new parts added.
- **Mixing.** A simple strip per sound in the sketch (volume and left or
  right, as dot rows) and effect flavors heard on the picked sound (Room,
  Hall, Echo, Warm, Punch, Wide: working names). They carry into the new
  song. The full Mix panel stays in Compose.
- **Layout B** (picked from
  [three layouts](https://claude.ai/artifact/1XinzMAJwZikWGzfbhqqgV)). One
  column left of the keyboard (changed 2026-11-12): the Mix in the top half
  (the strips, then the flavors), every sound by role in the bottom half
  (Keys, Organs and pads, Leads, Bass, Guitar, Drums), each half moving on
  its own. The stage takes the rest of the row; only the Jello AI rail
  narrows it. Above the keyboard: the Story box (the narration, Speak,
  Split into parts), the row of part cards with + Part, then a strip with
  Scale, Octave, Tempo and the picked sound, as wide as the keyboard; with
  the rail open the strip drops the picked sound and the scale picker wraps
  to two lines. The band under the keys that waits for the looper lane is
  used by the column and stage until the lane shows. The
  octave steps dim where the keys' notes would leave the range. The Story
  box takes the height the 180px row of part cards leaves. Open in Compose
  sits in the top bar where the song buttons are, dimmed while the sketch
  is empty (no scale, chords, parts or notes; `is_empty_sketch`); the
  song name's place is empty.
- **Where a sketch lives** (settled 2026-11-12): a song file in
  `Music/Jello/Sketches`. Opening Sketch saves the open song and sets it
  aside; leaving Sketch opens it again. Sounds, mix, parts and the agent
  reuse what songs already do. Open in Compose turns it into a new song in
  Songs.
- **Roles** (settled 2026-11-12, `roles.rs`): a `.sound` file may say
  `role = "bass"` (or keys, pads, leads, guitar); the pack sounds do. Others
  are guessed from their name's words, else Keys. Kits are Drums; an
  instrument a preset plays is left out, other instruments are Keys.
- **Phrases** (settled 2026-11-12): one per role, about 2 seconds, in the
  picked scale and octave. Keys: three chords. Pads: two long chords.
  Leads: a quick run up and down. Bass: root, root, fifth, octave, low.
  Guitar: a strummed chord twice. Drums: one bar of kick, hat, snare, hat.
- **Flavors** (settled 2026-11-12): on/off, several at once, on the picked
  sound's track, made of Mix's own effects. Room: small reverb. Hall: big
  reverb. Echo: delay on the beat. Warm: tape saturation and softer highs.
  Punch: compressor. Wide: chorus. In Compose they are plain Mix effects.
- **Parts** (settled 2026-11-12): a part card is one of the sketch's
  sections, with a `words` line saying what happens in it. + Part adds an
  empty one (8 bars), Edit changes its name, bars and words, x removes it,
  and Play opens it in the loop. Split into parts sends the agent "Split
  into parts:" and the story; it adds the parts with `jello_arrange add` and
  drafts each one (`agent-host/instructions.mjs`, Sketch).
- **Built** (2026-11-12): Rust `sketch.rs` (commands), `roles.rs`,
  `sketch_phrases.rs`, `sketch_tracks.rs` (a click picks the sound's track,
  made if needed; an untouched one is dropped for the next), `sketch_flavors.rs`;
  page `ui/SketchSounds.svelte`, `SketchPage.svelte` (Story, parts, tune
  strip), `SketchParts.svelte`, `SketchStory.svelte`, `SketchMix.svelte`,
  `SketchDots.svelte`, `sketch.ts`, `sketch.css`. Leaving Sketch, or the
  page loading again, opens the song set aside.
- Previews today borrow the picked track's sound and give it back
  (`cards.rs` `play_choice`, `drills.rs` `hear_target`): a starting point
  for hearing a sound without changing a song.

## Performance and system check

**The CPU makes the sound, the GPU does the visuals and AI.** Live audio must
finish every buffer within a few milliseconds; a GPU round trip adds delay and
jitter, and one late buffer is an audible click.

- CPU: process audio in small blocks with plain loops (the compiler turns them
  into SIMD). Tracks are independent, so they can later run on separate cores.
- GPU: visuals (spectrum, waveforms, falling notes) and AI (local models,
  transcription, pitch analysis, voice conversion).

**System check:**

1. Read the specs (CPU, cores, RAM, GPU) to show the user and pick defaults.
2. Benchmark the engine: render a burst of voices and effects silently, time
   it, and set safe limits.
3. Find the lowest safe latency: try smaller audio buffers on the real device
   and keep the smallest one that never glitches.
4. Keep watching: a live DSP load meter. Near the limit, warn or lower quality
   instead of crackling.

## Platforms

| | Laptop | Desktop |
|---|---|---|
| OS | macOS (Apple Silicon) | Windows 11 (assumed) |
| Hardware | | Ryzen 7 9800X3D, RTX 5070, 32 GB RAM |
| Audio | CoreAudio | WASAPI low-latency or exclusive; ASIO later with an audio interface |
| Webview | WebKit (no Web MIDI) | WebView2 |

Checks run locally, not on GitHub (GitHub Actions cost money, so they are
off since 2026-11-05): `npm run check` builds and tests everything, on the Mac
before each push and on the Windows machine when Windows work is checked. It
cannot hear anything: sound still gets checked by ear on each machine.

## UI design process

**Play mockups (2026-12-22).** Keep the local December 22 keyboard, including
its size, lettering, note colors and lighting. Change the typography around
it and leave the Jello wordmark out. The repeated dots across the rest of
the UI feel too close to Breader. Keep the controls quiet and let the notes
move. Ribbon draws a strand per pitch, Roll lines up the layers by bar, and
Deck puts a green pitch display above the keys. The choice is still open.

The user is very particular about UI, so UI is its own long, iterative track,
not a side task of each feature.

Stage uses dark tiles on a plain dark page and one permanent color for
each note letter ([ADR 0014](adr/0014-one-color-per-note-family.md)):
C lavender (#BFA5FF), D peach (#FFBC9A), E mint (#8BE6C2), F butter (#F5DD8C),
G pink (#FF91C4), A ice blue (#A9D8F5), and B pearl (#EAE4DB). Sharps share
their note letter's color across octaves. Chord keys use the root's
color; the readout colors each note. Since 2026-10-23 the page has no dot
grid, notes send no beams up it, and the keyboard sits on no box or status
line, so the space beside the keys stays free for more things later. The dev toggle, alternative
themes and saved theme selection are removed. Development and packaged
builds use the same colors, with no palette name shown in the app.

Still to design: the Produce screen (a dev panel for now,
[ADR 0016](adr/0016-play-compose-and-produce-tabs.md)). Compose's tape, its
chord guidance and the sound panel (below) are built. The tabs are words;
every other button is an icon ([below](#icons-not-words-2026-12-22)).

Until 2026-10-22, each screen was explored with mockups and built only
after approval. Since then, UI is built straight in the settled look
(Stage, note colors, white values, lavender only for what is picked, no
pills) and checked in the real app; the user asks for changes while using
Jello. Until a screen is built, it is a plain "dev panel" placeholder that
only exposes the feature for testing.

### Icons, not words (2026-12-22)

The user asked for UI instead of text: no helper text anywhere, and every
icon says what it is when hovered, in as little as possible. Where an older
passage here quotes a button's words or a line of help, this section wins.

- **Hover labels.** Anything with a `data-tip` shows one small label right by
  it once the pointer rests 220 ms, and the next one at once while moving
  along a row (`ui/tip.ts`, `ui/Tips.svelte`). A label is at most 32 letters,
  never a sentence; `data-keys` adds the key caps that do the same. A press
  hides it. Every icon button also has an `aria-label`.
  `tools/tests/ui-icons.test.mjs` fails when one is missing or too long.
- **Shared pieces.** `ui/icons.ts` and `Icon.svelte` (one set of line icons,
  and which one an instrument, effect, role or flavor gets),
  `ui/controls.css` (icon buttons, dashed tiles, fields), `Stepper.svelte`
  (an icon and a number, stepped or typed), `DigitField.svelte`,
  `ui/key-face.ts` (what each key draws).
- **Nothing for decoration.** An icon stands alone, or beside a number or a
  value it explains, or is an action (download, rename, open a list). It never
  stands beside a word that says the same, and nothing is drawn that means
  nothing. The user asked for this on 2026-12-22, and it took the icons off
  instrument, preset, effect and track names and the made-up tunes off the
  song tiles.
- **Same meaning, same look.** A dashed tile with a plus adds one. Lavender is
  what is picked or on. A breathing icon is busy. A shake says no.
- **Top bar.** Tabs in words; the open song's name in the middle opens Songs;
  Keys, Sound, Mix, Render WAV and Jello AI are icons at the right.
- **Tracks and looper.** A track is its number and its name; past four
  tracks only the picked one has room for its name, and the others show their
  instrument's icon instead. The recording length is 16 bars to click, lit up to it, with a loop
  icon for any length; vibrato, glide and pedal are icons lit while held.
- **Compose.** Every tape row is headed by an icon and ends in a dashed plus.
  A picked section opens its details in a rail on the left, its moves drawn
  as ramps. Play and Save are off while there is no loop.
- **Sound.** Eight pages as icons, the open one its name instead. An icon at the top
  right says whether changes move sounding notes or wait for the next one.
  Every sound is a tile on the [Instruments page](#instruments-page).
- **Mix.** Strips by icon and number, effects by name; `+` opens every effect
  as a tile.
- **Songs.** A tile each; the open song's pencil renames it in place.
- **Keys.** Press a key and it shows as a keycap with its notes beside it over
  a drawn piano (or a guitar neck); an empty keycap breathes until one is
  pressed. The scale picker is one octave of piano and a tile per kind drawn
  as twelve dots.
- **Sketch.** An empty Story is two big icons, say it or write it. Roles and
  flavors are icons; a part card shows its sounds' icons.
- **Agent rail.** Icons for Learn, Chats, Memory, New chat, Type, Speak, Hum
  and Attach; thinking is one icon with its seconds; a take is its number with
  swap, check and bin.
- **Practice and drills.** Settings are one row of icons and results are dots
  and numbers. A drill shows only its choices, or the sound to match and how
  close it is (`drills.rs` sends just the answer, no sentence).
- **Limits on typing.** Song, preset, track and section names stop at 40
  letters, and an empty section name puts the old one back. Double clicks
  never add, remove or open twice.
- **Checked** (2026-12-22): every button double clicked fast, text fields
  tried empty, with spaces, odd characters and 200 letters, and every screen
  looked at in the app's own WebKit window. The clicking found one engine
  crash: a silent voice read the freed instrument it last played, fixed in
  `Voice::start` (`engine/src/voice.cpp`).

### Compose screen

The tape look, [ADR 0022](adr/0022-compose-as-a-tape.md), picked over
chord cards and a dot-matrix readout. It sits above the keyboard, as wide as
the keyboard's panel. At the default window (1100x720) there are only
157 px between the tabs and the keyboard, so the approved stacked mockup was
refitted side by side (approved 2026-10-20): about 125 px tall, 16 px of
room above and below, and it still fits at 1000x640.

- **Lean rows** (mockup C, picked 2026-10-25, when the taller track row
  and transport left the guidance panels 11 px). Under the top row, each
  row is headed by an icon (words until 2026-12-22): the progression (or
  the key while the picker is open), the sections, then the tried chords.
  Tried holds the chords tried as chips,
  newest at the right, and Next says the chord numbered 1 on the keys, its
  key and why. A picked chord or section swaps that row for its buttons.
  The guidance columns and the hint line are gone: the keys show the
  numbers, dots and Return's ADD. At 1352x822 the rows end 19 px above the
  track row.
- **Rough timing.** The user composes by feel: not exact, and not fully on
  the beat. Each chord keeps the whole length it was held, in seconds, and
  is never snapped to the beat.
- **Top row.** Key on the left, Song next to it, Trying on the right: each
  a small Doto label over its value. Chord and key names keep their case,
  as on the keys ("Am", "Db major"); only the labels are capitals.
- **Room.** 16 px above the tape and below it. In a short window both
  shrink alike; in a tall one only the room below grows, so the tape stays
  under the tabs. The keyboard never moves.
- **Key.** Before a key is picked, it says "Pick a key" and the picker is
  open: two rows of 12, major above and minor below, each name in its home
  note's color (by pitch, so Db is C's purple and Bb is A's blue, like the
  keys). The picker sits in the song lane's place, exactly its height.
  Once picked, it folds into a
  readout ("C major" and a chevron); clicking that opens the picker again,
  and clicking it once more closes it.
- **Song.** The number of chords and the total length ("4 chords, 9.2 s"),
  or "No chords yet". Song and Trying show once a key is picked.
- **Trying.** The chord tried last, in its root's color, with its reason
  ("Em in the key. Gentle and a little sad. It often moves on to Am."), or
  "Play a chord to see how it fits." before any. Too long, it ends in
  "..." on its one line.
- **Song lane.** A play button and one block per chord: as wide
  as it was held, at the same width per second across the whole song,
  outlined and tinted in its root's note color, with its name and length.
  When the song outgrows the lane, it scrolls to keep the newest chord in
  view, with no scrollbar (a trackpad or Shift and the wheel scroll it
  back). The play button stays put; only the blocks scroll. Playing never
  scrolls the lane.
- **Names are never cut off.** Every block, the growing one too, is at least
  as wide as its name and length. On the mockup's scale (36 px a second)
  that is about 1.1 s, so shorter chords look a little longer than to
  scale; the seconds shown always give the true length.
- **Holding.** While a chord is held, a dashed block grows at the end.
  Return adds the chord being held, or the one just let go of; added while
  held, it keeps growing until it is let go. Delete takes the last chord
  off.
- **Hearing it.** Clicking a block lights it and plays that chord for its
  own length, with a playhead sweeping across. The play button plays every
  chord in turn, and the keyboard lights them as they come
  ([chord guidance](#chord-guidance)).
- **Empty song.** A dashed tile with a plus, which adds the chord tried
  last. The play button comes with the first chord.
- **Timing.** Rust times each chord (`src-tauri/src/compose.rs`): from its
  key going down to it coming up, read as each command starts, so waiting
  for a lock never counts. Losing the window's focus ends every held chord.
  The page gets each chord's length in milliseconds and whether it is still
  held, and where the playhead is: which chord and how many milliseconds
  into it. Rust works that out from the song's position in the engine and
  the lengths it sent. Each chord also carries its root (0 to 11) for its
  color, and `holding` is the chord held right now that isn't in the song
  yet: the dashed block. The page asks again after every key press and
  let-go, and every 50 ms while the song plays; in between, it grows held
  blocks and moves the playhead by its own clock, so they glide.
- **Build slices.** 1: Rust keeps each chord's length (done; the dev panel
  shows it). 2: a song player in the engine plays one chord, or the whole
  song, each for its own length, on its exact samples (done). 3: the tape
  screen replaces the dev panel (done, `ui/ComposeTape.svelte`).

### Sound panel

[ADR 0033](adr/0033-the-sound-panel.md): it replaces the sound's dev
panel. The mockups were approved one decision and one page at a time
(2026-10-22).

- **Where.** The Sound icon in the top action row (a small wave, lavender
  while open) opens it in the tape's
  place: 16 px under the tabs, as wide as the keyboard's panel and 320 px
  tall at fullscreen. The keyboard and the looper's lane stay in view, and
  every key keeps playing. Page tabs along its top, icons with the open one
  named: Instruments ([its page](#instruments-page)), Oscillators, Notes,
  Filter, LFOs, Connections and Amp (and Drums on a drums track). It opens on
  Instruments, and an
  icon at the right end says when changes are heard; the notes and hints
  quoted for each page below are now that icon and hover labels.
- **Values.** Each one is a name in small capitals, its number in Doto with
  the unit dimmer, and a row of dots lit from the first up to the value.
  Drag along the dots, or click one to jump there. A row lights
  `1 + round(share * (dots - 1))` dots, along the value's own curve: times
  go as `10000 ms * share^3`, so short times, where small changes are
  heard, get most of the row; the cutoff and an LFO's speed in Hz go in
  octaves; cents of a connection's pitch go as a cube too.
- **Picking.** Clicking a value (its name, number or dots), dragging it, or
  a drawing's square picks it: its frame and name turn lavender, its square
  is ringed, the drawn keyboard's arrow keys are framed, and the page's
  note becomes the value's name with "step" and "ten steps" beside the
  arrows. Left and right step it once, up and down ten times, and a held
  arrow keeps stepping. A step is 1 in the value's unit (ms, %, Hz, cents,
  copies, presses, steps), 0.1 for octaves, the shown digit for an LFO's
  Hz (0.01 below 1 Hz, 0.1 below 10, then 1), and the next note length for
  beats (1/16 to 128). Clicking empty panel space, another page or the
  Sound button lets go. The arrows play nothing and never reach Rust; Esc
  keeps its looper job.
- **Look.** A dark panel, dotted lines between its parts, Doto
  labels and square corners. Drawings are dotted white lines on a faint
  grid of dots, with square handles. Drawings, numbers and lit dots are
  white; lavender marks only the open page, the picked value and chosen
  tiles. A setting that would do nothing is dimmed to a third.
- **Oscillators.** Three side by side, each "Oscillator 1" to 3 with its
  kind's name as the hint (and the `\` key on oscillator 1, which still
  steps it). A drawing of what it plays around a faint middle line, as
  tall as its level, showing 2 cycles on the note and twice as many each
  octave up (from 0.5 to 16), so the tuning shows too; noise draws a fixed
  scribble. Its square, at the right end, drags the level; a square's
  drawing has a second one on its fall, which drags the width sideways.
  Under it, the kind tiles in one row (eight since the flute, 2026-11-26).
  A string and a flute draw nothing: their extra row of values takes the
  drawing's room so the panel fits. Then level and width, the width dimmed unless
  the kind is a square. On the row below, octaves, half steps and cents
  with dots growing either way from a middle zero, written as bare
  numbers since their names say the unit (with units, "-12 half steps"
  and "-100 cents" would not fit side by side), dimmed while the level is
  0 or the kind is noise; a silent oscillator's drawing is dimmed too.
  Note: "Changes start with the next key you press".
- **Notes.** Loudness ("how each
  note rises and fades"): the envelope drawn, KEY UP where the key comes
  up, each stage up to 90 px on the time curve; the peak's square drags
  the attack, the next corner the decay sideways and the sustain up and
  down, the KEY UP square the sustain, the last one the release; then
  attack, decay, sustain and release. Unison ("copies of each note"): a
  picture of the copies, not draggable, spread left to right and detuned
  up and down; copies (7 dots, one per count), detune and spread. Tuning:
  A4 in big digits, 415 to 466 Hz. Under it, vibrato rise and vibrato
  fall, then glide time, with no headings or hints of their own, since
  the drawn keyboard marks left Shift VIBRATO and left Option GLIDE (the
  column had no room for both keys' headings). Note: "Changes start with
  the next key you press".
- **Filter.** Filter, its hint saying what the type does ("takes the top
  off", "takes the bottom off", "keeps one band" or "cuts one band out"):
  the type's real curve from 20 Hz to 20 kHz with the resonance's bump or
  notch, and a faint curve, ENVELOPE PEAK, where the envelope takes the
  cutoff. Its one square drags the cutoff sideways and the resonance up
  and down (a notch's only sideways); at a low-pass's far right or a
  high-pass's far left the cutoff reads "open". Under it, four type tiles,
  each with its curve. Picking one keeps the cutoff and resonance. Filter envelope ("opens it as each note starts"):
  drawn like loudness, with its peak and sustain in octaves; amount (0 to 8
  octaves), attack, decay, sustain and release. Key tracking ("follows the
  note"): 0% and 100% as faint lines, the song's line lit through middle C
  and a square at its right end. Note: "Cutoff and resonance move notes
  already sounding".
- **LFOs.** The list: all 8, each with its number, its shape and what it
  moves (from the connections); unconnected ones are dim, and a click opens
  one. Its shape ("LFO 1 shape", the shape's name as the hint): two cycles
  drawn, its start a solid square and, per note, its spread a shaded band
  ending in a hollow square ("each note starts in the shaded part"). The
  steps shape draws its steps instead, a square on each to drag its height
  and one at the right end to drag how many there are (1 to 32). Under it,
  8 shape tiles. Speed: [Per note | Shared], [Hz | Beats | Presses], then
  speed, start, spread and smooth. Delay, fade-in: the wobble waiting, then
  growing, with a square at the end of each; delay and fade-in, in ms or,
  while the speed is in beats, beats; [Keeps going | Once]. Dimmed: smooth
  unless the shape jumps (square, both saws, random steps, steps), and
  spread and once while shared. Note: "Changes here move notes already
  sounding".
- **Connections.** The list ("6 of 64"): only connections in use, numbered
  in order, as "LFO 1 -> pitch" (an arrow on screen); a long one ends in
  "...", and many scroll. The open one is framed, with an x that removes it.
  "+ New connection" fills the first free place: the first LFO nothing uses
  yet, moving the pitch by 0, so nothing changes until its amount does.
  Moved by: the 8 LFOs (number and shape), the vibrato key, note height,
  random and both envelopes. Moves: every target, in four groups (Notes,
  Oscillators, Filter and LFO speed) whose names sit two by two above one
  group's targets at a time. Opening a connection shows its target's group;
  clicking a name shows another. The shown name is lavender with dots under
  it, like the page tabs, and the one holding the target is white. The hint
  says "moves while it sounds" or "read as each note starts". A shared LFO's
  speed is dimmed unless a shared LFO moves it. How much (in the target's
  unit): a picture of the move, not draggable; the amount, its dots growing
  either way from a middle zero; [Both ways | One way]; "Snap to notes",
  dimmed unless the target is a pitch, styled like the looper's snap switch.
  Scaled by: nothing, the 8 LFOs and the other sources. Note: "Changes here
  move notes already sounding".
- **Sending.** Each change sends its whole group, through `set_oscillator`,
  `set_loudness_envelope`, `set_unison`, `set_tuning`,
  `set_vibrato_key_times`, `set_glide_time`, `set_filter`,
  `set_filter_envelope`,
  `set_key_tracking`, `set_lfo` or `set_connection`, and the panel shows
  Rust's answer. Steps start from the value Rust answered last.
- **Code.** `ui/SoundPanel.svelte` holds the frame and the page tabs; a
  component per page (`ui/SoundOscillators.svelte`, `ui/SoundNotes.svelte`,
  `ui/SoundFilter.svelte`,
  `ui/SoundLfos.svelte`, `ui/SoundConnections.svelte`), one for a value
  (`ui/SoundValue.svelte`) and one for a drawing's square
  (`ui/SoundHandle.svelte`). What is picked lives in `ui/Stage.svelte`, so
  the arrow keys (sent from `ui/main.ts` to `stepPicked`) and the framed
  arrow keys reach it. The curves, steps and drawings' math are in
  `ui/sound-scales.ts`; the look is in `ui/sound-panel.css`.

## Open questions

Ask the user one at a time, when the step that needs the answer comes up.

- Is a level a version of a song (5 difficulties per song) or a tier of the
  course (different material per level)? Leaning: tiers.
- Design system for screens after the start page. They follow the start
  page's Stage look (ADR 0010); the details are settled screen by screen
  (see [UI design process](#ui-design-process)).
