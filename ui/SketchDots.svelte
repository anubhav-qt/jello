<!-- A value from `lowest` to `highest` as a row of dots, one per `step`:
     lit from the left up to it ("fill", as a volume), or one dot marked
     where it is ("mark", as a pan). Clicking a dot sets the value there, and
     dragging along the row follows the pointer. -->
<script lang="ts">
  interface Props {
    value: number;
    lowest: number;
    highest: number;
    step: number;
    look: "fill" | "mark";
    // What the row is, for its hover label.
    label: string;
    onSet: (value: number) => void;
  }
  let { value, lowest, highest, step, look, label, onSet }: Props = $props();

  // A filled row has a dot per step past the lowest; a marked row has one
  // at each value too, the lowest included, so its middle has a dot.
  let dots = $derived.by(() => {
    const steps = Math.round((highest - lowest) / step);
    if (look === "fill") {
      return steps;
    }
    return steps + 1;
  });

  // The dots lit, filled, or the one marked.
  let lit = $derived(Math.ceil((value - lowest) / step));
  let marked = $derived(Math.round((value - lowest) / step));

  function isLit(place: number): boolean {
    if (look === "fill") {
      return place < lit;
    }
    return place === marked;
  }

  let row: HTMLElement;
  // True from pressing on the dots until letting go.
  let dragging = false;
  // The value sent last while dragging, so the same one is not sent again.
  let sent: number | null = null;

  function valueAt(x: number): number {
    const place = row.getBoundingClientRect();
    let along = (x - place.left) / place.width;
    if (along < 0) {
      along = 0;
    }
    if (along > 1) {
      along = 1;
    }
    let steps = 0;
    if (look === "fill") {
      steps = Math.ceil(along * dots);
    } else {
      steps = Math.round(along * (dots - 1));
    }
    return lowest + steps * step;
  }

  function send(newValue: number) {
    if (newValue === sent) {
      return;
    }
    sent = newValue;
    onSet(newValue);
  }

  function startDrag(event: PointerEvent) {
    dragging = true;
    sent = value;
    row.setPointerCapture(event.pointerId);
    send(valueAt(event.clientX));
  }

  function drag(event: PointerEvent) {
    if (!dragging) {
      return;
    }
    send(valueAt(event.clientX));
  }

  function stopDrag() {
    dragging = false;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="sketch-dots"
  bind:this={row}
  data-tip={label}
  onpointerdown={startDrag}
  onpointermove={drag}
  onpointerup={stopDrag}
  onpointercancel={stopDrag}
>
  {#each { length: dots } as _, place}
    <i class:is-lit={isLit(place)} class:is-mark={look === "mark"}></i>
  {/each}
</div>
