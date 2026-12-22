<!-- The page's one hover label (ui/tip.ts): a few words, and key caps where
     keys do the same, right by whatever the pointer rests on. It follows
     its words while they change, as a volume does while it is dragged, and
     goes with a press or with the thing it was for. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { keyCaps, placeTip, waitBefore } from "./tip";

  // What the label is for now, or null, and what it says.
  let target: HTMLElement | null = $state(null);
  let words = $state("");
  let caps: string[] = $state([]);
  let spot: { left: number; top: number } | null = $state(null);
  let label: HTMLElement | undefined = $state();

  let timer = 0;
  let hiddenAt = -Infinity;
  // Pressed or shown already, so it stays quiet until the pointer leaves.
  let over: HTMLElement | null = null;

  const watcher = new MutationObserver(() => {
    if (target === null) {
      return;
    }
    if (!target.isConnected) {
      over = null;
      hide();
      return;
    }
    read(target);
  });

  function read(element: HTMLElement) {
    words = element.dataset.tip ?? "";
    caps = keyCaps(element.dataset.keys ?? "");
    if (words === "") {
      hide();
    }
  }

  function show(element: HTMLElement) {
    if (!element.isConnected) {
      return;
    }
    target = element;
    spot = null;
    read(element);
    watcher.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["data-tip", "data-keys"],
    });
  }

  function hide() {
    window.clearTimeout(timer);
    watcher.disconnect();
    if (target !== null) {
      hiddenAt = performance.now();
    }
    target = null;
    spot = null;
  }

  function follow(event: PointerEvent) {
    if (event.pointerType === "touch") {
      return;
    }
    let found: HTMLElement | null = null;
    if (event.target instanceof Element) {
      found = event.target.closest<HTMLElement>("[data-tip]");
    }
    if (found === over) {
      return;
    }
    hide();
    over = found;
    if (found === null) {
      return;
    }
    const next = found;
    timer = window.setTimeout(() => show(next), waitBefore(performance.now() - hiddenAt));
  }

  function leave() {
    over = null;
    hide();
  }

  // Tabbing to a button shows its label too.
  // A field can lose focus because it is being taken off the page, and
  // nothing may change until that is done.
  function blur() {
    queueMicrotask(hide);
  }

  function focus(event: FocusEvent) {
    if (!(event.target instanceof HTMLElement)) {
      return;
    }
    if (!event.target.matches(":focus-visible")) {
      return;
    }
    const found = event.target.closest<HTMLElement>("[data-tip]");
    hide();
    if (found !== null) {
      show(found);
    }
  }

  // Once the label is drawn its size is known, so it can be placed.
  $effect(() => {
    if (target === null || label === undefined || words === "") {
      return;
    }
    // Read here so the label moves when its words or keys change.
    void caps.length;
    const box = target.getBoundingClientRect();
    const size = { width: label.offsetWidth, height: label.offsetHeight };
    const page = { width: window.innerWidth, height: window.innerHeight };
    spot = placeTip(box, size, page);
  });

  onMount(() => {
    window.addEventListener("pointerover", follow, true);
    window.addEventListener("pointerdown", hide, true);
    window.addEventListener("wheel", hide, { capture: true, passive: true });
    window.addEventListener("focusin", focus);
    window.addEventListener("focusout", blur);
    window.addEventListener("blur", leave);
    document.documentElement.addEventListener("pointerleave", leave);
    return () => {
      hide();
      window.removeEventListener("pointerover", follow, true);
      window.removeEventListener("pointerdown", hide, true);
      window.removeEventListener("wheel", hide, true);
      window.removeEventListener("focusin", focus);
      window.removeEventListener("focusout", blur);
      window.removeEventListener("blur", leave);
      document.documentElement.removeEventListener("pointerleave", leave);
    };
  });
</script>

{#if target !== null && words !== ""}
  <div
    class="tip"
    class:is-placed={spot !== null}
    role="tooltip"
    bind:this={label}
    style:left={`${spot?.left ?? 0}px`}
    style:top={`${spot?.top ?? 0}px`}
  >
    <span>{words}</span>
    {#each caps as cap}
      <kbd>{cap}</kbd>
    {/each}
  </div>
{/if}

<style>
  .tip {
    position: fixed;
    z-index: 50;
    display: flex;
    align-items: center;
    gap: 5px;
    width: max-content;
    max-width: 280px;
    padding: 5px 9px;
    border: 1px solid rgba(var(--ink), 0.16);
    border-radius: 7px;
    background: #17171c;
    box-shadow: 0 8px 24px -6px rgba(0, 0, 0, 0.8);
    font-size: 11.5px;
    font-weight: 600;
    line-height: 16px;
    color: var(--text);
    opacity: 0;
    pointer-events: none;
  }
  @supports (corner-shape: squircle) {
    .tip {
      border-radius: 11px;
      corner-shape: squircle;
    }
  }
  .tip.is-placed {
    opacity: 1;
    animation: tip-in 120ms ease-out;
  }
  .tip kbd {
    padding: 0 5px;
    border: 1px solid rgba(var(--ink), 0.2);
    border-radius: 4px;
    font: inherit;
    font-size: 10px;
    line-height: 14px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .tip kbd:first-of-type {
    margin-left: 3px;
  }
  @keyframes tip-in {
    from {
      opacity: 0;
      transform: translateY(-2px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .tip.is-placed {
      animation: none;
    }
  }
</style>
