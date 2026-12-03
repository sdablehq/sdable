import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmod, lstat, mkdtemp, mkdir, readFile, rm, stat, symlink, utimes, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "vitest";
import { digestBuildInputs, readJsonIfPresent, sha256File, syncBuildTreeIfChanged, writeBuildFileIfChanged, writeJsonAtomic } from "../../../tooling/build/src/build-cache.ts";

test("build input digests are stable and change with content or declared values", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-cache-"));
  try {
    await mkdir(path.join(root, "nested"));
    await writeFile(path.join(root, "nested", "input.txt"), "one");
    const basis: Parameters<typeof digestBuildInputs>[0] = {
      namespace: "fixture-v1",
      values: [["target", "darwin-arm64"]],
      paths: [{ path: root, label: "fixture" }],
    };
    const first = await digestBuildInputs(basis);
    assert.equal(await digestBuildInputs(basis), first);

    await writeFile(path.join(root, "nested", "input.txt"), "two");
    assert.notEqual(await digestBuildInputs(basis), first);
    assert.notEqual(await digestBuildInputs({ ...basis, values: [["target", "linux-x64"]] }), first);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("cache receipts are atomic and artifact hashes are streamed accurately", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-cache-"));
  try {
    const artifact = path.join(root, "artifact.bin");
    const receipt = path.join(root, "receipt.json");
    await writeFile(artifact, "artifact");
    assert.equal(await sha256File(artifact), "c7c5c1d70c5dec4416ab6158afd0b223ef40c29b1dc1f97ed9428b94d4cadb1c");
    await writeJsonAtomic(receipt, { schemaVersion: 1, digest: "known" });
    assert.deepEqual(await readJsonIfPresent(receipt), { schemaVersion: 1, digest: "known" });
    assert.equal(await readJsonIfPresent(path.join(root, "missing.json")), null);
    await writeFile(receipt, "invalid");
    await assert.rejects(readJsonIfPresent(receipt), SyntaxError);
    assert.equal(await readJsonIfPresent(receipt, { invalid: "miss" }), null);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("runner-provided writer helper avoids another Cargo build while standalone writes retain it", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-owner-"));
  const helper = path.join(root, "writer-helper");
  const cargo = path.join(root, "cargo");
  const helperMarker = path.join(root, "helper-called");
  const cargoMarker = path.join(root, "cargo-called");
  const moduleUrl = new URL("../../../tooling/build/src/build-cache.ts", import.meta.url).href;
  const write = `const { writeJsonAtomic } = await import(process.argv[1]); await writeJsonAtomic(process.argv[2], { source: "runner" });`;
  try {
    await writeFile(helper, '#!/bin/sh\nprintf "called\\n" >> "$HELPER_MARKER"\nprintf "READY\\n"\ncat >/dev/null\n');
    await writeFile(cargo, '#!/bin/sh\nprintf "called\\n" >> "$CARGO_MARKER"\nexit 53\n');
    await chmod(helper, 0o755);
    await chmod(cargo, 0o755);
    const env = {
      ...process.env,
      PATH: `${root}${path.delimiter}${process.env.PATH ?? ""}`,
      HELPER_MARKER: helperMarker,
      CARGO_MARKER: cargoMarker,
      SDABLE_BUNDLE_WRITER_LOCK: helper,
    };
    const receipt = path.join(root, "receipt.json");
    const provided = spawnSync(process.execPath, ["--input-type=module", "-e", write, moduleUrl, receipt], {
      env, encoding: "utf8",
    });
    assert.equal(provided.status, 0, provided.stderr);
    assert.deepEqual(await readJsonIfPresent(receipt), { source: "runner" });
    assert.equal(await readFile(helperMarker, "utf8"), "called\n");
    await assert.rejects(lstat(cargoMarker), { code: "ENOENT" });

    const { SDABLE_BUNDLE_WRITER_LOCK: _omittedWriterLock, ...standaloneEnv } = env;
    const standalone = spawnSync(process.execPath, ["--input-type=module", "-e", write, moduleUrl, path.join(root, "standalone.json")], {
      env: standaloneEnv, encoding: "utf8",
    });
    assert.notEqual(standalone.status, 0);
    assert.equal(await readFile(cargoMarker, "utf8"), "called\n");
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("generated tree reconciliation preserves unchanged mtimes and repairs changed, missing and obsolete files", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-tree-"));
  const source = path.join(root, "source");
  const destination = path.join(root, "destination");
  try {
    await mkdir(path.join(source, "nested"), { recursive: true });
    await writeFile(path.join(source, "asset.txt"), "first");
    await writeFile(path.join(source, "nested", "child.txt"), "child");
    await chmod(path.join(source, "asset.txt"), 0o644);
    assert.deepEqual(await syncBuildTreeIfChanged(source, destination), { written: 2, removed: 0, modeUpdated: 0 });
    const fixed = new Date("2020-01-01T00:00:00.000Z");
    await utimes(path.join(destination, "asset.txt"), fixed, fixed);
    await utimes(destination, fixed, fixed);
    await writeFile(path.join(destination, "stale.txt"), "obsolete");
    await syncBuildTreeIfChanged(source, destination);
    assert.equal((await stat(path.join(destination, "asset.txt"))).mtimeMs, fixed.getTime());
    await utimes(destination, fixed, fixed);
    assert.deepEqual(await syncBuildTreeIfChanged(source, destination), { written: 0, removed: 0, modeUpdated: 0 });
    assert.equal((await stat(destination)).mtimeMs, fixed.getTime());
    await writeFile(path.join(source, "asset.txt"), "second");
    await rm(path.join(destination, "nested", "child.txt"));
    await syncBuildTreeIfChanged(source, destination);
    assert.equal(await readFile(path.join(destination, "asset.txt"), "utf8"), "second");
    assert.equal(await readFile(path.join(destination, "nested", "child.txt"), "utf8"), "child");
    await assert.rejects(lstat(path.join(destination, "stale.txt")), { code: "ENOENT" });
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("generated tree reconciliation handles file-directory changes and rejects links", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-tree-"));
  const source = path.join(root, "source");
  const destination = path.join(root, "destination");
  try {
    await mkdir(path.join(source, "shape"), { recursive: true });
    await writeFile(path.join(source, "shape", "child.txt"), "nested");
    await syncBuildTreeIfChanged(source, destination);
    await rm(path.join(source, "shape"), { recursive: true });
    await writeFile(path.join(source, "shape"), "flat");
    await syncBuildTreeIfChanged(source, destination);
    assert.equal(await readFile(path.join(destination, "shape"), "utf8"), "flat");
    await rm(path.join(source, "shape"));
    await mkdir(path.join(source, "shape"));
    await writeFile(path.join(source, "shape", "new.txt"), "nested again");
    await syncBuildTreeIfChanged(source, destination);
    assert.equal(await readFile(path.join(destination, "shape", "new.txt"), "utf8"), "nested again");
    await symlink("shape", path.join(source, "linked"));
    await assert.rejects(syncBuildTreeIfChanged(source, destination), /non-regular entry/);
    await rm(path.join(source, "linked"));
    await symlink("shape", path.join(destination, "linked"));
    await assert.rejects(syncBuildTreeIfChanged(source, destination), /non-regular entry/);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("content-aware single-file publication defaults new files to readable mode", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-build-file-"));
  try {
    const target = path.join(root, "output.txt");
    assert.equal(await writeBuildFileIfChanged(target, "same"), true);
    assert.equal((await stat(target)).mode & 0o777, 0o644);
    const fixed = new Date("2020-01-01T00:00:00.000Z");
    await utimes(target, fixed, fixed);
    assert.equal(await writeBuildFileIfChanged(target, "same"), false);
    assert.equal((await stat(target)).mtimeMs, fixed.getTime());
    assert.equal(await writeBuildFileIfChanged(target, "different"), true);
    assert.equal(await readFile(target, "utf8"), "different");
  } finally { await rm(root, { recursive: true, force: true }); }
});
