// Tests for the UI's own small rules: which keys the loop lights, and how a
// delay's length in beats is written. Node runs the TypeScript files as they
// are, so they may only import types.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

import { keysByNotes, keysOfPresses, keysPressedNow, layerPresses } from "../../ui/loop-keys.ts";
import { beatWords } from "../../ui/mix.ts";
import { flangerDb, phaserDb } from "../../ui/mix-drawing.ts";
import { canThink, mayChangeMemory, shortThinkingWord, thinkingWord, toolDetail, toolTitle } from "../../ui/agent.ts";
import { isPlaying, problemWith, stateOf } from "../../ui/sound-picks.ts";
import { rampPath } from "../../ui/compose.ts";
import { FLAVORS, groupByRole, octaveWords, partSounds, ROLE_GROUPS, splitMessage } from "../../ui/sketch.ts";

// A layout with a melody key, two keys for one chord and a drum key.
function layout() {
  return {
    notes: { KeyJ: 60, KeyK: 62 },
    chords: {
      KeyX: { notes: [64, 60, 67] },
      KeyA: { notes: [60, 64, 67] },
      KeyQ: { notes: [57, 60, 64] },
    },
    drums: { KeyF: "snare" },
  };
}

const PADS = ["kick", "snare", "rim"];

function note(pitch, start, end) {
  return { note: pitch, start, end };
}

function layer(notes, extra = {}) {
  return { bars: 1, notes, volume: 100, playing: true, recording: false, ...extra };
}

const LOOPING = { state: "looping", number: 1 };

test("each set of notes finds the first key by name that plays it", () => {
  const keys = keysByNotes(layout(), PADS);
  assert.equal(keys.get("60"), "KeyJ");
  assert.equal(keys.get("60,64,67"), "KeyA");
  assert.equal(keys.get("57,60,64"), "KeyQ");
  assert.equal(keys.get("131"), "KeyF");
  assert.equal(keys.get("130"), undefined);
});

test("a drum key whose pad the kit lacks plays nothing", () => {
  const keys = keysByNotes(layout(), ["kick"]);
  assert.equal(keys.get("131"), undefined);
  assert.equal(keys.size, 4);
});

test("notes that start and end together are one press", () => {
  const keys = keysByNotes(layout(), PADS);
  const notes = [note(67, 0, 1), note(60, 0, 1), note(64, 0, 1), note(62, 1, 1.5), note(64, 2, 2.5)];
  const [presses] = layerPresses([layer(notes)], keys);
  assert.deepEqual(presses.presses, [
    { key: "KeyA", start: 0, end: 1 },
    { key: "KeyK", start: 1, end: 1.5 },
  ]);
});

test("a chord's notes that end apart are not that chord, but light their own keys", () => {
  const keys = keysByNotes(layout(), PADS);
  const notes = [note(60, 0, 1), note(64, 0, 1), note(67, 0, 2)];
  const [presses] = layerPresses([layer(notes)], keys);
  assert.deepEqual(presses.presses, [{ key: "KeyJ", start: 0, end: 1 }]);
});

test("a press no key plays whole lights each of its notes' keys once", () => {
  const keys = keysByNotes(layout(), PADS);
  const notes = [note(60, 0, 1), note(62, 0, 1), note(70, 0, 1)];
  const [presses] = layerPresses([layer(notes)], keys);
  assert.deepEqual(presses.presses, [
    { key: "KeyJ", start: 0, end: 1 },
    { key: "KeyK", start: 0, end: 1 },
  ]);
});

test("the song's presses light the whole chord's key, else each note's", () => {
  const keys = keysByNotes(layout(), PADS);
  assert.deepEqual([...keysOfPresses([], keys)], []);
  assert.deepEqual([...keysOfPresses([[60, 64, 67]], keys)], ["KeyA"]);
  assert.deepEqual([...keysOfPresses([[57, 60, 64], [62]], keys)], ["KeyQ", "KeyK"]);
  assert.deepEqual([...keysOfPresses([[60, 62, 99]], keys)].sort(), ["KeyJ", "KeyK"]);
  // The same key from two presses lights once; notes no key plays light
  // nothing; drums light their pad's key.
  assert.deepEqual([...keysOfPresses([[60], [60]], keys)], ["KeyJ"]);
  assert.deepEqual([...keysOfPresses([[99], [100, 101]], keys)], []);
  assert.deepEqual([...keysOfPresses([[131]], keys)], ["KeyF"]);
});

test("a note still held is left out", () => {
  const keys = keysByNotes(layout(), PADS);
  const [presses] = layerPresses([layer([note(60, 0, null)])], keys);
  assert.deepEqual(presses.presses, []);
});

