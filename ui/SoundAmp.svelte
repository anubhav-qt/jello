<!-- The sound panel's Amp page (docs/design.md#guitar): the guitar amp every
     note plays through, off until switched on. Its knobs move notes already
     sounding. -->
<script lang="ts">
  import { PERCENT, type Picked, type Setting } from "./sound-scales";
  import type { Amp, SoundSender, SoundView } from "./sound";
  import { clickThenLetGo } from "./dom";
  import Icon from "./Icon.svelte";
  import SoundValue from "./SoundValue.svelte";

  interface Props {
    sound: SoundView;
    picked: Picked | null;
    onPick: (picked: Picked) => void;
    send: SoundSender;
  }

  let { sound, picked, onPick, send }: Props = $props();

  type Knob = Exclude<keyof Amp, "on">;

  function knob(name: string, field: Knob): Setting {
    return {
      id: `amp ${field}`,
      name,
      scale: PERCENT,
      now: () => sound.amp[field],
      set: (value) => send.setAmp({ ...sound.amp, [field]: value }),
    };
  }

  const knobs = [
    knob("Gain", "gain"),
    knob("Bass", "bass"),
    knob("Middle", "middle"),
    knob("Treble", "treble"),
    knob("Presence", "presence"),
    knob("Speaker", "speaker"),
    knob("Volume", "volume"),
  ];

  function switchAmp() {
    send.setAmp({ ...sound.amp, on: !sound.amp.on });
  }
</script>

<div class="amp-page">
  <button
    type="button"
    class="amp-switch"
    class:is-on={sound.amp.on}
    aria-label="Amp"
    aria-pressed={sound.amp.on}
    data-tip={sound.amp.on ? "Turn off" : "Turn on"}
    onclick={(event) => clickThenLetGo(event, switchAmp)}
  >
    <Icon name="power" size="26px" />
  </button>
  {#if sound.amp.on}
    <div class="sound-fields amp-knobs">
      {#each knobs as setting (setting.id)}
        <SoundValue {setting} dots={11} {picked} {onPick} />
      {/each}
    </div>
  {/if}
</div>

<style>
  .amp-page {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 44px;
    height: 100%;
    padding: 0 32px;
  }
  /* A lamp that is lit while the amp is on. */
  .amp-switch {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 76px;
    height: 76px;
    border: 1px solid rgba(var(--ink), 0.16);
    border-radius: 20px;
    color: var(--text-2);
    transition:
      color 300ms ease-out,
      box-shadow 300ms ease-out;
  }
  .amp-switch:hover {
    border-color: rgba(var(--ink), 0.4);
    color: var(--text);
  }
  .amp-switch.is-on {
    border-color: rgba(var(--accent), 0.7);
    box-shadow: 0 0 26px rgba(var(--accent), 0.22);
    color: rgb(var(--accent));
  }
  .amp-knobs {
    flex: 1 1 0;
    grid-template-columns: repeat(7, 1fr);
    margin: 0;
  }
  @supports (corner-shape: squircle) {
    .amp-switch {
      border-radius: 34px;
      corner-shape: squircle;
    }
  }
</style>
