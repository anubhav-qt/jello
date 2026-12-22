<!-- The phaser's page (docs/design.md#mix): the notches it carves in the
     middle of its swing, and faintly where the swing takes them; then its
     speed in Hz or as a cycle in beats, and its values. -->
<script lang="ts">
  import {
    beatScale,
    curvedScale,
    effectSetting,
    hzScale,
    linearScale,
    numberOf,
    percentScale,
    type MixSender,
    type SlotView,
  } from "./mix";
  import { curveHz, HEIGHT, pathOf, phaserDb, WIDTH, xOfHz, yOf } from "./mix-drawing";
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

  let stages = $derived(setting("stages", "Stages", linearScale(2, 12, 1, "")));
  let speed = $derived(setting("speed_hz", "Speed", curvedScale(0.01, 10, "Hz")));
  let cycle = $derived(setting("cycle_beats", "Cycle", beatScale(32)));
  let depth = $derived(setting("depth", "Depth", percentScale(100)));
  let center = $derived(setting("center_hz", "Center", hzScale(50, 10000)));
  let feedback = $derived(setting("feedback", "Feedback", percentScale(95)));
  let spread = $derived(setting("spread", "Spread", percentScale(100)));
  let mix = $derived(setting("mix", "Mix", percentScale(100)));

  // The curve with the swing `octaves` from the center.
  function curveAt(octaves: number): string {
    const turnHz = value("center_hz") * Math.pow(2, octaves);
    const points: [number, number][] = [];
    for (const hz of curveHz(240)) {
      const db = phaserDb(hz, value("stages"), turnHz, value("feedback") / 100, value("mix") / 100);
      points.push([xOfHz(hz), yOf(db, LOWEST_DB, HIGHEST_DB)]);
    }
    return pathOf(points);
  }

  // Full depth swings two octaves either way.
  let swing = $derived((2 * value("depth")) / 100);
  let middle = $derived(curveAt(0));
  let ends = $derived([curveAt(-swing), curveAt(swing)]);

  let speedTiles = $derived([
    { name: "Hz", chosen: !onBeat, onClick: () => send.setEffectValue(place, slot, "on_beat", false) },
    { name: "Beats", chosen: onBeat, onClick: () => send.setEffectValue(place, slot, "on_beat", true) },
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
    <MixChoice tiles={speedTiles} />
  </div>
  <div class="mix-fields">
    <SoundValue setting={stages} dots={6} {picked} {onPick} />
    {#if onBeat}
      <SoundValue setting={cycle} dots={9} {picked} {onPick} />
    {:else}
      <SoundValue setting={speed} dots={9} {picked} {onPick} />
    {/if}
    <SoundValue setting={depth} dots={9} {picked} {onPick} />
    <SoundValue setting={center} dots={9} {picked} {onPick} />
    <SoundValue setting={feedback} dots={9} {picked} {onPick} />
    <SoundValue setting={spread} dots={9} {picked} {onPick} />
    <SoundValue setting={mix} dots={9} {picked} {onPick} />
  </div>
</div>
