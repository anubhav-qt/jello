<script lang="ts">
  // The song's tracks, one tile each, over the looper's transport
  // (docs/design.md#tracks-and-sections). The picked track is lit in
  // lavender: the keys play it and the sound panel shows it. A click picks a
  // track, a double click renames it, its x, shown under the pointer,
  // removes it, and "+" makes the next one. The picked track's volume sits
  // at the row's right end.
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { instrumentIcon } from "./icons";
  import type { SoundView, TrackView } from "./sound";
  import TrackVolume from "./TrackVolume.svelte";

  interface Props {
    sound: SoundView;
    // Left Cmd on a Mac, left Alt on Windows: with a number it picks a track.
    pickModifier: string;
    // Each track counts from 1.
    onPick: (track: number) => void;
    onRename: (track: number, name: string) => void;
    onVolume: (track: number, volume: number) => void;
    onRemove: (track: number) => void;
  }
  let { sound, pickModifier, onPick, onRename, onVolume, onRemove }: Props =
    $props();

  // The most tracks a song has, one per number key.
  const MOST_TRACKS = 9;

  // The most tracks whose names fit side by side.
  const MOST_NAMES = 4;

  // The track being renamed, counted from 1, or null.
  let renaming: number | null = $state(null);
  let newName = $state("");

  let picked = $derived(sound.picked_track);
  let pickedTrack = $derived(sound.tracks[picked - 1]);
  // Whether `track` shows its name. Past what fits only the picked one does,
  // and the others show their instrument's icon instead. Those have no x
  // either: it would cover the whole tile, and a click must only pick it.
  function showsName(track: number): boolean {
    if (sound.tracks.length <= MOST_NAMES) {
      return true;
    }
    return track === picked;
  }

  // Removing is refused while the loop records, so the x says so.
  let recording = $derived(
    sound.looper.state === "recording" ||
      sound.looper.state === "layering" ||
      sound.looper.state === "counting in",
  );

  function startRenaming(track: number, view: TrackView) {
    renaming = track;
    newName = view.name;
  }

  function finishRenaming() {
    if (renaming === null) {
      return;
    }
    const track = renaming;
    renaming = null;
    onRename(track, newName);
  }

  function onRenameKey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      finishRenaming();
    } else if (event.key === "Escape") {
      // Escape only puts the name back: it must not reach the page and
      // close the panel, nor leave the Mac's full screen.
      event.preventDefault();
      event.stopPropagation();
      renaming = null;
    }
  }
</script>

