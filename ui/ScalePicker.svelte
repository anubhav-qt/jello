<!-- Picks a scale: its home note on one octave of a piano, then its kind
     from a tile that draws its notes as twelve dots. Pointing at a tile
     lights its notes on the piano. Keys play nothing until one is picked
     (docs/adr/0047-song-key-mappings.md). -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import { HOME_NOTES, isBlackNote, pitchesOf, SCALES } from "./keys";
  import { colorForNote } from "./note-colors";

  interface Props {
    // The home note showing as picked, from 0 (C) to 11 (B), or null.
    tonic: number | null;
    // The kind picked now, or null.
    kind: string | null;
    onPick: (tonic: number, kind: string) => void;
  }
  let { tonic, kind, onPick }: Props = $props();

  const PITCHES = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
  const WHITE_COUNT = 7;

  // The home note clicked, until a kind finishes the pick. C before one is.
  let chosenHome: number | null = $state(null);
  let home = $derived(chosenHome ?? tonic ?? 0);

  // The kind the pointer is on, or null.
  let pointedKind: string | null = $state(null);

  // The notes lit on the piano: the scale pointed at, or the one picked.
  let litPitches = $derived.by(() => {
    if (pointedKind !== null) {
      return pitchesOf(home, pointedKind);
    }
    if (kind !== null) {
      return pitchesOf(home, kind);
    }
    return [];
  });

  // How many white keys come before `pitch`, which is where it is drawn.
  function whitesBefore(pitch: number): number {
    return PITCHES.filter((each) => each < pitch && !isBlackNote(each)).length;
  }
</script>

<div class="scale-picker" style:--accent={colorForNote(home).accent}>
  <div class="scale-piano" style:--whites={WHITE_COUNT}>
    {#each PITCHES as pitch}
      <button
        type="button"
        class="scale-key"
        class:is-black={isBlackNote(pitch)}
        class:is-lit={litPitches.includes(pitch)}
        class:is-home={home === pitch}
        style:--place={whitesBefore(pitch)}
        style:--accent={colorForNote(pitch).accent}
        aria-label={`Home ${HOME_NOTES[pitch]}`}
        aria-pressed={home === pitch}
        onclick={(event) =>
          clickThenLetGo(event, () => {
            chosenHome = pitch;
          })}
      >
        {HOME_NOTES[pitch]}
      </button>
    {/each}
  </div>
  <div class="scale-tiles">
    {#each SCALES as scale (scale.kind)}
      <button
        type="button"
        class="scale-tile"
        class:is-picked={kind === scale.kind && home === tonic}
        onpointerenter={() => (pointedKind = scale.kind)}
        onpointerleave={() => (pointedKind = null)}
        onclick={(event) => clickThenLetGo(event, () => onPick(home, scale.kind))}
      >
        <span class="scale-dots">
          {#each PITCHES as step}
            <i class:is-on={scale.notes.includes(step)} class:is-black={isBlackNote(step)}></i>
          {/each}
        </span>
        <span class="scale-name">{scale.kind}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .scale-picker {
    flex: none;
    width: min(100%, 1080px);
    display: flex;
    align-items: flex-start;
    gap: 28px;
  }
  /* One octave: seven white keys side by side, the black ones over the
     gaps between them. */
  .scale-piano {
    --white: 36px;
    position: relative;
    flex: none;
    width: calc(var(--white) * var(--whites));
    height: 112px;
  }
  .scale-key {
    position: absolute;
    top: 0;
    left: calc(var(--white) * var(--place));
    display: flex;
    align-items: flex-end;
    justify-content: center;
    width: calc(var(--white) - 3px);
    height: 100%;
    margin: 0;
    padding: 0 0 7px;
    border: 1px solid rgba(var(--ink), 0.16);
    border-radius: 6px;
    background: rgba(var(--ink), 0.03);
    font-family: "Doto", monospace;
    font-size: 13px;
    font-weight: 800;
    color: rgba(var(--accent), 0.7);
    cursor: default;
  }
  .scale-key.is-black {
    z-index: 1;
    left: calc(var(--white) * var(--place) - 13px);
    width: 23px;
    height: 62%;
    padding-bottom: 5px;
    background: #0b0b10;
    font-size: 10px;
  }
  .scale-key:hover {
    border-color: rgba(var(--accent), 0.8);
    color: rgb(var(--accent));
  }
  .scale-key.is-lit {
    background: rgba(var(--accent), 0.16);
    border-color: rgba(var(--accent), 0.5);
    color: rgb(var(--accent));
  }
  .scale-key.is-black.is-lit {
    background: #1b1a24;
  }
  .scale-key.is-home,
  .scale-key.is-black.is-home {
    background: rgb(var(--accent));
    border-color: rgb(var(--accent));
    box-shadow: 0 0 14px rgba(var(--accent), 0.35);
    color: #0b0b10;
  }
  .scale-tiles {
    flex: 1 1 0;
    min-width: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(112px, 1fr));
    grid-auto-rows: 1fr;
    gap: 6px;
  }
  .scale-tile {
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 9px;
    min-height: 53px;
    margin: 0;
    padding: 8px 10px;
    border: 1px solid rgba(var(--ink), 0.1);
    border-radius: 8px;
    background: none;
    font: inherit;
    font-size: 11px;
    color: var(--text-2);
    text-align: left;
    cursor: default;
  }
  .scale-tile:hover {
    border-color: rgba(var(--accent), 0.6);
    color: var(--text);
  }
  .scale-tile.is-picked {
    border-color: rgb(var(--accent));
    background: rgba(var(--accent), 0.1);
    color: var(--text);
  }
  /* Twelve notes in a row, the black ones raised, the scale's lit. */
  .scale-dots {
    display: flex;
    justify-content: space-between;
    height: 11px;
    padding-top: 6px;
  }
  .scale-dots i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: rgba(var(--ink), 0.13);
  }
  .scale-dots i.is-black {
    margin-top: -6px;
  }
  .scale-dots i.is-on {
    background: rgb(var(--accent));
  }
  .scale-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @supports (corner-shape: squircle) {
    .scale-key,
    .scale-tile {
      border-radius: 12px;
      corner-shape: squircle;
    }
  }
</style>
