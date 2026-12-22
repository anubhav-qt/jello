// What a round of the golden set says (docs/evals.md): how each case did,
// and which got worse since another round.

// How many of a case's runs have to pass for the case to pass.
export function passes(result) {
  return result.passed * 2 > result.runs;
}

function middleOf(values) {
  const sorted = [...values].sort((one, other) => one - other);
  return sorted[Math.floor(sorted.length / 2)] ?? 0;
}

// The runs of one case as one line of the round. Each run is { name,
// failed: [words], seconds, usd, turns, calls }.
export function resultOf(name, runs) {
  const failed = new Set();
  let usd = 0;
  for (const run of runs) {
    usd += run.usd;
    for (const words of run.failed) {
      failed.add(words);
    }
  }
  return {
    name,
    runs: runs.length,
    passed: runs.filter((run) => run.failed.length === 0).length,
    seconds: middleOf(runs.map((run) => run.seconds)),
    turns: middleOf(runs.map((run) => run.turns)),
    calls: middleOf(runs.map((run) => run.calls)),
    usd,
    failed: [...failed],
  };
}

// The share of all runs that passed, in percent.
export function scoreOf(results) {
  let runs = 0;
  let passed = 0;
  for (const result of results) {
    runs += result.runs;
    passed += result.passed;
  }
  if (runs === 0) {
    return 0;
  }
  return Math.round((passed / runs) * 1000) / 10;
}

// What got worse from `before` to `now`: the cases that passed and now
// don't, and whether the score over the cases both rounds have fell.
export function regression(before, now) {
  const flipped = [];
  const shared = [];
  for (const old of before) {
    const result = now.find((each) => each.name === old.name);
    if (result === undefined) {
      continue;
    }
    shared.push([old, result]);
    if (passes(old) && !passes(result)) {
      flipped.push(old.name);
    }
  }
  const scoreBefore = scoreOf(shared.map(([old]) => old));
  const scoreNow = scoreOf(shared.map(([, result]) => result));
  return { flipped, scoreBefore, scoreNow, worse: flipped.length > 0 || scoreNow < scoreBefore };
}

// The round as text, one case a line, then the totals.
export function reportOf(results) {
  const lines = [];
  for (const result of results) {
    let mark = "pass";
    if (!passes(result)) {
      mark = "FAIL";
    }
    lines.push(`${mark} ${result.passed}/${result.runs} ${result.seconds.toFixed(1)}s ${result.turns} turns ${result.calls} calls $${result.usd.toFixed(3)}  ${result.name}`);
    for (const words of result.failed) {
      lines.push(`       ${words}`);
    }
  }
  const usd = results.reduce((sum, result) => sum + result.usd, 0);
  const seconds = middleOf(results.map((result) => result.seconds));
  lines.push(`${scoreOf(results)}% of runs passed, ${results.filter(passes).length} of ${results.length} cases, ${seconds.toFixed(1)}s in the middle, $${usd.toFixed(2)}`);
  return lines.join("\n");
}
