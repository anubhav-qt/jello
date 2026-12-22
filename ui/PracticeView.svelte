<!-- Practice on the Play tab (docs/design.md#the-tutor-to-mastery): the
     piece the Tutor set, its settings in one row of icons, its lane with a
     playhead, Start and Stop, and every try's results. Rust plays and scores each try
     (src-tauri/src/practice_run.rs) and says how it goes as events. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { colorForNote } from "./note-colors";
  import Stepper from "./Stepper.svelte";
  import {
    HANDS,
    headline,
    LEVELS,
    MODE_ICONS,
    MODE_WORDS,
    MODES,
    nextOf,
    offsetWords,
    PHASE_ICONS,
    SWINGS,
    type PracticeLane,
    type PracticeTry,
    type PracticeView,
    type Tally,
  } from "./practice";

  interface Props {
    view: PracticeView;
    // A try ended: its number, and whether to coach on it.
    onTry: (number: number, coach: boolean) => void;
  }
  let { view, onTry }: Props = $props();

  // As slow and as fast as Rust takes a tempo (src-tauri/src/engine.rs).
  const LOWEST_TEMPO = 40;
  const HIGHEST_TEMPO = 240;

  // The lane's drawing, in its own units.
  const LANE_WIDTH = 1000;
  const LANE_ROW = 6;
  const LANE_LEAST_HEIGHT = 90;

  // The try playing: when it said it started, by performance.now(), and its
  // clock.
  let started: {
    at: number;
    phase: string;
    countInMs: number;
    msPerBeat: number;
    lengthMs: number;
    hidden: boolean;
  } | null = $state(null);
  let now = $state(0);
  let hit: number[] = $state([]);
  let missed: number[] = $state([]);
  let answered = $state(0);
  // What the running try says it is doing, like "Playing".
  let livePhase = $state("");
  let problem = $state("");
  let frame = 0;
  const unlisteners: UnlistenFn[] = [];

  let running = $derived(view.running === true);
  let settings = $derived(view.settings);
  let lane = $derived(view.lane);
  let tries = $derived(view.tries ?? []);
  let lastTry: PracticeTry | null = $derived.by(() => {
    if (tries.length === 0) {
      return null;
    }
    return tries[tries.length - 1];
  });

  onMount(() => {
    listenTo();
    const step = () => {
      now = performance.now();
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  });

  onDestroy(() => {
    cancelAnimationFrame(frame);
    for (const unlisten of unlisteners) {
      unlisten();
    }
  });

  async function listenTo() {
    unlisteners.push(
      await listen<{ phase: string; count_in_ms: number; ms_per_beat: number; length_ms: number; hidden: boolean }>(
        "practice-started",
        (event) => {
          const said = event.payload;
          started = {
            at: performance.now(),
            phase: said.phase,
            countInMs: said.count_in_ms,
            msPerBeat: said.ms_per_beat,
            lengthMs: said.length_ms,
            hidden: said.hidden,
          };
          if (said.phase !== "answer") {
            hit = [];
            missed = [];
          }
          answered = 0;
        },
      ),
    );
    unlisteners.push(
      await listen<{ hit?: number[]; missed?: number[]; answered?: number }>("practice-progress", (event) => {
        const said = event.payload;
        if (said.hit !== undefined) {
          hit = said.hit;
        }
        if (said.missed !== undefined) {
          missed = said.missed;
        }
        if (said.answered !== undefined) {
          answered = said.answered;
        }
      }),
    );
    unlisteners.push(
      await listen<{ phase: string }>("practice-phase", (event) => {
        livePhase = event.payload.phase;
      }),
    );
    unlisteners.push(
      await listen<{ number: number; coach: boolean }>("practice-try", (event) => {
        onTry(event.payload.number, event.payload.coach);
      }),
    );
  }

  // Where the playhead is, in beats from the lane's start, or null.
  let playhead: number | null = $derived.by(() => {
    if (!running || started === null) {
      return null;
    }
    if (started.phase === "wait" || started.phase === "answer") {
      return null;
    }
    return (now - started.at - started.countInMs) / started.msPerBeat;
  });

  // The beats left to count in, or 0.
  let countingIn: number = $derived.by(() => {
    if (playhead === null || playhead >= 0) {
      return 0;
    }
    return Math.ceil(-playhead);
  });

  let laneHidden = $derived.by(() => {
    if (settings === undefined) {
      return false;
    }
    if (settings.mode === "improvise") {
      return false;
    }
    if (started === null || !running) {
      return false;
    }
    return started.hidden;
  });

  // What the try is doing, as Rust says it, like "Playing".
  let phaseWords = $derived.by(() => {
    if (started !== null && started.phase === "answer") {
      return "Your turn";
    }
    if (livePhase !== "") {
      return livePhase;
    }
    return view.phase ?? "";
  });

  let phaseIcon: IconName = $derived(PHASE_ICONS[phaseWords] ?? "play");

  // The number beside it: the beats left to count in, or the notes answered.
  let phaseNumber = $derived.by(() => {
    if (countingIn > 0) {
      return String(countingIn);
    }
    if (started !== null && started.phase === "answer") {
      return String(answered);
    }
    return "";
  });

  function laneRange(drawn: PracticeLane): { low: number; high: number } {
    let low = 127;
    let high = 0;
    for (const part of drawn.parts) {
      for (const note of part.notes) {
        for (const pitch of note.pitches) {
          low = Math.min(low, pitch);
          high = Math.max(high, pitch);
        }
      }
    }
    if (low > high) {
      return { low: 60, high: 72 };
    }
    return { low: low - 1, high: high + 1 };
  }

  function laneHeight(drawn: PracticeLane): number {
    const range = laneRange(drawn);
    return Math.max(LANE_LEAST_HEIGHT, (range.high - range.low + 1) * LANE_ROW);
  }

  function laneY(drawn: PracticeLane, pitch: number): number {
    const range = laneRange(drawn);
    const rows = (range.high - range.low + 1) * LANE_ROW;
    return (range.high - pitch) * LANE_ROW + (laneHeight(drawn) - rows) / 2;
  }

  function laneX(drawn: PracticeLane, beats: number): number {
    return (beats / drawn.beats) * LANE_WIDTH;
  }

  function beatLines(drawn: PracticeLane): number[] {
    const lines: number[] = [];
    for (let beat = 1; beat < drawn.beats; beat += 1) {
      lines.push(beat);
    }
    return lines;
  }

  function octaveWords(moved: number): string {
    if (moved > 0) {
      return `+${moved}`;
    }
    return `${moved}`;
  }

  async function change(changes: Record<string, unknown>) {
    problem = "";
    try {
      await invoke("practice_settings", { settings: changes });
    } catch (error) {
      problem = String(error);
    }
  }

  async function start() {
    problem = "";
    try {
      await invoke("start_practice");
    } catch (error) {
      problem = String(error);
    }
  }

  async function stop() {
    await invoke("stop_practice");
  }

  async function close() {
    await invoke("close_practice");
  }

  function sectionAfter(current: string | null): string | null {
    const names: (string | null)[] = [null];
    for (const section of view.piece?.sections ?? []) {
      names.push(section.name);
    }
    return nextOf(names, current);
  }

  function sectionWords(current: string | null): string {
    if (current === null) {
      return "All";
    }
    return current;
  }

  const HAND_LETTERS: Record<string, string> = { both: "L R", left: "L", right: "R" };
  const HAND_TIPS: Record<string, string> = { both: "Both hands", left: "Left hand", right: "Right hand" };

  // The settings that are on or off.
  type Switch = { setting: "click" | "wait" | "loop" | "coach"; icon: IconName; tip: string };
  const SWITCHES: Switch[] = [
    { setting: "click", icon: "volume", tip: "Click" },
    { setting: "wait", icon: "wait", tip: "Wait for each note" },
    { setting: "loop", icon: "loop", tip: "Loop" },
    { setting: "coach", icon: "learn", tip: "Coach every try" },
  ];

  function capitalized(word: string): string {
    return word.charAt(0).toUpperCase() + word.slice(1);
  }

  function levelNumber(level: string): number {
    return (LEVELS as readonly string[]).indexOf(level) + 1;
  }

  function tallyRows(attempt: PracticeTry): { name: string; tally: Tally }[] {
    const rows: { name: string; tally: Tally }[] = [];
    if (attempt.left !== undefined && attempt.left !== null) {
      rows.push({ name: "L", tally: attempt.left });
    }
    if (attempt.right !== undefined && attempt.right !== null) {
      rows.push({ name: "R", tally: attempt.right });
    }
    for (const section of attempt.sections ?? []) {
      rows.push({ name: section.name, tally: section.tally });
    }
    return rows;
  }

  function msWords(value: number | null | undefined): string {
    if (value === null || value === undefined) {
      return "-";
    }
    return `${Math.round(value)} ms`;
  }

  function percentWords(value: number | null | undefined): string {
    if (value === null || value === undefined) {
      return "-";
    }
    return `${value}%`;
  }
</script>

{#snippet measure(icon: IconName, tip: string, value: string | number)}
  <span class="practice-measure" data-tip={tip}><Icon name={icon} size="15px" /> {value}</span>
{/snippet}

{#if view.piece !== undefined && settings !== undefined && lane !== undefined}
  <section class="practice">
    <header class="practice-top">
      <h2>{view.piece.name}</h2>
      {@render measure("bars", "Bars", view.piece.bars)}
      {@render measure("tempo", view.tempo_note ? capitalized(view.tempo_note) : "Tempo now", view.tempo_now ?? settings.tempo)}
      <span class="agent-grow"></span>
      {#if running}
        <span class="practice-phase" data-tip={phaseWords}><Icon name={phaseIcon} size="20px" /> {phaseNumber}</span>
        <button
          type="button"
          class="icon-button is-framed is-main"
          aria-label="Stop"
          data-tip="Stop"
          onclick={(event) => clickThenLetGo(event, stop)}><Icon name="stop" size="14px" /></button
        >
      {:else}
        <button
          type="button"
          class="icon-button is-framed is-main"
          aria-label="Start"
          data-tip="Start"
          onclick={(event) => clickThenLetGo(event, start)}><Icon name="play" size="14px" /></button
        >
      {/if}
      <button
        type="button"
        class="icon-button"
        aria-label="Close"
        data-tip="Close"
        disabled={running}
        onclick={(event) => clickThenLetGo(event, close)}><Icon name="close" /></button
      >
    </header>

    <div class="practice-settings">
      <div class="choices">
        {#each MODES as mode (mode)}
          <button
            type="button"
            class="icon-button"
            class:is-on={settings.mode === mode}
            aria-label={MODE_WORDS[mode]}
            aria-pressed={settings.mode === mode}
            data-tip={MODE_WORDS[mode]}
            disabled={running}
            onclick={(event) => clickThenLetGo(event, () => change({ mode }))}><Icon name={MODE_ICONS[mode]} /></button
          >
        {/each}
      </div>
      <div class="choices">
        {#each HANDS as hands (hands)}
          <button
            type="button"
            class="icon-button practice-hand"
            class:is-on={settings.hands === hands}
            aria-label={HAND_TIPS[hands]}
            aria-pressed={settings.hands === hands}
            data-tip={HAND_TIPS[hands]}
            disabled={running}
            onclick={(event) => clickThenLetGo(event, () => change({ hands }))}>{HAND_LETTERS[hands]}</button
          >
        {/each}
      </div>
      <div class="practice-levels" class:is-off={running}>
        {#each LEVELS as level, place (level)}
          <button
            type="button"
            class:is-on={place < levelNumber(settings.level)}
            aria-label={capitalized(level)}
            aria-pressed={settings.level === level}
            data-tip={capitalized(level)}
            disabled={running}
            onclick={(event) => clickThenLetGo(event, () => change({ level }))}
          ></button>
        {/each}
      </div>
      <Stepper
        icon="tempo"
        tip="Tempo"
        value={settings.tempo}
        lowest={LOWEST_TEMPO}
        highest={HIGHEST_TEMPO}
        stepSize={5}
        label="Practice tempo"
        downTip="Slower"
        upTip="Faster"
        disabled={running}
        onSet={(tempo) => change({ tempo })}
      />
      <Stepper
        icon="bars"
        tip="Bars counted in"
        value={settings.count_in}
        lowest={0}
        highest={2}
        label="Bars counted in"
        downTip="Fewer"
        upTip="More"
        disabled={running}
        onSet={(bars) => change({ count_in: bars })}
      />
      <button
        type="button"
        class="practice-measure is-button"
        class:is-on={settings.swing !== 50}
        aria-label="Swing"
        data-tip="Swing"
        disabled={running}
        onclick={(event) =>
          clickThenLetGo(event, () => change({ swing: nextOf(SWINGS, settings.swing as (typeof SWINGS)[number]) }))}
      >
        <Icon name="swing" size="15px" />
        {settings.swing}%
      </button>
      {#if view.piece.sections.length > 0}
        <button
          type="button"
          class="practice-measure is-button"
          class:is-on={settings.section !== null}
          aria-label="Section"
          data-tip="Section"
          disabled={running}
          onclick={(event) => clickThenLetGo(event, () => change({ section: sectionAfter(settings.section) }))}
        >
          <Icon name="sections" size="15px" />
          {sectionWords(settings.section)}
        </button>
      {/if}
      {#if settings.ladder !== null}
        {@render measure("stairs", "Tempo climbs to", settings.ladder.top)}
      {/if}
      <div class="choices">
        {#each SWITCHES as each (each.setting)}
          <button
            type="button"
            class="icon-button"
            class:is-on={settings[each.setting]}
            aria-label={each.tip}
            aria-pressed={settings[each.setting]}
            data-tip={each.tip}
            disabled={running}
            onclick={(event) => clickThenLetGo(event, () => change({ [each.setting]: !settings[each.setting] }))}
            ><Icon name={each.icon} /></button
          >
        {/each}
      </div>
    </div>

    <div class="practice-lane-box">
      <div class="practice-parts">
        {#each lane.parts as part (part.name)}
          <span class:is-jello={!part.player}>
            {#if !part.player}<span data-tip="Jello plays"><Icon name="spark" size="11px" /></span>{/if}
            {part.name}
          </span>
        {/each}
      </div>
      {#if laneHidden}
        <div class="practice-hidden" data-tip="From memory"><Icon name="memory" size="34px" /></div>
      {:else}
        {@const height = laneHeight(lane)}
        <svg class="practice-lane" viewBox={`0 0 ${LANE_WIDTH} ${height}`} preserveAspectRatio="none" aria-hidden="true">
          {#each beatLines(lane) as beat (beat)}
            <line class:is-bar={beat % 4 === 0} x1={laneX(lane, beat)} x2={laneX(lane, beat)} y1="0" y2={height} />
          {/each}
          {#each lane.parts as part, partPlace (partPlace)}
            {#each part.notes as note, notePlace (notePlace)}
              {#each note.pitches as pitch (pitch)}
                <rect
                  x={laneX(lane, note.start)}
                  y={laneY(lane, pitch)}
                  width={Math.max(2, laneX(lane, note.hold) - 2)}
                  height={LANE_ROW - 1}
                  rx="1"
                  style:fill={`rgb(${colorForNote(pitch).accent})`}
                  class:is-jello={!part.player}
                  class:is-hit={hit.includes(note.index)}
                  class:is-missed={missed.includes(note.index)}
                />
              {/each}
              {#if note.moved !== null && note.moved !== undefined}
                <text class="practice-octave" x={laneX(lane, note.start)} y="12">{octaveWords(note.moved)}</text>
              {/if}
            {/each}
          {/each}
          {#if playhead !== null && playhead >= 0 && playhead <= lane.beats}
            <line class="practice-playhead" x1={laneX(lane, playhead)} x2={laneX(lane, playhead)} y1="0" y2={height} />
          {/if}
        </svg>
        <div class="practice-beats">
          <span>1</span>
          <span>{lane.beats / 4}</span>
        </div>
      {/if}
    </div>

    {#if problem !== ""}
      <p class="practice-problem">{problem}</p>
    {/if}

    {#if lastTry !== null}
      <div class="practice-results">
        <span class="practice-big" class:is-clean={lastTry.clean} data-tip={lastTry.clean ? "Clean try" : "Last try"}
          >{headline(lastTry)}</span
        >
        {#if lastTry.whole !== undefined}
          {@render measure("target", "Timing", offsetWords(lastTry.whole.mean_offset_ms))}
          {@render measure("swing", "Unevenness", msWords(lastTry.whole.spread_ms))}
          {@render measure("pedal", "Notes held", percentWords(lastTry.whole.hold_percent))}
          {@render measure("none", "Missed", lastTry.whole.missed)}
          {@render measure("close", "Wrong", lastTry.wrong ?? 0)}
          {@render measure("plus", "Extra", lastTry.extras ?? 0)}
          {#if lastTry.together_ms !== null && lastTry.together_ms !== undefined}
            {@render measure("hands", "Hands apart", msWords(lastTry.together_ms))}
          {/if}
          {#each tallyRows(lastTry) as row (row.name)}
            <span
              class="practice-tally"
              data-tip={`${offsetWords(row.tally.mean_offset_ms)}, uneven by ${msWords(row.tally.spread_ms)}`}
            >
              {row.name}
              <span class="agent-try-bar"><i style:width={`${row.tally.accuracy_percent}%`}></i></span>
              {row.tally.accuracy_percent}%
            </span>
          {/each}
        {:else if lastTry.echo !== undefined}
          {@render measure("check", "Right", `${lastTry.echo.right}/${lastTry.echo.steps}`)}
          {@render measure("close", "First wrong", lastTry.echo.first_wrong ?? "-")}
          {@render measure("plus", "Extra", lastTry.echo.extra_presses)}
        {:else if lastTry.improvised !== undefined}
          {@render measure("scale", "In key", percentWords(lastTry.improvised.in_key_percent))}
          {@render measure(
            "chords",
            "Chord tones on 1 and 3",
            percentWords(lastTry.improvised.chord_tones_on_strong_beats_percent),
          )}
          {@render measure("drum", "Rhythms", lastTry.improvised.rhythm_kinds)}
          {@render measure("loop", "Motif repeats", lastTry.improvised.motif_repeats)}
          {@render measure("notes", "Notes", lastTry.improvised.notes)}
        {:else if lastTry.waited !== undefined}
          {@render measure("check", "Steps", lastTry.waited.steps)}
          {@render measure("close", "Wrong", lastTry.waited.wrong)}
          {@render measure("tempo", "Time", `${lastTry.waited.seconds} s`)}
        {/if}
      </div>
    {/if}

    {#if tries.length > 1}
      <ol class="practice-history">
        {#each tries as attempt (attempt.try)}
          <li class:is-clean={attempt.clean} data-tip={`Try ${attempt.try}, tempo ${attempt.tempo}`}>
            {headline(attempt)}
          </li>
        {/each}
      </ol>
    {/if}
  </section>
{/if}
