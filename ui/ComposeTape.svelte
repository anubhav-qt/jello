<!-- Compose's tape (docs/adr/0022-compose-as-a-tape.md and docs/design.md,
     "Compose screen"): the song's key, the song as a row of blocks, each as
     wide as its chord was held, and the chord tried last with the best to
     play next. Clicking a block plays that chord, and the play button plays
     the whole song. Under the progression come the sections, then the chords
     tried. Every row is headed by an icon and ends in a dashed plus. The
     keys show the rest of the guidance. It sits between the tabs and the
     keyboard, as wide as the keyboard's panel. -->
<script lang="ts">
  import {
    fitWords,
    lengthSince,
    nextChordsOf,
    playingShare,
    rootOf,
    secondsWords,
    shortWhy,
    type ChordGuide,
    type ChordInSong,
    type ComposeView,
    type SectionEdit,
    type SectionsView,
  } from "./compose";
  import SectionsLane from "./SectionsLane.svelte";
  import { clickOnceThenLetGo, clickThenLetGo } from "./dom";
  import { keyLabel } from "./keyboard";
  import Icon from "./Icon.svelte";
  import ScalePicker from "./ScalePicker.svelte";
  import { colorForNote } from "./note-colors";
  import type { PathView, StageView } from "./path";
  import TopicMap from "./TopicMap.svelte";

  interface Props {
    // What Compose shows, or null until Rust has said.
    view: ComposeView | null;
    // When Rust answered, by performance.now(). Until the next answer, held
    // chords grow and the playhead moves on by the page's own clock.
    answeredAt: number;
    // What guidance says about the chord tried last, or null.
    tried: ChordGuide | null;
    // How many key widths wide the keyboard is, so the tape is as wide.
    keysAcross: number;
    onScalePick: (tonic: number, kind: string) => void;
    // A block was clicked: `place` is its place in the song, from 0.
    onChordClick: (place: number) => void;
    onPlayClick: () => void;
    onEdit: (action: string, place: number) => void;
    // The sections lane under the progression. A section's details show in
    // the left rail (Stage.svelte) while one is picked.
    sections: SectionsView | null;
    // Whether there is a loop, and whether it can be saved as a section.
    loopExists: boolean;
    canSave: boolean;
    // The place in the sections' order picked, from 1, or null.
    pickedSection: number | null;
    // Left Cmd on a Mac, left Alt on Windows.
    modifierName: string;
    // Return on a Mac, Enter on Windows.
    returnName: string;
    onSectionEdit: (edit: SectionEdit) => void;
    // The song's learning path, or null until Rust has said. With Learn
    // on, a strip of its stages sits on top of the tape.
    path: PathView | null;
    // Whether an open take from the agent changed the tape and is on
    // screen: the tape is drawn as a draft, dashed lavender.
    draft: boolean;
  }

  let {
    view,
    answeredAt,
    tried,
    keysAcross,
    onScalePick,
    onChordClick,
    onPlayClick,
    onEdit,
    sections,
    loopExists,
    canSave,
    pickedSection = $bindable(),
    modifierName,
    returnName,
    onSectionEdit,
    path,
    draft,
  }: Props = $props();

  // Whether the stage strip shows: only with Learn on.
  let pathShown = $derived.by(() => {
    if (path === null) {
      return false;
    }
    return path.learn;
  });
  // The topic map takes the rest of the tape's place while open.
  let mapOpen = $state(false);
  let mapShown = $derived(pathShown && mapOpen);

  // A stage's hover words: its name and what the song has for it.
  function stageTitle(stage: StageView): string {
    if (stage.note === "") {
      return stage.name;
    }
    return `${stage.name}: ${stage.note}`;
  }

  function switchMap() {
    mapOpen = !mapOpen;
  }

  // Turning Learn off closes the map, so it doesn't open again with it.
  $effect(() => {
    if (!pathShown) {
      mapOpen = false;
    }
  });

  // Esc closes the topic map. Returns true if it was open.
  export function closeMap(): boolean {
    if (!mapShown) {
      return false;
    }
    mapOpen = false;
    return true;
  }


  // How wide one second of a chord is drawn, in pixels.
  const PIXELS_PER_SECOND = 36;
  let selectedSong = $state<number | null>(null);
  // The chords to play next, the best first, numbered as on the keys, each
  // with every key that plays it. None before a chord is played.
  let nextChords = $derived(nextChordsOf(view?.live_guide ?? {}));
  // The chord picked in the song, or null.
  let selectedChord = $derived.by(() => {
    if (view === null || selectedSong === null) {
      return null;
    }
    const chord = view.progression[selectedSong];
    if (chord === undefined) {
      return null;
    }
    return chord;
  });
  function selectSong(place: number) {
    selectedSong = place;
    onChordClick(place);
  }
  function moveSong(direction: "left" | "right") {
    if (selectedSong === null || view === null) {
      return;
    }
    const next = selectedSong + (direction === "left" ? -1 : 1);
    if (next < 0 || next >= view.progression.length) {
      return;
    }
    onEdit(direction, selectedSong);
    selectedSong = next;
  }
  function removeSelected() {
    if (selectedSong === null) {
      return;
    }
    onEdit("remove", selectedSong);
    selectedSong = null;
  }

  // A click on a tried chord makes it what the guidance follows; a click on
  // that chord again goes back to following what is played.
  function pickTried(place: number) {
    if (view !== null && view.selected_history === place) {
      onEdit("follow_live", 0);
    } else {
      onEdit("select_history", place);
    }
  }

  // The page's clock, by performance.now(). It ticks every frame while
  // something on the tape moves.
  let clock = $state(performance.now());

  // How long ago Rust answered, by the page's clock.
  let sinceAnswer = $derived(Math.max(0, clock - answeredAt));

  // Whether something on the tape moves: the playhead while the song plays,
  // and every chord still held, which keeps growing.
  let moving = $derived.by(() => {
    if (view === null) {
      return false;
    }
    if (view.playing !== null) {
      return true;
    }
    if (view.holding !== null) {
      return true;
    }
    for (const chord of view.progression) {
      if (chord.still_held) {
        return true;
      }
    }
    return false;
  });

  $effect(() => {
    if (!moving) {
      return;
    }
    let frame = 0;
    function tick() {
      clock = performance.now();
      frame = requestAnimationFrame(tick);
    }
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
    };
  });

  // How long `chord` has been held, in milliseconds: what Rust said, and
  // while it is still held, the time since then too.
  function lengthNow(chord: ChordInSong): number {
    return lengthSince(chord, sinceAnswer);
  }

  // How wide a chord `ms` milliseconds long is drawn. A block is never
  // narrower than its name and length (stage.css), so a short chord can
  // look a little longer.
  function widthFor(ms: number): string {
    const pixels = (ms / 1000) * PIXELS_PER_SECOND;
    return `${pixels}px`;
  }

  // How far the playhead is through the chord at `place` in the song, from
  // 0 at its start to 1 at its end. Null while that chord isn't playing.
  function playedShare(place: number): number | null {
    if (view === null) {
      return null;
    }
    if (view.playing === null) {
      return null;
    }
    if (view.playing.chord !== place) {
      return null;
    }
    return playingShare(view.playing, view.progression, sinceAnswer);
  }

  // How long the whole song is, in milliseconds.
  let songMs = $derived.by(() => {
    let total = 0;
    if (view !== null) {
      for (const chord of view.progression) {
        total += lengthNow(chord);
      }
    }
    return total;
  });

  // Whether the player opened the key picker again after picking a key.
  let pickerReopened = $state(false);

  // The picker is open until a key is picked, and after that while the
  // player has it open again. It takes the song lane's place.
  let pickerShown = $derived.by(() => {
    if (view === null) {
      return false;
    }
    if (view.key === null) {
      return true;
    }
    return pickerReopened;
  });

  function openOrClosePicker() {
    pickerReopened = !pickerReopened;
  }

  function pick(tonic: number, kind: string) {
    pickerReopened = false;
    onScalePick(tonic, kind);
  }

  // Adds the chord tried last to the end of the song, as Return does.
  function addLastTried() {
    if (view === null || view.history.length === 0) {
      return;
    }
    onEdit("add_history", view.history.length - 1);
  }

  // The song's length, for the progression's icon.
  let songTip = $derived.by(() => {
    if (songMs === 0) {
      return "Progression";
    }
    return `Progression, ${secondsWords(songMs)}`;
  });

  // What a tried chord does when clicked.
  function triedTip(place: number): string {
    if (view !== null && view.selected_history === place) {
      return "Follow playing";
    }
    return "Guide from here";
  }

  // Keeps the end of a row in view: the song's, or the chords tried.
  // Whenever the row gets wider or narrower, as a chord is added, taken off
  // or held, it scrolls to its end. Playing changes no width, so it never
  // scrolls.
  function keepEndInView(track: HTMLElement) {
    const lane = track.parentElement;
    const watcher = new ResizeObserver(() => {
      if (lane !== null) {
        lane.scrollLeft = lane.scrollWidth;
      }
    });
    watcher.observe(track);
    return {
      destroy() {
        watcher.disconnect();
      },
    };
  }
