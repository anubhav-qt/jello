// Where a hover label goes, and when it shows (ui/Tips.svelte). Anything on
// the page with a data-tip says, in a word or three, what it is, does or
// shows once the pointer rests on it, and its data-keys are the keys that do
// the same. Node's tests run this file as it is, so it may only import types.

// How long the pointer rests before the first label, in milliseconds. After
// one has shown, the next shows at once for a moment, so a row of icons can
// be read by moving along it.
export const REST_MS = 220;
export const WARM_MS = 500;

// The room between a label and what it is for, and the window's edge.
const GAP = 8;
const EDGE = 8;

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Size {
  width: number;
  height: number;
}

// How long to wait before a label shows, when the last one went away
// `sinceLast` milliseconds ago.
export function waitBefore(sinceLast: number): number {
  if (sinceLast < WARM_MS) {
    return 0;
  }
  return REST_MS;
}

// Where a label of size `tip` goes for the thing at `box`: centered under
// it, or over it where the window has no room below, never past an edge.
export function placeTip(box: Box, tip: Size, page: Size): { left: number; top: number } {
  let left = box.left + box.width / 2 - tip.width / 2;
  const furthest = page.width - tip.width - EDGE;
  if (left > furthest) {
    left = furthest;
  }
  if (left < EDGE) {
    left = EDGE;
  }
  let top = box.top + box.height + GAP;
  if (top + tip.height > page.height - EDGE) {
    top = box.top - GAP - tip.height;
  }
  if (top < EDGE) {
    top = EDGE;
  }
  return { left, top };
}

// The keys in a data-keys, one cap each: "Left ⌘+Return" is two.
export function keyCaps(keys: string): string[] {
  const caps: string[] = [];
  for (const cap of keys.split("+")) {
    const name = cap.trim();
    if (name !== "") {
      caps.push(name);
    }
  }
  return caps;
}
