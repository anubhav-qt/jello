<!-- The Sketch tab's part cards (docs/design.md#sketch): the sketch's
     sections in the order they play, each with its length in bars, an icon
     for each sound it plays and its words. Its icons play it in the loop,
     edit its name, bars and words, and take it out. The dashed card adds an
     empty one. -->
<script lang="ts">
  import { barsWords, type SectionEdit, type SectionsView, type SectionView } from "./compose";
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { instrumentIcon } from "./icons";
  import Stepper from "./Stepper.svelte";
  import {
    NEW_PART_BARS,
    PART_MOST_BARS,
    PART_NAME_LONGEST,
    PART_WORDS_LONGEST,
    partSounds,
  } from "./sketch";

  interface Props {
    sections: SectionsView;
    // Whether there is a loop, whose layers the parts play.
    loopExists: boolean;
    // The part opened last with Play, from 1, while the loop plays it.
    playingPart: number | null;
    onPlay: (section: number) => void;
    onStop: () => void;
    onEdit: (edit: SectionEdit) => void;
  }
  let { sections, loopExists, playingPart, onPlay, onStop, onEdit }: Props = $props();

  // The part being edited, from 1, or null.
  let editing: number | null = $state(null);

  // The sketch holds at most this many parts (`MOST_SECTIONS` in
  // src-tauri/src/song_file.rs).
  const MOST_PARTS = 64;

  function rename(event: Event, section: number, name: string) {
    const field = event.currentTarget as HTMLInputElement;
    const typed = field.value.trim();
    // Shown again until Rust answers with the new name.
    field.value = name;
    if (typed === "" || typed === name) {
      return;
    }
    onEdit({ action: "rename", section, name: typed });
  }

  function changeWords(event: Event, section: number, words: string) {
    const field = event.currentTarget as HTMLTextAreaElement;
    const typed = field.value.trim();
    field.value = words;
    if (typed === words) {
      return;
    }
    onEdit({ action: "words", section, words: typed });
  }

  // Removing a part numbers the ones after it again, so editing stops.
  function remove(section: number) {
    editing = null;
    onEdit({ action: "remove", section });
  }

  // A part plays its layers of the loop, so it needs both.
  function canPlay(part: SectionView): boolean {
    if (!loopExists) {
      return false;
    }
    return part.layers.length > 0;
  }

  function addPart() {
    editing = null;
    onEdit({ action: "add", name: "", bars: NEW_PART_BARS, words: "" });
  }
</script>

<div class="sketch-parts">
  {#each sections.order as number, place (place)}
    {@const part = sections.sections[number - 1]}
    {#if part !== undefined}
      {@const sounds = partSounds(part, sections.tracks)}
      <div class="sketch-part" class:is-on={playingPart === number}>
        {#if editing === number}
          <input
            class="sketch-part-name-field"
            aria-label="The part's name"
            maxlength={PART_NAME_LONGEST}
            value={part.name}
            onchange={(event) => rename(event, number, part.name)}
          />
          <div class="sketch-part-bars">
            <Stepper
              icon="bars"
              tip="Bars"
              value={part.bars}
              lowest={1}
              highest={PART_MOST_BARS}
              label="The part's bars"
              downTip="Shorter"
              upTip="Longer"
              onSet={(bars) => onEdit({ action: "bars", section: number, bars })}
            />
          </div>
          <textarea
            class="sketch-part-words-field"
            aria-label="What happens in the part"
            maxlength={PART_WORDS_LONGEST}
            value={part.words}
            onchange={(event) => changeWords(event, number, part.words)}
          ></textarea>
          <div class="sketch-part-actions">
            <button
              type="button"
              class="icon-button is-small is-main"
              aria-label="Done"
              data-tip="Done"
              onclick={(event) => clickThenLetGo(event, () => (editing = null))}
              ><Icon name="check" size="14px" /></button
            >
          </div>
        {:else}
          <div class="sketch-part-head">
            <span class="sketch-part-number">{place + 1}</span>
            <span class="sketch-part-name">{part.name}</span>
            <span class="sketch-part-length" data-tip={barsWords(part.bars)}>{part.bars}</span>
          </div>
          <p class="sketch-part-words">{part.words}</p>
          <div class="sketch-part-actions">
            {#if playingPart === number}
              <button
                type="button"
                class="icon-button is-small is-on"
                aria-label="Stop"
                data-tip="Stop"
                onclick={(event) => clickThenLetGo(event, onStop)}><Icon name="stop" size="13px" /></button
              >
            {:else}
              <button
                type="button"
                class="icon-button is-small"
                aria-label={`Play ${part.name}`}
                data-tip={canPlay(part) ? "Play" : "Nothing to play yet"}
                disabled={!canPlay(part)}
                onclick={(event) => clickThenLetGo(event, () => onPlay(number))}
                ><Icon name="play" size="13px" /></button
              >
            {/if}
            {#each sounds as name (name)}
              <span class="icon-label" data-tip={name}><Icon name={instrumentIcon(name, false)} size="14px" /></span>
            {/each}
            <span class="sketch-grow"></span>
            <button
              type="button"
              class="icon-button is-small"
              aria-label={`Edit ${part.name}`}
              data-tip="Edit"
              onclick={(event) => clickThenLetGo(event, () => (editing = number))}
              ><Icon name="edit" size="14px" /></button
            >
            <button
              type="button"
              class="icon-button is-small is-danger"
              aria-label={`Remove ${part.name}`}
              data-tip="Remove"
              onclick={(event) => clickOnceThenLetGo(event, () => remove(number))}
              ><Icon name="trash" size="14px" /></button
            >
          </div>
        {/if}
      </div>
    {/if}
  {/each}
  <button
    type="button"
    class="sketch-add-part"
    aria-label="New part"
    data-tip="New part"
    disabled={sections.sections.length >= MOST_PARTS}
    onclick={(event) => clickOnceThenLetGo(event, addPart)}><Icon name="plus" size="20px" /></button
  >
</div>
