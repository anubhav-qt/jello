<!-- The top half of the Sketch tab's left column (docs/design.md#sketch):
     a strip for each sound in the sketch, its volume and its pan as dot
     rows, then an icon for each flavor, lit while it is on the picked sound.
     A strip's name picks its sound. Every value is the song's own and waits in Compose's Mix panel. -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { panWords, type MixView } from "./mix";
  import { FLAVORS } from "./sketch";
  import SketchDots from "./SketchDots.svelte";
  import type { SoundView } from "./sound";

  interface Props {
    sound: SoundView;
    mix: MixView | null;
    // The flavors on the picked track, by word.
    flavors: string[];
    // Tracks count from 1.
    onPick: (track: number) => void;
    onVolume: (track: number, volume: number) => void;
    onPan: (track: number, pan: number) => void;
    onFlavor: (word: string, on: boolean) => void;
  }
  let { sound, mix, flavors, onPick, onVolume, onPan, onFlavor }: Props = $props();

  // Track `index`'s pan, from 0, as the mix last said, or centered.
  function panOf(index: number): number {
    if (mix === null) {
      return 0;
    }
    const strip = mix.tracks[index];
    if (strip === undefined) {
      return 0;
    }
    return strip.pan;
  }
</script>

<aside class="sketch-column sketch-mix" aria-label="Mix">
  <div class="sketch-strips">
    {#each sound.tracks as track, index (index)}
      <div class="sketch-strip">
        <button
          type="button"
          class="sketch-strip-name"
          class:is-on={index + 1 === sound.picked_track}
          onclick={(event) => clickThenLetGo(event, () => onPick(index + 1))}
        >
          {track.name}
        </button>
        <div class="sketch-mix-row">
          <span class="icon-label" data-tip="Volume"><Icon name="volume" size="14px" /></span>
          <SketchDots
            value={track.volume}
            lowest={0}
            highest={100}
            step={5}
            look="fill"
            label="Volume"
            onSet={(volume) => onVolume(index + 1, volume)}
          />
          <span class="sketch-mix-value">{track.volume}</span>
        </div>
        <div class="sketch-mix-row">
          <span class="icon-label" data-tip="Pan"><Icon name="pan" size="14px" /></span>
          <SketchDots
            value={panOf(index)}
            lowest={-100}
            highest={100}
            step={10}
            look="mark"
            label="Pan"
            onSet={(pan) => onPan(index + 1, pan)}
          />
          <span class="sketch-mix-value">{panWords(panOf(index))}</span>
        </div>
      </div>
    {/each}
  </div>
  <div class="sketch-flavors">
    {#each FLAVORS as flavor (flavor.word)}
      {@const on = flavors.includes(flavor.word)}
      <button
        type="button"
        class="icon-button is-framed"
        class:is-on={on}
        aria-label={flavor.label}
        aria-pressed={on}
        data-tip={flavor.label}
        onclick={(event) => clickThenLetGo(event, () => onFlavor(flavor.word, !on))}
      >
        <Icon name={flavor.icon} size="18px" />
      </button>
    {/each}
  </div>
</aside>
