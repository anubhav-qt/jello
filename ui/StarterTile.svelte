<!-- A starter not downloaded yet, as the instrument pickers show it: dashed,
     in the place it will have once it is there. A click downloads it, and the
     tile fills from the left as it comes. Clicked while another one is
     coming, it waits its turn. On hover it says how big it is, on what terms
     and whose. -->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { clickThenLetGo } from "./dom";
  import type { SoundSender, StarterProgress, StarterView } from "./sound";

  interface Props {
    starter: StarterView;
    send: SoundSender;
  }

  let { starter, send }: Props = $props();

  // How much of it has come, in percent.
  let got = $state(0);

  onMount(() => {
    const stop = listen<StarterProgress>("starter-download", (event) => {
      const { name, received, total } = event.payload;
      if (name === starter.name && total > 0) {
        got = Math.floor((received / total) * 100);
      }
    });
    return () => {
      stop.then((unlisten) => unlisten());
    };
  });

  let tip = $derived.by(() => {
    if (starter.downloading) {
      return `${got}%`;
    }
    if (starter.waiting) {
      return "Waits its turn";
    }
    return `Download ${starter.megabytes} MB, ${starter.license}, ${starter.credit}`;
  });
</script>

<button
  type="button"
  class="sound-tile starter-tile"
  class:is-downloading={starter.downloading}
  class:is-waiting={starter.waiting}
  style:--got={`${got}%`}
  aria-label={`Download ${starter.name}`}
  data-tip={tip}
  disabled={starter.downloading || starter.waiting}
  onclick={(event) => clickThenLetGo(event, () => send.downloadStarter(starter.name))}
>
  <span class="starter-name">{starter.name}</span>
</button>

<style>
  .starter-tile {
    width: 100%;
    min-width: 0;
    border-style: dashed;
    color: var(--text-3);
  }

  .starter-tile:hover {
    color: var(--text);
  }

  .starter-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .starter-tile.is-waiting,
  .starter-tile.is-downloading {
    border-color: rgba(var(--accent), 0.6);
    color: rgb(var(--accent));
  }

  .starter-tile.is-downloading {
    background: linear-gradient(
      to right,
      rgba(var(--accent), 0.28) var(--got),
      transparent var(--got)
    );
  }
</style>
