<!-- Taste drills in the rail (docs/design.md#ai-and-learning-rethought-2026-11-03),
     while Learn is on: pick Chord, Interval or Sound. Jello plays the
     question from the player's own song or presets (src-tauri/src/drills.rs).
     A chord or interval is answered by playing it back on the keys, checked
     a moment after the last key goes up, or by picking one of four answers.
     The sound drill is matched in the Sound panel, then measured. -->
<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import type { DrillView } from "./agent";
  import type { IconName } from "./icons";

  interface Props {
    // The drill the agent started (jello_practice), or null.
    given: DrillView | null;
    // The player ended the drill.
    onEnd: () => void;
  }
  let { given, onEnd }: Props = $props();

  const KINDS: { kind: string; label: string; icon: IconName }[] = [
    { kind: "chord", label: "Chord", icon: "chords" },
    { kind: "interval", label: "Interval", icon: "interval" },
    { kind: "sound", label: "Sound", icon: "sound" },
  ];
  // How long after the last key goes up a play-back is checked, in ms.
  const CHECK_AFTER_MS = 900;
  // How long Jello plays a question, in ms (the longest, the sound drill's,
  // in src-tauri/src/drills.rs). Hear waits for it, so it never doubles.
  const QUESTION_MS = 1500;

  let drill = $state<DrillView | null>(null);
  let problem = $state("");
  // A click is on its way, so a quick second one waits.
  let busy = $state(false);
  let checkTimer: ReturnType<typeof setTimeout> | null = null;
  // The question is playing.
  let hearing = $state(false);
  let hearTimer: ReturnType<typeof setTimeout> | null = null;

  let over = $derived(isOver(drill));

  onMount(() => {
    window.addEventListener("keyup", keyUp);
  });

  onDestroy(() => {
    window.removeEventListener("keyup", keyUp);
    clearCheck();
    if (hearTimer !== null) {
      clearTimeout(hearTimer);
    }
    if (drill !== null) {
      invoke("end_drill");
    }
  });

  // The agent's drill takes the place of one going on.
  $effect(() => {
    if (given === null) {
      return;
    }
    clearCheck();
    problem = "";
    drill = given;
    untrack(questionPlays);
  });

  function isOver(view: DrillView | null): boolean {
    if (view === null) {
      return false;
    }
    return view.state === "right" || view.state === "told" || view.state === "close";
  }

  function clearCheck() {
    if (checkTimer !== null) {
      clearTimeout(checkTimer);
      checkTimer = null;
    }
  }

  // Keys typed into a text box are words, not a play-back.
  function isTyping(event: KeyboardEvent): boolean {
    const target = event.target;
    if (!(target instanceof HTMLElement)) {
      return false;
    }
    if (target.isContentEditable) {
      return true;
    }
    return target.tagName === "INPUT" || target.tagName === "TEXTAREA";
  }

  function keyUp(event: KeyboardEvent) {
    if (drill === null || over || drill.kind === "sound") {
      return;
    }
    if (isTyping(event)) {
      return;
    }
    clearCheck();
    checkTimer = setTimeout(check, CHECK_AFTER_MS);
  }

  async function run(action: () => Promise<DrillView>) {
    if (busy) {
      return;
    }
    busy = true;
    problem = "";
    try {
      drill = await action();
    } catch (error) {
      problem = String(error);
    }
    busy = false;
  }

  // Hear stays off while the question plays.
  function questionPlays() {
    hearing = true;
    if (hearTimer !== null) {
      clearTimeout(hearTimer);
    }
    hearTimer = setTimeout(() => {
      hearing = false;
      hearTimer = null;
    }, QUESTION_MS);
  }

  async function start(kind: string) {
    clearCheck();
    await run(() => invoke<DrillView>("start_drill", { kind }));
    if (problem === "") {
      questionPlays();
    }
  }

  // Another drill of the same kind.
  function next() {
    if (drill === null) {
      return;
    }
    start(drill.kind);
  }

  function answer(choice: string) {
    run(() => invoke<DrillView>("answer_drill", { choice }));
  }

  function check() {
    checkTimer = null;
    run(() => invoke<DrillView>("check_drill"));
  }

  async function hear() {
    if (hearing) {
      return;
    }
    problem = "";
    questionPlays();
    try {
      await invoke("hear_drill");
    } catch (error) {
      problem = String(error);
    }
  }

  async function stop() {
    clearCheck();
    drill = null;
    problem = "";
    await invoke("end_drill");
    onEnd();
  }

  // The answer picked wrong, or the right one once the drill is over.
  function isAnswer(choice: string): boolean {
    return over && drill !== null && drill.said === choice;
  }

  function isWrongPick(choice: string): boolean {
    return drill !== null && drill.state === "wrong" && drill.said === choice;
  }

  // What a sound still needs. A chord's answer is lit on its own tile.
  function stillNeeds(view: DrillView): string {
    if (view.state === "far") {
      return view.said;
    }
    return "";
  }
</script>

<div class="agent-jam">
  <div class="agent-jam-top">
    <span class="icon-label" data-tip="Ear drills"><Icon name="ear" size="18px" /></span>
    {#each KINDS as known (known.kind)}
      <button
        type="button"
        class="icon-button"
        class:is-on={drill !== null && drill.kind === known.kind}
        aria-label={known.label}
        data-tip={known.label}
        disabled={busy}
        onclick={() => start(known.kind)}><Icon name={known.icon} size="18px" /></button
      >
    {/each}
    <span class="agent-grow"></span>
    {#if drill !== null}
      <button type="button" class="icon-button is-small" aria-label="Stop" data-tip="Stop" onclick={stop}
        ><Icon name="close" size="14px" /></button
      >
    {/if}
  </div>
  {#if drill !== null}
    <div class="agent-drill">
      <button
        type="button"
        class="agent-mic-button"
        class:is-breathing={hearing}
        aria-label="Hear it"
        data-tip="Hear it"
        disabled={hearing}
        onclick={hear}><Icon name="play" size="18px" /></button
      >
      {#if drill.choices.length > 0}
        <div class="agent-drill-choices">
          {#each drill.choices as choice (choice)}
            <button
              type="button"
              class="agent-drill-choice"
              class:is-right={isAnswer(choice)}
              class:is-wrong={isWrongPick(choice)}
              disabled={busy || over}
              onclick={() => answer(choice)}>{choice}</button
            >
          {/each}
        </div>
      {:else}
        <div class="agent-drill-match">
          <span class="agent-drill-target" data-tip="Match this sound">{drill.prompt}</span>
          <span class="agent-drill-close" data-tip="How close">
            <i style:width={`${drill.closeness ?? 0}%`}></i>
          </span>
          {#if stillNeeds(drill) !== ""}
            <span class="agent-quiet">{stillNeeds(drill)}</span>
          {/if}
        </div>
      {/if}
      {#if over}
        <button
          type="button"
          class="icon-button is-framed is-main"
          aria-label="Next"
          data-tip="Next"
          disabled={busy}
          onclick={next}><Icon name="right" /></button
        >
      {:else if drill.kind === "sound"}
        <button
          type="button"
          class="icon-button is-framed is-main"
          class:is-breathing={busy}
          aria-label="Measure"
          data-tip="Check"
          disabled={busy}
          onclick={check}><Icon name="check" /></button
        >
      {/if}
    </div>
  {/if}
  {#if problem !== ""}
    <p class="agent-error">{problem}</p>
  {/if}
</div>
