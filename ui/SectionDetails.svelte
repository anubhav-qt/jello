<!-- A section's details, in a rail on the left of Compose while its block
     is picked on the tape (docs/design.md#tracks-and-sections): its name,
     bars, tempo and key shift, each track's layers on or off, and the
     values it moves, each drawn as a ramp up or down. Every change is the section's, so every place in the
     order that uses it changes too. Practice on a track plays the section
     as a practice piece for that track. -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import {
    moveName,
    TRACK_MOVES,
    type AutomationView,
    type SectionEdit,
    type SectionsView,
  } from "./compose";
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { instrumentIcon, type IconName } from "./icons";
  import { TEMPO_FASTEST, TEMPO_SLOWEST } from "./sound";
  import Stepper from "./Stepper.svelte";

  interface Props {
    sections: SectionsView;
    // The section shown, from 1.
    number: number;
    // Whether there is a loop to save over it.
    canSave: boolean;
    onEdit: (edit: SectionEdit) => void;
    onClose: () => void;
  }
  let { sections, number, canSave, onEdit, onClose }: Props = $props();

  // The most a section can last, and shift its key by.
  const MOST_BARS = 64;
  const MOST_HALF_STEPS = 12;
  const TEMPO = "tempo";

  let section = $derived(sections.sections[number - 1]);

  // Practicing a track of this section (src-tauri/src/practice_song.rs),
  // and why it couldn't start, if it couldn't.
  let practiceProblem = $state("");
  let practicing = false;

  function playsHere(track: number): boolean {
    for (const [onTrack] of section.layers) {
      if (onTrack === track) {
        return true;
      }
    }
    return false;
  }

  async function practice(track: number) {
    if (practicing) {
      return;
    }
    practicing = true;
    practiceProblem = "";
    try {
      await invoke("practice_section", { section: number - 1, track: track - 1 });
    } catch (error) {
      practiceProblem = String(error);
    }
    practicing = false;
  }

  // The move being added: its track, from 1, or 0 for the song's tempo.
  let newTrack = $state(1);
  let newValue = $state("filter cutoff_hz");
  let newFrom: number | null = $state(200);
  let newTo: number | null = $state(8000);

  // The song itself only moves its tempo from here.
  function pickWhose() {
    if (newTrack === 0) {
      newValue = TEMPO;
      newFrom = section.tempo;
      newTo = section.tempo;
      return;
    }
    if (newValue === TEMPO) {
      newValue = TRACK_MOVES[0].value;
      startMove();
    }
  }

  // A value picked starts out moving across a range that is easy to hear.
  function startMove() {
    const move = TRACK_MOVES.find((each) => each.value === newValue);
    if (move !== undefined) {
      newFrom = move.from;
      newTo = move.to;
    }
  }

  function isOn(track: number, layer: number): boolean {
    for (const [onTrack, onLayer] of section.layers) {
      if (onTrack === track && onLayer === layer) {
        return true;
      }
    }
    return false;
  }

  function rename(event: Event) {
    const field = event.currentTarget as HTMLInputElement;
    const typed = field.value.trim();
    // Shown again until Rust answers with the new name.
    field.value = section.name;
    if (typed === "" || typed === section.name) {
      return;
    }
    onEdit({ action: "rename", section: number, name: typed });
  }

  // Return sets the name and leaves the field; Escape puts the old one back.
  function onNameKey(event: KeyboardEvent) {
    const field = event.currentTarget as HTMLInputElement;
    if (event.key === "Enter") {
      field.blur();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      field.value = section.name;
      field.blur();
    }
  }

  function switchLayer(track: number, layer: number) {
    const on = !isOn(track, layer);
    onEdit({ action: "layer", section: number, track, layer, on });
  }

  function trackOf(choice: number): number | null {
    if (choice === 0) {
      return null;
    }
    return choice;
  }

  function addMove() {
    if (newFrom === null || newTo === null) {
      return;
    }
    onEdit({
      action: "automate",
      section: number,
      track: trackOf(newTrack),
      value: newValue,
      from: newFrom,
      to: newTo,
    });
  }

  // Whose value moves, for its icon and hover label.
  function whoseIcon(track: number | null): IconName {
    if (track === null) {
      return "output";
    }
    return instrumentIcon(sections.tracks[track - 1]?.name ?? "", false);
  }

  function whoseName(track: number | null): string {
    if (track === null) {
      return "Song";
    }
    return sections.tracks[track - 1]?.name ?? `Track ${track}`;
  }

  // The ramp a move draws: up, down, or level.
  function rampPath(moved: AutomationView): string {
    if (moved.to > moved.from) {
      return "M1 11 L27 1";
    }
    if (moved.to < moved.from) {
      return "M1 1 L27 11";
    }
    return "M1 6 L27 6";
  }

  // Where the section plays, with the key it is shifted to.
  let keyTip = $derived.by(() => {
    if (section.key === null) {
      return "Key shift";
    }
    return `Plays in ${section.key}`;
  });
</script>

<section class="section-details">
  <div class="details-heading">
    <input
      class="section-name"
      aria-label="The section's name"
      maxlength="40"
      value={section.name}
      onchange={rename}
      onkeydown={onNameKey}
    />
    <button
      type="button"
      class="icon-button"
      aria-label="Save playing layers"
      data-tip="Save loop here"
      disabled={!canSave}
      onclick={(event) =>
        clickThenLetGo(event, () => onEdit({ action: "save_again", section: number }))}
      ><Icon name="layers" /></button
    >
    <button
      type="button"
      class="icon-button"
      aria-label="Close"
      data-tip="Close"
      onclick={(event) => clickThenLetGo(event, onClose)}><Icon name="close" /></button
    >
  </div>

  <div class="section-columns">
    <div class="section-column section-numbers">
      <Stepper
        icon="bars"
        tip="Bars"
        value={section.bars}
        lowest={1}
        highest={MOST_BARS}
        label="Bars"
        downTip="Shorter"
        upTip="Longer"
        onSet={(bars) => onEdit({ action: "bars", section: number, bars })}
      />
      <Stepper
        icon="tempo"
        tip="Tempo"
        value={section.tempo}
        lowest={TEMPO_SLOWEST}
        highest={TEMPO_FASTEST}
        label="Tempo BPM"
        downTip="Slower"
        upTip="Faster"
        onSet={(tempo) => onEdit({ action: "tempo", section: number, tempo })}
      />
      <Stepper
        icon="octave"
        tip={keyTip}
        value={section.key_shift}
        lowest={-MOST_HALF_STEPS}
        highest={MOST_HALF_STEPS}
        label="Key shift in half steps"
        downTip="Key down"
        upTip="Key up"
        onSet={(key_shift) => onEdit({ action: "key_shift", section: number, key_shift })}
      />
    </div>

    <div class="section-column">
      {#each sections.tracks as track, index}
        {@const trackNumber = index + 1}
        {#if track.layers > 0}
          <div class="section-track">
            <span class="icon-label" data-tip={track.name}
              ><Icon name={instrumentIcon(track.name, false)} /></span
            >
            <span class="section-layers">
              {#each { length: track.layers } as _, layerIndex}
                {@const layer = layerIndex + 1}
                <button
                  type="button"
                  class="section-layer"
                  class:is-on={isOn(trackNumber, layer)}
                  aria-pressed={isOn(trackNumber, layer)}
                  data-tip={`Layer ${layer}`}
                  onclick={(event) =>
                    clickThenLetGo(event, () => switchLayer(trackNumber, layer))}
                  >{layer}</button
                >
              {/each}
            </span>
            {#if playsHere(trackNumber)}
              <button
                type="button"
                class="icon-button"
                aria-label={`Practice ${track.name}`}
                data-tip="Practice"
                onclick={(event) => clickThenLetGo(event, () => practice(trackNumber))}
                ><Icon name="hands" /></button
              >
            {/if}
          </div>
        {/if}
      {/each}
      {#if practiceProblem !== ""}
        <p class="section-problem">{practiceProblem}</p>
      {/if}
    </div>

    <div class="section-column">
      {#each section.automation as moved}
        <div class="section-move">
          <span class="icon-label" data-tip={whoseName(moved.track)}
            ><Icon name={whoseIcon(moved.track)} /></span
          >
          <span class="section-move-name">{moveName(moved.value)}</span>
          <span class="section-move-number">{moved.from}</span>
          <svg class="section-ramp" viewBox="0 0 28 12" aria-hidden="true"
            ><path d={rampPath(moved)} /></svg
          >
          <span class="section-move-number">{moved.to}</span>
          <button
            type="button"
            class="icon-button is-small is-danger"
            aria-label={`Remove ${moveName(moved.value)}`}
            data-tip="Remove"
            onclick={(event) =>
              clickThenLetGo(event, () =>
                onEdit({
                  action: "stop_automating",
                  section: number,
                  track: moved.track,
                  value: moved.value,
                }),
              )}><Icon name="close" size="12px" /></button
          >
        </div>
      {/each}
      <div class="section-new-move">
        <select
          aria-label="Whose value moves"
          data-tip="Whose"
          bind:value={newTrack}
          onchange={pickWhose}
        >
          <option value={0}>Song</option>
          {#each sections.tracks as track, index}
            <option value={index + 1}>{track.name}</option>
          {/each}
        </select>
        <select
          aria-label="What moves"
          data-tip="What moves"
          bind:value={newValue}
          onchange={startMove}
        >
          {#if newTrack === 0}
            <option value={TEMPO}>Tempo</option>
          {:else}
            {#each TRACK_MOVES as move (move.value)}
              <option value={move.value}>{move.name}</option>
            {/each}
          {/if}
        </select>
        <input type="number" aria-label="Where it starts" data-tip="From" bind:value={newFrom} />
        <span class="icon-label"><Icon name="right" size="12px" /></span>
        <input type="number" aria-label="Where it ends" data-tip="To" bind:value={newTo} />
        <button
          type="button"
          class="icon-button is-framed"
          aria-label="Add move"
          data-tip="Add move"
          disabled={newFrom === null || newTo === null}
          onclick={(event) => clickOnceThenLetGo(event, addMove)}><Icon name="plus" size="14px" /></button
        >
      </div>
    </div>
  </div>
</section>

<style>
  .section-details {
    flex: none;
    width: var(--section-width);
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 12px;
    border: 1px solid rgba(var(--ink), 0.09);
    border-radius: 10px;
    background: var(--panel-bg);
    overflow: hidden;
    font-size: 12px;
    color: var(--text-2);
  }
  .details-heading {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .section-name {
    flex: 1 1 0;
    min-width: 0;
    padding: 4px 6px;
    border: 1px solid transparent;
    border-radius: 6px;
    outline: none;
    background: none;
    color: rgb(var(--accent));
    font:
      800 16px Doto,
      monospace;
    text-transform: uppercase;
  }
  .section-name:hover,
  .section-name:focus {
    border-color: rgba(var(--accent), 0.5);
  }
  /* One part under another, scrolling in the rail when they don't fit. */
  .section-columns {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .section-column {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding: 14px 6px;
    border-top: 1px solid rgba(var(--ink), 0.07);
  }
  .section-numbers {
    gap: 10px;
  }
  .section-track {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 28px;
  }
  .section-layers {
    flex: 1 1 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .section-layer {
    width: 26px;
    height: 26px;
    margin: 0;
    padding: 0;
    border: 1px solid rgba(var(--ink), 0.14);
    border-radius: 7px;
    background: none;
    color: var(--text-3);
    font:
      800 13px Doto,
      monospace;
    cursor: default;
  }
  .section-layer:hover {
    border-color: rgba(var(--ink), 0.4);
  }
  .section-layer.is-on {
    border-color: rgb(var(--accent));
    background: rgba(var(--accent), 0.12);
    color: rgb(var(--accent));
  }
  .section-problem {
    margin: 0;
    color: rgb(var(--rec));
  }
  .section-move {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text);
  }
  .section-move-name {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .section-move-number {
    font:
      800 13px Doto,
      monospace;
  }
  .section-ramp {
    flex: none;
    width: 28px;
    height: 12px;
    fill: none;
    stroke: var(--text-2);
    stroke-width: 1.5;
    stroke-linecap: round;
  }
  .section-new-move {
    display: grid;
    grid-template-columns: 1fr auto 1fr auto;
    align-items: center;
    gap: 6px;
  }
  .section-new-move select:first-child {
    grid-column: 1 / 3;
  }
  .section-new-move select:nth-child(2) {
    grid-column: 3 / 5;
  }
  .section-new-move select,
  .section-new-move input {
    min-width: 0;
    width: 100%;
    padding: 5px 8px;
    border: 1px solid rgba(var(--ink), 0.14);
    border-radius: 7px;
    outline: none;
    background: var(--panel-bg);
    color: var(--text);
    font: inherit;
    appearance: none;
  }
  .section-new-move select:hover,
  .section-new-move input:hover,
  .section-new-move select:focus,
  .section-new-move input:focus {
    border-color: rgba(var(--accent), 0.6);
  }
  /* The arrow of a list to pick from. */
  .section-new-move select {
    padding-right: 24px;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='none' stroke='%23888' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M4 6l4 4 4-4'/%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 7px center;
    background-size: 12px;
    text-overflow: ellipsis;
  }
  .section-new-move input::-webkit-inner-spin-button {
    appearance: none;
  }
</style>
