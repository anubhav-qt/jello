<!-- A picked value's arrow keys, at the top right of the sound and Mix
     panels: its name, the modifier, then left and right for a step and up
     and down for ten. -->
<script lang="ts">
  import Icon from "./Icon.svelte";

  interface Props {
    name: string;
    adjustModifier: string;
  }

  let { name, adjustModifier }: Props = $props();
</script>

<span class="sound-pick-hint">
  <span class="sound-picked-name">{name}</span>
  <kbd>{adjustModifier}</kbd>
  <span class="sound-arrows" data-tip="1 step">
    <kbd><Icon name="left" size="10px" /></kbd>
    <kbd><Icon name="right" size="10px" /></kbd>
  </span>
  <span class="sound-arrows" data-tip="10 steps">
    <kbd><Icon name="up" size="10px" /></kbd>
    <kbd><Icon name="arrowDown" size="10px" /></kbd>
  </span>
</span>
