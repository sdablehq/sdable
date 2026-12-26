import type { BinaryLike } from "node:crypto";
import { test } from "vitest";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, writeFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { generateKeyPairSync, verify } from "node:crypto";
import { pathToFileURL } from "node:url";
import { stageCuaAsset } from "../../../tooling/build/src/stage-cua-asset.ts";
import { componentSigningPayload } from "../../../tooling/build/src/component-asset.ts";
import { prepareLocalCua, stageCuaDriver } from "../../../tooling/build/src/stage-cua-driver.ts";

test("Cua staging verifies archive and binary, preserves license and reuses verified cache", { timeout: 30_000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), "sdable-cua-stage-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  const version = "0.28.2";
  const member = `cua-driver-rs-${version}-darwin-arm64`;
  await mkdir(join(root, member)); await mkdir(join(root, "third-party/cua"), { recursive: true });
  await writeFile(join(root, member, "cua-driver"), "verified driver fixture");
  const archive = join(root, "fixture.tar.gz");
  assert.equal(spawnSync("tar", ["-czf", archive, "-C", root, member]).status, 0);
  const bytes = await readFile(archive);
  const sha = (value: BinaryLike) => createHash("sha256").update(value).digest("hex");
  const distribution = { version, platform: "darwin-arm64", sizeBytes: bytes.length, archiveSha256: sha(bytes), binarySha256: sha("verified driver fixture"), url: `https://github.com/trycua/cua/releases/download/cua-driver-rs-v${version}/cua-driver-rs-${version}-darwin-arm64.tar.gz` };
  await writeFile(join(root, "third-party/cua/distribution.json"), JSON.stringify(distribution));
  await writeFile(join(root, "third-party/cua/LICENSE.md"), "license fixture");
  const destination = join(root, "bundle");
  let downloads = 0;
  const fetchArchive = async () => { downloads++; return new Response(bytes); };
  await stageCuaDriver({ root, destination, fetchArchive, platform: "darwin-arm64" });
  assert.equal(await readFile(join(destination, "cua-driver"), "utf8"), "verified driver fixture");
  assert.equal(await readFile(join(destination, "LICENSE.cua.md"), "utf8"), "license fixture");
  await stageCuaDriver({ root, destination, fetchArchive, platform: "darwin-arm64" });
  assert.equal(downloads, 1);
  const local = await prepareLocalCua(root, "darwin-arm64");
  assert.equal(await readFile(local.driver, "utf8"), "verified driver fixture");
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const output = join(root, ".runtime/local-delivery/cua");
  const asset = await stageCuaAsset({ root, platform: "darwin-arm64", key: privateKey, output,
    artifactBaseUrl: pathToFileURL(join(root, "archives")).href, catalogName: "catalog.json" });
  assert.deepEqual(await readFile(new URL(asset.url)), bytes);
  const authentic = (id: "tilt" | "cua", input = asset) => verify(null, Buffer.from(componentSigningPayload(id, input)),
    publicKey, Buffer.from(asset.signature, "base64"));
  assert.ok(authentic("cua"));
  assert.ok(!authentic("tilt"));
  assert.ok(!authentic("cua", { ...asset, version: "9.9.9" }));
  await writeFile(join(root, ".runtime/cache/cua", `${distribution.archiveSha256}.tar.gz`), "corrupt");
  await assert.rejects(stageCuaDriver({ root, destination, fetchArchive: async () => new Response("corrupt"), platform: "darwin-arm64" }), /checksum mismatch/);
  await assert.rejects(stageCuaDriver({ root, destination, fetchArchive, platform: "linux-x64" }), /unsupported platform/);
});

test("Windows Preview carries client bindings only and the App excludes CUA", async () => {
  const { checkCuaMaterials, excludeEmbeddedComponents } = await import("../../../tooling/build/src/component-materials.ts");
  const sdk = "node_modules/@trycua/cua-driver-win32-x64-msvc/";
  const files = [sdk + "cua_driver_node_runtime.node", sdk + "cua_driver_sdk.dll"].map(file => "preview-tauri/" + file);
  checkCuaMaterials(files, "win32-x64");
  for (const file of files) {
    assert.throws(() => checkCuaMaterials(files.filter(other => file !== other), "win32-x64"), /Missing CUA material/);
  }
  assert.throws(() => checkCuaMaterials([...files, "preview-tauri/cua-driver"], "win32-x64"));
  assert.throws(() => excludeEmbeddedComponents(["resources\\nested\\CUA-DRIVER.EXE"]));
  excludeEmbeddedComponents(["resources/other.dll"]);
});
