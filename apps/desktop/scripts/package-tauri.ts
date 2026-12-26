import { nativeBuildTarget } from "../../../tooling/build/src/desktop-target.ts";
import { spawnSync } from "node:child_process";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { applicationBuildContextFromEnvironment } from "../../../tooling/build/src/application-build-context.ts";
import { signingConfiguration, verifyWindowsInstaller } from "../../../tooling/build/src/windows-release.ts";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const productRoot = fileURLToPath(new URL("..", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
import { timeBuildStep } from "../../../tooling/build/src/build-step-timing.ts";
import {
  finalizeApplicationBundle,
  installerImages,
  patchInstallerImage,
  resolveProductName,
} from "../../../tooling/build/src/finalize-app-bundle.ts";

const [mode, ...options] = process.argv.slice(2);
if (mode !== undefined && mode !== "app" && mode !== "dmg" && mode !== "app-debug") {
  console.error(`unsupported Tauri bundle: ${mode}`);
  process.exit(2);
}
const debug = mode === "app-debug";
const windows = nativeBuildTarget().nodeOS === "win32";
if (windows && mode === "dmg") throw new Error("Creating a DMG requires macOS");
const bundle = windows ? "nsis" : debug ? "app" : mode === "dmg" ? "app,dmg" : mode;

const tauriEnv = { ...process.env };
delete tauriEnv.SDABLE_PACKAGE_TAURI_STRICT_NOTICES;
if (!debug && process.env.SDABLE_RELEASE_NOTICES === "1") tauriEnv.SDABLE_PACKAGE_TAURI_STRICT_NOTICES = "1";

const ci = (process.env.CI ?? "").trim().toLowerCase();
const isCI = ci !== "" && ci !== "0" && ci !== "false";
const hasIncrementalOverride = [
  "CARGO_PROFILE_RELEASE_INCREMENTAL",
  "CARGO_BUILD_INCREMENTAL",
  "CARGO_INCREMENTAL",
].some(name => Object.hasOwn(tauriEnv, name));
if (!debug && !isCI && process.env.SDABLE_RELEASE_NOTICES !== "1" && !hasIncrementalOverride) {
  tauriEnv.CARGO_PROFILE_RELEASE_INCREMENTAL = "true";
  if (!Object.hasOwn(tauriEnv, "CARGO_PROFILE_RELEASE_CODEGEN_UNITS")) {
    tauriEnv.CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16";
  }
}

const buildArgs = [join(productRoot, "scripts/tauri.ts"), "build"];
const signedWindowsRelease = windows && !debug && applicationBuildContextFromEnvironment().context.environment === "production";
if (signedWindowsRelease) {
  const config = { bundle: { windows: signingConfiguration(tauriEnv) } };
  buildArgs.push("--config", JSON.stringify(config));
}
if (debug) buildArgs.push("--debug");
if (bundle) buildArgs.push("--bundles", bundle);
if (debug) buildArgs.push(...options);
if (process.env.SDABLE_CARGO_TIMINGS === "1") buildArgs.push("--", "--timings");

const steps: [string, string[]][] = [["Tauri build", buildArgs]];
if (!debug && !windows) steps.push(["bundle check", ["tooling/build/src/check-tauri-bundle.ts"]]);

for (const [label, args] of steps) {
  const command = process.execPath;
  console.log(`\n$ ${command} ${args.map((value, index) => args[index - 1] === "--config" ? "[configuration]" : value).join(" ")}`);
  const result = await timeBuildStep(label, () => spawnSync(command, args, {
    cwd: repositoryRoot,
    env: tauriEnv,
    stdio: "inherit",
  }));
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
  if (label === "Tauri build") {
    const productName = resolveProductName(repositoryRoot, productRoot, options);
    const targetRoot = resolve(repositoryRoot, process.env.CARGO_TARGET_DIR ?? "target", process.env.CARGO_BUILD_TARGET ?? "");
    const profile = debug ? "debug" : "release";
    if (windows) {
      const { readdirSync, statSync } = await import("node:fs");
      const folder = join(targetRoot, profile, "bundle", "nsis");
      const installers = readdirSync(folder).filter(name => name.startsWith(productName + "_") && name.endsWith("_x64-setup.exe"));
      if (installers.length !== 1 || !statSync(join(folder, installers[0]!)).isFile()) {
        throw new Error("Expected one Windows x64 NSIS installer");
      }
      if (signedWindowsRelease) {
        const { version } = JSON.parse(readFileSync(join(productRoot, "host/tauri.conf.json"), "utf8"));
        verifyWindowsInstaller(join(folder, installers[0]!), version);
      }
      continue;
    }
    const application = join(targetRoot, profile, "bundle", "macos", `${productName}.app`);
    if (!existsSync(application)) throw new Error(`Tauri bundle is missing: ${application}`);
    await timeBuildStep("managed Git", async () =>
      finalizeApplicationBundle(application, join(productRoot, ".runtime", "git"), join(productRoot, "host", "Entitlements.plist")));
    for (const image of mode === "app" ? [] : installerImages(targetRoot, profile, productName)) {
      await timeBuildStep("installer image", async () => patchInstallerImage(image, application, productName));
    }
  }
}
