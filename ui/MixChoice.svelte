<!-- A row of tiles on a Mix effect page, one of which is chosen, like a
     saturation's curve; or switches, each lit while on. A tile is an icon,
     with its name on hover, or a short word or number. -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import type { MixTile } from "./mix";

  interface Props {
    tiles: MixTile[];
    // The icon that heads the row, if any, and what it says on hover.
    icon?: IconName;
    tip?: string;
  }

  let { tiles, icon, tip = "" }: Props = $props();

  // A tile showing only its icon says its name on hover.
  function tipOf(tile: MixTile): string {
    if (tile.tip !== undefined) {
      return tile.tip;
    }
    if (tile.icon !== undefined) {
      return tile.name;
    }
    return "";
  }
</script>

<div class="mix-tiles">
  {#if icon !== undefined}
    <span class="icon-label mix-tiles-icon" data-tip={tip}><Icon name={icon} /></span>
  {/if}
  {#each tiles as tile (tile.name)}
    <button
      type="button"
      class="mix-tile"
      class:is-chosen={tile.chosen}
      aria-label={tipOf(tile) || tile.name}
      aria-pressed={tile.chosen}
      data-tip={tipOf(tile)}
      onclick={(event) => clickThenLetGo(event, tile.onClick)}
    >
      {#if tile.icon === undefined}
        {tile.name}
      {:else}
        <Icon name={tile.icon} />
      {/if}
    </button>
  {/each}
</div>