</script>

<section
  class="tape"
  class:has-path={pathShown}
  class:is-draft={draft}
  style:--keys-across={keysAcross}
>
  {#if view !== null}
    {#if pathShown && path !== null}
      <button
        type="button"
        class="tape-path"
        class:is-open={mapOpen}
        aria-label="Topics"
        onclick={(event) => clickThenLetGo(event, switchMap)}
      >
        <span class="icon-label tape-row-label" data-tip="Topics"><Icon name="learn" /></span>
        <span class="tape-stages">
          {#each path.stages as stage (stage.id)}
            <span
              class="tape-stage"
              class:is-done={stage.state === "done"}
              class:is-current={stage.state === "current"}
              class:is-later={stage.state === "later"}
              data-tip={stageTitle(stage)}
            >
              <span class="tape-stage-name">{stage.name}</span>
            </span>
          {/each}
        </span>
      </button>
    {/if}

    {#if mapShown && path !== null}
      <TopicMap {path} onClose={switchMap} />
    {:else}
      {#if view.scale !== null}
        <div class="tape-top">
          <button
            type="button"
            class="tape-key"
            class:is-open={pickerReopened}
            style:--accent={colorForNote(view.scale.tonic).accent}
            data-tip="Scale"
            onclick={(event) => clickThenLetGo(event, openOrClosePicker)}
          >
            {view.scale.name}
            <Icon name="down" size="14px" />
          </button>

          <!-- The chord tried, outlined as its key is, then the best next. -->
          {#if tried !== null}
            <div class="tape-guide">
              <span
                class="tape-tried-chord"
                data-fit={tried.fit}
                style:--accent={colorForNote(rootOf(tried.name)).accent}
                data-tip={`${fitWords(tried.fit)}: ${shortWhy(tried.why)}`}>{tried.name}</span
              >
              {#if nextChords.length > 0}
                <span class="icon-label" data-tip="Next"><Icon name="right" /></span>
                {#each nextChords as next (next.name)}
                  <span
                    class="tape-next-chord"
                    style:--accent={colorForNote(rootOf(next.name)).accent}
                    data-tip={shortWhy(next.why)}
                  >
                    <span class="tape-next-rank">{next.rank}</span>
                    {next.name}
                    {#each next.keys as code}
                      <kbd>{keyLabel(code)}</kbd>
                    {/each}
                  </span>
                {/each}
              {/if}
            </div>
          {/if}
        </div>
      {/if}

      {#if pickerShown}
        <ScalePicker
          tonic={view.scale?.tonic ?? null}
          kind={view.scale?.kind ?? null}
          onPick={pick}
        />
      {:else}
        <div class="tape-row">
          <span class="icon-label tape-row-label" data-tip={songTip}><Icon name="chords" /></span>
          <div class="tape-lane">
            {#if view.progression.length > 0}
              <button
                type="button"
                class="tape-play"
                aria-label="Play the song"
                data-tip="Play"
                onclick={(event) => clickThenLetGo(event, onPlayClick)}
              >
                <Icon name="play" size="14px" />
              </button>
            {/if}
            <div class="tape-scroller">
              <div class="tape-track" use:keepEndInView>
                {#each view.progression as chord, place}
                  {@const played = playedShare(place)}
                  <button
                    type="button"
                    class="tape-block"
                    class:is-playing={played !== null}
                    class:is-selected={selectedSong === place}
                    style:--accent={colorForNote(chord.root).accent}
                    style:width={widthFor(lengthNow(chord))}
                    data-tip={secondsWords(lengthNow(chord))}
                    onclick={(event) => clickThenLetGo(event, () => selectSong(place))}
                  >
                    <span class="tape-block-name">{chord.name}</span>
                    {#if played !== null}
                      <span class="tape-playhead" style:--played={played}></span>
                    {/if}
                  </button>
                {/each}
                {#if view.holding !== null}
                  <div
                    class="tape-block is-holding"
                    style:--accent={colorForNote(view.holding.root).accent}
                    style:width={widthFor(lengthNow(view.holding))}
                  >
                    <span class="tape-block-name">{view.holding.name}</span>
                  </div>
                {/if}
              </div>
            </div>
            <button
              type="button"
              class="tape-add"
              aria-label="Add chord"
              data-tip="Add chord"
              data-keys={returnName}
              disabled={view.history.length === 0}
              onclick={(event) => clickOnceThenLetGo(event, addLastTried)}
            >
              <Icon name="plus" size="14px" />
            </button>
          </div>
          {#if selectedChord !== null && selectedSong !== null}
            <!-- A chord picked in the song can be moved or taken off. -->
            <div class="tape-tools">
              <button
                type="button"
                class="icon-button"
                aria-label="Move left"
                data-tip="Move left"
                disabled={selectedSong === 0}
                onclick={(event) => clickThenLetGo(event, () => moveSong("left"))}
                ><Icon name="left" /></button
              >
              <button
                type="button"
                class="icon-button"
                aria-label="Move right"
                data-tip="Move right"
                disabled={selectedSong === view.progression.length - 1}
                onclick={(event) => clickThenLetGo(event, () => moveSong("right"))}
                ><Icon name="right" /></button
              >
              <button
                type="button"
                class="icon-button is-danger"
                aria-label="Remove chord"
                data-tip="Remove"
                onclick={(event) => clickOnceThenLetGo(event, removeSelected)}
                ><Icon name="trash" /></button
              >
              <button
                type="button"
                class="icon-button"
                aria-label="Done"
                data-tip="Done"
                onclick={(event) => clickThenLetGo(event, () => (selectedSong = null))}
                ><Icon name="close" /></button
              >
            </div>
          {/if}
        </div>
      {/if}

      <SectionsLane
        {sections}
        {loopExists}
        {canSave}
        {modifierName}
        {returnName}
        picked={pickedSection}
        onPick={(place) => (pickedSection = place)}
        onEdit={onSectionEdit}
      />

      {#if view.history.length > 0}
        <div class="tape-row tape-bottom">
          <span class="icon-label tape-row-label" data-tip="Tried"><Icon name="tried" /></span>
          <div class="tape-tried">
            <div class="tape-tried-track" use:keepEndInView>
              {#each view.history as chord, place}
                <div
                  class="tried-chord"
                  class:is-selected={view.selected_history === place}
                  style:--accent={colorForNote(chord.root).accent}
                >
                  <button
                    type="button"
                    class="tried-pick"
                    data-tip={triedTip(place)}
                    onclick={(event) => clickThenLetGo(event, () => pickTried(place))}
                    >{chord.name}</button
                  >
                  <button
                    type="button"
                    class="tried-add"
                    aria-label={`Add ${chord.name}`}
                    data-tip="Add chord"
                    onclick={(event) =>
                      clickOnceThenLetGo(event, () => onEdit("add_history", place))}
                    ><Icon name="plus" size="11px" /></button
                  >
                </div>
              {/each}
            </div>
          </div>
        </div>
      {/if}
    {/if}
  {/if}
</section>
