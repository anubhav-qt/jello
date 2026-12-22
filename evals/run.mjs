// Runs the golden set (docs/evals.md):
//   node evals/run.mjs --route good
//   node evals/run.mjs --route rail --agent-dir <folder> --cap 5 --save rail.json
//   node evals/run.mjs --route claude --cap 5 --against rail.json
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { CASES, callsIn } from "./cases.mjs";
import { openJello } from "./jello.mjs";
import { regression, reportOf, resultOf } from "./report.mjs";
import { doSteps, ROUTES } from "./routes.mjs";
import { tracksOf } from "./song.mjs";

const RUST = join(dirname(fileURLToPath(import.meta.url)), "../src-tauri");
// How long one answer may take before it counts as failed.
const LONGEST_MS = 10 * 60 * 1000;

// Builds the silent Jello and gives its path. It has a target folder of its
// own, since its engine is built without speakers.
function builtJello() {
  const target = join(RUST, "target/silent");
  const wanted = ["build", "--example", "headless", "--features", "silent", "--target-dir", target];
  const { status } = spawnSync("cargo", ["--quiet", ...wanted], { cwd: RUST, stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, RUSTFLAGS: "-Awarnings" } });
  if (status !== 0) {
    throw new Error("the silent Jello doesn't build");
  }
  return join(target, "debug/examples/headless");
}

// One run of case `asked` over `route`: what failed, how long the answer
// took and what it cost.
export async function runCase(asked, route, path, options) {
  const jello = await openJello(path);
  const failed = [];
  let answer = { said: "", usd: 0, turns: 0 };
  let seconds = 0;
  let calls = 0;
  try {
    await doSteps(jello, asked.before);
    if (asked.plays !== undefined) {
      await jello.play(asked.plays);
    }
    await jello.playerSays(asked.playerSays ?? true);
    const was = await jello.state();
    const began = performance.now();
    answer = await route.answer({ jello, asked, options, signal: AbortSignal.timeout(LONGEST_MS) });
    seconds = (performance.now() - began) / 1000;
    const state = await jello.state();
    // Only what the agent did counts, not what made the song.
    state.calls = state.calls.slice(was.calls.length);
    state.shown = state.shown.slice(was.shown.length);
    calls = callsIn(state).length;
    const check = (words, passed) => {
      if (!passed) {
        failed.push(words);
      }
    };
    const run = { check, state, was, song: tracksOf(state), wasSong: tracksOf(was), said: answer.said, measure: jello.measure };
    await asked.grade(run);
  } catch (error) {
    failed.push(String(error.message ?? error));
  } finally {
    await jello.close();
  }
  return { name: asked.name, failed, seconds, calls, usd: answer.usd ?? 0, turns: answer.turns };
}

// Runs every case `times` times, `atOnce` at a time. Once the runs have cost
// `cap` dollars no new one starts.
export async function runAll(cases, times, atOnce, cap, one) {
  const waiting = [];
  for (let time = 0; time < times; time += 1) {
    waiting.push(...cases);
  }
  const done = new Map(cases.map((asked) => [asked.name, []]));
  let spent = 0;
  async function worker() {
    while (waiting.length > 0 && spent < cap) {
      const asked = waiting.shift();
      const run = await one(asked);
      spent += run.usd;
      done.get(asked.name).push(run);
    }
  }
  await Promise.all(Array.from({ length: atOnce }, worker));
  const results = [];
  for (const [name, runs] of done) {
    if (runs.length > 0) {
      results.push(resultOf(name, runs));
    }
  }
  return { results, notRun: waiting.length };
}

async function main() {
  const { values } = parseArgs({
    options: {
      route: { type: "string", default: "good" },
      times: { type: "string" },
      only: { type: "string" },
      cap: { type: "string" },
      model: { type: "string" },
      thinking: { type: "string" },
      "agent-dir": { type: "string" },
      jello: { type: "string" },
      save: { type: "string" },
      against: { type: "string" },
    },
  });
  const route = ROUTES[values.route];
  if (route === undefined) {
    throw new Error(`--route is one of ${Object.keys(ROUTES).join(", ")}`);
  }
  if (route.paid && !(Number(values.cap) > 0)) {
    throw new Error("a paid route needs --cap, the most dollars to spend");
  }
  const cases = CASES.filter((asked) => values.only === undefined || asked.name.includes(values.only));
  if (cases.length === 0) {
    throw new Error(`no case is called ${values.only}`);
  }
  let times = 1;
  let atOnce = 6;
  if (route.paid) {
    // A model answers differently each time.
    times = 3;
    atOnce = 3;
  }
  const options = { agentDir: values["agent-dir"], model: values.model, thinking: values.thinking };
  const path = values.jello ?? builtJello();
  const { results, notRun } = await runAll(cases, Number(values.times ?? times), atOnce, Number(values.cap ?? Infinity), (asked) =>
    runCase(asked, route, path, options),
  );
  console.log(reportOf(results));
  if (notRun > 0) {
    console.log(`${notRun} runs were left out: the cap of $${values.cap} was reached`);
  }
  if (values.save !== undefined) {
    writeFileSync(values.save, `${JSON.stringify(results, null, 2)}\n`);
  }
  if (values.against !== undefined) {
    const { flipped, scoreBefore, scoreNow, worse } = regression(JSON.parse(readFileSync(values.against, "utf8")), results);
    console.log(`${scoreBefore}% before, ${scoreNow}% now. Passed before, fail now: ${flipped.join(", ") || "none"}`);
    if (worse) {
      process.exitCode = 1;
    }
  }
  // The case's own answers must all pass, and doing nothing never may.
  if (values.route === "good" && results.some((result) => result.passed < result.runs)) {
    process.exitCode = 1;
  }
  if (values.route === "nothing" && results.some((result) => result.passed > 0)) {
    process.exitCode = 1;
  }
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main();
}
