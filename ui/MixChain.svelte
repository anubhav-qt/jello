<!-- The picked strip's chain (docs/design.md#mix): its effects, top to
     bottom, a plus for the next one, then Out, where the sound leaves. A
     click opens an effect or Out on the right, the dot at the right switches
     an effect on or off, and dragging an effect moves it. -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { kindName, type Chain } from "./mix";

  interface Props {
    chain: Chain;
    // The slot open on the right, from 1, or "out" or "add".
    open: number | "out" | "add";
    // The slot whose plus was clicked, while the effects to add are open.
    adding: number | null;
    // How far each slot turns the sound down now, in dB.
    reductions: number[];
    // What Out is called: "Out", or the master's "Limiter".
    outName: string;
    onOpen: (slot: number | "out") => void;
    onAdd: (slot: number) => void;
    onSwitch: (slot: number, on: boolean) => void;
    onMove: (from: number, to: number) => void;
  }

  let { chain, open, adding, reductions, outName, onOpen, onAdd, onSwitch, onMove }: Props = $props();

  // How many slots show: every one up to the last effect, and an empty one
  // to add the next.
  let shownSlots = $derived.by(() => {
    let last = 0;
    let empties = 0;
    for (let slot = 1; slot <= chain.length; slot += 1) {
      if (chain[slot - 1] !== null) {
        last = slot;
      }
    }
    for (let slot = 1; slot <= last; slot += 1) {
      if (chain[slot - 1] === null) {
        empties += 1;
      }
    }
    if (empties === 0 && last < chain.length) {
      return last + 1;
    }
    return last;
  });

  // How far it turns down, written like "-4.2", or "" under 0.1 dB.
  function reductionWords(slot: number): string {
    const reduction = reductions[slot - 1] ?? 0;
    if (reduction < 0.1) {
      return "";
    }
    return `-${reduction.toFixed(1)}`;
  }

  // A press on a slot: a click opens it; moving 4px or more drags it
  // over the others, and letting go moves it where the pointer is.
  const DRAG_DISTANCE = 4;
  let rows: HTMLElement;
  let pressed: { slot: number; y: number } | null = null;
  let dragging = $state(false);
  let from: number | null = $state(null);
  let over: number | null = $state(null);

  function slotAt(y: number): number {
    const slots = rows.querySelectorAll(".mix-slot");
    let nearest = 1;
    for (let place = 0; place < slots.length; place += 1) {
      const box = slots[place].getBoundingClientRect();
      if (y >= box.top) {
        nearest = place + 1;
      }
    }
    return nearest;
  }

  function press(event: PointerEvent, slot: number) {
    if (event.button !== 0) {
      return;
    }
    pressed = { slot, y: event.clientY };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    if (pressed === null) {
      return;
    }
    if (!dragging) {
      if (Math.abs(event.clientY - pressed.y) < DRAG_DISTANCE) {
        return;
      }
      if (chain[pressed.slot - 1] === null) {
        return;
      }
      dragging = true;
      from = pressed.slot;
    }
    over = slotAt(event.clientY);
  }

  function release() {
    if (pressed === null) {
      return;
    }
    const slot = pressed.slot;
    if (dragging && from !== null && over !== null && over !== from) {
      onMove(from, over);
    } else if (!dragging) {
      clickSlot(slot);
    }
    pressed = null;
    dragging = false;
    from = null;
    over = null;
  }

  function cancel() {
    pressed = null;
    dragging = false;
    from = null;
    over = null;
  }

  function clickSlot(slot: number) {
    if (chain[slot - 1] === null) {
      onAdd(slot);
      return;
    }
    onOpen(slot);
  }

  function switchOn(event: MouseEvent, slot: number) {
    event.stopPropagation();
    const effect = chain[slot - 1];
    if (effect === null) {
      return;
    }
    clickThenLetGo(event, () => onSwitch(slot, !effect.on));
  }

  function isOpen(slot: number): boolean {
    if (open === "add") {
      return adding === slot;
    }
    return open === slot;
  }
</script>

<div class="mix-chain" class:is-dragging={dragging} bind:this={rows}>
  {#each chain.slice(0, shownSlots) as effect, place (place)}
    {@const slot = place + 1}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="mix-slot"
      class:is-empty={effect === null}
      class:is-open={isOpen(slot)}
      class:is-off={effect !== null && !effect.on}
      class:is-from={from === slot}
      class:is-over={dragging && over === slot && over !== from}
      data-tip={effect === null ? "Add effect" : ""}
      onpointerdown={(event) => press(event, slot)}
      onpointermove={move}
      onpointerup={release}
      onpointercancel={cancel}
    >
      {#if effect !== null}
        <span class="mix-slot-name">{kindName(effect.kind)}</span>
        <span class="mix-slot-reduction">{reductionWords(slot)}</span>
        <button
          type="button"
          class="mix-on"
          class:is-on={effect.on}
          aria-label={`${kindName(effect.kind)} on`}
          aria-pressed={effect.on}
          data-tip={effect.on ? "Turn off" : "Turn on"}
          onpointerdown={(event) => event.stopPropagation()}
          onclick={(event) => switchOn(event, slot)}
        ></button>
      {:else}
        <Icon name="plus" />
      {/if}
    </div>
  {/each}
  <button
    type="button"
    class="mix-slot mix-out"
    class:is-open={open === "out"}
    onclick={(event) => clickThenLetGo(event, () => onOpen("out"))}
  >
    <span class="mix-slot-name">{outName}</span>
  </button>
</div>
