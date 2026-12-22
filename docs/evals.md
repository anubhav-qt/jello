# The agent's golden set

44 things a player asks for, each with a song to start from and a grader that
says pass or fail. It answers two questions: can the tools do it at all, and
does an agent do it well with them. Every bug found by hand becomes a case
before it is fixed.

## Run it

Free, and part of `npm run check` as `npm run test:evals`:

```bash
npm run evals -- --route good
```

```bash
npm run evals -- --route nothing
```

With a model, which costs money and so needs a cap in dollars:

```bash
npm run evals -- --route claude --cap 5 --save claude.json
```

```bash
npm run evals -- --route rail --agent-dir <folder with its sign-in> --cap 5 --save rail.json --against claude.json
```

| Route | Who answers | Must |
|---|---|---|
| `good` | the case's own right answer, as tool calls | pass every case |
| `nothing` | nobody | pass none, or a grader is too kind |
| `rail` | Jello's own agent: the same host, prompt and tools as the rail | |
| `claude` | Claude Code with Jello's tool server and nothing else | |

- `--only "tempo"` runs the cases with that in their name. `--times 1` runs
  each once; a paid route runs each 3 times, since a model answers
  differently each time.
- `--model anthropic/claude-opus-5-6` and `--thinking medium` set both for one
  run, so the two routes can be compared on the same model.
- `--against before.json` compares with a saved round, over the cases both
  have: which passed before and fail now, and whether the score fell. Either
  ends the run with an error. To compare with `main`, save a round there first.
- Once the runs have cost `--cap`, no new one starts. The ones going on
  still finish, so it can go over by up to three answers.

A round prints, per case, how many runs passed, the middle time, turns, tool
calls and cost, and why it failed.

## How it works

- **The Jello it runs on** has no window and makes no sound
  (`src-tauri/src/headless.rs`, the feature `silent`: the engine knows only
  miniaudio's null device). Each run gets a new one on a home folder of its
  own, with four small made-up instruments and a kit, so nothing touches the
  player's songs. The tool server is the app's own.
- **A case** (`evals/cases.mjs`) has a name, the tool calls that make its song
  (`before`), what the player says (`ask`), a right answer (`good`) and
  `grade`.
- **Graders** read the song file and what `jello_listen` measures. Exact
  checks come first (this note, this layer, nothing else changed), then
  ranges (brighter by 15%, at most 10 ms). No AI judges anything: every ask
  is one whose answer can be measured. Whether music is good is the player's
  to say, by ear.
- **Files:** `run.mjs` (the runner), `routes.mjs` (who answers), `jello.mjs`
  (starts the silent Jello), `song.mjs` (reads a song), `report.mjs` (scores
  and comparing). Tests: `tools/tests/evals.test.mjs`, where the rail's agent
  runs on pi's fake model.

## What it found

- 2026-12-22, before any model ran: the tempo couldn't change once there was a
  loop; a third above F in A minor was a G#; a shift squashed the notes it
  pushed past the layer's end; and a call right after another could miss the
  layer just written. All four are fixed, and each has its case or test.
- Not run yet: `rail` and `claude`. So how far apart the two are is not
  measured yet.
