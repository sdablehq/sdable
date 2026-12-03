import { test } from "vitest";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, readFileSync, writeFileSync, mkdtempSync, mkdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { create as createArchive } from "tar";
import { createHash } from "node:crypto";
import { publishConnectorCatalog, catalogArchiveFiles, type NpmCommand } from "./connector-catalog.ts";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const configuration = { environment: "test" as const, connectors: { catalogPackage: "@sdable/connector-catalog" as const, catalogTag: "stable" as const, npmRegistry: "http://127.0.0.1:4873/", checkIntervalSeconds: 21600 } };
const input = { schemaVersion: 1, connectors: [] };
function commandFixture(corrupt: boolean) {
  let archive = "";
  let published = false;
  let promoted = false;
  let readback = false;
  const command: NpmCommand = (args, cwd) => {
    if (args[0] === "pack" && args[1] === "--ignore-scripts") {
      const actual = spawnSync("npm", [...args, "--cache", join(cwd, ".cache")], { cwd, encoding: "utf8" });
      assert.equal(actual.status, 0, actual.stderr);
      archive = join(cwd, JSON.parse(actual.stdout)[0].filename);
      return actual.stdout;
    }
    if (args[0] === "publish") { published = true; return ""; }
    if (args[0] === "view" && args[2] !== "dist-tags") return JSON.stringify({ name: configuration.connectors.catalogPackage, version: "0.1.0", dist: { integrity: `sha512-${createHash("sha512").update(readFileSync(archive)).digest("base64")}`, tarball: "http://127.0.0.1:4873/catalog.tgz" } });
    if (args[0] === "pack") {
      assert.ok(cwd.endsWith("catalog-readback"));
      assert.ok(args.includes(join(cwd, ".npm-cache")));
      readback = true;
      const received = join(cwd, "actual-remote.tgz");
      if (corrupt) writeFileSync(received, "remote bytes differ"); else cpSync(archive, received);
      return JSON.stringify([{ filename: "actual-remote.tgz" }]);
    }
    if (args[0] === "dist-tag") { promoted = true; throw new Error("unknown mutation response"); }
    if (args[0] === "view" && args[2] === "dist-tags") return JSON.stringify({ stable: "0.1.0" });
    throw new Error("unexpected command");
  };
  return { command, published: () => published, promoted: () => promoted, readback: () => readback };
}
test("stable promotion awaits compatibility, follows archive readback and resolves unknown mutation result", { timeout: 30_000 }, async () => {
  const fixture = commandFixture(false);
  let complete!: () => void;
  const validation = new Promise<void>(resolve => { complete = resolve; });
  const publication = publishConnectorCatalog(root, input, "0.1.0", configuration, async () => validation, fixture.command);
  await Promise.resolve();
  assert.equal(fixture.published(), false);
  complete();
  await publication;
  assert.ok(fixture.readback()); assert.ok(fixture.promoted());
});
test("metadata matching local archive never authorizes promotion when remote bytes differ", { timeout: 30_000 }, async () => {
  const fixture = commandFixture(true);
  await assert.rejects(publishConnectorCatalog(root, input, "0.1.0", configuration, async () => {}, fixture.command), /readback archive differs/);
  assert.ok(fixture.readback()); assert.equal(fixture.promoted(), false);
});

test("failed compatibility prevents every Registry mutation", { timeout: 30_000 }, async () => {
  const fixture = commandFixture(false);
  await assert.rejects(publishConnectorCatalog(root, input, "0.1.0", configuration, async () => { throw new Error("actual compatibility failed"); }, fixture.command), /actual compatibility failed/);
  assert.equal(fixture.published(), false);
  assert.equal(fixture.promoted(), false);
});

test("a different reviewed archive prevents compatibility execution and Registry mutation", { timeout: 30_000 }, async t => {
  const directory = mkdtempSync(join(tmpdir(), "sdable-catalog-reviewed-"));
  t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  const reviewedArchive = join(directory, "reviewed.tgz");
  writeFileSync(reviewedArchive, "different bytes");
  const fixture = commandFixture(false);
  await assert.rejects(publishConnectorCatalog(root, input, "0.1.0", configuration, async () => {
    assert.fail("compatibility must not run for a different archive");
  }, fixture.command, reviewedArchive), /differs from the reviewed archive/);
  assert.equal(fixture.published(), false);
  assert.equal(fixture.promoted(), false);
});

test("data archives reject links directories duplicates unexpected paths and oversized members", { timeout: 30_000 }, t => {
  const directory = mkdtempSync(join(tmpdir(), "sdable-catalog-safety-")); t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  mkdirSync(join(directory, "package"));
  for (const name of ["package.json", "catalog.json", "catalog.schema.json", "LICENSE"]) writeFileSync(join(directory, "package", name), "{}");
  const archive = join(directory, "fixture.tgz");
  const files = ["package/package.json", "package/catalog.json", "package/catalog.schema.json", "package/LICENSE"];
  createArchive({ cwd: directory, file: archive, sync: true, gzip: true }, files);
  assert.equal(catalogArchiveFiles(archive).size, 4);
  createArchive({ cwd: directory, file: archive, sync: true, gzip: true }, [...files, files[0]!]);
  assert.throws(() => catalogArchiveFiles(archive), /unsafe/);
  createArchive({ cwd: directory, file: archive, sync: true, gzip: true }, ["package"]);
  assert.throws(() => catalogArchiveFiles(archive), /unsafe/);
  rmSync(join(directory, "package/LICENSE")); symlinkSync("catalog.json", join(directory, "package/LICENSE"));
  createArchive({ cwd: directory, file: archive, sync: true, gzip: true }, files);
  assert.throws(() => catalogArchiveFiles(archive), /unsafe/);
  rmSync(join(directory, "package/LICENSE")); writeFileSync(join(directory, "package/LICENSE"), Buffer.alloc(8 * 1024 * 1024 + 1));
  createArchive({ cwd: directory, file: archive, sync: true, gzip: true }, files);
  assert.throws(() => catalogArchiveFiles(archive), /unsafe/);
});
