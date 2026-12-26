import assert from "node:assert/strict";
import { test, type TestContext } from "vitest";
import { lstat, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { stagePreviewTauriRuntime } from "./stage-preview-tauri.ts";
import { signCuaSdkNativeLibraries, stageCuaSdkRuntime } from "./stage-cua-sdk.ts";

const officialPackages = [
  ["@trycua/cua-driver", "0.28.2"],
  ["@trycua/cua-driver-darwin-arm64", "0.28.2"],
  ["@ubjs/core", "0.31.0-3"],
  ["@ubjs/node", "0.31.0-3"],
] as const;

async function assertNoSymlinks(root: string): Promise<void> {
  for (const entry of await readdir(root, { withFileTypes: true })) {
    const path = join(root, entry.name);
    assert.equal((await lstat(path)).isSymbolicLink(), false, `staged package must not link back to the checkout: ${path}`);
    if (entry.isDirectory()) await assertNoSymlinks(path);
  }
}

async function fixtureRoot(t: TestContext): Promise<string> {
  const temporary = await mkdtemp(join(tmpdir(), "sdable-cua-sdk-packages-"));
  const root = join(temporary, "previews/tauri");
  await mkdir(root, { recursive: true });
  t.onTestFinished(() => rm(temporary, { recursive: true, force: true }));
  await writeFile(join(root, "package.json"), JSON.stringify({ type: "module" }));
  for (const [name, version] of officialPackages) {
    const directory = join(root, "node_modules", name);
    await mkdir(directory, { recursive: true });
    const manifest: Record<string, unknown> = { name, version };
    if (name === "@trycua/cua-driver") {
      manifest.dependencies = { "@ubjs/core": "0.31.0-3", "@ubjs/node": "0.31.0-3" };
      manifest.optionalDependencies = { "@trycua/cua-driver-darwin-arm64": "0.28.2" };
    }
    if (name === "@trycua/cua-driver-darwin-arm64") {
      manifest.os = ["darwin"];
      manifest.cpu = ["arm64"];
    }
    await writeFile(join(directory, "package.json"), JSON.stringify(manifest));
    await writeFile(join(directory, "runtime.js"), "export {};\n");
  }
  await writeFile(join(root, "node_modules/@trycua/cua-driver-darwin-arm64/cua_driver_node_runtime.node"), "fixture");
  await writeFile(join(root, "node_modules/@trycua/cua-driver-darwin-arm64/libcua_driver_sdk.dylib"), "fixture");
  await mkdir(join(root, "../../third-party/cua"), { recursive: true });
  await mkdir(join(root, "third-party/licenses"), { recursive: true });
  await writeFile(join(root, "../../third-party/cua/distribution.json"), JSON.stringify({ version: "0.28.2" }));
  await writeFile(join(root, "../../third-party/cua/LICENSE.md"), "MIT fixture\n");
  await writeFile(join(root, "third-party/licenses/66a3107d5ad6a058.txt"), "MPL fixture\n");
  return root;
}

test("official CUA SDK stages as a self-contained arm64 runtime and imports outside the checkout", { timeout: 30_000 }, async t => {
  if (`${process.platform}-${process.arch}` !== "darwin-arm64") {
    t.skip("The fixed native SDK package supports only darwin-arm64");
    return;
  }
  const root = process.cwd();
  const temporary = await mkdtemp(join(tmpdir(), "sdable-cua-sdk-import-"));
  const destination = join(temporary, "preview-tauri");
  t.onTestFinished(() => rm(temporary, { recursive: true, force: true }));
  await mkdir(join(destination, "node_modules/@trycua/cua-driver-linux-x64-gnu"), { recursive: true });
  await writeFile(join(destination, "cua-transport.mjs"), "stale transport\n");

  await stagePreviewTauriRuntime(temporary, { sourceRoot: root });
  await signCuaSdkNativeLibraries(destination, "-");
  await assert.rejects(readFile(join(destination, "cua-transport.mjs")), { code: "ENOENT" });
  const packages = await readdir(join(destination, "node_modules", "@trycua"));
  assert.deepEqual(packages.sort(), ["cua-driver", "cua-driver-darwin-arm64"]);
  assert.deepEqual((await readdir(join(destination, "node_modules", "@ubjs"))).sort(), ["core", "node"]);
  const probe = join(destination, "sdk-import-probe.mjs");
  await writeFile(probe, `import { CuaDriver, DriverError } from "@trycua/cua-driver";
const driver = CuaDriver.connect("/tmp/sdable-missing-cua-endpoint");
try {
  await driver.listToolsJson();
  throw new Error("missing endpoint unexpectedly connected");
} catch (error) {
  if (!DriverError.instanceOf(error) || error.tag !== "Transport") throw error;
} finally {
  await driver.shutdown().catch(() => {});
}
`);
  const imported = spawnSync(process.execPath, [probe], { cwd: destination, encoding: "utf8" });
  assert.equal(imported.status, 0, imported.stderr || imported.stdout);

  const stagedRoot = join(destination, "node_modules");
  await assertNoSymlinks(stagedRoot);
  for (const [name, version] of officialPackages) {
    assert.equal(JSON.parse(await readFile(join(stagedRoot, name, "package.json"), "utf8")).version, version);
  }
  const entries = await readdir(join(stagedRoot, "@trycua", "cua-driver-darwin-arm64"));
  assert.ok(entries.includes("cua_driver_node_runtime.node"));
  assert.ok(entries.includes("libcua_driver_sdk.dylib"));
  assert.ok(!entries.some(name => /linux|win32|darwin-x64/.test(name)));
  assert.equal(await readFile(join(stagedRoot, "@trycua/cua-driver/LICENSE.md"), "utf8"), await readFile(join(root, "third-party/cua/LICENSE.md"), "utf8"));
  assert.match(await readFile(join(stagedRoot, "@trycua/cua-driver-darwin-arm64/node-runtime-NOTICE.md"), "utf8"), /Mozilla Public License 2\.0/);
  for (const name of ["@trycua/cua-driver-darwin-arm64", "@ubjs/core", "@ubjs/node"]) {
    assert.match(await readFile(join(stagedRoot, name, "LICENSE-MPL-2.0.txt"), "utf8"), /Mozilla Public License/);
  }
});

test("SDK staging rejects missing, mismatched and unsupported runtime packages", { timeout: 30_000 }, async t => {
  if (`${process.platform}-${process.arch}` !== "darwin-arm64") {
    t.skip("The fixed native SDK package supports only darwin-arm64");
    return;
  }
  const root = await fixtureRoot(t);
  const destination = join(root, "stage");

  await rm(join(root, "node_modules/@ubjs/node"), { recursive: true });
  await assert.rejects(stageCuaSdkRuntime(root, destination), /Required official CUA runtime package is missing: @ubjs\/node/);
  await mkdir(join(root, "node_modules/@ubjs/node"), { recursive: true });
  await writeFile(join(root, "node_modules/@ubjs/node/package.json"), JSON.stringify({ name: "@ubjs/node", version: "0.31.0-3" }));
  await writeFile(join(root, "node_modules/@ubjs/node/runtime.js"), "export {};\n");

  await writeFile(join(root, "node_modules/@trycua/cua-driver/package.json"), JSON.stringify({
    name: "@trycua/cua-driver", version: "0.28.1",
    dependencies: { "@ubjs/core": "0.31.0-3", "@ubjs/node": "0.31.0-3" },
    optionalDependencies: { "@trycua/cua-driver-darwin-arm64": "0.28.2" },
  }));
  await assert.rejects(stageCuaSdkRuntime(root, destination), /expected 0\.28\.2, found 0\.28\.1/);

  await writeFile(join(root, "node_modules/@trycua/cua-driver/package.json"), JSON.stringify({
    name: "@trycua/cua-driver", version: "0.28.2",
    dependencies: { "@ubjs/core": "0.31.0-3", "@ubjs/node": "0.31.0-3" },
    optionalDependencies: { "@trycua/cua-driver-darwin-arm64": "0.28.2" },
  }));
  await writeFile(join(root, "../../third-party/cua/distribution.json"), JSON.stringify({ version: "0.29.0" }));
  await assert.rejects(stageCuaSdkRuntime(root, destination), /does not match Host driver version 0\.29\.0/);

  await assert.rejects(stageCuaSdkRuntime(root, destination, { platform: "linux-x64" }), /unsupported on linux-x64/);
});
