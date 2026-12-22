// The golden set's own parts (docs/evals.md): what counts as passed, what
// counts as worse, the cap, and the rail's agent answering a case. No model
// is paid for: the agent runs on pi's fake one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ModelRuntime } from "@earendil-works/pi-coding-agent";
import { fauxAssistantMessage, fauxProvider, fauxText, fauxToolCall } from "@earendil-works/pi-ai";
import { CASES } from "../../evals/cases.mjs";
import { passes, regression, reportOf, resultOf, scoreOf } from "../../evals/report.mjs";
import { answerOf } from "../../evals/routes.mjs";
import { runAll } from "../../evals/run.mjs";
import { changedPaths, chordsIn, classesOf, midiOf } from "../../evals/song.mjs";
import { Host } from "../../src-tauri/agent-host/host.mjs";

function run(name, failed = [], usd = 0) {
  return { name, failed, seconds: 1, turns: 2, calls: 3, usd };
}

function result(name, passed, runs = 3) {
  return { name, passed, runs, seconds: 1, turns: 2, calls: 3, usd: 0, failed: [] };
}

test("every case has a name of its own and something to ask, do and grade", () => {
  const names = new Set();
  for (const asked of CASES) {
    names.add(asked.name);
    assert.ok(asked.ask.length > 0, asked.name);
    assert.ok(Array.isArray(asked.before), asked.name);
    assert.ok(asked.good.length > 0 || asked.answer !== undefined, asked.name);
    assert.equal(typeof asked.grade, "function", asked.name);
  }
  assert.equal(names.size, CASES.length);
});

test("a case passes when most of its runs do, and keeps every reason once", () => {
  assert.equal(passes(result("a", 2)), true);
  assert.equal(passes(result("a", 1)), false);
  assert.equal(passes(result("a", 1, 2)), false);

  const runs = [
    { ...run("a", ["too loud"], 0.1), seconds: 9 },
    { ...run("a", ["too loud", "too long"], 0.2), seconds: 2 },
    { ...run("a", [], 0.3), seconds: 4 },
  ];
  const made = resultOf("a", runs);
  assert.deepEqual(made.failed, ["too loud", "too long"]);
  assert.equal(made.passed, 1);
  assert.equal(made.seconds, 4);
  assert.ok(Math.abs(made.usd - 0.6) < 1e-9);
  assert.match(reportOf([made]), /^FAIL 1\/3 4\.0s 2 turns 3 calls \$0\.600 {2}a\n {7}too loud\n {7}too long\n33\.3% of runs passed, 0 of 1 cases/);
});

test("a round is worse when a case flips or the score falls, over the cases both have", () => {
  const before = [result("a", 3), result("b", 0), result("only before", 3)];
  assert.equal(scoreOf(before), 66.7);
  assert.equal(scoreOf([]), 0);

  const same = regression(before, [result("a", 3), result("b", 0), result("only now", 0)]);
  assert.deepEqual(same, { flipped: [], scoreBefore: 50, scoreNow: 50, worse: false });
  // A flip counts even when the score rose.
  const flipped = regression(before, [result("a", 1), result("b", 3)]);
  assert.deepEqual(flipped.flipped, ["a"]);
  assert.ok(flipped.scoreNow > flipped.scoreBefore);
  assert.equal(flipped.worse, true);
  // So does a lower score with no flip.
  const lower = regression(before, [result("a", 2), result("b", 0)]);
  assert.deepEqual([lower.flipped, lower.worse], [[], true]);
});

test("no new run starts once the cap is spent", async () => {
  const cases = [{ name: "a" }, { name: "b" }, { name: "c" }];
  let started = 0;
  const one = async (asked) => {
    started += 1;
    return run(asked.name, [], 1);
  };
  const capped = await runAll(cases, 3, 1, 4, one);
  assert.equal(started, 4);
  assert.equal(capped.notRun, 5);
  assert.deepEqual(capped.results.map((each) => each.runs), [2, 1, 1]);

  const all = await runAll(cases, 3, 2, Infinity, one);
  assert.equal(all.notRun, 0);
  assert.deepEqual(all.results.map((each) => each.runs), [3, 3, 3]);
});

test("what a grader reads from a song", () => {
  assert.equal(midiOf("C4"), 60);
  assert.equal(midiOf("F#3"), 54);
  assert.equal(classesOf([57, 60, 64, 69]), "0 4 9");
  const chords = chordsIn([{ midi: 64, start: 0.1 }, { midi: 60, start: 0.2 }, { midi: 67, start: 1 }]);
  assert.deepEqual(chords.map((chord) => chord.midis), [[60, 64], [67]]);

  const before = { tempo: 120, track: [{ volume: 80, notes: [1, 2] }] };
  assert.deepEqual(changedPaths(before, structuredClone(before)), []);
  const after = { tempo: 120.0004, track: [{ volume: 81, notes: [1] }], key: "A minor" };
  assert.deepEqual(changedPaths(before, after), ["track.0.volume", "track.0.notes.1", "key"]);
});

// A host on pi's fake model, as the rail has one, answering with `responses`.
async function fakeRail(responses) {
  const agentDir = mkdtempSync(join(tmpdir(), "jello-evals-host-"));
  const runtime = await ModelRuntime.create({ authPath: join(agentDir, "auth.json"), modelsPath: null, refreshOnCreate: false });
  const faux = fauxProvider({ tokensPerSecond: 1000 });
  runtime.registerNativeProvider(faux.provider);
  await runtime.refresh({ allowNetwork: false });
  faux.setResponses(responses);
  const called = [];
  const tools = [
    {
      name: "jello_look",
      label: "jello_look",
      description: "Reads Jello.",
      parameters: { type: "object", properties: {} },
      execute: async () => {
        called.push("jello_look");
        return { content: [{ type: "text", text: "{}" }], details: {} };
      },
    },
  ];
  const host = new Host({ tell: () => {}, agentDir, chatsDir: join(agentDir, "Chats"), runtime, tools, guide: "" });
  const model = faux.getModel();
  const options = { model: `${model.provider}/${model.id}` };
  return { host, options, called, agentDir };
}

test("the rail's agent answers a case with its last words, its turns and its cost", async () => {
  const rail = await fakeRail([
    fauxAssistantMessage([fauxText("Let me look."), fauxToolCall("jello_look", {})], { stopReason: "toolUse" }),
    fauxAssistantMessage([fauxText("The drums are loudest.")]),
  ]);
  try {
    const answer = await answerOf(rail.host, { ask: "Which track is loudest?" }, rail.options, new AbortController().signal);
    assert.deepEqual(rail.called, ["jello_look"]);
    assert.equal(answer.said, "The drums are loudest.");
    assert.equal(answer.turns, 2);
    assert.equal(typeof answer.usd, "number");
  } finally {
    rmSync(rail.agentDir, { recursive: true, force: true });
  }
});

test("a rail whose model fails says why instead of passing", async () => {
  const rail = await fakeRail([fauxAssistantMessage([], { stopReason: "error", errorMessage: "out of credit" })]);
  try {
    const asked = answerOf(rail.host, { ask: "Louder" }, rail.options, new AbortController().signal);
    await assert.rejects(asked, /out of credit/);
  } finally {
    rmSync(rail.agentDir, { recursive: true, force: true });
  }
});
