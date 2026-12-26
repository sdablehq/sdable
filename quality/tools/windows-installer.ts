import { excludeEmbeddedComponents } from "../../tooling/build/src/component-materials.ts";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { writeFileSync, unlinkSync, existsSync, mkdtempSync, readFileSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { inspectNsisPayload, verifyX64Image } from "../../tooling/build/src/windows-release.ts";
import { inspectGitRuntime, readGitDistribution } from "../../tooling/build/src/git-runtime.ts";

if (process.platform !== "win32" || process.arch !== "x64" ||
    process.env.GITHUB_ACTIONS !== "true" || process.env.RUNNER_ENVIRONMENT !== "github-hosted") {
  throw new Error("Installation smoke test requires an isolated GitHub-hosted Windows x64 runner");
}
const folder = resolve("target/debug/bundle/nsis");
const installers = readdirSync(folder).filter(name => name.endsWith("_x64-setup.exe"));
assert.equal(installers.length, 1);
const destination = join(mkdtempSync(join(tmpdir(), "sdable-install-")), "app");
const uninstaller = join(destination, "uninstall.exe");
const binary = join(destination, "sdable-desktop.exe");
const appData = process.env.APPDATA;
assert.ok(appData);
const { identifier } = JSON.parse(readFileSync("apps/desktop/host/tauri.conf.json", "utf8"));
const sentinel = randomUUID();
const data = join(appData, identifier, "retention-" + sentinel + ".txt");
assert.ok(statSync(join(appData, identifier)).isDirectory(), "Expected the first successful desktop startup");
writeFileSync(data, sentinel, { flag: "wx" });
const options = { windowsHide: true, timeout: 120000, stdio: "ignore" as const };
execFileSync(join(folder, installers[0]!), ["/S", "/D=" + destination], options);
try {
  for (const file of ["sdable-desktop.exe", "uninstall.exe", "openspec/openspec-bundle.json",
    "sdable-mcp-host.mjs", "sdable-acp-bridge.mjs", "sdable-cursor-sdk.mjs"]) {
    assert.ok(statSync(join(destination, file)).isFile(), file);
  }
  excludeEmbeddedComponents(readdirSync(destination, { recursive: true, encoding: "utf8" }));
  const header = readFileSync(binary);
  verifyX64Image(header);
  inspectNsisPayload(join(folder, installers[0]!), path => assert.ok(header.equals(readFileSync(path))));
  const pe = header.readUInt32LE(0x3c);
  assert.equal(header.readUInt32LE(pe), 0x4550);
  assert.equal(header.readUInt16LE(pe + 4), 0x8664);
  await inspectGitRuntime(join(destination, "git"), { distribution: readGitDistribution(process.cwd()) });
  execFileSync(process.execPath, ["quality/tools/desktop-startup.ts", binary], {
    ...options, stdio: "inherit",
  });
} finally {
  if (existsSync(uninstaller)) execFileSync(uninstaller, ["/S"], options);
}
for (let i = 0; i < 120 && existsSync(binary); i++) await delay(250);
assert.equal(readFileSync(data, "utf8"), sentinel, "Uninstall removed existing user data");
unlinkSync(data);
assert.ok(!existsSync(binary), "Uninstall left the desktop binary behind");
console.log("Verified unsigned Windows x64 installer, bundled resources, WebView reopen, uninstall and user data retention");
