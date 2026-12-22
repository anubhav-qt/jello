<!-- The sound panel's Instruments page (docs/design.md#instruments-page):
     every sound there is to pick, all in view, in a column for each way a
     sound can feel, from deep to sparkly, then the drums and the player's
     own. A click plays it on the picked track, or on a track of its own when
     that track plays the other sort, drums or notes. The one playing is lit,
     breathes while it loads and turns red if it can't be read. A starter is
     dashed until a click has downloaded it (ui/StarterTile.svelte). The star
     on a saved sound makes it the one new songs start with. The last column's
     first tile takes a name and saves the song's sound under it; renaming and
     removing is done in the folder. -->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { isPlaying, problemWith, stateOf } from "./sound-picks";
  import StarterTile from "./StarterTile.svelte";
  import type { FeelGroup, SoundPick, SoundSender, SoundView } from "./sound";

  interface Props {
    sound: SoundView;
    send: SoundSender;
  }

  let { sound, send }: Props = $props();

  // The sounds, as Rust listed them when the page opened or after they last
  // changed.
  let groups: FeelGroup[] = $state([]);

  async function relist() {
    const listed = await send.listPicks();
    if (listed !== null) {
      groups = listed;
    }
  }

  onMount(() => {
    relist();
    const stops = [
      listen("instruments-changed", relist),
      // The agent may have saved a sound, or marked the starting one.
      listen("agent-acted", relist),
    ];
    return () => {
      for (const stop of stops) {
        stop.then((unlisten) => unlisten());
      }
    };
  });

  // The name typed in the field, and why Rust says it can't name a sound, or
  // null if it can.
  let name = $state("");
  let problem: string | null = $state(null);

  // Asks Rust about the name each time it changes. An answer about a name
  // typed since is left out.
  async function checkName() {
    const asked = name;
    const answer = await send.presetNameProblem(asked);
    if (asked === name) {
      problem = answer;
    }
  }

  // The saved sound the typed name would replace: one called the same, with
  // upper and lower case taken as the same. null if there is none.
  let replacing = $derived.by(() => {
    const typed = name.trim().toLowerCase();
    for (const group of groups) {
      for (const pick of group.sounds) {
        if (pick.kind === "preset" && pick.name.toLowerCase() === typed) {
          return pick;
        }
      }
    }
    return null;
  });

  let canSave = $derived(name.trim() !== "" && problem === null);

  // What the button beside the name does.
  let saveTip = $derived.by(() => {
    if (replacing === null) {
      return "Save sound";
    }
    return `Replace ${replacing.name}`;
  });

  // Why the name typed can't be used, or "".
  let nameProblem = $derived.by(() => {
    if (name.trim() === "" || problem === null) {
      return "";
    }
    return problem;
  });

  function onNameKey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      save();
    }
  }

  // Asks about the name once more first, as Return can come before the last
  // answer does. What is typed while it saves stays in the field.
  async function save() {
    const asked = name;
    await checkName();
    if (asked !== name || !canSave) {
      return;
    }
    await send.savePreset(asked);
    if (asked === name) {
      name = "";
    }
    await relist();
  }

  // Marks `pick` as the starting sound, or unmarks it if it is already.
  async function switchStarting(pick: SoundPick) {
    if (pick.starting) {
      await send.markStartingPreset(null);
    } else {
      await send.markStartingPreset(pick.name);
    }
    await relist();
  }

  // What `pick`'s tile says on hover: why it can't play, or its whole name.
  function tipOf(pick: SoundPick): string {
    if (!pick.readable) {
      return "Can't be read";
    }
    if (isPlaying(pick, sound)) {
      const why = problemWith(pick, sound);
      if (why !== "") {
        return why;
      }
    }
    return pick.name;
  }
</script>

