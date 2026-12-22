<!-- The instruments to pick from (docs/design.md#sampler), for an oscillator
     or as the drum kit: the folders in Music/Jello/Instruments by feel, a
     word for each feel that has any, and the open one's as tiles by name,
     with none first. The picked one is lavender, breathes while it loads and
     turns red if it can't be read. After them, dashed, the feel's starters
     not fetched yet (ui/StarterTile.svelte). The last tile opens the folder.
     The Drums page shows only the drum kits and the player's own. There each
     kit also has a plus, which adds a drums track playing it: each drum
     family its own track, Tab apart (docs/design.md#drum-families). -->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import StarterTile from "./StarterTile.svelte";
  import type { InstrumentGroup, InstrumentView, SoundSender } from "./sound";

  interface Props {
    // The instrument picked now, and what picking one does: null is none.
    chosen: InstrumentView;
    onChoose: (name: string | null) => void;
    // True on the Drums page.
    drums: boolean;
    send: SoundSender;
    // What "+ track" beside a kit does, on the Drums page only.
    onNewTrack?: (name: string) => void;
  }

  let { chosen, onChoose, drums, send, onNewTrack }: Props = $props();

  // The instruments, as Rust listed them when the page opened or after they
  // last changed. null until the first list comes back.
  let groups: InstrumentGroup[] | null = $state(null);

  async function relist() {
    const listed = await send.listInstruments(drums);
    if (listed !== null) {
      groups = listed;
    }
  }

  onMount(() => {
    relist();
    const stop = listen("instruments-changed", relist);
    return () => {
      stop.then((unlisten) => unlisten());
    };
  });

  // What tile `name` says on hover while it isn't ready, or "".
  function stateTip(name: string): string {
    if (chosen.name !== name) {
      return "";
    }
    if (chosen.state === "loading") {
      return "Loading";
    }
    if (chosen.state === "failed") {
      return chosen.problem ?? "Can't be read";
    }
    return "";
  }

  // The feel whose instruments show: the one clicked, else the picked
  // instrument's, else the first.
  let clicked: string | null = $state(null);
  let shown = $derived.by(() => {
    if (groups === null) {
      return undefined;
    }
    const byClick = groups.find((each) => each.feel === clicked);
    if (byClick !== undefined) {
      return byClick;
    }
    return groups.find((each) => chosen.name !== null && each.names.includes(chosen.name)) ?? groups[0];
  });

  // The picked instrument, if no group lists it, as one gone from the folder
  // or put away. It still gets a tile, so the song's pick shows.
  let unlisted = $derived.by(() => {
    const name = chosen.name;
    if (name === null || groups === null) {
      return null;
    }
    if (groups.some((each) => each.names.includes(name))) {
      return null;
    }
    return name;
  });

  // The tiles by name, each with whether it gets a "+ track".
  let tiles = $derived.by(() => {
    const listed = [];
    if (unlisted !== null) {
      listed.push({ name: unlisted, newTrack: false });
    }
    for (const name of shown?.names ?? []) {
      listed.push({ name, newTrack: onNewTrack !== undefined });
    }
    return listed;
  });
</script>

{#if groups !== null && groups.length > 1}
  <div class="instrument-feels">
    {#each groups as each (each.feel)}
      <button
        type="button"
        class="instrument-feel sound-label"
        class:is-on={each.feel === shown?.feel}
        aria-pressed={each.feel === shown?.feel}
        onclick={(event) => clickThenLetGo(event, () => (clicked = each.feel))}
      >
        {each.feel}
      </button>
    {/each}
  </div>
{/if}
<div class="instrument-tiles">
  <button
    type="button"
    class="sound-tile instrument-tile"
    class:is-chosen={chosen.name === null}
    aria-label="None"
    data-tip="None"
    onclick={(event) => clickThenLetGo(event, () => onChoose(null))}
    ><Icon name="none" size="14px" /></button
  >
  {#each tiles as { name, newTrack } (name)}
    <span class="instrument-pair sound-tile" class:is-chosen={chosen.name === name}>
      <button
        type="button"
        class="instrument-tile"
        class:is-loading={chosen.name === name && chosen.state === "loading"}
        class:is-failed={chosen.name === name && chosen.state === "failed"}
        data-tip={stateTip(name)}
        onclick={(event) => clickThenLetGo(event, () => onChoose(name))}
      >
        <span class="instrument-name">{name}</span>
      </button>
      {#if newTrack}
        <button
          type="button"
          class="instrument-new-track"
          aria-label={`New track with ${name}`}
          data-tip="New drums track"
          onclick={(event) => clickThenLetGo(event, () => onNewTrack?.(name))}
          ><Icon name="plus" size="12px" /></button
        >
      {/if}
    </span>
  {/each}
  {#each shown?.starters ?? [] as starter (starter.name)}
    <span class="instrument-starter"><StarterTile {starter} {send} /></span>
  {/each}
  <button
    type="button"
    class="sound-tile instrument-tile"
    aria-label="Open the Instruments folder"
    data-tip="Open folder"
    onclick={(event) => clickThenLetGo(event, () => send.openInstrumentsFolder())}
    ><Icon name="folder" size="14px" /></button
  >
</div>

<style>
  .instrument-feels {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-bottom: 10px;
  }

  .instrument-feel:hover {
    color: var(--text);
  }

  .instrument-feel.is-on {
    color: rgb(var(--accent));
  }

  .instrument-tiles {
    display: flex;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: 5px;
    min-height: 0;
    overflow-y: auto;
  }

  .instrument-tile {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    height: 28px;
    padding: 0 9px;
    font-size: 11.5px;
    white-space: nowrap;
  }

  .instrument-pair {
    height: 28px;
    max-width: 100%;
    padding: 0;
  }

  .instrument-pair > .instrument-tile {
    height: 100%;
  }

  .instrument-new-track {
    flex: none;
    display: flex;
    align-items: center;
    height: 100%;
    padding: 0 8px 0 2px;
    color: var(--text-3);
  }

  .instrument-new-track:hover {
    color: var(--text);
  }

  .instrument-name {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .instrument-starter {
    max-width: 100%;
  }

  .instrument-starter :global(.starter-tile) {
    height: 28px;
    padding: 0 9px;
  }

  .instrument-tile.is-loading {
    animation: instrument-breathe 1.1s ease-in-out infinite alternate;
  }

  .instrument-tile.is-failed {
    color: rgb(var(--rec));
  }

  @keyframes instrument-breathe {
    to {
      opacity: 0.35;
    }
  }
</style>
