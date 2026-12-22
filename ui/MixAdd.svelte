<!-- The effects to add, open on the Mix panel's right: every kind as a tile
     with its name, and what it does on hover. A click puts it in the slot. -->
<script lang="ts">
  import { clickOnceThenLetGo } from "./dom";
  import { KINDS } from "./mix";

  interface Props {
    onChoose: (kind: string) => void;
  }

  let { onChoose }: Props = $props();
</script>

<div class="mix-add-list">
  {#each KINDS as each (each.kind)}
    <button
      type="button"
      class="mix-add-kind"
      data-tip={each.tip}
      onclick={(event) => clickOnceThenLetGo(event, () => onChoose(each.kind))}
    >
      {each.name}
    </button>
  {/each}
</div>
