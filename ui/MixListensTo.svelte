<!-- What an effect listens to (docs/design.md#mix): its own input, or
     another track or a bus, the sidechain. -->
<script lang="ts">
  import { listenPlaces, type MixSender, type MixTile, type MixView, type SlotView } from "./mix";
  import MixChoice from "./MixChoice.svelte";

  interface Props {
    place: string;
    slot: number;
    effect: SlotView;
    view: MixView;
    send: MixSender;
  }

  let { place, slot, effect, view, send }: Props = $props();

  // What a tile's click sends: "own", "track 2" or "bus 1".
  function chooser(word: string): () => void {
    return () => send.setEffectValue(place, slot, "listens_to", word);
  }

  // The track's or the bus's name, from its place, like "track 2".
  function nameOf(listenPlace: string): string {
    const number = Number(listenPlace.split(" ")[1]);
    if (listenPlace.startsWith("track ")) {
      return view.tracks[number - 1]?.name ?? "";
    }
    return view.buses[number - 1]?.name ?? "";
  }

  let tiles = $derived.by(() => {
    const now = effect.values.listens_to;
    const all: MixTile[] = [{ name: "Own", chosen: now === "own", tip: "Itself", onClick: chooser("own") }];
    for (const each of listenPlaces(view, place)) {
      all.push({
        name: each.name,
        chosen: now === each.word,
        tip: nameOf(each.word),
        onClick: chooser(each.word),
      });
    }
    return all;
  });
</script>

<div class="mix-listens">
  <MixChoice {tiles} icon="ear" tip="Listens to" />
</div>
