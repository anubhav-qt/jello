<!-- The Sketch tab's Story box (docs/design.md#sketch): one big narration of
     the song. While it is empty it offers two big icons, to say the story or
     to write it; after that the words fill it, with the mic and Split into
     parts, which sends it to the agent to make the part cards, on the right. Speaking uses the rail's dictation: the
     words are read on this computer and land in the box. -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { tick } from "svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { STORY_LONGEST } from "./sketch";

  interface Props {
    story: string;
    // True while the agent works, so it can't be sent a second message.
    agentBusy: boolean;
    onSplit: () => void;
  }
  let { story = $bindable(), agentBusy, onSplit }: Props = $props();

  // Speaking: "asking" before the speech model is downloaded, "starting"
  // while the mic turns on, "finishing" while the last words are read.
  type Speech = "off" | "asking" | "downloading" | "starting" | "listening" | "finishing";
  let speech: Speech = $state("off");
  let modelMegabytes = $state(148);
  let downloaded = $state(0);
  let problem = $state("");
  // What the box held before speaking began.
  let typedBefore = "";

  let canSplit = $derived(story.trim() !== "" && !agentBusy && speech === "off");

  function withSpoken(words: string): string {
    if (typedBefore === "") {
      return words;
    }
    if (words === "") {
      return typedBefore;
    }
    return `${typedBefore} ${words}`;
  }

  async function speak() {
    if (speech !== "off") {
      return;
    }
    problem = "";
    speech = "starting";
    try {
      const status = await invoke<{ ready: boolean; downloading: boolean; megabytes: number }>(
        "dictation_status",
      );
      modelMegabytes = status.megabytes;
      if (status.downloading) {
        speech = "downloading";
        return;
      }
      if (!status.ready) {
        speech = "asking";
        return;
      }
      await startListening();
    } catch (error) {
      problem = String(error);
      speech = "off";
    }
  }

  async function downloadModel() {
    speech = "downloading";
    downloaded = 0;
    try {
      await invoke("download_dictation_model");
    } catch (error) {
      problem = String(error);
      speech = "off";
      return;
    }
    await startListening();
  }

  async function startListening() {
    speech = "starting";
    typedBefore = story.trim();
    try {
      await invoke("start_dictation", { input: null });
      speech = "listening";
    } catch (error) {
      problem = String(error);
      speech = "off";
    }
  }

  async function finishSpeaking() {
    if (speech !== "listening") {
      return;
    }
    speech = "finishing";
    try {
      const words = await invoke<string>("stop_dictation");
      story = withSpoken(words).slice(0, STORY_LONGEST);
    } catch (error) {
      problem = String(error);
    }
    speech = "off";
  }

  function clickSpeak() {
    if (speech === "listening") {
      finishSpeaking();
      return;
    }
    speak();
  }

  // What the mic says on hover.
  let speakTip = $derived.by(() => {
    if (speech === "listening") {
      return "Done";
    }
    return "Say the story";
  });

  // Whether the box is being written in. An empty box that isn't shows its
  // two ways to begin.
  let writing = $state(false);
  let box: HTMLTextAreaElement | undefined = $state();
  let showsStart = $derived(story === "" && !writing && speech === "off");

  async function write() {
    writing = true;
    await tick();
    box?.focus();
  }

  // How much of the speech model has come, from 0 to 1.
  let share = $derived(Math.min(1, downloaded / (modelMegabytes * 1_000_000)));

  $effect(() => {
    const unlistenWords = listen<{ words: string }>("dictation-words", (event) => {
      if (speech === "listening") {
        story = withSpoken(event.payload.words).slice(0, STORY_LONGEST);
      }
    });
    const unlistenDownload = listen<{ received: number }>("dictation-download", (event) => {
      downloaded = event.payload.received;
    });
    const unlistenFull = listen("dictation-full", () => {
      finishSpeaking();
    });
    return () => {
      unlistenWords.then((unlisten) => unlisten());
      unlistenDownload.then((unlisten) => unlisten());
      unlistenFull.then((unlisten) => unlisten());
    };
  });

  // Leaving the tab while listening turns the mic off.
  $effect(() => {
    return () => {
      if (speech === "listening") {
        invoke("stop_dictation").catch(() => {});
      }
    };
  });
</script>

<section class="sketch-story">
  {#if showsStart}
    <div class="sketch-story-start">
      <button
        type="button"
        class="sketch-start"
        aria-label="Say the story"
        data-tip="Say the story"
        onclick={(event) => clickThenLetGo(event, clickSpeak)}><Icon name="mic" size="28px" /></button
      >
      <button
        type="button"
        class="sketch-start"
        aria-label="Write the story"
        data-tip="Write the story"
        onclick={write}><Icon name="edit" size="28px" /></button
      >
    </div>
  {:else if speech === "asking"}
    <!-- The speech model comes once, from Hugging Face; the voice itself is
         read on this computer and never sent. -->
    <div class="sketch-story-start">
      <button
        type="button"
        class="sketch-start is-wide"
        aria-label="Download the speech model"
        data-tip="Speech model from Hugging Face"
        onclick={(event) => clickThenLetGo(event, downloadModel)}
      >
        <Icon name="mic" size="24px" />
        <Icon name="save" size="20px" />
        <span class="sketch-start-size">{modelMegabytes} MB</span>
      </button>
      <button
        type="button"
        class="icon-button"
        aria-label="Not now"
        data-tip="Not now"
        onclick={(event) => clickThenLetGo(event, () => (speech = "off"))}><Icon name="close" /></button
      >
    </div>
  {:else if speech === "downloading"}
    <div class="sketch-story-start">
      <div class="sketch-start is-wide is-downloading" style:--got={`${share * 100}%`}>
        <Icon name="mic" size="24px" />
        <span class="sketch-start-size">{Math.floor(downloaded / 1_000_000)}/{modelMegabytes} MB</span>
      </div>
    </div>
  {:else}
    <textarea
      class="sketch-story-text"
      aria-label="The story of the song"
      maxlength={STORY_LONGEST}
      readonly={speech === "listening" || speech === "finishing"}
      bind:this={box}
      bind:value={story}
      onfocus={() => (writing = true)}
      onblur={() => (writing = false)}
    ></textarea>
    <div class="sketch-story-tools">
      <button
        type="button"
        class="icon-button is-framed"
        class:is-on={speech === "listening"}
        class:is-listening={speech === "listening"}
        aria-label={speakTip}
        data-tip={speakTip}
        disabled={speech === "starting" || speech === "finishing"}
        onclick={(event) => clickThenLetGo(event, clickSpeak)}
        ><Icon name={speech === "listening" ? "check" : "mic"} /></button
      >
      <button
        type="button"
        class="icon-button is-framed is-main"
        aria-label="Split into parts"
        data-tip="Split into parts"
        disabled={!canSplit}
        onclick={(event) => clickThenLetGo(event, onSplit)}><Icon name="parts" /></button
      >
    </div>
  {/if}
  {#if problem !== ""}
    <p class="sketch-story-problem">{problem}</p>
  {/if}
</section>