<div class="track-row">
  {#each sound.tracks as view, place (place)}
    {@const track = place + 1}
    <div
      class="track"
      class:is-picked={track === picked}
      class:is-renaming={renaming === track}
    >
      {#if renaming === track}
        <span class="track-number">{track}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="track-name-input"
          aria-label={`Track ${track}'s name`}
          maxlength="40"
          bind:value={newName}
          autofocus
          onkeydown={onRenameKey}
          onblur={finishRenaming}
        />
      {:else}
        <button
          type="button"
          class="track-pick"
          data-tip={view.name}
          data-keys={`${pickModifier}+${track}`}
          onclick={(event) => clickThenLetGo(event, () => onPick(track))}
          ondblclick={() => startRenaming(track, view)}
        >
          <span class="track-number">{track}</span>
          {#if showsName(track)}
            <span class="track-name">{view.name}</span>
          {:else}
            <Icon name={instrumentIcon(view.name, view.drums)} size="1.25em" />
          {/if}
        </button>
        {#if sound.tracks.length > 1 && showsName(track)}
          <button
            type="button"
            class="track-remove"
            aria-label={`Remove track ${track}`}
            data-tip="Remove"
            disabled={recording}
            onclick={(event) => clickOnceThenLetGo(event, () => onRemove(track))}
          >
            <Icon name="close" size="0.85em" />
          </button>
        {/if}
      {/if}
    </div>
  {/each}
  {#if sound.tracks.length < MOST_TRACKS}
    <button
      type="button"
      class="track-add"
      aria-label={`Make track ${sound.tracks.length + 1}`}
      data-tip="New track"
      data-keys={`${pickModifier}+${sound.tracks.length + 1}`}
      onclick={(event) =>
        clickOnceThenLetGo(event, () => onPick(sound.tracks.length + 1))}
    >
      <Icon name="plus" size="1.1em" />
    </button>
  {/if}
  <span class="track-row-gap"></span>
  {#if pickedTrack !== undefined}
    <TrackVolume
      track={picked}
      volume={pickedTrack.volume}
      onVolume={(volume) => onVolume(picked, volume)}
    />
  {/if}
</div>

<style>
  /* Sizes are in em, so the row scales with the keys (.stage-controls). */
  .track-row {
    display: flex;
    align-items: center;
    gap: 0.46em;
  }
  /* Tiles look like the keys under them. With many tracks they shrink and
     long names are cut off, so the row stays one line. */
  .track {
    position: relative;
    display: flex;
    align-items: center;
    flex: 0 1 auto;
    min-width: 3.6em;
    max-width: 15.4em;
    height: 2.92em;
    background: var(--key-bg);
    border: 1px solid rgba(var(--ink), 0.09);
    border-radius: 7px;
  }
  .track.is-picked {
    /* The picked track keeps its whole name; the others give way. */
    flex-shrink: 0;
    border-color: rgb(var(--accent));
    box-shadow: 0 0 14px -4px rgba(var(--accent), 0.5);
  }
  .track-pick {
    display: flex;
    align-items: center;
    gap: 0.62em;
    min-width: 0;
    height: 100%;
    padding: 0 0.92em;
    color: var(--text-2);
    background: none;
    border: 0;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .track-number {
    flex: none;
    font-family: "Doto", monospace;
    font-weight: 800;
    font-size: 1.08em;
    color: var(--text-3);
  }
  .track-name {
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .track.is-picked .track-pick,
  .track.is-picked .track-number {
    color: rgb(var(--accent));
  }
  .track.is-picked .track-name {
    color: inherit;
  }
  /* While renaming, the number stays and the name becomes a field. A class,
     not :has(), since WebKit kept the :has() style after the field left. */
  .track.is-renaming {
    gap: 0.62em;
    padding-left: 0.92em;
  }
  .track-name-input {
    width: 10em;
    height: 100%;
    padding: 0 0.92em 0 0;
    color: rgb(var(--accent));
    background: none;
    border: 0;
    outline: none;
    font: inherit;
  }
  /* The x lies over the tile's right end, there only under the pointer. */
  .track-remove {
    position: absolute;
    right: 0;
    display: flex;
    align-items: center;
    height: 100%;
    padding: 0 0.7em 0 1.4em;
    color: var(--text-2);
    background: linear-gradient(to right, transparent, var(--key-bg) 45%);
    border: 0;
    border-radius: 0 7px 7px 0;
    font: inherit;
    cursor: pointer;
    opacity: 0;
    transition: opacity 120ms ease-out;
  }
  .track:hover .track-remove,
  .track-remove:focus-visible {
    opacity: 1;
  }
  .track-remove:hover:not(:disabled) {
    color: rgb(var(--rec));
  }
  .track-remove:disabled {
    color: var(--text-3);
    cursor: default;
  }
  .track-add {
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
    height: 2.92em;
    color: var(--text-2);
    background: var(--key-bg);
    border: 1px solid rgba(var(--ink), 0.09);
    border-radius: 7px;
    font: inherit;
    cursor: pointer;
    width: 2.92em;
  }
  .track-add:hover,
  .track:not(.is-picked):hover {
    border-color: rgba(var(--accent), 0.45);
  }
  .track-row-gap {
    flex: 1 0 0.92em;
  }
</style>