test("a key lights from its start up to, not at, its end", () => {
  const keys = keysByNotes(layout(), PADS);
  const layers = layerPresses([layer([note(60, 1, 2)])], keys);
  assert.deepEqual([...keysPressedNow(LOOPING, layers, 0.99)], []);
  assert.deepEqual([...keysPressedNow(LOOPING, layers, 1)], ["KeyJ"]);
  assert.deepEqual([...keysPressedNow(LOOPING, layers, 1.99)], ["KeyJ"]);
  assert.deepEqual([...keysPressedNow(LOOPING, layers, 2)], []);
});

test("a short layer goes round on its own inside a longer loop", () => {
  const keys = keysByNotes(layout(), PADS);
  const looper = { state: "looping", number: 2 };
  const layers = layerPresses([layer([note(60, 1, 2)], { bars: 1 })], keys);
  assert.deepEqual([...keysPressedNow(looper, layers, 5.5)], ["KeyJ"]);
  // A layer of 0 bars is as long as the loop.
  const whole = layerPresses([layer([note(60, 1, 2)], { bars: 0 })], keys);
  assert.deepEqual([...keysPressedNow(looper, whole, 5.5)], []);
  assert.deepEqual([...keysPressedNow(looper, whole, 1.5)], ["KeyJ"]);
});

test("paused layers, a layer being recorded and a stopped loop light nothing", () => {
  const keys = keysByNotes(layout(), PADS);
  const notes = [note(60, 0, 1)];
  const paused = layerPresses([layer(notes, { playing: false })], keys);
  assert.deepEqual([...keysPressedNow(LOOPING, paused, 0.5)], []);
  const recording = layerPresses([layer(notes, { recording: true })], keys);
  assert.deepEqual([...keysPressedNow(LOOPING, recording, 0.5)], []);
  const playing = layerPresses([layer(notes)], keys);
  for (const state of ["idle", "counting in", "recording", "paused"]) {
    assert.deepEqual([...keysPressedNow({ state, number: 1 }, playing, 0.5)], []);
  }
  assert.deepEqual([...keysPressedNow({ state: "layering", number: 1 }, playing, 0.5)], ["KeyJ"]);
});

test("every beat step, as Rust sends it back, reads as its fraction", () => {
  const steps = {
    "1/16": 1 / 16, "1/12": 1 / 12, "3/32": 3 / 32, "1/8": 1 / 8, "1/6": 1 / 6, "3/16": 3 / 16,
    "1/4": 1 / 4, "1/3": 1 / 3, "3/8": 3 / 8, "1/2": 1 / 2, "2/3": 2 / 3, "3/4": 3 / 4, "1": 1,
    "4/3": 4 / 3, "3/2": 3 / 2, "2": 2, "3": 3, "4": 4, "6": 6, "8": 8, "12": 12, "16": 16,
    "24": 24, "32": 32,
  };
  for (const [words, beats] of Object.entries(steps)) {
    // Rust keeps 4 decimals of an f32.
    const fromRust = Number(Math.fround(beats).toFixed(4));
    assert.equal(beatWords(beats), words);
    assert.equal(beatWords(fromRust), words);
  }
  assert.equal(beatWords(0.55), "11/20");
  assert.equal(beatWords(0.123456), "0.123");
});

test("each thinking level reads as words, and a new one as itself", () => {
  assert.equal(thinkingWord("off"), "Off");
  assert.equal(thinkingWord("medium"), "Medium");
  assert.equal(thinkingWord("xhigh"), "Extra high");
  assert.equal(thinkingWord("max"), "Max");
  assert.equal(thinkingWord("ultra"), "ultra");
  assert.equal(shortThinkingWord("minimal"), "Min");
  assert.equal(shortThinkingWord("medium"), "Med");
  assert.equal(shortThinkingWord("xhigh"), "XHigh");
  assert.equal(shortThinkingWord("high"), "High");
  assert.equal(shortThinkingWord("ultra"), "ultra");
});

test("only a model with a level besides off can think", () => {
  const model = (thinking) => ({ provider: "p", id: "m", name: "M", thinking });
  assert.equal(canThink(model(["off"])), false);
  assert.equal(canThink(model([])), false);
  assert.equal(canThink(model(["low", "medium", "high"])), true);
  assert.equal(canThink(model(["off", "low"])), true);
  assert.equal(canThink(model(["high"])), true);
});

function sketchSound(name, role) {
  return { name, role, instrument: false };
}

