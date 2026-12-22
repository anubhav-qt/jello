<!-- The mapping page (docs/adr/0047-song-key-mappings.md): press a laptop key,
     then click notes on the drawn piano to add or take them off it, each
     sounding as it is clicked. The key shows as a keycap with its notes beside
     it; until one is pressed the keycap is empty and breathes. A key that
     can't play notes shakes it. A song has a main mapping, and a section may
     have its own, marked with a dot. Locked keys, with a padlock, never move
     when the agent optimizes. Its guitar side edits what the same keys play on
     a guitar's track (docs/adr/0049-the-keyboard-guitar.md): press a left-hand
     key, or none for the open strings, then move each string's note on the
     drawn neck. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import Keyboard from "./Keyboard.svelte";
  import Stepper from "./Stepper.svelte";
  import { keyLabel, noteName, type KeyLayout, type Platform } from "./keyboard";
  import {
    LOCK_MARK,
    PIANO_HIGHEST,
    PIANO_LOWEST,
    STRUM_SLOWEST_MS,
    STRUM_STEP_MS,
    isBlackNote,
    layoutOfGuitar,
    layoutOfMapping,
    withNoteSwitched,
    withStringMoved,
    type GuitarStrings,
    type MappingSender,
    type MappingView,
  } from "./keys";
  import { colorForNote } from "./note-colors";
  import type { PracticeMark } from "./practice";

  interface Props {
    platform: Platform;
    layout: KeyLayout;
    send: MappingSender;
    onClose: () => void;
  }
  let { platform, layout, send, onClose }: Props = $props();

  let view: MappingView | null = $state(null);
  let section: number | null = $state(null);
  // The laptop key being edited, like "KeyF".
  let selected: string | null = $state(null);
  // The piano note sounding while it is pressed.
  let sounding: number | null = $state(null);
  // The last key pressed that can't play notes, until a key that can.
  let refusedKey: string | null = $state(null);
  // Whether the page edits the guitar instead of the piano keys, and the
  // left-hand key it edits, or null for the open strings.
  let guitar = $state(false);
  let shape: string | null = $state(null);

  onMount(() => {
    load(null);
    return () => {
      letGoOfNote();
    };
  });

  async function load(next: number | null) {
    refusedKey = null;
    section = next;
    const answer = await send.look(next);
    if (answer !== null) {
      view = answer;
    }
  }

  function show(answer: MappingView | null) {
    if (answer !== null) {
      view = answer;
    }
  }

  // A laptop key went down: main.ts sends every key here while the page is
  // open, so it edits instead of playing.
  export function keyPressed(code: string) {
    if (view === null) {
      return;
    }
    if (guitar) {
      if (view.guitar_shape_keys.includes(code)) {
        refusedKey = null;
        shape = code;
      } else {
        refusedKey = code;
      }
      return;
    }
    if (!view.mappable.includes(code)) {
      refusedKey = code;
      return;
    }
    refusedKey = null;
    selected = code;
  }

  function clickOnKeyboard(event: MouseEvent) {
    if (!(event.target instanceof Element)) {
      return;
    }
    const key = event.target.closest<HTMLElement>("[data-code]");
    if (key === null) {
      return;
    }
    const code = key.dataset.code;
    if (code === undefined || code === "") {
      return;
    }
    keyPressed(code);
  }

  let drawn = $derived.by(() => {
    if (view === null) {
      return layout;
    }
    if (guitar) {
      return layoutOfGuitar(view, layout, shape);
    }
    return layoutOfMapping(view, layout);
  });

  // The strings being edited, thickest first.
  let shownStrings: GuitarStrings = $derived.by(() => {
    if (view === null) {
      return [];
    }
    if (shape !== null && view.guitar.shapes[shape] !== undefined) {
      return view.guitar.shapes[shape].strings;
    }
    return view.guitar.open;
  });

  function noteWords(note: number): string {
    const parts = noteName(note);
    return `${parts.pitch}${parts.octave}`;
  }

  function soundOf(note: number | null) {
    letGoOfNote();
    if (note === null) {
      return;
    }
    sounding = note;
    send.soundNote(note, true);
  }

  async function moveString(string: number, steps: number) {
    if (view === null) {
      return;
    }
    let from = view.guitar.open[string];
    if (from === null) {
      from = 40;
    }
    const strings = withStringMoved(shownStrings, string, steps, from);
    soundOf(strings[string]);
    show(await send.setGuitar(section, shape, strings));
  }

  // J and K strum; each string waits this long after the one before.
  async function setStrum(ms: number) {
    show(await send.setStrum(section, ms));
  }

  async function silenceString(string: number) {
    const strings = [...shownStrings];
    strings[string] = null;
    letGoOfNote();
    show(await send.setGuitar(section, shape, strings));
  }

  let selectedNotes = $derived.by(() => {
    if (view === null || selected === null) {
      return [];
    }
    const notes = view.keys[selected];
    if (notes === undefined) {
      return [];
    }
    return notes;
  });

  let selectedLocked = $derived.by(() => {
    if (view === null || selected === null) {
      return false;
    }
    return view.locked.includes(selected);
  });

  // The selected key shows as practice's next key, and locked ones are marked.
  let selectionMarks = $derived.by(() => {
    const marks = new Map<string, PracticeMark>();
    let marked = selected;
    if (guitar) {
      marked = shape;
    }
    if (marked !== null) {
      marks.set(marked, { key: marked, label: "", state: "next" });
    }
    return marks;
  });

  let lockMarks = $derived.by(() => {
    const marks = new SvelteMap<string, string>();
    if (view !== null) {
      for (const key of view.locked) {
        marks.set(key, LOCK_MARK);
      }
    }
    return marks;
  });

  const NO_HELD = new Set<string>();

  // The piano's white keys, each with the black key on its right, if any.
  let whiteNotes = $derived.by(() => {
    const whites: { note: number; black: number | null }[] = [];
    for (let note = PIANO_LOWEST; note <= PIANO_HIGHEST; note += 1) {
      if (isBlackNote(note)) {
        continue;
      }
      let black: number | null = null;
      if (note < PIANO_HIGHEST && isBlackNote(note + 1)) {
        black = note + 1;
      }
      whites.push({ note, black });
    }
    return whites;
  });

  function isOn(note: number): boolean {
    return selectedNotes.includes(note);
  }

  // A piano note pressed: it sounds, and goes on or off the selected key.
  async function pressNote(note: number) {
    letGoOfNote();
    refusedKey = null;
    sounding = note;
    send.soundNote(note, true);
    if (selected === null) {
      return;
    }
    const notes = withNoteSwitched(selectedNotes, note);
    show(await send.setNotes(section, selected, notes));
  }

  function letGoOfNote() {
    if (sounding === null) {
      return;
    }
    send.soundNote(sounding, false);
    sounding = null;
  }

  async function clearKey() {
    refusedKey = null;
    if (selected === null) {
      return;
    }
    show(await send.setNotes(section, selected, []));
  }

  async function switchLock() {
    refusedKey = null;
    if (selected === null) {
      return;
    }
    show(await send.setLocked(section, selected, !selectedLocked));
  }

  async function reset() {
    refusedKey = null;
    show(await send.reset(section));
  }

  let resetTip = $derived.by(() => {
    if (section === null) {
      return "Reset to the scale";
    }
    return "Reset to main";
  });

  // The key being edited, on either side, or null.
  let editedKey = $derived.by(() => {
    if (guitar) {
      return shape;
    }
    return selected;
  });

  // The name of the shape the left-hand key holds, or "".
  let shapeName = $derived.by(() => {
    if (view === null || shape === null) {
      return "";
    }
    return view.guitar.shapes[shape]?.name ?? "";
  });

  function showSide(newGuitar: boolean) {
    guitar = newGuitar;
    refusedKey = null;
  }

  function openStrings() {
    shape = null;
    refusedKey = null;
  }

  // A string is drawn thinner the higher it is, in pixels.
  function thicknessOf(string: number): number {
    return shownStrings.length - string * 0.8;
  }
