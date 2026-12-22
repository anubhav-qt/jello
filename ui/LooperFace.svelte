<!-- Right Shift's face (docs/adr/0024-the-looper-s-look.md): four beat
     lights, an icon and a number for what the looper is doing, and a bar
     along the key's bottom edge that fills as the loop goes round, red while
     recording the first loop or a layer. -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { isRecording, litBeat, looperFace, looperFill, type SoundView } from "./sound";

  interface Props {
    // The sound, the tempo and the looper, or null until Rust has said.
    sound: SoundView | null;
    // How many beats into the count-in, the recording or the repeat playing
    // now the looper is, counted on to this frame.
    beats: number;
  }

  let { sound, beats }: Props = $props();

  // One light for each beat of a bar.
  const BEAT_LIGHTS = [1, 2, 3, 4];

  let state = $derived.by(() => {
    if (sound === null) {
      return "idle";
    }
    return sound.looper.state;
  });

  // Recording the first loop, or a layer over it.
  let recording = $derived.by(() => {
    if (sound === null) {
      return false;
    }
    return isRecording(sound.looper);
  });

  let lit = $derived.by(() => {
    if (sound === null) {
      return 0;
    }
    return litBeat(sound.looper, beats);
  });

  // During the count-in, the beats already counted stay half lit.
  function isCounted(beat: number): boolean {
    if (state !== "counting in") {
      return false;
    }
    return beat < lit;
  }

  let face = $derived.by(() => {
    if (sound === null) {
      return null;
    }
    return looperFace(sound, beats);
  });

  let fill = $derived.by(() => {
    if (sound === null) {
      return 0;
    }
    return looperFill(sound.looper, beats);
  });
</script>

<span class="key-note looper-face">
  <span class="looper-beats">
    {#each BEAT_LIGHTS as beat}
      <span class="looper-beat" class:is-on={beat === lit} class:is-counted={isCounted(beat)}></span>
    {/each}
  </span>
  {#if face !== null}
    <span class="looper-doing" class:is-recording={recording}>
      <Icon name={face.icon} size="100%" />
    </span>
    {#if face.number !== null}
      <span class="looper-number">{face.number}</span>
    {/if}
  {/if}
</span>
<span class="looper-bar" class:is-recording={recording} style:width={`${fill * 100}%`}></span>
