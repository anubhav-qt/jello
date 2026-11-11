// What tools/bundle-agent.mjs decides, against small made-up package folders.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { everyFolderNeeded, folderOf, isNewEnough } from "../bundle-agent.mjs";

// Makes package `name` in `folder`/node_modules, needing `needs`.
function makePackage(folder, name, needs) {
  const packageFolder = join(folder, "node_modules", name);
  mkdirSync(packageFolder, { recursive: true });
  const dependencies = {};
  for (const need of needs) {
    dependencies[need] = "1.0.0";
  }
  writeFileSync(join(packageFolder, "package.json"), JSON.stringify({ name, dependencies }));
  return packageFolder;
}

test("only Node 22.19 and newer is new enough", () => {
  const oldest = [22, 19];
  assert.equal(isNewEnough("22.19.0", oldest), true);
  assert.equal(isNewEnough("22.20.1", oldest), true);
  assert.equal(isNewEnough("24.0.0", oldest), true);
  assert.equal(isNewEnough("22.18.9", oldest), false);
  assert.equal(isNewEnough("18.19.0", oldest), false);
});

test("a package is found in its own node_modules first, then above", () => {
  const top = mkdtempSync(join(tmpdir(), "jello-bundle-"));
  const a = makePackage(top, "a", ["b"]);
  const topB = makePackage(top, "b", []);
  assert.equal(folderOf("b", a, top), topB);
  const ownB = makePackage(a, "b", []);
  assert.equal(folderOf("b", a, top), ownB);
  assert.equal(folderOf("missing", a, top), null);
  rmSync(top, { recursive: true });
});

test("everything needed is gathered once, even in a circle", () => {
  const top = mkdtempSync(join(tmpdir(), "jello-bundle-"));
  const a = makePackage(top, "a", ["b", "@scope/c"]);
  const b = makePackage(top, "b", ["a", "not-installed"]);
  const c = makePackage(top, "@scope/c", []);
  makePackage(top, "unused", []);
  const found = everyFolderNeeded(["a"], top);
  assert.deepEqual(found.sort(), [a, b, c].sort());
  rmSync(top, { recursive: true });
});

test("a missing package the host imports stops the bundle", () => {
  const top = mkdtempSync(join(tmpdir(), "jello-bundle-"));
  assert.throws(() => everyFolderNeeded(["a"], top), /not installed/);
  rmSync(top, { recursive: true });
});
