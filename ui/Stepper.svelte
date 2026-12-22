<!-- A whole number headed by its icon: stepped with the arrows on its sides,
     or typed over (ui/DigitField.svelte). Sizes are in em, so it scales with
     its row. -->
<script lang="ts">
  import DigitField from "./DigitField.svelte";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  interface Props {
    icon: IconName;
    // What the icon says on hover, like "Tempo".
    tip: string;
    value: number;
    lowest: number;
    highest: number;
    // What a screen reader says the field is.
    label: string;
    // What the arrows say on hover, and the keys that do the same, or "".
    downTip: string;
    upTip: string;
    downKeys?: string;
    upKeys?: string;
    disabled?: boolean;
    // How far one press of an arrow goes.
    stepSize?: number;
    onSet: (value: number) => void;
  }
  let {
    icon,
    tip,
    value,
    lowest,
    highest,
    label,
    downTip,
    upTip,
    downKeys = "",
    upKeys = "",
    disabled = false,
    stepSize = 1,
    onSet,
  }: Props = $props();

  // One press of an arrow, stopping at the ends.
  function step(way: number) {
    const next = Math.max(lowest, Math.min(highest, value + way * stepSize));
    if (next !== value) {
      onSet(next);
    }
  }
</script>

<div class="stepper">
  <span class="icon-label" data-tip={tip}><Icon name={icon} size="1.3em" /></span>
  <button
    type="button"
    class="icon-button is-small"
    aria-label={downTip}
    data-tip={downTip}
    data-keys={downKeys}
    disabled={disabled || value <= lowest}
    onclick={(event) => clickThenLetGo(event, () => step(-1))}
  >
    <Icon name="back" size="0.9em" />
  </button>
  <DigitField {value} {lowest} {highest} {label} {disabled} {onSet} />
  <button
    type="button"
    class="icon-button is-small"
    aria-label={upTip}
    data-tip={upTip}
    data-keys={upKeys}
    disabled={disabled || value >= highest}
    onclick={(event) => clickThenLetGo(event, () => step(1))}
  >
    <Icon name="next" size="0.9em" />
  </button>
</div>

<style>
  .stepper {
    display: flex;
    align-items: center;
    gap: 0.46em;
  }
</style>
