<!-- The looper's transport: one dark panel under the track row, split into
     segments. Record, the recording length as a row of 16 bars, lit up to
     it, with a loop beside them for any length, the tempo, stepped or typed,
     then the vibrato, glide and pedal lamps, lit while held. While the first
     loop records, the bars recorded so far turn red. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { Platform } from "./keyboard";
  import Stepper from "./Stepper.svelte";
  import { barNow, looperFace, TEMPO_FASTEST, TEMPO_SLOWEST, type SoundView } from "./sound";

  interface Props {
    sound: SoundView;
    // How many beats into what the looper is doing it is now.
    beats: number;
    platform: Platform;
    onRecord: () => void;
    onTempo: (tempo: number) => void;
    onExpression: (key: string, held: boolean) => void;
    // In drum mode Space hits the kick, so the pedal's lamp can't hold it.
    drumMode: boolean;
  }
  let {
    sound,
    beats,
    platform,
    onRecord,
    onTempo,
    onExpression,
    drumMode,
  }: Props = $props();

  // The longest recording to pick, in bars.
  const MOST_BARS = 16;

  // The recording's length in bars; 0 is any length.
  let bars = $state(8);
  let vibrato = $state(false);
  let glide = $state(false);
  let pedal = $state(false);
  let looperState = $derived(sound.looper.state);
  let tempo = $derived(sound.tempo);
  let recording = $derived(
    looperState === "recording" ||
      looperState === "layering" ||
      looperState === "counting in",
  );
  let label = $derived(looperFace(sound, 0).tip);

  // What the row of bars says: the length, and how long it lasts.
  let lengthTip = $derived.by(() => {
    if (bars === 0) {
      return "Any length";
    }
    const seconds = ((bars * 240) / tempo).toFixed(1);
    if (bars === 1) {
      return `1 bar, ${seconds} s`;
    }
    return `${bars} bars, ${seconds} s`;
  });

  // How many bars of the first loop are recorded so far, the one going on
  // counted, to turn them red.
  let recordedBars = $derived.by(() => {
    if (looperState !== "recording") {
      return 0;
    }
    return barNow(beats);
  });

  // The keys that do the same as Record and the lamps.
  let recordKey = $derived(platform === "mac" ? "Right ⇧" : "Right Shift");
  let vibratoKey = $derived(platform === "mac" ? "Left ⇧" : "Left Shift");
  let glideKey = $derived(platform === "mac" ? "Left ⌥" : "Right Alt");

  // The first recording closes at the nearest bar; overdubs stop after the
  // selected duration. A free recording still closes with the same button.
  $effect(() => {
    const current = looperState;
    const length = bars;
    const bpm = tempo;
    if (length === 0) return;
    let left = length * 4;
    if (current === "counting in") {
      left += 4 - untrack(() => sound.looper.beats_in);
    } else if (current === "recording") {
      left -= untrack(() => sound.looper.beats_in);
    } else if (current !== "layering") {
      return;
    }
    const timer = window.setTimeout(onRecord, Math.max(0, (left * 60000) / bpm - 60));
    return () => window.clearTimeout(timer);
  });

  let barRow: HTMLElement;
  // True from pressing on the bars until letting go.
  let picking = false;

  // The length under the pointer: the bar it is on.
  function barsAt(x: number): number {
    const place = barRow.getBoundingClientRect();
    const along = (x - place.left) / place.width;
    const bar = Math.ceil(along * MOST_BARS);
    return Math.max(1, Math.min(MOST_BARS, bar));
  }

  function startPicking(event: PointerEvent) {
    if (recording) {
      return;
    }
    picking = true;
    barRow.setPointerCapture(event.pointerId);
    bars = barsAt(event.clientX);
  }

  function keepPicking(event: PointerEvent) {
    if (picking && !recording) {
      bars = barsAt(event.clientX);
    }
  }

  function stopPicking() {
    picking = false;
  }

  // Any length: the loop closes when Record is pressed again.
  function switchFree() {
    if (bars === 0) {
      bars = 8;
    } else {
      bars = 0;
    }
  }

  function switchVibrato() {
    vibrato = !vibrato;
    onExpression("ShiftLeft", vibrato);
  }

  function switchGlide() {
    glide = !glide;
    onExpression("AltLeft", glide);
  }

  function switchPedal() {
    pedal = !pedal;
    onExpression("Space", pedal);
  }
</script>

