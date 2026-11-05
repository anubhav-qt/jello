<!-- The sound panel (docs/adr/0033-the-sound-panel.md): the song's sound,
     set while the keyboard keeps playing. It opens in Compose's tape's
     place, as wide as the keyboard's panel, on one of seven pages:
     Oscillators, Notes, Filter, LFOs, Connections, Drums
     (docs/design.md#sampler) and Presets (docs/adr/0037-presets.md). A note at the top right says when
     changes are heard. While a value is picked, it says which, and what the
     arrow keys do to it. Clicking empty space in the panel lets go. -->
<script lang="ts">
  import type { Picked } from "./sound-scales";
  import type { SoundSender, SoundView } from "./sound";
  import { clickThenLetGo } from "./dom";
  import SoundConnections from "./SoundConnections.svelte";
  import SoundDrums from "./SoundDrums.svelte";
  import SoundFilter from "./SoundFilter.svelte";
  import SoundLfos from "./SoundLfos.svelte";
  import SoundNotes from "./SoundNotes.svelte";
  import SoundOscillators from "./SoundOscillators.svelte";
  import SoundAmp from "./SoundAmp.svelte";
  import SoundPresets from "./SoundPresets.svelte";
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
    | "oscillators"
    | "notes"
    | "filter"
    | "lfos"
    | "connections"
    | "drums"
    | "amp"
    | "presets";

  const PAGES: { page: Page; name: string; note: string }[] = [
    {
      page: "oscillators",
      name: "Oscillators",
      note: "Changes start with the next key you press",
    },
    {
      page: "notes",
      name: "Notes",
      note: "Changes start with the next key you press",
    },
    {
      page: "filter",
      name: "Filter",
      note: "Cutoff and resonance move notes already sounding",
    },
    {
      page: "lfos",
      name: "LFOs",
      note: "Changes here move notes already sounding",
    },
    {
      page: "connections",
      name: "Connections",
      note: "Changes here move notes already sounding",
    },
    {
      page: "amp",
      name: "Amp",
      note: "Changes here move notes already sounding",
    },
    {
      page: "drums",
      name: "Drums",
      note: "Changes start with the next hit",
    },
    {
      page: "presets",
      name: "Presets",
      note: "Loading one changes the song's sound",
    },
  ];

  // The page picked. It opens on the oscillators.
  let page: Page = $state("oscillators");

  // Only a drums track has drums, so only its panel has the Drums page
  // (docs/design.md#sampler). A kit never takes an instrument's place.
  let drumsTrack = $derived(sound.tracks[sound.picked_track - 1]?.drums ?? false);

  let pages = $derived.by(() => {
    if (drumsTrack) {
      return PAGES;
    }
    return PAGES.filter((each) => each.page !== "drums");
  });

  // The page shown: the picked one, or the oscillators when an instrument
  // track is picked with the Drums page open.
  let shown: Page = $derived.by(() => {
    if (page === "drums" && !drumsTrack) {
      return "oscillators";
    }
    return page;
  });

  let note = $derived.by(() => {
    for (const each of PAGES) {
      if (each.page === shown) {
        return each.note;
      }
    }
    return "";
  });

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
    <!-- The picked track's sound (docs/design.md#tracks-and-sections). -->
    <span class="sound-panel-title">
      Sound: {sound.picked_track}. {sound.tracks[sound.picked_track - 1]?.name ?? ""}
    </span>
    {#each pages as each (each.page)}
      <button
        type="button"
        class="sound-page-tab"
        class:is-open={shown === each.page}
        onclick={(event) => clickThenLetGo(event, () => showPage(each.page))}
      >
        {each.name}
      </button>
    {/each}

    {#if picked === null}
      <span class="sound-panel-note">{note}</span>
    {:else}
      <PickHint name={picked.name} {adjustModifier} />
    {/if}
  </div>

  <div class="sound-panel-content">
    {#if shown === "oscillators"}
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
    {:else if shown === "drums"}
      <SoundDrums {sound} {picked} {onPick} {onLetGo} {send} />
    {:else}
      <SoundPresets {sound} {send} />
    {/if}
  </div>
</section>
