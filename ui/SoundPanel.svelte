<!-- The sound panel (docs/adr/0033-the-sound-panel.md): the song's sound,
     set while the keyboard keeps playing. It opens in Compose's tape's
     place, as wide as the keyboard's panel, on one of eight pages:
     Instruments (docs/design.md#instruments-page), Oscillators, Notes,
     Filter, LFOs, Connections, Amp and Drums (docs/design.md#sampler). Each
     page is an icon, and the open one its name instead. An icon at the
     top right shows whether changes move notes already sounding or start
     with the next one. While a value is picked, its name and the arrow keys
     take that place. Clicking empty space in the panel lets go. -->
<script lang="ts">
  import type { Picked } from "./sound-scales";
  import type { SoundSender, SoundView } from "./sound";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import SoundConnections from "./SoundConnections.svelte";
  import SoundDrums from "./SoundDrums.svelte";
  import SoundFilter from "./SoundFilter.svelte";
  import SoundLfos from "./SoundLfos.svelte";
  import SoundNotes from "./SoundNotes.svelte";
  import SoundOscillators from "./SoundOscillators.svelte";
  import SoundAmp from "./SoundAmp.svelte";
  import SoundPicks from "./SoundPicks.svelte";
  import PickHint from "./PickHint.svelte";

  interface Props {
    // The song's sound, as Rust answered last.
    sound: SoundView;
    // How many key widths wide the keyboard is, so the panel is as wide.
    keysAcross: number;
    // The value picked for the arrow keys, if any, what picks one, and
    // what lets go.
    picked: Picked | null;
    adjustModifier: string;
    onPick: (picked: Picked) => void;
    onLetGo: () => void;
    send: SoundSender;
  }

  let {
    sound,
    keysAcross,
    picked,
    adjustModifier,
    onPick,
    onLetGo,
    send,
  }: Props = $props();

  type Page =
    | "instruments"
    | "oscillators"
    | "notes"
    | "filter"
    | "lfos"
    | "connections"
    | "drums"
    | "amp";

  // `live` pages move notes already sounding; the others' changes start with
  // the next note.
  const PAGES: { page: Page; name: string; icon: IconName; live: boolean }[] = [
    { page: "instruments", name: "Instruments", icon: "piano", live: false },
    { page: "oscillators", name: "Oscillators", icon: "sound", live: false },
    { page: "notes", name: "Notes", icon: "notes", live: false },
    { page: "filter", name: "Filter", icon: "filter", live: true },
    { page: "lfos", name: "LFOs", icon: "lfo", live: true },
    { page: "connections", name: "Connections", icon: "connections", live: true },
    { page: "amp", name: "Amp", icon: "amp", live: true },
    { page: "drums", name: "Drums", icon: "drum", live: false },
  ];

  // The page picked. It opens on the instruments.
  let page: Page = $state("instruments");

  // Only a drums track has drums, so only its panel has the Drums page
  // (docs/design.md#sampler). A kit never takes an instrument's place.
  let drumsTrack = $derived(sound.tracks[sound.picked_track - 1]?.drums ?? false);

  let pages = $derived.by(() => {
    if (drumsTrack) {
      return PAGES;
    }
    return PAGES.filter((each) => each.page !== "drums");
  });

  // The page shown: the picked one, or the instruments when an instrument
  // track is picked with the Drums page open.
  let shown: Page = $derived.by(() => {
    if (page === "drums" && !drumsTrack) {
      return "instruments";
    }
    return page;
  });

  let live = $derived(PAGES.find((each) => each.page === shown)?.live ?? false);

  // The picked track's name (docs/design.md#tracks-and-sections).
  let trackName = $derived(sound.tracks[sound.picked_track - 1]?.name ?? "");

  function showPage(newPage: Page) {
    page = newPage;
    onLetGo();
  }

  // Pressing on the panel anywhere but a value, a drawing's square or a
  // button lets go of the value picked.
  function letGoOutside(event: PointerEvent) {
    const target = event.target as Element;
    if (target.closest("button, .sound-value, .sound-handle") !== null) {
      return;
    }
    onLetGo();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<section
  class="sound-panel"
  style:--keys-across={keysAcross}
  onpointerdown={letGoOutside}
>
  <div class="sound-panel-top">
    <span class="sound-panel-track">{trackName}</span>
    {#each pages as each (each.page)}
      <button
        type="button"
        class="sound-page-tab"
        class:is-open={shown === each.page}
        aria-label={each.name}
        data-tip={shown === each.page ? "" : each.name}
        onclick={(event) => clickThenLetGo(event, () => showPage(each.page))}
      >
        {#if shown === each.page}
          {each.name}
        {:else}
          <Icon name={each.icon} />
        {/if}
      </button>
    {/each}

    {#if picked !== null}
      <PickHint name={picked.name} {adjustModifier} />
    {:else if live}
      <span class="icon-label sound-panel-when" data-tip="Changes sounding notes"
        ><Icon name="live" /></span
      >
    {:else}
      <span class="icon-label sound-panel-when" data-tip="Starts with the next note"
        ><Icon name="nextNote" /></span
      >
    {/if}
  </div>

  <div class="sound-panel-content">
    {#if shown === "instruments"}
      <SoundPicks {sound} {send} />
    {:else if shown === "oscillators"}
      <SoundOscillators {sound} {picked} {onPick} {send} />
    {:else if shown === "notes"}
      <SoundNotes {sound} {picked} {onPick} {send} />
    {:else if shown === "filter"}
      <SoundFilter {sound} {picked} {onPick} {send} />
    {:else if shown === "lfos"}
      <SoundLfos {sound} {picked} {onPick} {onLetGo} {send} />
    {:else if shown === "connections"}
      <SoundConnections {sound} {picked} {onPick} {onLetGo} {send} />
    {:else if shown === "amp"}
      <SoundAmp {sound} {picked} {onPick} {send} />
    {:else}
      <SoundDrums {sound} {picked} {onPick} {onLetGo} {send} />
    {/if}
  </div>
</section>