<svelte:window onblur={() => { vibrato = false; glide = false; pedal = false; }} />
<div class="loop-transport">
  <button
    type="button"
    class="transport-record"
    class:is-recording={recording}
    aria-label={label}
    data-tip={label}
    data-keys={recordKey}
    onclick={(event) => clickThenLetGo(event, onRecord)}
  >
    <span class="transport-record-dot"></span>
  </button>

  <div class="transport-segment" class:is-off={recording}>
    <!-- A click picks a bar and a drag follows the pointer. The buttons in
         it are for keys and screen readers. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="transport-bars"
      data-tip={lengthTip}
      bind:this={barRow}
      onpointerdown={startPicking}
      onpointermove={keepPicking}
      onpointerup={stopPicking}
      onpointercancel={stopPicking}
    >
      {#each { length: MOST_BARS } as _, place}
        <button
          type="button"
          class="transport-bar"
          class:is-lit={place < bars}
          class:is-recorded={place < recordedBars}
          aria-label={`Record ${place + 1} bars`}
          aria-pressed={bars === place + 1}
          disabled={recording}
          onclick={(event) => clickThenLetGo(event, () => (bars = place + 1))}
        ></button>
      {/each}
    </div>
    <span class="transport-length">{bars === 0 ? "" : bars}</span>
    <button
      type="button"
      class="icon-button is-small"
      class:is-on={bars === 0}
      aria-label="Any length"
      aria-pressed={bars === 0}
      data-tip="Any length"
      disabled={recording}
      onclick={(event) => clickThenLetGo(event, switchFree)}
    >
      <Icon name="loop" size="1.1em" />
    </button>
  </div>

  <div class="transport-segment" class:is-off={sound.looper.busy}>
    <Stepper
      icon="tempo"
      tip="Tempo"
      value={tempo}
      lowest={TEMPO_SLOWEST}
      highest={TEMPO_FASTEST}
      label="Tempo BPM"
      downTip="Slower"
      upTip="Faster"
      downKeys="-"
      upKeys="="
      disabled={sound.looper.busy}
      onSet={onTempo}
    />
  </div>

  <span class="transport-gap"></span>

  <div class="transport-segment">
    <button
      type="button"
      class="icon-button transport-lamp"
      class:is-on={vibrato}
      aria-pressed={vibrato}
      aria-label="Hold vibrato"
      data-tip="Vibrato"
      data-keys={vibratoKey}
      onclick={(event) => clickThenLetGo(event, switchVibrato)}
    >
      <Icon name="vibrato" size="1.4em" />
    </button>
    <button
      type="button"
      class="icon-button transport-lamp"
      class:is-on={glide}
      aria-pressed={glide}
      aria-label="Hold glide"
      data-tip="Glide"
      data-keys={glideKey}
      onclick={(event) => clickThenLetGo(event, switchGlide)}
    >
      <Icon name="glide" size="1.4em" />
    </button>
    <button
      type="button"
      class="icon-button transport-lamp"
      class:is-on={pedal}
      aria-pressed={pedal}
      aria-label="Hold the pedal"
      data-tip="Pedal"
      data-keys="Space"
      disabled={drumMode && !pedal}
      onclick={(event) => clickThenLetGo(event, switchPedal)}
    >
      <Icon name="pedal" size="1.4em" />
    </button>
  </div>
</div>

<style>
  /* Sizes are in em, so the panel scales with the keys (.stage-controls). */
  .loop-transport {
    display: flex;
    align-items: stretch;
    height: 3.38em;
    margin-top: 0.77em;
    background: var(--panel-bg);
    border: 1px solid rgba(var(--ink), 0.09);
    border-radius: 7px;
    white-space: nowrap;
  }
  /* Every segment is split from the next by a thin line. */
  .loop-transport > * {
    display: flex;
    flex: none;
    align-items: center;
    gap: 0.46em;
    padding: 0 0.9em;
    border: 0;
    border-right: 1px solid rgba(var(--ink), 0.09);
  }
  .loop-transport > :last-child {
    gap: 0.3em;
    border-right: 0;
  }
  /* The free room between the settings and the lamps, with no line. */
  .loop-transport > .transport-gap {
    flex: 1 1 0;
    padding: 0;
    border-right: 0;
  }
  .transport-record {
    justify-content: center;
    width: 3.9em;
    color: inherit;
    background: none;
    font: inherit;
    border-radius: 7px 0 0 7px;
    cursor: pointer;
  }
  .transport-record:hover {
    background: rgba(var(--rec), 0.08);
  }
  /* A red lamp that turns into a square, as on any recorder, while it
     records. */
  .transport-record-dot {
    width: 1.08em;
    height: 1.08em;
    border-radius: 0.54em;
    background: rgb(var(--rec));
    box-shadow: 0 0 10px rgba(var(--rec), 0.6);
    transition: border-radius 200ms cubic-bezier(0.32, 0.72, 0, 1);
  }
  .transport-record.is-recording {
    background: rgba(var(--rec), 0.1);
  }
  .transport-record.is-recording .transport-record-dot {
    border-radius: 0.2em;
  }
  /* The 16 bars, in fours, tall enough to hit easily. */
  .transport-bars {
    display: grid;
    grid-template-columns: repeat(16, 0.72em);
    height: 100%;
    touch-action: none;
    cursor: pointer;
  }
  .transport-segment.is-off .transport-bars {
    cursor: default;
  }
  .transport-bar {
    display: flex;
    align-items: center;
    height: 100%;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    /* The row takes the pointer, so a drag can cross the bars. */
    pointer-events: none;
  }
  .transport-bar::before {
    content: "";
    width: 0.4em;
    height: 1.1em;
    border-radius: 1.5px;
    background: rgba(var(--ink), 0.13);
    transition: background-color 120ms ease-out;
  }
  /* The first of every four stands taller. */
  .transport-bar:nth-child(4n + 1)::before {
    height: 1.55em;
  }
  .transport-bars:hover .transport-bar::before {
    background: rgba(var(--ink), 0.22);
  }
  .transport-bar.is-lit::before,
  .transport-bars:hover .transport-bar.is-lit::before {
    background: rgba(var(--ink), 0.88);
  }
  .transport-bar.is-recorded::before,
  .transport-bars:hover .transport-bar.is-recorded::before {
    background: rgb(var(--rec));
    box-shadow: 0 0 6px rgba(var(--rec), 0.7);
  }
  /* Two digits wide, so the row keeps its place. */
  .transport-length {
    width: 1.4em;
    color: rgba(var(--ink), 0.92);
    text-align: center;
    text-shadow: 0 0 10px rgba(var(--ink), 0.25);
    font-family: "Doto", monospace;
    font-weight: 800;
    font-size: 1.31em;
  }
  .transport-lamp {
    width: 2.5em;
    height: 2.3em;
  }
  .transport-lamp.is-on {
    filter: drop-shadow(0 0 6px rgba(var(--accent), 0.7));
  }
</style>
