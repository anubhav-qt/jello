<!-- The jam partner in the rail (docs/design.md#ai-and-learning-rethought-2026-11-03):
     Start counts in a bar, then the player plays a 2 bar call and the AI
     answers it (src-tauri/src/jam_partner.rs). After 8 bars the jam so far
     loops while the AI thinks. The icon lit is whose turn it is; Stop ends
     it at once. When the card goes away (Chats, Memory, the rail closing) the partner stops too, so its Stop is never out of reach. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  interface PartnerEvent {
    state: string;
    said: string;
    looping: boolean;
  }

  // The jam's steps in order, each lit while it goes on.
  const STEPS: { state: string; tip: string; icon: IconName }[] = [
    { state: "count_in", tip: "Counting in", icon: "tempo" },
    { state: "call", tip: "You play", icon: "hands" },
    { state: "thinking", tip: "Jello thinks", icon: "think" },
    { state: "answer", tip: "Jello plays", icon: "spark" },
  ];

  let phase = $state("off");
  let looping = $state(false);
  let said = $state("");
  // A click on Start is on its way, so a quick second one waits.
  let busy = $state(false);
  let unlisten: UnlistenFn | null = null;
  let gone = false;

  let on = $derived(phase !== "off");

  onMount(async () => {
    const found = await listen<PartnerEvent>("partner", (event) => {
      phase = event.payload.state;
      looping = event.payload.looping;
      if (event.payload.state === "off") {
        said = event.payload.said;
      }
    });
    if (gone) {
      found();
      return;
    }
    unlisten = found;
  });

  onDestroy(() => {
    gone = true;
    if (unlisten !== null) {
      unlisten();
    }
    if (on) {
      invoke("stop_partner");
    }
  });

  async function start() {
    if (busy || on) {
      return;
    }
    busy = true;
    said = "";
    try {
      await invoke("start_partner");
      phase = "count_in";
      // The card went away while the partner was starting.
      if (gone) {
        invoke("stop_partner");
      }
    } catch (error) {
      said = String(error);
    }
    busy = false;
  }

  async function stop() {
    await invoke("stop_partner");
  }
</script>

<div class="agent-jam">
  <div class="agent-jam-top">
    {#if on}
      <div class="agent-turns">
        {#each STEPS as step (step.state)}
          <span class:is-on={step.state === phase} data-tip={step.tip}><Icon name={step.icon} size="18px" /></span>
        {/each}
        <span class:is-on={looping} data-tip="The jam loops"><Icon name="loop" size="18px" /></span>
      </div>
      <span class="agent-grow"></span>
      <button type="button" class="icon-button is-framed is-main" aria-label="Stop" data-tip="Stop" onclick={stop}
        ><Icon name="stop" size="14px" /></button
      >
    {:else}
      <span class="icon-label" data-tip="Jam with Jello"><Icon name="hands" size="18px" /></span>
      <span class="agent-quiet agent-grow">{said}</span>
      <button
        type="button"
        class="icon-button is-framed"
        aria-label="Start a jam"
        data-tip="Start a jam"
        disabled={busy}
        onclick={start}><Icon name="play" size="14px" /></button
      >
    {/if}
  </div>
</div>
