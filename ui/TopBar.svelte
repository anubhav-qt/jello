<!-- The page's top bar, built like GitHub's repository header: a title row
     with the open song's name on the left, which opens the Songs panel
     (docs/adr/0038-song-files.md), and actions on the right, then a row of
     tabs: Play and Compose. Messages for the player are typed out
     after the title, wrapping onto a second line when long. The Keys, Sound,
     Mix and Render WAV buttons sit on the right of the title row, an icon
     each, and the rail's button, Jello AI, at the right end of the tabs: one agent with no
     jobs (docs/adr/0050-ai-and-learning-rethought.md). While drum mode is on,
     DRUMS is lit before them (docs/design.md#sampler), and Tab steps to the
     song's next kit (docs/design.md#drum-families). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { clickThenLetGo } from "./dom";
  import type { Tab } from "./tabs";

  interface Props {
    // The tab open now.
    tab: Tab;
    // The open song's name, or "" until Rust has said, whether the Songs
    // panel is open, and what clicking the name does.
    songName: string;
    songsOpen: boolean;
    onSongClick: () => void;
    onTabClick: (tab: Tab) => void;
    onRenderClick: () => void;
    // The message typed out so far, and whether it is shown.
    message: string;
    messageShown: boolean;
    // The Sound button, drawn by Stage.
    endButtons: Snippet;
    // Whether the agent's panel is open, and what its button does.
    agentOpen: boolean;
    onAgentClick: () => void;
    // Whether the letters hit drums, and the key that switches them back.
    drumMode: boolean;
    drumModeKey: string;
  }

  let {
    tab,
    songName,
    songsOpen,
    onSongClick,
    onTabClick,
    onRenderClick,
    message,
    messageShown,
    endButtons,
    agentOpen,
    onAgentClick,
    drumMode,
    drumModeKey,
  }: Props = $props();

</script>

<header class="topbar">
  <div class="topbar-row">
    <div class="crumbs">
      <span class="logo"></span>
      <span class="crumb">Jello</span>
      <span class="crumb-divider">/</span>
      <button
        type="button"
        class="crumb is-current crumb-song"
        class:is-open={songsOpen}
        title="Songs: open, make or rename one"
        onclick={(event) => clickThenLetGo(event, onSongClick)}
      >
        {songName}
      </button>
    </div>

    <!-- The text and cursor sit on one line, so no space comes between them. -->
    <p class="topbar-message" class:is-shown={messageShown}>
      <span class="topbar-message-text">{message}</span><span
        class="topbar-message-cursor"
      ></span>
    </p>

    <div class="actions">
      {#if drumMode}
        <span class="topbar-drums" title="The letters hit drums. Tab picks the next kit. {drumModeKey} switches them back to notes.">
          <span class="action-name">Drums</span>
          <span class="topbar-drums-key">{drumModeKey}</span>
        </span>
      {/if}
      {@render endButtons()}
      <button
        type="button"
        class="action top-button"
        aria-label="Render WAV"
        title="Render WAV: save the song as a WAV file, its sections, or the loop when there are none"
        onclick={(event) => clickThenLetGo(event, onRenderClick)}
      >
        <!-- An arrow down onto a line. -->
        <svg class="action-icon" viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="M8 2.25v8M4.75 7.25L8 10.5l3.25-3.25M2.75 13.25h10.5"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </button>
    </div>
  </div>

  <nav class="tabs">
    <button
      type="button"
      class="tab"
      class:is-active={tab === "play"}
      onclick={(event) => clickThenLetGo(event, () => onTabClick("play"))}
    >
      <!-- A small piano, drawn in the text's color. -->
      <svg
        class="tab-icon"
        viewBox="0 0 16 16"
        width="16"
        height="16"
        aria-hidden="true"
      >
        <rect
          x="1.75"
          y="2.75"
          width="12.5"
          height="10.5"
          rx="1.5"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
        <path
          d="M6 9v4.25M10 9v4.25"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
        <path
          d="M4.75 2.75h2.5V9h-2.5zM8.75 2.75h2.5V9h-2.5z"
          fill="currentColor"
        />
      </svg>
      <span class="tab-label">Play</span>
    </button>

    <button
      type="button"
      class="tab"
      class:is-active={tab === "compose"}
      onclick={(event) => clickThenLetGo(event, () => onTabClick("compose"))}
    >
      <!-- A pencil. -->
      <svg
        class="tab-icon"
        viewBox="0 0 16 16"
        width="16"
        height="16"
        aria-hidden="true"
      >
        <path
          d="M10.5 2.25l3.25 3.25-8 8H2.5v-3.25z"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linejoin="round"
        />
        <path
          d="M8.75 4l3.25 3.25"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
      </svg>
      <span class="tab-label">Compose</span>
    </button>

    <div class="tabs-end">
      <button
        type="button"
        class="action agent-button"
        class:is-open={agentOpen}
        aria-label="Jello AI"
        title="Jello AI: the agent's panel"
        onclick={(event) => clickThenLetGo(event, onAgentClick)}
      >
        <!-- A four-point spark. -->
        <svg class="action-icon" viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="M8 1.75l1.6 4.65 4.65 1.6-4.65 1.6L8 14.25 6.4 9.6 1.75 8 6.4 6.4z"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </button>
    </div>
  </nav>
</header>
