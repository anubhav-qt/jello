<!-- One key: what is printed on it, and the note, chord, wave or drum it
     plays, or what it does to the beat. -->
<script lang="ts">
  import {
    shortWhy,
    type BestNext,
    type ChordGuide,
    type Fit,
    type SongKeys,
  } from "./compose";
  import { colorForNote, NOTE_COLORS } from "./note-colors";
  import {
    kindOf,
    noteName,
    notesOf,
    type KeyLayout,
    type KeySpec,
  } from "./keyboard";
  import { LOCK_MARK } from "./keys";
  import Icon from "./Icon.svelte";
  import { faceOf } from "./key-face";
  import LooperFace from "./LooperFace.svelte";
  import type { PracticeMark } from "./practice";
  import { looperFace, type SoundView } from "./sound";
  import { KINDS } from "./sound-scales";

  interface Props {
    spec: KeySpec;
    layout: KeyLayout;
    // Whether the key is held down right now, and whether by the agent,
    // playing a phrase.
    held: boolean;
    byAgent: boolean;
    // Whether the picked track's loop presses the key right now.
    byLoop: boolean;
    // The agent's mark on the key, from a keys card, or undefined.
    mark: string | undefined;
    // Practice's mark on the key, which hides the agent's, or undefined.
    practiceMark: PracticeMark | undefined;
    // The sound, the tempo and the looper, or null until Rust has said.
    sound: SoundView | null;
    // How many beats into what the looper is doing it is now, for right
    // Shift's face.
    looperBeats: number;
    // Compose's guidance for each chord key. Empty outside Compose.
    guide: Record<string, ChordGuide>;
    liveGuide: Record<string, ChordGuide>;
    compatible: Record<string, string>;
    melodyNext: Record<string, BestNext>;
    // Compose's guidance for each melody key. Empty outside Compose.
    melody: Record<string, Fit>;
    // The notes of the chords held now, as pitches from 0 (C) to 11 (B).
    // Empty outside Compose.
    chordNotes: number[];
    // The chord keys Compose's song lights while it plays, or null.
    song: SongKeys | null;
    // What each action key does on the open tab, like "add" for Return.
    actions: Record<string, string>;
    // True while a value is picked in the sound panel, so the arrow keys,
    // which step it, are framed.
    stepping: boolean;
  }

  let {
    spec,
    layout,
    held,
    byAgent,
    byLoop,
    mark,
    practiceMark,
    sound,
    looperBeats,
    guide,
    liveGuide,
    compatible,
    melodyNext,
    melody,
    chordNotes,
    song,
    actions,
    stepping,
  }: Props = $props();

  const ARROW_KEYS = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];

  let isStepping = $derived.by(() => {
    if (!stepping) {
      return false;
    }
    return ARROW_KEYS.includes(spec.code);
  });

  let action = $derived(actions[spec.code]);
  let liveNext = $derived(liveGuide[spec.code]?.next);
  let noteNext = $derived(melodyNext[spec.code]);
  let worksWith = $derived(compatible[spec.code]);
  let kind = $derived.by(() => {
    if (action !== undefined) {
      return "action";
    }
    return kindOf(spec.code, layout);
  });
  let note = $derived(layout.notes[spec.code]);
  // The notes it plays, lowest first. A chord's lowest note is its root, the
  // note it is named after.
  let notes = $derived(notesOf(spec.code, layout));
  let color = $derived.by(() => {
    if (notes.length > 0) {
      return colorForNote(notes[0]);
    }
    return NOTE_COLORS.C;
  });

  let name = $derived.by(() => {
    if (kind === "note") {
      return noteName(note);
    }
    return { pitch: "", octave: 0 };
  });

  // A flute's breath key shows the open note it blows with no finger down.
  let openWords = $derived.by(() => {
    if (layout.open_note === null) {
      return "";
    }
    const open = noteName(layout.open_note);
    return `${open.pitch}${open.octave}`;
  });

  // What Compose says about the chord this key plays, if anything.
  let chordGuide = $derived(guide[spec.code]);

  // A chord key shows its chord's name, the way a chord chart writes it,
  // like "C" or "Cm". Compose spells it for the song's key.
  let chordName = $derived.by(() => {
    if (kind !== "chord") {
      return "";
    }
    if (chordGuide !== undefined) {
      return chordGuide.name;
    }
    return layout.chords[spec.code].name;
  });

  // How well that chord fits the song's key, for Compose's outline.
  let fit = $derived.by(() => {
    if (kind !== "chord") {
      return undefined;
    }
    if (chordGuide === undefined) {
      return undefined;
    }
    return chordGuide.fit;
  });

  // Whether that chord is one of the best to play next, by its rank: 1 is
  // the strongest. Undefined if it isn't one, while the song plays, since
  // the keys show the song then, and once a chord is tried, since the keys
  // then number what follows it instead.
  let bestRank = $derived.by(() => {
    if (kind !== "chord") {
      return undefined;
    }
    if (song !== null) {
      return undefined;
    }
    if (Object.keys(liveGuide).length > 0) {
      return undefined;
    }
    if (chordGuide === undefined) {
      return undefined;
    }
    if (chordGuide.next === null) {
      return undefined;
    }
    return chordGuide.next.rank;
  });

  // The corner's three squares, lit like signal bars: all three for the
  // strongest, one for the third.
  let bestSquares = $derived.by(() => {
    const squares: boolean[] = [];
    if (bestRank === undefined) {
      return squares;
    }
    const lit = 4 - bestRank;
    for (let square = 1; square <= 3; square++) {
      squares.push(square <= lit);
    }
    return squares;
  });

  // While Compose's song plays, whether this key plays the chord playing...
  let isSongNow = $derived.by(() => {
    if (song === null) {
      return false;
    }
    return song.now.includes(spec.code);
  });

  // ...and how full it is if it plays the chord coming next, like "40%",
  // full as that chord starts. Undefined if it doesn't.
  let songFill = $derived.by(() => {
    if (song === null) {
      return undefined;
    }
    if (!song.next.includes(spec.code)) {
      return undefined;
    }
    return `${song.share * 100}%`;
  });

  // Compose dims a melody key whose note is outside the song's key...
  let isOutside = $derived.by(() => {
    if (kind !== "note") {
      return false;
    }
    return melody[spec.code] === "outside";
  });

  // ...and fills one that plays a note of a chord held now, even outside
  // the key, since that note sounds right over that chord.
  let isChordNote = $derived.by(() => {
    if (kind !== "note") {
      return false;
    }
    return chordNotes.includes(note % 12);
  });

  // The wave key draws the kind the first oscillator plays, once Rust has
  // said which.
  let wave = $derived.by(() => {
    if (kind !== "wave" || sound === null) {
      return null;
    }
    const playing = sound.oscillators[0].kind;
    return KINDS.find((each) => each.name === playing) ?? null;
  });

  // Right Shift runs the looper and shows what it is doing.
  let isLooper = $derived.by(() => {
    if (kind !== "beat") {
      return false;
    }
    return layout.beat_keys[spec.code] === "looper";
  });

  // What any other key that does something shows.
  let face = $derived.by(() => {
    const canClear = sound !== null && sound.looper.state !== "idle";
    return faceOf(kind, spec.code, layout, action, canClear);
  });

  // What the key's hover label says: what it does, or in Compose why its
  // chord or note fits, or nothing.
  let tip = $derived.by(() => {
    if (isLooper && sound !== null) {
      return looperFace(sound, looperBeats).tip;
    }
    if (wave !== null) {
      return `Wave: ${wave.name}`;
    }
    if (face !== null) {
      return face.tip;
    }
    if (liveNext !== undefined && liveNext !== null) {
      return shortWhy(liveNext.why);
    }
    if (noteNext !== undefined) {
      return shortWhy(noteNext.why);
    }
    if (chordGuide !== undefined) {
      return shortWhy(chordGuide.why);
    }
    return undefined;
  });

  // What the picked kit calls the drum this key hits ("gong" on the china
  // pad, docs/design.md#drum-families), or the pad's own name.
  let drumLabel = $derived.by(() => {
    const pad = layout.drums[spec.code];
    if (pad === undefined) {
      return "";
    }
    if (sound === null) {
      return pad;
    }
    const found = sound.drums.pads.find((each) => each.name === pad);
    if (found === undefined) {
      return pad;
    }
    return found.label;
  });
