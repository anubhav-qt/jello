<!-- The page's top bar, one row: the logo and the tabs, Play, Sketch and
     Compose, on the left, the open song's name in the middle, which opens the
     Songs panel (docs/adr/0038-song-files.md), and the panels' icons on the
     right: Keys, Sound, Mix, Render WAV and Jello AI, one agent with no jobs
     (docs/adr/0050-ai-and-learning-rethought.md). While Sketch is open the
     middle is empty, and Open in Compose takes the panels' place
     (docs/design.md#sketch). Messages for the player are typed out in the
     song name's place, wrapping onto a second line when long. While drum mode
     is on, a lit drum comes before the icons (docs/design.md#sampler). Every
     icon says what it is on hover (ui/tip.ts). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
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

  const TABS: { tab: Tab; name: string }[] = [
    { tab: "play", name: "Play" },
    { tab: "sketch", name: "Sketch" },
    { tab: "compose", name: "Compose" },
  ];
</script>

<header class="topbar">
  <span class="logo"></span>

  <nav class="tabs">
    {#each TABS as each (each.tab)}
      <button
        type="button"
        class="tab"
        class:is-active={tab === each.tab}
        aria-current={tab === each.tab ? "page" : undefined}
        onclick={(event) => clickThenLetGo(event, () => onTabClick(each.tab))}
      >
        {each.name}
      </button>
    {/each}
  </nav>

  <div class="topbar-middle">
    {#if tab !== "sketch"}
      <button
        type="button"
        class="topbar-song"
        class:is-open={songsOpen}
        class:is-hidden={messageShown}
        data-tip="Songs"
        onclick={(event) => clickThenLetGo(event, onSongClick)}
      >
        <span class="topbar-song-name">{songName}</span>
        <Icon name="down" size="12px" />
      </button>
    {/if}

    <!-- The text and cursor sit on one line, so no space comes between them. -->
    <p class="topbar-message" class:is-shown={messageShown} role="status">
      <span class="topbar-message-text">{message}</span><span
        class="topbar-message-cursor"
      ></span>
    </p>
  </div>

  <div class="actions">
    {#if drumMode}
      <span class="topbar-drums" data-tip="Keys play drums" data-keys={drumModeKey}>
        <Icon name="drum" size="18px" />
      </span>
    {/if}
    {@render endButtons()}
    {#if tab !== "sketch"}
      <button
        type="button"
        class="action top-button"
        aria-label="Render WAV"
        data-tip="Save as WAV"
        onclick={(event) => clickThenLetGo(event, onRenderClick)}
      >
        <Icon name="save" size="18px" />
      </button>
    {/if}
    <button
      type="button"
      class="action agent-button"
      class:is-open={agentOpen}
      aria-label="Jello AI"
      data-tip="Jello AI"
      onclick={(event) => clickThenLetGo(event, onAgentClick)}
    >
      <Icon name="spark" size="18px" />
    </button>
  </div>
</header>
