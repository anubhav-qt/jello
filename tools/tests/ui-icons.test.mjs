// Tests for the page's icons and hover labels: where a label goes, which
// icon a name gets, and that every icon button says what it does. Node runs
// the TypeScript files as they are, so they may only import types.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

import { moveName, nextChordsOf, rootOf, shortWhy } from "../../ui/compose.ts";
import { ICONS, instrumentIcon } from "../../ui/icons.ts";
import { faceOf } from "../../ui/key-face.ts";
import { keyLabel } from "../../ui/keyboard.ts";
import { HOME_NOTES, pitchesOf, SCALES } from "../../ui/keys.ts";
import { MODE_ICONS, MODES } from "../../ui/practice.ts";
import { FLAVORS, ROLE_GROUPS } from "../../ui/sketch.ts";
import { canSaveLoop, looperFace } from "../../ui/sound.ts";
import { keyCaps, placeTip, REST_MS, waitBefore, WARM_MS } from "../../ui/tip.ts";

const UI = new URL("../../ui/", import.meta.url);
const PAGE = { width: 1512, height: 945 };
const TIP = { width: 100, height: 30 };

// The most letters a hover label may have: a word or three, never a sentence.
const LONGEST_TIP = 32;

function box(left, top) {
  return { left, top, width: 40, height: 40 };
}

// Every Svelte file, by name.
function pages() {
  const files = readdirSync(UI).filter((name) => name.endsWith(".svelte"));
  return files.map((name) => ({ name, text: readFileSync(new URL(name, UI), "utf8") }));
}

// Where the tag opened at `start` ends, past any > inside {} or quotes.
function tagEnd(text, start) {
  let depth = 0;
  let quote = "";
  for (let place = start; place < text.length; place += 1) {
    const letter = text[place];
    if (quote !== "") {
      if (letter === quote) {
        quote = "";
      }
    } else if (letter === '"' || letter === "`") {
      quote = letter;
    } else if (letter === "{") {
      depth += 1;
    } else if (letter === "}") {
      depth -= 1;
    } else if (letter === ">" && depth === 0) {
      return place;
    }
  }
  return text.length;
}

function buttonsOf(text) {
  const tags = [];
  let start = text.indexOf("<button");
  while (start !== -1) {
    const end = tagEnd(text, start);
    tags.push(text.slice(start, end));
    start = text.indexOf("<button", end);
  }
  return tags;
}

test("a label sits centered under its icon", () => {
  assert.deepEqual(placeTip(box(500, 300), TIP, PAGE), { left: 470, top: 348 });
});

test("a label goes over its icon at the window's foot", () => {
  assert.deepEqual(placeTip(box(500, 900), TIP, PAGE), { left: 470, top: 862 });
});

test("a label never passes the window's edge", () => {
  assert.equal(placeTip(box(0, 300), TIP, PAGE).left, 8);
  assert.equal(placeTip(box(1490, 300), TIP, PAGE).left, 1512 - 100 - 8);
  const wide = { width: 2000, height: 30 };
  assert.equal(placeTip(box(500, 300), wide, PAGE).left, 8);
});

test("the first label waits, and the next one shows at once", () => {
  assert.equal(waitBefore(Infinity), REST_MS);
  assert.equal(waitBefore(WARM_MS), REST_MS);
  assert.equal(waitBefore(WARM_MS - 1), 0);
});

test("a label's keys are one cap each", () => {
  assert.deepEqual(keyCaps("Left ⌘+Return"), ["Left ⌘", "Return"]);
  assert.deepEqual(keyCaps("Esc"), ["Esc"]);
  assert.deepEqual(keyCaps(""), []);
});

test("a name gets its instrument's icon, word by word", () => {
  assert.equal(instrumentIcon("Grand Piano", false), "piano");
  assert.equal(instrumentIcon("Bass Guitar", false), "bass");
  assert.equal(instrumentIcon("Arctic Monkeys Guitar", false), "guitar");
  assert.equal(instrumentIcon("Warm Strings", false), "strings");
  assert.equal(instrumentIcon("YOASOBI Choir", false), "voices");
  assert.equal(instrumentIcon("Init", false), "sound");
  assert.equal(instrumentIcon("", false), "sound");
  assert.equal(instrumentIcon("Grand Piano", true), "drum");
});