</script>

<div
  class="key"
  class:is-half={spec.half === true}
  class:is-held={held}
  class:is-agent={byAgent}
  class:is-loop-now={byLoop}
  class:is-marked={mark !== undefined && practiceMark === undefined}
  class:is-practice-next={practiceMark?.state === "next"}
  class:is-outside={isOutside}
  class:is-chord-note={isChordNote}
  class:is-looper={isLooper}
  class:is-stepping={isStepping}
  class:is-song-now={isSongNow}
  class:is-song-next={songFill !== undefined}
  class:is-drum-mode={kind === "drum mode" && layout.drum_mode}
  style:--w={spec.width}
  style:--song-fill={songFill}
  data-code={spec.code}
  data-kind={kind}
  data-note={note}
  data-fit={fit}
  data-best={bestRank}
  data-live-next={liveNext?.rank}
  data-melody-next={noteNext?.rank}
  class:is-compatible={worksWith !== undefined}
  data-tip={tip}
  style:--accent={color.accent}
  style:--accent-core={color.core}
>
  {#if spec.symbol !== undefined}
    <span class="key-symbol">{spec.symbol}</span>
  {/if}
  {#if practiceMark !== undefined}
    {#if practiceMark.state === "later"}
      <span class="key-practice-mark">{practiceMark.label}</span>
    {/if}
  {:else if mark !== undefined}
    <span class="key-agent-mark" class:is-lock={mark === LOCK_MARK}>
      {#if mark === LOCK_MARK}
        <Icon name="lock" size="10px" />
      {:else}
        {mark}
      {/if}
    </span>
  {/if}
  <!-- Words like "shift" are printed smaller than single letters. -->
  <span class="key-label" class:is-word={spec.label.length > 1}
    >{spec.label}</span
  >

  {#if kind === "note"}
    <!-- The note's name in two parts, so the octave can be drawn smaller.
         They sit on one line, so no space comes between them. -->
    <span class="key-note"
      ><span class="key-pitch">{name.pitch}</span><span class="key-octave"
        >{name.octave}</span
      ></span
    >
  {/if}
  {#if kind === "chord"}
    <span class="key-note">{chordName}</span>
  {/if}
  {#if liveNext !== undefined && liveNext !== null}
    <span class="key-live-rank">{liveNext.rank}</span>
  {:else if noteNext !== undefined}
    <span class="key-live-rank">{noteNext.rank}</span>
  {/if}
  {#if bestRank !== undefined}
    <span class="key-best">
      {#each bestSquares as lit}
        <span class="key-best-square" class:is-lit={lit}></span>
      {/each}
    </span>
  {/if}
  {#if wave !== null}
    <span class="key-face">
      <svg class="key-wave" viewBox="0 0 20 12" aria-hidden="true"><path d={wave.glyph} /></svg>
    </span>
  {/if}
  {#if face !== null}
    <span class="key-face">
      <Icon name={face.icon} size="var(--face)" />
      {#if kind === "breath"}
        <span class="key-note">{openWords}</span>
      {/if}
    </span>
  {/if}
  {#if kind === "drum"}
    <span class="key-note">{drumLabel}</span>
  {/if}
  {#if isLooper}
    <LooperFace {sound} beats={looperBeats} />
  {/if}
</div>
