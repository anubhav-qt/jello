<!-- The flanger's page (docs/design.md#mix): the comb it carves in the
     middle of its swing, and faintly where the swing takes it; then its
     speed in Hz or as a cycle in beats, through zero, and its values. -->
<script lang="ts">
  import {
    beatScale,
    curvedScale,
    effectSetting,
    linearScale,
    numberOf,
    percentScale,
    type MixSender,
    type SlotView,
  } from "./mix";
  import { curveHz, HEIGHT, pathOf, flangerDb, WIDTH, xOfHz, yOf } from "./mix-drawing";
  import MixChoice from "./MixChoice.svelte";
  import type { Picked, Setting } from "./sound-scales";
  import SoundValue from "./SoundValue.svelte";

  interface Props {
    place: string;
    slot: number;
    effect: SlotView;
    picked: Picked | null;
    onPick: (picked: Picked) => void;
    send: MixSender;
  }

  let { place, slot, effect, picked, onPick, send }: Props = $props();

  // The drawing reads from LOWEST_DB to HIGHEST_DB.
  const LOWEST_DB = -36;
  const HIGHEST_DB = 18;

  function value(word: string): number {
    return numberOf(effect.values[word]);
  }

  function setting(word: string, name: string, scale: Setting["scale"]): Setting {
    return effectSetting(place, slot, word, name, scale, () => value(word), send);
  }

  let onBeat = $derived(effect.values.on_beat === true);
  let throughZero = $derived(effect.values.through_zero === true);

  let speed = $derived(setting("speed_hz", "Speed", curvedScale(0.01, 10, "Hz")));
  let cycle = $derived(setting("cycle_beats", "Cycle", beatScale(32)));
  let depth = $derived(setting("depth", "Depth", percentScale(100)));
  let delay = $derived(setting("delay_ms", "Delay", curvedScale(0.1, 20, "ms")));
  let feedback = $derived(setting("feedback", "Feedback", linearScale(-95, 95, 1, "%", true)));
  let spread = $derived(setting("spread", "Spread", percentScale(100)));
  let mix = $derived(setting("mix", "Mix", percentScale(100)));

  // The curve with the copy `copyMs` late. Through zero, the sound beside
  // it is as late as the middle of the swing.
  function curveAt(copyMs: number): string {
    let soundMs = 0;
    if (throughZero) {
      soundMs = value("delay_ms");
    }
    const points: [number, number][] = [];
    for (const hz of curveHz(400)) {
      const db = flangerDb(hz, copyMs, soundMs, value("feedback") / 100, value("mix") / 100);
      points.push([xOfHz(hz), yOf(db, LOWEST_DB, HIGHEST_DB)]);
    }
    return pathOf(points);
  }

  // Full depth swings the copy from right on the sound to twice the delay.
  let swing = $derived((value("delay_ms") * value("depth")) / 100);
  let middle = $derived(curveAt(value("delay_ms")));
  let ends = $derived([curveAt(value("delay_ms") - swing), curveAt(value("delay_ms") + swing)]);

  let speedTiles = $derived([
    { name: "Hz", chosen: !onBeat, onClick: () => send.setEffectValue(place, slot, "on_beat", false) },
    { name: "Beats", chosen: onBeat, onClick: () => send.setEffectValue(place, slot, "on_beat", true) },
  ]);

  let zeroTiles = $derived([
    {
      name: "Through zero",
      icon: "throughZero" as const,
      tip: "Through zero, like tape",
      chosen: throughZero,
      onClick: () => send.setEffectValue(place, slot, "through_zero", !throughZero),
    },
  ]);
</script>

<div class="mix-effect">
  <div class="mix-drawing-column">
    <div class="sound-drawing is-fixed mix-drawing">
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none">
        {#each ends as end, side (side)}
          <path class="sound-lit-soft is-faint" d={end} />
        {/each}
        <path class="sound-lit is-fine" d={middle} />
      </svg>
    </div>
    <div class="mix-tile-rows">
      <MixChoice tiles={speedTiles} />
      <MixChoice tiles={zeroTiles} />
    </div>
  </div>
  <div class="mix-fields">
    {#if onBeat}
      <SoundValue setting={cycle} dots={9} {picked} {onPick} />
    {:else}
      <SoundValue setting={speed} dots={9} {picked} {onPick} />
    {/if}
    <SoundValue setting={depth} dots={9} {picked} {onPick} />
    <SoundValue setting={delay} dots={9} {picked} {onPick} />
    <SoundValue setting={feedback} dots={9} {picked} {onPick} />
    <SoundValue setting={spread} dots={9} {picked} {onPick} />
    <SoundValue setting={mix} dots={9} {picked} {onPick} />
  </div>
</div>
