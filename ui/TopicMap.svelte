<!-- The topic map, in the tape's place while open
     (docs/design.md#ai-and-learning-rethought-2026-11-03): every topic of
     Theory, Composition, Lyrics and Finishing, white once covered and
     lavender for the one being learned now, under a bar of how many are
     covered. The stage strip, the cross or Esc closes it. -->
<script lang="ts">
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import { coveredCount, type PathView } from "./path";

  interface Props {
    path: PathView;
    onClose: () => void;
  }
  let { path, onClose }: Props = $props();

  let counts = $derived(coveredCount(path));
  let share = $derived.by(() => {
    if (counts.all === 0) {
      return 0;
    }
    return counts.covered / counts.all;
  });
</script>

<div class="topic-map">
  <div class="topic-map-head">
    <span class="topic-progress" data-tip={`${counts.covered} of ${counts.all} covered`}>
      <span style:width={`${share * 100}%`}></span>
    </span>
    <button
      type="button"
      class="icon-button"
      aria-label="Close topics"
      data-tip="Close"
      data-keys="Esc"
      onclick={(event) => clickThenLetGo(event, onClose)}><Icon name="close" /></button
    >
  </div>
  <div class="topic-areas">
    {#each path.areas as area (area.name)}
      <div class="topic-area">
        <p class="tape-label">{area.name}</p>
        <div class="topic-list">
          {#each area.topics as topic (topic.name)}
            <span
              class="topic"
              class:is-done={topic.state === "done"}
              class:is-current={topic.state === "current"}>{topic.name}</span
            >
          {/each}
        </div>
      </div>
    {/each}
  </div>
</div>
