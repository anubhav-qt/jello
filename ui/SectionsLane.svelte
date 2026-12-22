<!-- The sections lane, under the progression on Compose's tape
     (docs/design.md#tracks-and-sections): one block per place in the order
     the song plays its sections, as wide as its bars, a play button for the
     whole order, and a dashed plus that saves the layers playing now as a new
     section. Clicking a block picks it, opens its details and shows what can
     be done with it; clicking it again closes them. -->
<script lang="ts">
  import {
    sectionWords,
    type SectionEdit,
    type SectionsView,
  } from "./compose";
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";

  interface Props {
    sections: SectionsView | null;
    // Whether there is a loop, whose layers the sections play, and whether
    // it can be saved as a section.
    loopExists: boolean;
    canSave: boolean;
    // Left Cmd on a Mac, left Alt on Windows.
    modifierName: string;
    // Return on a Mac, Enter on Windows.
    returnName: string;
    // The place in the order picked, from 1, or null.
    picked: number | null;
    onPick: (place: number | null) => void;
    onEdit: (edit: SectionEdit) => void;
  }
  let {
    sections,
    loopExists,
    canSave,
    modifierName,
    returnName,
    picked,
    onPick,
    onEdit,
  }: Props = $props();

  // How wide one bar of a section is drawn, in pixels.
  const PIXELS_PER_BAR = 22;

  let isPlaying = $derived(sections !== null && sections.playing !== null);
  // A click on a block picks it and turns its layers on in the looper, at
  // its tempo, if there is a loop; a click on the picked one closes it.
  function pick(place: number) {
    if (sections === null) {
      return;
    }
    if (picked === place) {
      onPick(null);
      return;
    }
    onPick(place);
    if (loopExists) {
      onEdit({ action: "open", section: sections.order[place - 1] });
    }
  }

  function playOrStop() {
    if (isPlaying) {
      onEdit({ action: "stop" });
    } else {
      onEdit({ action: "play" });
    }
  }

  function move(place: number, to: number) {
    onEdit({ action: "move", place, to });
    onPick(to);
  }

  function useAgain(place: number) {
    onEdit({ action: "use_again", place });
    onPick(place + 1);
  }

  function remove(place: number) {
    onEdit({ action: "remove_use", place });
    onPick(null);
  }
</script>

{#if sections !== null}
  <div class="tape-row sections-slot">
    <span class="icon-label tape-row-label" data-tip="Sections"><Icon name="sections" /></span>
    <div class="tape-lane">
      {#if sections.order.length > 0}
        <button
          type="button"
          class="tape-play"
          aria-label={isPlaying ? "Stop the sections" : "Play the sections"}
          data-tip={isPlaying ? "Stop" : "Play"}
          disabled={!loopExists}
          onclick={(event) => clickThenLetGo(event, playOrStop)}
        >
          <Icon name={isPlaying ? "stop" : "play"} size="14px" />
        </button>
      {/if}
      <div class="tape-scroller">
        <div class="tape-track">
          {#each sections.order as number, index}
            {@const place = index + 1}
            {@const section = sections.sections[number - 1]}
            <button
              type="button"
              class="tape-block section-block"
              class:is-playing={sections.playing === place}
              class:is-selected={picked === place}
              style:width={`${section.bars * PIXELS_PER_BAR}px`}
              data-tip={sectionWords(section, sections.tempo)}
              onclick={(event) => clickThenLetGo(event, () => pick(place))}
            >
              <span class="tape-block-name"
                ><span class="section-number">{number}</span>
                {section.name}</span
              >
              <span class="section-bars">
                {#each { length: section.bars } as _}
                  <i></i>
                {/each}
              </span>
            </button>
          {/each}
        </div>
      </div>
      <button
        type="button"
        class="tape-add"
        disabled={!canSave}
        aria-label="Save loop as section"
        data-tip="Save loop as section"
        data-keys={`${modifierName}+${returnName}`}
        onclick={(event) => clickOnceThenLetGo(event, () => onEdit({ action: "save" }))}
      >
        <Icon name="plus" size="14px" />
      </button>
    </div>
    {#if picked !== null && sections.order[picked - 1] !== undefined}
      <div class="tape-tools">
        <button
          type="button"
          class="icon-button"
          aria-label="Move left"
          data-tip="Move left"
          disabled={picked === 1}
          onclick={(event) => clickThenLetGo(event, () => move(picked, picked - 1))}
          ><Icon name="left" /></button
        >
        <button
          type="button"
          class="icon-button"
          aria-label="Move right"
          data-tip="Move right"
          disabled={picked === sections.order.length}
          onclick={(event) => clickThenLetGo(event, () => move(picked, picked + 1))}
          ><Icon name="right" /></button
        >
        <button
          type="button"
          class="icon-button"
          aria-label="Use again"
          data-tip="Repeat"
          onclick={(event) => clickOnceThenLetGo(event, () => useAgain(picked))}
          ><Icon name="copy" /></button
        >
        <button
          type="button"
          class="icon-button is-danger"
          aria-label="Remove section"
          data-tip="Remove"
          onclick={(event) => clickOnceThenLetGo(event, () => remove(picked))}
          ><Icon name="trash" /></button
        >
      </div>
    {/if}
  </div>
{/if}

<style>
  /* White blocks, lavender once picked, as wide as their bars. */
  .section-block {
    justify-content: space-between;
    min-width: 96px;
    padding: 6px 8px 7px;
    border-color: rgba(var(--ink), 0.35);
    background: rgba(var(--ink), 0.04);
  }
  .section-block:hover {
    background: rgba(var(--ink), 0.08);
  }
  .section-block :global(.tape-block-name) {
    font-size: 13px;
    line-height: 18px;
    color: var(--text);
  }
  .section-block.is-selected {
    border-color: rgb(var(--accent));
  }
  .section-block.is-selected :global(.tape-block-name) {
    color: rgb(var(--accent));
  }
  .section-block.is-playing {
    background: rgba(var(--ink), 0.16);
  }
  .section-number {
    font-family: "Doto", monospace;
    font-weight: 800;
    color: var(--text-3);
  }
  .section-block.is-selected .section-number {
    color: rgba(var(--accent), 0.6);
  }
  /* One tick for each bar. */
  .section-bars {
    display: flex;
    gap: 2px;
    width: 100%;
  }
  .section-bars i {
    flex: 1 1 0;
    height: 3px;
    border-radius: 1px;
    background: rgba(var(--ink), 0.3);
  }
  .section-block.is-selected .section-bars i {
    background: rgba(var(--accent), 0.55);
  }
</style>