test("sketch sounds group by role in the column's order, empty groups left out", () => {
  const sounds = [
    sketchSound("Low Bass", "bass"),
    sketchSound("Glass Keys", "keys"),
    sketchSound("Big Drums", "drums"),
    sketchSound("Soft Pad", "pads"),
    sketchSound("Grand", "keys"),
  ];
  const groups = groupByRole(sounds);
  assert.deepEqual(
    groups.map((group) => group.label),
    ["Keys", "Organs and pads", "Bass", "Drums"],
  );
  assert.deepEqual(
    groups[0].sounds.map((sound) => sound.name),
    ["Glass Keys", "Grand"],
  );
  assert.deepEqual(groupByRole([]), []);
});

test("every role Rust sends has a group, and every flavor a word Rust takes", () => {
  assert.deepEqual(
    ROLE_GROUPS.map((group) => group.role),
    ["keys", "pads", "leads", "bass", "guitar", "drums"],
  );
  assert.deepEqual(
    FLAVORS.map((flavor) => flavor.word),
    ["room", "hall", "echo", "warm", "punch", "wide"],
  );
});

test("a part's sounds are its tracks' names, in track order, each once", () => {
  const tracks = [
    { name: "Soft Pad", layers: 2 },
    { name: "Grand", layers: 1 },
    { name: "Big Drums", layers: 1 },
  ];
  const part = { layers: [[3, 1], [1, 2], [1, 1], [9, 1]] };
  assert.deepEqual(partSounds(part, tracks), ["Soft Pad", "Big Drums"]);
  assert.deepEqual(partSounds({ layers: [] }, tracks), []);
});

test("Split into parts sends its label, then the story, trimmed", () => {
  assert.equal(splitMessage("  A slow song.\n"), "Split into parts: A slow song.");
});

test("the octave reads with its sign, and none for no shift", () => {
  assert.equal(octaveWords(0), "0");
  assert.equal(octaveWords(2), "+2");
  assert.equal(octaveWords(-1), "-1");
});

// Whether two levels in dB are as good as the same.
function near(one, other) {
  return Math.abs(one - other) < 0.01;
}

test("a phaser's curve has a notch for each two stages, around its middle", () => {
  // Four stages turn the copy half a turn round at these two places.
  const notches = [1000 * Math.tan(Math.PI / 8), 1000 * Math.tan((3 * Math.PI) / 8)];
  for (const hz of notches) {
    assert.ok(phaserDb(hz, 4, 1000, 0, 0.5) < -60);
  }
  // Between them, and far below, the copy lines up again.
  assert.ok(near(phaserDb(1000, 4, 1000, 0, 0.5), 0));
  assert.ok(near(phaserDb(1, 4, 1000, 0, 0.5), 0));
  // None of the copy is the sound alone.
  assert.ok(near(phaserDb(notches[0], 4, 1000, 0.9, 0), 0));
});

test("feedback makes a phaser's peaks stand up", () => {
  assert.ok(phaserDb(1000, 4, 1000, 0.8, 0.5) > phaserDb(1000, 4, 1000, 0, 0.5) + 3);
});

test("a flanger's notches are even steps apart, as its copy is late", () => {
  // A copy 1 ms late lines up at every 1000 Hz and cancels between.
  assert.ok(flangerDb(500, 1, 0, 0, 0.5) < -60);
  assert.ok(flangerDb(1500, 1, 0, 0, 0.5) < -60);
  assert.ok(near(flangerDb(1000, 1, 0, 0, 0.5), 0));
  // Through zero, a sound as late as its copy is the sound itself.
  assert.ok(near(flangerDb(500, 1, 1, 0, 0.5), 0));
});

// A sound as Rust sends it, with only what the Instruments page reads.
function soundPlaying(changes) {
  const silent = { kind: "saw", instrument: { name: null, state: "none", problem: null } };
  return {
    picked_track: 1,
    tracks: [{ drums: false }],
    preset: null,
    oscillators: [silent, silent, silent],
    drums: { kit: { name: null, state: "none", problem: null } },
    ...changes,
  };
}

function sampleOf(name, state, problem = null) {
  return { kind: "sample", instrument: { name, state, problem } };
}

