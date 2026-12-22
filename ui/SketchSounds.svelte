<!-- The bottom half of the Sketch tab's left column (docs/design.md#sketch):
     every sound Jello has, by role: an icon for each role, and the open
     role's sounds. A click picks the sound, plays a phrase that suits it, and
     the typing keys play it after. The picked one is lit. -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { groupByRole, type Role, type SketchSound, type SoundGroup } from "./sketch";

  interface Props {
    // Every sound, or null until Rust has said.
    sounds: SketchSound[] | null;
    // The picked track's name, lit when a sound has it.
    pickedName: string | null;
    onPick: (name: string) => void;
  }
  let { sounds, pickedName, onPick }: Props = $props();

  let groups = $derived(groupByRole(sounds ?? []));

  // The role whose sounds show: the one clicked, else the picked sound's.
  let clicked: Role | null = $state(null);

  function holdsPicked(group: SoundGroup): boolean {
    return group.sounds.some((sound) => sound.name === pickedName);
  }

  let shown = $derived.by(() => {
    const byClick = groups.find((group) => group.role === clicked);
    if (byClick !== undefined) {
      return byClick;
    }
    return groups.find(holdsPicked) ?? groups[0];
  });
</script>

<aside class="sketch-column sketch-sounds" aria-label="Sounds">
  {#if shown !== undefined}
    <div class="sketch-roles">
      {#each groups as group (group.role)}
        <button
          type="button"
          class="icon-button"
          class:is-on={group.role === shown.role}
          aria-label={group.label}
          data-tip={group.label}
          onclick={(event) => clickThenLetGo(event, () => (clicked = group.role))}
        >
          <Icon name={group.icon} />
        </button>
      {/each}
    </div>
    <div class="sketch-sound-list">
      {#each shown.sounds as sound (sound.name)}
        <button
          type="button"
          class="sketch-tile"
          class:is-on={sound.name === pickedName}
          onclick={(event) => clickThenLetGo(event, () => onPick(sound.name))}
        >
          {sound.name}
        </button>
      {/each}
    </div>
  {/if}
</aside>
