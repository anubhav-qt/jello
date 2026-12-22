<!-- The Songs panel (docs/adr/0038-song-files.md): the songs in
     Music/Jello/Songs, as tiles sorted by name, and the open song lit. Clicking one opens it,
     after the open song is saved. The dashed tile makes a new one. The open
     song's pencil renames it in place: Return or leaving the field keeps
     the name, Escape puts it back. Every song saves itself as it changes,
     so there is no save button. Songs are removed in the folder. The panel
     opens from the top bar's song name, in every tab, in the place of
     Compose's tape, as wide as the keyboard's panel. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { SongSender, SongsView, SongView } from "./songs";

  interface Props {
    // The songs and the one open, as Rust answered last, or null until it
    // has.
    songs: SongsView | null;
    // How many key widths wide the keyboard is, so the panel is as wide.
    keysAcross: number;
    send: SongSender;
  }

  let { songs, keysAcross, send }: Props = $props();

  // The panel lists the folder again each time it opens, so songs added,
  // renamed or removed there show up.
  onMount(() => {
    send.listSongs();
  });

  let songList: SongView[] = $derived.by(() => {
    if (songs === null) {
      return [];
    }
    return songs.songs;
  });

  let openName = $derived.by(() => {
    if (songs === null) {
      return "";
    }
    return songs.open;
  });

  // Whether the open song is being renamed, the name typed, and why Rust
  // says it can't be called that, or null if it can.
  let renaming = $state(false);
  let name = $state("");
  let problem: string | null = $state(null);

  function startRenaming() {
    name = openName;
    problem = null;
    renaming = true;
  }

  // Asks Rust about the name each time it changes. An answer about a name
  // typed since is left out.
  async function checkName() {
    const asked = name;
    const answer = await send.songNameProblem(asked);
    if (name === asked) {
      problem = answer;
    }
  }

  let typed = $derived(name.trim());

  // Why the name typed can't be used, or "".
  let shownProblem = $derived.by(() => {
    if (typed === "" || typed === openName || problem === null) {
      return "";
    }
    return problem;
  });

  // Keeps the name typed, if it can be used and is a new one.
  function finishRenaming() {
    if (!renaming) {
      return;
    }
    renaming = false;
    if (typed !== "" && typed !== openName && problem === null) {
      send.renameSong(typed);
    }
  }

  // Return keeps the name, but stays in the field while it can't be used.
  // Escape must not reach the page, where it would close the panel.
  function onNameKey(event: KeyboardEvent) {
    if (event.key === "Enter" && shownProblem === "") {
      finishRenaming();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      renaming = false;
    }
  }

  // Puts the caret in the field as it shows, with the whole name selected.
  function selectName(field: HTMLInputElement) {
    field.select();
  }

  // The open song is open already, so clicking its tile does nothing.
  function open(song: SongView) {
    if (song.name === openName) {
      return;
    }
    send.openSong(song.name);
  }
</script>

<section class="sound-panel songs-panel" style:--keys-across={keysAcross}>
  <div class="song-tiles">
    <button
      type="button"
      class="sound-tile song-tile is-new"
      aria-label="New song"
      data-tip="New song"
      onclick={(event) => clickOnceThenLetGo(event, () => send.newSong())}
    >
      <Icon name="plus" />
    </button>
    {#each songList as song (song.name)}
      {#if song.name === openName}
        <div class="sound-tile song-tile is-chosen" class:is-problem={renaming && shownProblem !== ""}>
          {#if renaming}
            <input
              class="song-name-field"
              type="text"
              aria-label="Song name"
              spellcheck="false"
              autocomplete="off"
              maxlength="40"
              bind:value={name}
              use:selectName
              oninput={checkName}
              onkeydown={onNameKey}
              onblur={finishRenaming}
            />
            {#if shownProblem !== ""}
              <span class="song-problem">{shownProblem}</span>
            {/if}
          {:else}
            <button
              type="button"
              class="song-rename"
              aria-label="Rename"
              data-tip="Rename"
              onclick={(event) => clickThenLetGo(event, startRenaming)}
            >
              <span class="song-tile-name">{song.name}</span>
              <Icon name="edit" size="13px" />
            </button>
          {/if}
        </div>
      {:else}
        <button
          type="button"
          class="sound-tile song-tile"
          class:is-dim={!song.readable}
          disabled={!song.readable}
          data-song={song.name}
          data-tip={song.readable ? "" : "Can't be read"}
          onclick={(event) => clickThenLetGo(event, () => open(song))}
        >
          <span class="song-tile-name">{song.name}</span>
        </button>
      {/if}
    {/each}
  </div>
</section>
