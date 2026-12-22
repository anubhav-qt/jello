<!-- The middle of the Sketch tab (docs/design.md#sketch), above the keys:
     the Story box, the part cards, then the tune strip with the scale, the
     octave and the tempo. Clicking the scale opens the scale picker where
     the cards are. -->
<script lang="ts">
  import type { SectionEdit, SectionsView } from "./compose";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { colorForNote } from "./note-colors";
  import ScalePicker from "./ScalePicker.svelte";
  import { octaveWords } from "./sketch";
  import SketchParts from "./SketchParts.svelte";
  import SketchStory from "./SketchStory.svelte";
  import Stepper from "./Stepper.svelte";
  import { TEMPO_FASTEST, TEMPO_SLOWEST } from "./sound";

  interface Props {
    story: string;
    agentBusy: boolean;
    onSplit: () => void;
    // The sketch's sections, or null until Rust has said.
    sections: SectionsView | null;
    // Whether there is a loop, whose layers the parts play.
    loopExists: boolean;
    playingPart: number | null;
    onPlay: (section: number) => void;
    onStop: () => void;
    onEdit: (edit: SectionEdit) => void;
    // The scale picked, or null.
    scale: { tonic: number; kind: string; name: string } | null;
    onScalePick: (tonic: number, kind: string) => void;
    octave: number;
    // Whether one more octave up, or down, keeps every note in range.
    octaveUpFits: boolean;
    octaveDownFits: boolean;
    onOctave: (steps: number) => void;
    tempo: number;
    // True while the looper records, which holds the tempo.
    tempoHeld: boolean;
    onTempo: (tempo: number) => void;
    // How many keys wide the keyboard is, so the strip matches it.
    keysAcross: number;
  }
  let {
    story = $bindable(),
    agentBusy,
    onSplit,
    sections,
    loopExists,
    playingPart,
    onPlay,
    onStop,
    onEdit,
    scale,
    onScalePick,
    octave,
    octaveUpFits,
    octaveDownFits,
    onOctave,
    tempo,
    tempoHeld,
    onTempo,
    keysAcross,
  }: Props = $props();

  let pickerOpen = $state(false);

  // Until a scale is picked the keys play nothing, so the picker shows.
  let pickerShown = $derived(pickerOpen || scale === null);

  function scaleColor(): string {
    if (scale === null) {
      return "var(--text-2)";
    }
    return `rgb(${colorForNote(scale.tonic).accent})`;
  }
</script>

<div class="sketch-page">
  <SketchStory bind:story {agentBusy} {onSplit} />

  {#if pickerShown}
    <div class="sketch-picker">
      <ScalePicker
        tonic={scale?.tonic ?? null}
        kind={scale?.kind ?? null}
        onPick={(tonic, kind) => {
          pickerOpen = false;
          onScalePick(tonic, kind);
        }}
      />
    </div>
  {:else if sections !== null}
    <SketchParts {sections} {loopExists} {playingPart} {onPlay} {onStop} {onEdit} />
  {/if}

  <div class="sketch-tune" style:--keys-across={keysAcross}>
    <button
      type="button"
      class="sketch-tune-cell sketch-scale"
      class:is-open={pickerOpen}
      style:color={scaleColor()}
      aria-label="Scale"
      data-tip="Scale"
      onclick={(event) => clickThenLetGo(event, () => (pickerOpen = !pickerOpen))}
    >
      {#if scale === null}
        <Icon name="scale" size="1.2em" />
      {:else}
        <span class="sketch-tune-value">{scale.name}</span>
      {/if}
      <Icon name="down" size="0.8em" />
    </button>
    <div class="sketch-tune-cell">
      <span class="icon-label" data-tip="Octave"><Icon name="octave" size="1.3em" /></span>
      <button
        type="button"
        class="icon-button is-small"
        aria-label="An octave down"
        data-tip="Lower"
        data-keys="←"
        disabled={!octaveDownFits}
        onclick={(event) => clickThenLetGo(event, () => onOctave(-1))}><Icon name="back" size="0.9em" /></button
      >
      <span class="sketch-tune-value sketch-octave">{octaveWords(octave)}</span>
      <button
        type="button"
        class="icon-button is-small"
        aria-label="An octave up"
        data-tip="Higher"
        data-keys="→"
        disabled={!octaveUpFits}
        onclick={(event) => clickThenLetGo(event, () => onOctave(1))}><Icon name="next" size="0.9em" /></button
      >
    </div>
    <div class="sketch-tune-cell">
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
        disabled={tempoHeld}
        onSet={onTempo}
      />
    </div>
  </div>
</div>
