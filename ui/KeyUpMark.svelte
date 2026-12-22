<!-- Where the key comes up on an envelope's drawing: a dotted line with a
     small arrow leaving the key at its top. -->
<svelte:options namespace="svg" />

<script lang="ts">
  interface Props {
    // Where the line is, in the drawing's own units.
    x: number;
  }
  let { x }: Props = $props();
</script>

<path class="sound-lit-soft" d="M{x} 10 L {x} 130" />
<g class="sound-key-up" transform="translate({x + 5} 9)" data-tip="Key up">
  <rect width="14" height="13" />
  <path d="M3 11.5 H11 M7 8.5 V2 M4.5 4.5 L7 2 L9.5 4.5" />
</g>
