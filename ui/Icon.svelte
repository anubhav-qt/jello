<!-- One icon from the page's set (ui/icons.ts), in the color of the text
     around it. What it means shows on hover, from the button's data-tip
     (ui/tip.ts), so screen readers skip the drawing. -->
<script lang="ts">
  import { ICONS, isFilled, type IconName } from "./icons";

  interface Props {
    name: IconName;
    // How wide and tall, like "18px" or "1.2em".
    size?: string;
  }
  let { name, size = "16px" }: Props = $props();
</script>

<svg
  class="icon"
  class:is-filled={isFilled(name)}
  viewBox="0 0 16 16"
  aria-hidden="true"
  style:width={size}
  style:height={size}
>
  <path d={ICONS[name]} />
</svg>

<style>
  .icon {
    display: block;
    flex: none;
    overflow: visible;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .icon.is-filled {
    fill: currentColor;
    stroke-width: 1;
  }
</style>
