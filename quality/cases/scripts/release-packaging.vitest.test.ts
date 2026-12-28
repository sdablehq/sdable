import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "vitest";
import { extractChangelogSection } from "../../../tooling/build/src/release/changelog.ts";
import { BUILD_CONFIGURATION_FILE_ENV, type ApplicationBuildContext } from "../../../tooling/build/src/application-build-context.ts";
import { releasePackagingFixture } from "../../fixtures/native/release-packaging.ts";

function buildContext(write: (name: string, contents?: string | Uint8Array) => string): { path: string; tauri: unknown } {
  const hostConfigurationFile = write("host.json", JSON.stringify({ schemaVersion: 1, environment: "test" }));
  const tauri = {
    bundle: { createUpdaterArtifacts: false },
    plugins: { updater: { pubkey: "fixture-public-key", endpoints: [], dangerousInsecureTransportProtocol: false } },
  };
  const tauriConfigurationFile = write("tauri.json", JSON.stringify(tauri));
  const context = {
    schemaVersion: 1,
    environment: "test",
    inputDigest: "b".repeat(64),
    hostConfigurationFile,
    tauriConfigurationFile,
    configuration: {
      updater: { enabled: false },
      publishing: { updater: { artifactBaseUrl: "http://127.0.0.1:43180/app/" } },
    },
    tauriConfiguration: tauri,
  } as unknown as ApplicationBuildContext;
  return { path: write("build-context.json", JSON.stringify(context)), tauri };
}

test("App manifest rejects same-basename architectures before writing output", { timeout: 30_000 }, t => {
  const { root, write } = releasePackagingFixture(t);
  const signature = Buffer.from("untrusted comment: fixture signature").toString("base64");
  for (const name of ["arm/Sdable.app.tar.gz", "intel/Sdable.app.tar.gz", "intel/Sdable-intel.app.tar.gz"]) {
    write(name, "fixture archive"); write(`${name}.sig`, signature);
  }
  const output = join(root, "latest.json");
  const context = buildContext(write);
  const run = (intel: string) => spawnSync(process.execPath, [resolve("apps/desktop/scripts/prepare-app-update-manifest.ts"), "0.0.1", output, `darwin-aarch64=${join(root, "arm/Sdable.app.tar.gz")}`, `darwin-x86_64=${join(root, intel)}`], { encoding: "utf8", env: { ...process.env, [BUILD_CONFIGURATION_FILE_ENV]: context.path } });
  const conflict = run("intel/Sdable.app.tar.gz");
  assert.notEqual(conflict.status, 0);
  assert.match(conflict.stderr, /Duplicate release asset filename/);
  assert.equal(existsSync(output), false);
  const distinct = run("intel/Sdable-intel.app.tar.gz");
  assert.equal(distinct.status, 0, distinct.stderr);
  const manifest = JSON.parse(readFileSync(output, "utf8")) as { platforms: Record<string, { url: string }> };
  assert.deepEqual(new Set(Object.values(manifest.platforms).map(platform => platform.url)), new Set([
    "http://127.0.0.1:43180/app/v0.0.1/Sdable.app.tar.gz",
    "http://127.0.0.1:43180/app/v0.0.1/Sdable-intel.app.tar.gz",
  ]));
});

test("App update overlay comes from the selected validated configuration", { timeout: 30_000 }, async t => {
  const { root, write } = releasePackagingFixture(t);
  const output = join(root, "updater.json");
  const context = buildContext(write);
  const result = spawnSync(process.execPath, [resolve("apps/desktop/scripts/prepare-app-update-config.ts"), output], { encoding: "utf8", env: { ...process.env, [BUILD_CONFIGURATION_FILE_ENV]: context.path } });
  assert.equal(result.status, 0, result.stderr);
  const config = JSON.parse(readFileSync(output, "utf8"));
  assert.deepEqual(config, context.tauri);
});

test("production manifest resolves the App root and uses the exact finalized notes", { timeout: 30_000 }, t => {
  const { root, write } = releasePackagingFixture(t);
  const version = readFileSync(resolve("apps/desktop/version.txt"), "utf8").trim();
  const archive = write("Sdable.app.tar.gz", "fixture");
  write("Sdable.app.tar.gz.sig", Buffer.from("untrusted comment: fixture signature").toString("base64"));
  const output = join(root, "latest.json");
  const env = {...process.env};
  delete env[BUILD_CONFIGURATION_FILE_ENV];
  const result = spawnSync(process.execPath, [resolve("apps/desktop/scripts/prepare-app-update-manifest.ts"),
    "--env", "production", version, output, "darwin-aarch64=" + archive], { encoding: "utf8", env });
  assert.equal(result.status, 0, result.stderr);
  const manifest = JSON.parse(readFileSync(output, "utf8"));
  assert.equal(manifest.version, version);
  assert.match(manifest.notes, /### English/);
  assert.equal(manifest.notes, extractChangelogSection(readFileSync(resolve("apps/desktop/CHANGELOG.md"), "utf8"), version));
  assert.equal(manifest.platforms["darwin-aarch64"].url, "https://github.com/sdablehq/sdable/releases/download/v" + version + "/Sdable.app.tar.gz");
});
