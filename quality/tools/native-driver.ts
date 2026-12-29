import { isHostEndpoint } from "../../previews/tauri/src/cua-sdk.ts";
import { localWebDriverPort } from "../../previews/tauri/src/application-identity.ts";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, realpathSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { template } from "@sdable/service-runtime/configuration";
import { createTauriServiceAdapter } from "../../previews/tauri/src/service-adapter.ts";
import { execute as provider } from "../../previews/tauri/src/provider.ts";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { execute } from "../../previews/tauri/src/service-entry.ts";

// Verifying a Node binding does not authorize desktop input or install a Host driver.
const root = resolve("previews/tauri");
const distribution = JSON.parse(readFileSync(join(root, "../../third-party/cua/distribution.json"), "utf8"));
const sdk = realpathSync(join(root, "node_modules/@trycua/cua-driver/package.json"));
const manifest = JSON.parse(readFileSync(sdk, "utf8"));
const windows = process.platform === "win32";
const target = windows ? "win32-x64-msvc" : "darwin-arm64";
const binding = "@trycua/cua-driver-" + target;
assert.equal(manifest.version, distribution.version);
assert.equal(manifest.optionalDependencies[binding], distribution.version);
const directory = createRequire(sdk).resolve.paths(binding)?.map(dir => join(dir, binding))
  .find(dir => { try { return !!realpathSync(join(dir, "package.json")); } catch { return false; } });
assert.ok(directory);
const native = JSON.parse(readFileSync(join(directory, "package.json"), "utf8"));
assert.equal(native.version, distribution.version);
assert.deepEqual(native.os, [process.platform]);
assert.deepEqual(native.cpu, [process.arch]);
const files = readdirSync(directory).filter(file => /\.(node|dll|dylib)$/.test(file));
assert.ok(files.some(file => file.endsWith(".node")));
assert.ok(files.some(file => file.endsWith(windows ? ".dll" : ".dylib")));
const windowsDistribution = JSON.parse(readFileSync(join(root, "../../third-party/cua/distribution.windows-x64.json"), "utf8"));
assert.equal(windowsDistribution.version, manifest.version);
if (windows) for (const file of files) {
  const pe: Buffer = readFileSync(join(directory, file));
  assert.equal(createHash("sha256").update(pe).digest("hex"), windowsDistribution.files[file]);
  const offset = pe.readUInt32LE(60);
  assert.equal(pe.readUInt32LE(offset), 0x4550);
  assert.equal(pe.readUInt16LE(offset + 4), 0x8664);
}
const pipe = String.raw`\\.\pipe\sdable-cua-` + "0123456789abcdef".repeat(2);
assert.ok(isHostEndpoint(pipe, "win32"));
for (const invalid of [pipe + "/file", pipe.replace(".", "remote"), pipe + "\n", "/tmp/driver.sock", String.raw`\\.\pipe\cua-driver`]) {
  assert.equal(isHostEndpoint(invalid, "win32"), false);
}
assert.equal(isHostEndpoint(pipe, "darwin"), false);
assert.equal(localWebDriverPort("http://127.0.0.1:9999"), 9999);
for (const invalid of ["http://localhost:9999", "http://user@127.0.0.1:9999", "http://127.0.0.1:9999/extra", "https://127.0.0.1:9999"]) {
  assert.throws(() => localWebDriverPort(invalid));
}
const request = { protocolVersion: 1, bundleId: "tauri", configuration: template("tauri"), action: "probe" };
const result = await execute(request) as { ready: boolean };
const resourceContext = { resourceHostPath: "", resourceTicket: { recordPath: "", generation: "" } };
const direct = await provider("probe", { runtimeRoot: root, instanceKey: "probe::tauri", resourceContext });
assert.deepEqual(result, { ready: true, error: null });
assert.equal(direct.ready, result.ready);
assert.equal(direct.error, null);
if (windows) {
  let calls = 0;
  const unexpected = async () => { calls++; throw new Error("Unexpected driver access"); };
  const adapter = createTauriServiceAdapter(Object.assign(unexpected, { raw: unexpected }));
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-control-"));
  try {
    for (const action of ["start", "computer", "capture", "nativeTool"]) {
      assert.ok(adapter.supports(action, "tauri"));
      await assert.rejects(adapter.execute({
        ...request, action, runtimeRoot, runDirectory: join(runtimeRoot, "unused"),
        runId: "probe::tauri", workspace: root, serviceId: "tauri", resourceContext,
      }), action === "start" ? /resource Host context is missing/ : /private Host session/);
    }
    assert.equal(calls, 0);
  } finally {
    rmSync(runtimeRoot, { recursive: true, force: true });
  }
}
console.log("Verified pinned native SDK", native.version, target, files);