// An icon that only repeats the name beside it is decoration
// (docs/design.md#icons-not-words-2026-12-22). An action's icon, like the
// arrow on an instrument to download, is written out, so it isn't matched.
test("no icon stands beside the name it stands for", () => {
  const repeated = /<Icon name=\{[^>]*\/>\s*(<span[^>]*>\s*)?\{[\w.]*name\}/gi;
  for (const page of pages()) {
    assert.deepEqual(page.text.match(repeated) ?? [], [], page.name);
  }
});

test("every list that names an icon names one that is drawn", () => {
  const named = [
    ...ROLE_GROUPS.map((each) => each.icon),
    ...FLAVORS.map((each) => each.icon),
    ...MODES.map((mode) => MODE_ICONS[mode]),
  ];
  for (const icon of named) {
    assert.ok(icon in ICONS, `${icon} is not drawn`);
  }
});

test("a key that does something shows it, and a note key shows nothing", () => {
  const layout = { strum_keys: { KeyJ: "down", KeyK: "up" }, beat_keys: { Escape: "clear", Minus: "slower" } };
  assert.equal(faceOf("strum", "KeyJ", layout, undefined, false).icon, "strumDown");
  assert.equal(faceOf("strum", "KeyK", layout, undefined, false).icon, "strumUp");
  assert.equal(faceOf("beat", "Minus", layout, undefined, false).tip, "Slower");
  assert.equal(faceOf("beat", "Escape", layout, undefined, true).icon, "trash");
  assert.equal(faceOf("beat", "Escape", layout, undefined, false), null);
  assert.equal(faceOf("action", "Enter", layout, "add", false).icon, "plus");
  assert.equal(faceOf("action", "Enter", layout, undefined, false), null);
  assert.equal(faceOf("note", "KeyA", layout, undefined, false), null);
});

test("right Shift shows what the looper is doing", () => {
  const looper = (state) => ({ looper: { state, number: 3, layers: [{}, {}], bars: 2, beats: 0 } });
  assert.deepEqual(looperFace(looper("idle"), 0), { icon: "record", number: null, tip: "Record loop" });
  assert.deepEqual(looperFace(looper("recording"), 5), { icon: "record", number: 2, tip: "Close loop" });
  assert.deepEqual(looperFace(looper("looping"), 0), { icon: "loop", number: 3, tip: "Record layer" });
  assert.deepEqual(looperFace(looper("layering"), 0), { icon: "record", number: 2, tip: "Finish layer" });
  assert.deepEqual(looperFace(looper("paused"), 0), { icon: "pause", number: null, tip: "Record layer" });
});

test("a loop is saved only once a finished layer plays", () => {
  const layer = (playing, recording) => ({ playing, recording });
  assert.equal(canSaveLoop({ layers: [] }), false);
  assert.equal(canSaveLoop({ layers: [layer(true, true)] }), false);
  assert.equal(canSaveLoop({ layers: [layer(false, false)] }), false);
  assert.equal(canSaveLoop({ layers: [layer(false, false), layer(true, false)] }), true);
});

test("a keycap says what is printed on the key", () => {
  assert.equal(keyLabel("KeyQ"), "Q");
  assert.equal(keyLabel("Digit4"), "4");
  assert.equal(keyLabel("BracketLeft"), "[");
  assert.equal(keyLabel("ControlLeft"), "Ctrl");
});

test("the scales drawn are the ones Rust plays", () => {
  const rust = readFileSync(new URL("../../src-tauri/src/scales.rs", import.meta.url), "utf8");
  const words = [...rust.matchAll(/ScaleKind::(\w+) => "([^"]+)"/g)];
  const cores = [...rust.matchAll(/ScaleKind::(\w+) => ScaleShape \{\s*core: &\[([^\]]+)\]/g)];
  const notesByName = new Map(cores.map((found) => [found[1], found[2].split(",").map(Number)]));
  assert.equal(words.length, SCALES.length);
  for (const [, name, word] of words) {
    const drawn = SCALES.find((each) => each.kind === word);
    assert.deepEqual(drawn?.notes, notesByName.get(name), word);
  }
});

test("a scale's pitches start at its home note", () => {
  assert.deepEqual(pitchesOf(9, "minor pentatonic"), [9, 0, 2, 4, 7]);
  assert.deepEqual(pitchesOf(0, "no such scale"), []);
  assert.equal(HOME_NOTES.length, 12);
});

test("a chord's root is read from its name", () => {
  assert.equal(rootOf("C"), 0);
  assert.equal(rootOf("Bbm"), 10);
  assert.equal(rootOf("F#dim"), 6);
  assert.equal(rootOf("Cb"), 11);
});

test("the next chords come strongest first, two keys of one chord together", () => {
  const guide = {
    KeyC: { name: "E", next: { rank: 2, why: "" } },
    KeyD: { name: "E", next: { rank: 2, why: "" } },
    KeyS: { name: "F#", next: { rank: 1, why: "" } },
    KeyA: { name: "B", next: null },
  };
  const next = nextChordsOf(guide);
  assert.deepEqual(next.map((chord) => chord.name), ["F#", "E"]);
  assert.deepEqual(next[1].keys, ["KeyC", "KeyD"]);
});

test("why a chord fits is its first sentence", () => {
  assert.equal(shortWhy("Pulls home. Strong in pop."), "Pulls home");
  assert.equal(shortWhy("Pulls home."), "Pulls home");
  assert.equal(shortWhy(""), "");
});

test("a moved value has a name", () => {
  assert.equal(moveName("filter cutoff_hz"), "Cutoff");
  assert.equal(moveName("oscillator 2 level"), "Oscillator 2 level");
  assert.equal(moveName("lfo 1 rate_hz"), "Lfo 1 rate");
});

test("every icon button has a hover label and a name", () => {
  for (const page of pages()) {
    for (const tag of buttonsOf(page.text)) {
      if (!/class="[^"]*icon-button/.test(tag)) {
        continue;
      }
      assert.match(tag, /data-tip=/, `${page.name}: ${tag}`);
      assert.match(tag, /aria-label=/, `${page.name}: ${tag}`);
    }
  }
});

test("hover labels are a few words, and nothing uses the browser's own", () => {
  for (const page of pages()) {
    for (const [, tip] of page.text.matchAll(/data-tip="([^"]*)"/g)) {
      assert.ok(tip.length <= LONGEST_TIP, `${page.name}: "${tip}" is too long`);
      assert.ok(!tip.endsWith("."), `${page.name}: "${tip}" is a sentence`);
    }
    assert.doesNotMatch(page.text, /\s title=/, `${page.name} has a title=`);
    assert.doesNotMatch(page.text, /\n\s*title=\{?["`{]/, `${page.name} has a title=`);
  }
});