test("the tile lit is the one the picked track plays", () => {
  const preset = { name: "Harp", kind: "preset" };
  const kit = { name: "Harp", kind: "kit" };
  const own = { name: "My Cello", kind: "instrument" };
  assert.ok(isPlaying(preset, soundPlaying({ preset: "Harp" })));
  assert.ok(!isPlaying(kit, soundPlaying({ preset: "Harp" })));
  // A kit lights only while a drums track is picked.
  assert.ok(!isPlaying(kit, soundPlaying({ drums: { kit: { name: "Harp", state: "ready" } } })));
  assert.ok(!isPlaying(preset, soundPlaying({})));

  const drums = { tracks: [{ drums: true }], preset: "Harp", drums: { kit: { name: "Harp", state: "ready" } } };
  assert.ok(isPlaying(kit, soundPlaying(drums)));
  assert.ok(!isPlaying(preset, soundPlaying(drums)));

  // An instrument with no saved sound, as when its song is opened again.
  const cello = sampleOf("My Cello", "ready");
  assert.ok(isPlaying(own, soundPlaying({ oscillators: [cello] })));
  assert.ok(isPlaying(own, soundPlaying({ oscillators: [cello], preset: "My Cello" })));
  assert.ok(!isPlaying(own, soundPlaying({ oscillators: [cello], preset: "Bowed Dream" })));
  assert.ok(!isPlaying(preset, soundPlaying({ oscillators: [sampleOf("Harp", "ready")] })));
});

test("a lit tile says when its recordings load or can't be read", () => {
  const pick = { name: "Layers", kind: "preset" };
  const loading = soundPlaying({ oscillators: [sampleOf("Harp", "ready"), sampleOf("Sitar", "loading")] });
  assert.equal(stateOf(pick, loading), "loading");
  assert.equal(problemWith(pick, loading), "");
  const failed = soundPlaying({ oscillators: [sampleOf("Harp", "loading"), sampleOf("Sitar", "failed", "no recordings")] });
  assert.equal(stateOf(pick, failed), "failed");
  assert.equal(problemWith(pick, failed), "no recordings");
  assert.equal(stateOf(pick, soundPlaying({})), "ready");

  const kit = { name: "Rock Kit", kind: "kit" };
  assert.equal(stateOf(kit, soundPlaying({ drums: { kit: { name: "Rock Kit", state: "loading" } } })), "loading");
});

// Every tool the agent has (src-tauri/src/*.rs), by name.
function toolNames() {
  const names = new Set();
  for (const file of readdirSync("src-tauri/src")) {
    if (!file.endsWith(".rs")) {
      continue;
    }
    const code = readFileSync(`src-tauri/src/${file}`, "utf8");
    for (const found of code.matchAll(/"name": "(jello_[a-z]+)"/g)) {
      names.add(found[1]);
    }
  }
  return names;
}

test("every tool's step has a title of its own", () => {
  const names = toolNames();
  assert.ok(names.size >= 23, `only ${names.size} tools were found`);
  for (const name of names) {
    const title = toolTitle({ tool: name, args: {}, done: true, changes: [] });
    assert.notEqual(title, name.replace("jello_", ""), `${name} has no title`);
  }
});

test("a step says what it is doing, how many and to what", () => {
  const step = (tool, args, done = true) => ({ tool, args, done, changes: [] });
  assert.equal(toolTitle(step("jello_batch", {}, false)), "Making changes");
  assert.equal(toolTitle(step("jello_batch", {})), "Made changes");
  assert.equal(toolDetail(step("jello_batch", { steps: [{}, {}] })), "2 steps");
  assert.equal(toolDetail(step("jello_batch", { steps: [{}] })), "1 step");
  assert.equal(toolDetail(step("jello_play", { presses: [{}, {}] })), "2 presses");
  assert.equal(toolDetail(step("jello_notes", { notes: [["C4", 0, 1]] })), "1 note");
  assert.equal(toolDetail(step("jello_notes", { action: "change" })), "change");
  assert.equal(toolDetail(step("jello_listen", { what: "section" })), "section");
  assert.equal(toolDetail(step("jello_sounds", { action: "use", name: "Upright Bass" })), "Upright Bass");
  assert.equal(toolDetail(step("jello_sounds", { action: "list" })), "list");
});

test("a batch may hold a memory step, so the notes are read again", () => {
  assert.equal(mayChangeMemory("jello_memory"), true);
  assert.equal(mayChangeMemory("jello_batch"), true);
  assert.equal(mayChangeMemory("jello_sound"), false);
});

test("a section's move draws its line through its points", () => {
  const move = (from, to, points = []) => ({ track: 1, value: "pan", from, to, points });
  assert.equal(rampPath(move(0, 100), 16), "M1 11 L27 1");
  assert.equal(rampPath(move(100, 0), 16), "M1 1 L27 11");
  assert.equal(rampPath(move(50, 50), 16), "M1 6 L27 6");
  // Up by the middle, then a jump back down on beat 12.
  const curve = move(0, 0, [[8, 100], [12, 100], [12, 0]]);
  assert.equal(rampPath(curve, 16), "M1 11 L14 1 L20.5 1 L20.5 11 L27 11");
});
