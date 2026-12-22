// The silent, windowless Jello the golden set runs on (docs/evals.md,
// src-tauri/src/headless.rs). Each case gets a new one on a home folder of
// its own, so no case sees another's song and none touches the player's.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { tmpdir } from "node:os";
import { join } from "node:path";

const RATE = 22050;
const OVERTONES = 12;

// A short recording: a note at `hz` dying away, or noise with `hz` null.
function recording(hz, seconds) {
  const frames = Math.round(RATE * seconds);
  const bytes = Buffer.alloc(44 + frames * 2);
  bytes.write("RIFF", 0);
  bytes.writeUInt32LE(36 + frames * 2, 4);
  bytes.write("WAVEfmt ", 8);
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(1, 20);
  bytes.writeUInt16LE(1, 22);
  bytes.writeUInt32LE(RATE, 24);
  bytes.writeUInt32LE(RATE * 2, 28);
  bytes.writeUInt16LE(2, 32);
  bytes.writeUInt16LE(16, 34);
  bytes.write("data", 36);
  bytes.writeUInt32LE(frames * 2, 40);
  let noise = 1;
  for (let frame = 0; frame < frames; frame += 1) {
    const fade = Math.exp((-5 * frame) / frames);
    // Overtones, each quieter than the last, so a filter has some to take.
    let wave = 0;
    for (let overtone = 1; overtone <= OVERTONES; overtone += 1) {
      wave += Math.sin((2 * Math.PI * hz * overtone * frame) / RATE) / (overtone * 2);
    }
    if (hz === null) {
      // The same noise every run, so every run measures the same.
      noise = (noise * 16807) % 2147483647;
      wave = (noise / 2147483647) * 2 - 1;
    }
    bytes.writeInt16LE(Math.round(wave * fade * 16000), 44 + frame * 2);
  }
  return bytes;
}

// The instruments and kits every case finds downloaded, under names Jello
// knows. They stand in for the real recordings, which are too big to keep
// here, and are named by the note or drum each file is.
const INSTRUMENTS = {
  "Kawai Grand": { C4: [261.6, 1.5] },
  "Flatwound Bass": { C2: [65.4, 1.5] },
  "Strings": { C4: [261.6, 2] },
  "Trumpet": { C4: [261.6, 1] },
  "Rock Kit": {
    kick: [60, 0.3],
    snare: [null, 0.2],
    "closed hat": [null, 0.05],
    "open hat": [null, 0.4],
    crash: [null, 1],
    ride: [null, 0.6],
    "low tom": [90, 0.4],
    "high tom": [150, 0.3],
  },
};

function writeInstruments(home) {
  for (const [name, files] of Object.entries(INSTRUMENTS)) {
    const folder = join(home, "Instruments", name);
    mkdirSync(folder, { recursive: true });
    for (const [file, [hz, seconds]] of Object.entries(files)) {
      writeFileSync(join(folder, `${file}.wav`), recording(hz, seconds));
    }
  }
}

// Starts the program at `path` and resolves once its tool server answers.
export async function openJello(path) {
  const home = mkdtempSync(join(tmpdir(), "jello-evals-"));
  writeInstruments(home);
  const program = spawn(path, [home], {
    stdio: ["pipe", "pipe", "inherit"],
    env: { PATH: process.env.PATH, HOME: home, TMPDIR: tmpdir() },
  });
  const ended = new Promise((done) => program.on("close", done));
  const lines = createInterface({ input: program.stdout })[Symbol.asyncIterator]();

  async function nextLine() {
    const { value, done } = await lines.next();
    if (done) {
      throw new Error("the silent Jello stopped");
    }
    return JSON.parse(value);
  }

  async function ask(question) {
    program.stdin.write(`${JSON.stringify(question)}\n`);
    const answer = await nextLine();
    if (answer.why !== undefined) {
      throw new Error(answer.why);
    }
    return answer.ok;
  }

  const { url, password } = await nextLine();
  return {
    url,
    password,
    home,
    // The song and everything the run did, as src/headless.rs tells it.
    state: () => ask({ do: "state" }),
    // What jello_listen measures, without it counting as the agent's call.
    measure: (listen) => ask({ do: "measure", arguments: listen }),
    // The player playing: [key, start, hold] in ms.
    play: (presses) => ask({ do: "play", presses }),
    // What the player answers every question from now on.
    playerSays: (yes) => ask({ do: "says_yes", yes }),
    close: async () => {
      program.stdin.end();
      await ended;
      rmSync(home, { recursive: true, force: true });
    },
  };
}