</script>

<!-- Letting go anywhere ends the note. -->
<svelte:window onpointerup={letGoOfNote} onblur={letGoOfNote} />

<section class="keys-page" style:--whites={whiteNotes.length}>
  <header class="keys-top">
    <div class="keys-scopes">
      <button
        type="button"
        class="keys-scope"
        class:is-picked={section === null}
        onclick={(event) => clickThenLetGo(event, () => load(null))}
      >
        Main
      </button>
      {#if view !== null}
        {#each view.sections as found, number}
          <button
            type="button"
            class="keys-scope"
            class:is-picked={section === number}
            class:is-own={found.own}
            data-tip={found.own ? "Own keys" : "Same as main"}
            onclick={(event) => clickThenLetGo(event, () => load(number))}
          >
            {found.name}
          </button>
        {/each}
      {/if}
    </div>
    <div class="choices">
      <button
        type="button"
        class="icon-button"
        class:is-on={!guitar}
        aria-label="Piano"
        data-tip="Piano"
        onclick={(event) => clickThenLetGo(event, () => showSide(false))}><Icon name="piano" /></button
      >
      <button
        type="button"
        class="icon-button"
        class:is-on={guitar}
        aria-label="Guitar"
        data-tip="Guitar"
        onclick={(event) => clickThenLetGo(event, () => showSide(true))}><Icon name="guitar" /></button
      >
    </div>
    <button
      type="button"
      class="icon-button"
      aria-label="Close"
      data-tip="Close"
      data-keys="Esc"
      onclick={(event) => clickThenLetGo(event, onClose)}
    >
      <Icon name="close" />
    </button>
  </header>

  <div class="keys-editing">
    <!-- A key that can't be edited takes the keycap for a moment. -->
    {#if refusedKey !== null}
      {#key refusedKey}
        <span class="keys-cap is-refused" data-tip="Can't play notes">{keyLabel(refusedKey)}</span>
      {/key}
    {:else if editedKey !== null}
      <span class="keys-cap">{keyLabel(editedKey)}</span>
    {:else if guitar}
      <span class="keys-cap" data-tip="Open strings"><Icon name="guitar" size="18px" /></span>
    {:else}
      <span class="keys-cap is-empty" data-tip="Press a key"></span>
    {/if}

    {#if guitar}
      {#if shapeName !== ""}
        <span class="keys-shape">{shapeName}</span>
      {/if}
      {#if shape !== null}
        <button
          type="button"
          class="icon-button"
          aria-label="Open strings"
          data-tip="Open strings"
          onclick={(event) => clickThenLetGo(event, openStrings)}
        >
          <Icon name="close" />
        </button>
      {/if}
      <span class="keys-tools">
        <Stepper
          icon="strumDown"
          tip="Strum speed, ms"
          value={view?.guitar.strum_ms ?? 0}
          lowest={0}
          highest={STRUM_SLOWEST_MS}
          label="Strum speed in milliseconds"
          downTip="Faster"
          upTip="Slower"
          stepSize={STRUM_STEP_MS}
          disabled={view === null}
          onSet={setStrum}
        />
      </span>
    {:else}
      {#each selectedNotes as note (note)}
        <span class="keys-note" style:--accent={colorForNote(note).accent}>{noteWords(note)}</span>
      {/each}
      <span class="keys-tools">
        <button
          type="button"
          class="icon-button is-danger"
          aria-label="Clear key"
          data-tip="Clear key"
          disabled={selected === null || selectedNotes.length === 0}
          onclick={(event) => clickThenLetGo(event, clearKey)}
        >
          <Icon name="trash" />
        </button>
        <button
          type="button"
          class="icon-button"
          class:is-on={selectedLocked}
          aria-label="Lock key"
          aria-pressed={selectedLocked}
          data-tip={selectedLocked ? "Unlock" : "Lock"}
          disabled={selected === null}
          onclick={(event) => clickThenLetGo(event, switchLock)}
        >
          <Icon name={selectedLocked ? "lock" : "unlock"} />
        </button>
      </span>
    {/if}
    <button
      type="button"
      class="icon-button"
      aria-label={resetTip}
      data-tip={resetTip}
      disabled={view === null || view.scale === null}
      onclick={(event) => clickThenLetGo(event, reset)}
    >
      <Icon name="reset" />
    </button>
  </div>

  {#if guitar}
    <!-- The neck, thickest string first, each under the key that plucks it.
         Each string's note sounds as it moves. -->
    <div class="keys-neck">
      {#each shownStrings as note, string}
        <div class="keys-string" class:is-silent={note === null} style:--thick={`${thicknessOf(string)}px`}>
          <kbd>{keyLabel(view?.guitar_strings[string] ?? "")}</kbd>
          <span class="keys-string-note">
            <button
              type="button"
              class="icon-button is-small"
              aria-label={`String ${string + 1} down`}
              data-tip="Lower"
              disabled={note === 0}
              onpointerdown={() => moveString(string, -1)}><Icon name="minus" size="13px" /></button
            >
            {#if note === null}
              <span class="keys-note is-silent"><Icon name="mute" size="14px" /></span>
            {:else}
              <span class="keys-note" style:--accent={colorForNote(note).accent}>{noteWords(note)}</span>
            {/if}
            <button
              type="button"
              class="icon-button is-small"
              aria-label={`String ${string + 1} up`}
              data-tip="Higher"
              disabled={note === 127}
              onpointerdown={() => moveString(string, 1)}><Icon name="plus" size="13px" /></button
            >
          </span>
          <button
            type="button"
            class="icon-button is-small"
            aria-label={`Silence string ${string + 1}`}
            data-tip="Silence"
            disabled={note === null}
            onclick={(event) => clickThenLetGo(event, () => silenceString(string))}
            ><Icon name="mute" size="14px" /></button
          >
        </div>
      {/each}
    </div>
  {:else}
  <!-- Each note sounds while pressed. -->
  <div class="keys-piano">
    {#each whiteNotes as white (white.note)}
      <div class="keys-white-place">
        <button
          type="button"
          class="keys-white"
          class:is-on={isOn(white.note)}
          aria-label={`${noteName(white.note).pitch}${noteName(white.note).octave}`}
          data-tip={`${noteName(white.note).pitch}${noteName(white.note).octave}`}
          style:--accent={colorForNote(white.note).accent}
          onpointerdown={() => pressNote(white.note)}
        >
          {#if white.note % 12 === 0}
            <span class="keys-octave">C{noteName(white.note).octave}</span>
          {/if}
        </button>
        {#if white.black !== null}
          {@const black = white.black}
          <button
            type="button"
            class="keys-black"
            class:is-on={isOn(black)}
            aria-label={`${noteName(black).pitch}${noteName(black).octave}`}
            data-tip={`${noteName(black).pitch}${noteName(black).octave}`}
            style:--accent={colorForNote(black).accent}
            onpointerdown={() => pressNote(black)}
          ></button>
        {/if}
      </div>
    {/each}
  </div>
  {/if}

  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="keys-keyboard" onclick={clickOnKeyboard}>
    <Keyboard
      {platform}
      layout={drawn}
      agentHeld={NO_HELD}
      loopPressed={NO_HELD}
      agentMarks={lockMarks}
      practiceMarks={selectionMarks}
      held={NO_HELD}
      sound={null}
      looperBeats={0}
      guide={{}}
      liveGuide={{}}
      compatible={{}}
      melodyNext={{}}
      melody={{}}
      chordNotes={[]}
      song={null}
      actions={{}}
      stepping={false}
    />
  </div>
</section>
