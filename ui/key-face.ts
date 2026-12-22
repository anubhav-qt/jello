// What a key that does something, rather than play a note, shows: a drawing,
// and the word or two its hover label says (ui/tip.ts). Node's tests run this
// file as it is, so it may only import types.

import type { IconName } from "./icons";
import type { KeyKind, KeyLayout } from "./keyboard";

export interface KeyFace {
  icon: IconName;
  tip: string;
}

// The keys that show the same thing whatever is going on.
const FACES: Partial<Record<KeyKind, KeyFace>> = {
  vibrato: { icon: "vibrato", tip: "Vibrato" },
  glide: { icon: "glide", tip: "Glide" },
  pedal: { icon: "pedal", tip: "Pedal" },
  damp: { icon: "mute", tip: "Mute strings" },
  breath: { icon: "breath", tip: "Blow" },
  "drum mode": { icon: "drum", tip: "Drums" },
  "next drums": { icon: "next", tip: "Next kit" },
};

const BEAT_FACES: Record<string, KeyFace> = {
  slower: { icon: "slower", tip: "Slower" },
  faster: { icon: "faster", tip: "Faster" },
};

// What the open tab's action keys do (ui/Stage.svelte).
const ACTION_FACES: Record<string, KeyFace> = {
  add: { icon: "plus", tip: "Add chord" },
  undo: { icon: "undo", tip: "Undo chord" },
};

// The face of key `code`, a `kind` key, or null for one that shows a note, a
// chord, a drum or nothing. `action` is what an action key does, and
// `canClear` is whether Esc has a loop to clear.
export function faceOf(
  kind: KeyKind,
  code: string,
  layout: KeyLayout,
  action: string | undefined,
  canClear: boolean,
): KeyFace | null {
  if (kind === "action" && action !== undefined) {
    return ACTION_FACES[action] ?? null;
  }
  if (kind === "strum") {
    if (layout.strum_keys[code] === "up") {
      return { icon: "strumUp", tip: "Strum up" };
    }
    return { icon: "strumDown", tip: "Strum down" };
  }
  if (kind === "beat") {
    const beatKey = layout.beat_keys[code];
    if (beatKey === "clear") {
      if (canClear) {
        return { icon: "trash", tip: "Clear loop" };
      }
      return null;
    }
    return BEAT_FACES[beatKey] ?? null;
  }
  return FACES[kind] ?? null;
}
