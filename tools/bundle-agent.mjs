// Gathers what the built app needs to run the agent, into
// src-tauri/agent-bundle, which `npm run app` puts inside Jello:
//
//   agent-bundle/node (node.exe on Windows)   the Node running this script
//   agent-bundle/host/host.mjs                the agent host
//   agent-bundle/host/instructions.mjs
//   agent-bundle/host/node_modules/           pi and everything pi needs
//
// A built Jello can't count on Node being installed, or on finding it:
// apps opened from the Finder don't see the shell's PATH. So Jello carries
// its own. Run it with the Node in .nvmrc (`nvm use`).

import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

// The oldest Node the agent host runs on.
const OLDEST_NODE = [22, 19];

// The packages host.mjs imports. Everything they need comes with them.
const HOST_PACKAGES = ["@earendil-works/pi-coding-agent", "@earendil-works/pi-ai"];

const repo = join(dirname(fileURLToPath(import.meta.url)), "..");
const modules = join(repo, "node_modules");

// Whether Node version `version`, like "24.3.0", is `oldest` or newer.
export function isNewEnough(version, oldest) {
  const parts = version.split(".");
  const major = Number(parts[0]);
  const minor = Number(parts[1]);
  if (major > oldest[0]) {
    return true;
  }
  if (major < oldest[0]) {
    return false;
  }
  return minor >= oldest[1];
}

// The folder of package `name` as code in `fromFolder` would find it:
// in its own node_modules first, then each folder above, up to `top`.
// null if it isn't installed.
export function folderOf(name, fromFolder, top) {
  let folder = fromFolder;
  while (true) {
    const candidate = join(folder, "node_modules", name);
    if (existsSync(join(candidate, "package.json"))) {
      return candidate;
    }
    if (folder === top) {
      return null;
    }
    const above = dirname(folder);
    if (above === folder) {
      return null;
    }
    folder = above;
  }
}

// The names of the packages the package in `folder` needs to run.
function needsOf(folder) {
  const about = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
  const names = [];
  for (const name of Object.keys(about.dependencies ?? {})) {
    names.push(name);
  }
  for (const name of Object.keys(about.optionalDependencies ?? {})) {
    names.push(name);
  }
  return names;
}

// Every package folder `names` need, with all they need in turn, starting
// the search in `top`. A package that isn't installed is left out only if
// nothing must have it (an optional one for another system).
export function everyFolderNeeded(names, top) {
  const found = new Set();
  const waiting = [];
  for (const name of names) {
    const folder = folderOf(name, top, top);
    if (folder === null) {
      throw new Error(`${name} is not installed: run npm install`);
    }
    waiting.push(folder);
  }
  while (waiting.length > 0) {
    const folder = waiting.pop();
    if (found.has(folder)) {
      continue;
    }
    found.add(folder);
    for (const name of needsOf(folder)) {
      const needed = folderOf(name, folder, top);
      if (needed !== null) {
        waiting.push(needed);
      }
    }
  }
  return [...found];
}

// Whether `folder` sits inside another package's own node_modules: it is
// copied along with that package.
function isNested(folder) {
  const inside = relative(modules, folder);
  return inside.split(sep).includes("node_modules");
}

function bundle() {
  const version = process.versions.node;
  if (!isNewEnough(version, OLDEST_NODE)) {
    throw new Error(`the agent needs Node ${OLDEST_NODE.join(".")} or newer, and this is ${version}: run nvm use`);
  }

  const bundleFolder = join(repo, "src-tauri", "agent-bundle");
  rmSync(bundleFolder, { recursive: true, force: true });
  const hostFolder = join(bundleFolder, "host");
  mkdirSync(hostFolder, { recursive: true });

  let nodeName = "node";
  if (process.platform === "win32") {
    nodeName = "node.exe";
  }
  cpSync(process.execPath, join(bundleFolder, nodeName));

  const sourceFolder = join(repo, "src-tauri", "agent-host");
  for (const file of ["host.mjs", "instructions.mjs"]) {
    cpSync(join(sourceFolder, file), join(hostFolder, file));
  }
  // host.mjs is an ES module wherever it sits.
  writeFileSync(join(hostFolder, "package.json"), '{ "type": "module" }\n');

  let copied = 0;
  for (const folder of everyFolderNeeded(HOST_PACKAGES, repo)) {
    if (isNested(folder)) {
      continue;
    }
    const target = join(hostFolder, "node_modules", relative(modules, folder));
    cpSync(folder, target, { recursive: true, dereference: true });
    copied += 1;
  }
  console.log(`agent bundle: Node ${version} and ${copied} packages in ${bundleFolder}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  bundle();
}