<div class="picks-page">
  {#each groups as group (group.feel)}
    <section class="picks-column" aria-label={group.feel}>
      <div class="picks-top">
        <h3 class="sound-label">{group.feel}</h3>
        {#if group.feel === "yours"}
          <button
            type="button"
            class="icon-button is-small"
            aria-label="Open the Instruments folder"
            data-tip="Open folder"
            onclick={(event) => clickThenLetGo(event, () => send.openInstrumentsFolder())}
          >
            <Icon name="folder" size="13px" />
          </button>
        {/if}
      </div>
      <div class="picks-tiles">
        {#if group.feel === "yours"}
          <label
            class="sound-tile pick-save"
            class:is-problem={nameProblem !== ""}
            data-tip={name === "" ? "Save this sound" : ""}
          >
            <Icon name="plus" size="13px" />
            <input
              type="text"
              aria-label="Name this sound"
              spellcheck="false"
              autocomplete="off"
              maxlength="40"
              bind:value={name}
              oninput={checkName}
              onkeydown={onNameKey}
            />
            {#if name.trim() !== ""}
              <button
                type="button"
                class="icon-button is-small"
                aria-label={saveTip}
                data-tip={saveTip}
                disabled={!canSave}
                onclick={(event) => clickThenLetGo(event, save)}
              >
                <Icon name={replacing === null ? "check" : "swap"} size="13px" />
              </button>
            {/if}
          </label>
          {#if nameProblem !== ""}
            <p class="pick-problem">{nameProblem}</p>
          {/if}
        {/if}
        {#each group.sounds as pick (`${pick.kind} ${pick.name}`)}
          {#if pick.starter !== null}
            <StarterTile starter={pick.starter} {send} />
          {:else}
            {@const playing = isPlaying(pick, sound)}
            <div
              class="sound-tile pick-tile"
              class:is-chosen={playing}
              class:is-loading={playing && stateOf(pick, sound) === "loading"}
              class:is-failed={playing && stateOf(pick, sound) === "failed"}
              class:is-dim={!pick.readable}
              data-tip={tipOf(pick)}
            >
              <button
                type="button"
                class="pick-play"
                disabled={!pick.readable}
                aria-pressed={playing}
                onclick={(event) => clickThenLetGo(event, () => send.pickSound(pick.name, pick.kind))}
              >
                {pick.name}
              </button>
              {#if pick.kind === "preset" && pick.readable}
                <button
                  type="button"
                  class="pick-start"
                  class:is-starting={pick.starting}
                  aria-label={`Start new songs with ${pick.name}`}
                  aria-pressed={pick.starting}
                  data-tip="New songs start with this"
                  onclick={(event) => clickThenLetGo(event, () => switchStarting(pick))}
                >
                  <Icon name="star" size="12px" />
                </button>
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    </section>
  {/each}
</div>

<style>
  .picks-page {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    grid-template-rows: minmax(0, 1fr);
    gap: 8px;
    height: 100%;
    padding: 16px;
  }

  .picks-column {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .picks-top {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 16px;
    margin-bottom: 8px;
    padding-left: 8px;
  }

  .picks-top h3 {
    margin: 0;
    color: var(--text-2);
  }

  .picks-tiles {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-height: 0;
    overflow-y: auto;
  }

  .picks-tiles :global(.sound-tile) {
    flex: none;
    height: 30px;
    padding: 0 8px;
    border-radius: 7px;
    font-size: 12px;
  }

  .picks-tiles .pick-tile {
    position: relative;
    padding: 0;
  }

  .pick-play {
    width: 100%;
    min-width: 0;
    height: 100%;
    padding: 0 8px;
    overflow: hidden;
    color: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pick-tile.is-loading {
    animation: pick-breathe 1.1s ease-in-out infinite alternate;
  }

  .pick-tile.is-failed {
    border-color: rgba(var(--rec), 0.7);
    color: rgb(var(--rec));
  }

  /* The star of the sound new songs start with: over the name's end, there on
     hover, and always, filled, on that sound. */
  .pick-start {
    position: absolute;
    right: 0;
    display: flex;
    align-items: center;
    height: 100%;
    padding: 0 9px 0 18px;
    border-radius: 0 6px 6px 0;
    background: linear-gradient(to right, transparent, var(--panel-bg) 45%);
    color: var(--text-2);
    opacity: 0;
  }

  .pick-tile:hover .pick-start,
  .pick-start:focus-visible,
  .pick-start.is-starting {
    opacity: 1;
  }

  .pick-start:hover,
  .pick-start.is-starting {
    color: var(--text);
  }

  .pick-start.is-starting :global(path) {
    fill: currentColor;
  }

  /* A name to save the song's sound under. */
  .picks-tiles .pick-save {
    gap: 7px;
    padding-right: 4px;
    border-style: dashed;
    color: var(--text-3);
  }

  .pick-save:hover {
    color: var(--text);
  }

  .pick-save:focus-within {
    border-color: rgba(var(--accent), 0.7);
  }

  .pick-save.is-problem {
    border-color: rgba(var(--rec), 0.7);
  }

  .pick-save input {
    flex: 1 1 0;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    outline: none;
    background: transparent;
    font: inherit;
    color: var(--text);
  }

  .pick-problem {
    margin: 0;
    padding: 0 8px;
    font-size: 11.5px;
    color: rgb(var(--rec));
  }

  @keyframes pick-breathe {
    to {
      opacity: 0.35;
    }
  }
</style>
