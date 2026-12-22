// What the Instruments page's tiles show (ui/SoundPicks.svelte). Node's tests
// run this file as it is, so it may only import types.
import type { InstrumentView, SoundPick, SoundView } from "./sound";

// Whether the picked track is a drums track.
function playsDrums(sound: SoundView): boolean {
  return sound.tracks[sound.picked_track - 1]?.drums ?? false;
}

// Whether the picked track plays `pick` now. An instrument with no saved
// sound of its own also counts once its song is opened again, when only the
// first oscillator says so.
export function isPlaying(pick: SoundPick, sound: SoundView): boolean {
  if (pick.kind === "kit") {
    return playsDrums(sound) && sound.drums.kit.name === pick.name;
  }
  if (playsDrums(sound)) {
    return false;
  }
  if (sound.preset !== null) {
    return sound.preset === pick.name;
  }
  const first = sound.oscillators[0];
  return pick.kind === "instrument" && first.kind === "sample" && first.instrument.name === pick.name;
}

// The recordings `pick`, which is playing, plays from.
function recordingsOf(pick: SoundPick, sound: SoundView): InstrumentView[] {
  if (pick.kind === "kit") {
    return [sound.drums.kit];
  }
  const recordings: InstrumentView[] = [];
  for (const oscillator of sound.oscillators) {
    if (oscillator.kind === "sample" && oscillator.instrument.name !== null) {
      recordings.push(oscillator.instrument);
    }
  }
  return recordings;
}

// How loading `pick`, which is playing, went: "failed" if any of it can't be
// read, "loading" while some of it is, else "ready".
export function stateOf(pick: SoundPick, sound: SoundView): "failed" | "loading" | "ready" {
  const recordings = recordingsOf(pick, sound);
  if (recordings.some((each) => each.state === "failed")) {
    return "failed";
  }
  if (recordings.some((each) => each.state === "loading")) {
    return "loading";
  }
  return "ready";
}

// Why `pick`, which is playing, can't be heard, or "".
export function problemWith(pick: SoundPick, sound: SoundView): string {
  for (const each of recordingsOf(pick, sound)) {
    if (each.state === "failed") {
      return each.problem ?? "Can't be read";
    }
  }
  return "";
}
