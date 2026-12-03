import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { verifyPreparedDependencyArchive } from "./prepare-local-delivery-registry.ts";

test("prepared npm dependency verifies original SHA-1 lock bytes despite SHA-512 pack output and recovers after repair", { timeout: 30_000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), "sdable-prepared-registry-sri-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  for (const file of ["userconfig", "globalconfig", ".npmrc"]) await writeFile(join(root, file), "");
  await writeFile(join(root, "package.json"), JSON.stringify({ name: "fixture-legacy-dependency", version: "1.0.0", main: "index.js" }));
  await writeFile(join(root, "index.js"), 'module.exports = "fixture";');
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.toLowerCase().startsWith("npm_config_")));
  const packed = spawnSync("npm", ["pack", "--json", "--offline", "--ignore-scripts", "--update-notifier=false", "--audit=false", "--fund=false",
    "--userconfig", join(root, "userconfig"), "--globalconfig", join(root, "globalconfig"), "--cache", join(root, "cache"), "--workspaces=false"],
  { cwd: root, env, encoding: "utf8", timeout: 30_000 });
  assert.equal(packed.status, 0, packed.stderr);
  const archive = JSON.parse(packed.stdout)[0] as { filename: string; integrity: string };
  const path = join(root, archive.filename);
  const bytes = await readFile(path);
  const originalLockIntegrity = `sha1-${createHash("sha1").update(bytes).digest("base64")}`;
  assert.match(archive.integrity, /^sha512-/);
  assert.notEqual(originalLockIntegrity, archive.integrity);
  await verifyPreparedDependencyArchive(path, originalLockIntegrity);
  await verifyPreparedDependencyArchive(path, archive.integrity);
  await writeFile(path, Buffer.concat([bytes, Buffer.from("changed bytes")]));
  await assert.rejects(verifyPreparedDependencyArchive(path, originalLockIntegrity), /resolved integrity/);
  await writeFile(path, bytes);
  await verifyPreparedDependencyArchive(path, originalLockIntegrity);
});
