import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import { inspectPackagedSdableGovernance } from "@sdable/build-tools/openspec-governance";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { writePreviewMaterials } from "@sdable/build-tools/preview-materials";
import { stagePreviewTauriRuntime } from "../../previews/tauri/scripts/stage-preview-tauri.ts";
import { signCuaSdkNativeLibraries } from "../../previews/tauri/scripts/stage-cua-sdk.ts";
import { debugFrontendEnvironment } from "../../apps/desktop/scripts/frontend-output.ts";
import {
  APPLICATION_CONFIGURATION_FILE_ENV, BUILD_CONFIGURATION_DIGEST_ENV, BUILD_CONFIGURATION_FILE_ENV,
  buildContextEnvironment, resolveApplicationBuildContext,
} from "../../tooling/build/src/application-build-context.ts";
import { inspectManagedOpenSpecRuntime } from "../material-inputs/runtime-material.ts";

function run(file: string, args: string[], source: string, timeout: number, env: NodeJS.ProcessEnv = {}, logPath?: string) {
  const result = spawnSync(file, args, {
    cwd: source, encoding: "utf8", timeout, maxBuffer: 16 * 1024 * 1024,
    env: { ...process.env, VITE_SDABLE_TEST_AUTOMATION: "1", ...env },
  });
  if (logPath) writeFileSync(logPath, JSON.stringify({ file, args, cwd: source, status: result.status,
    error: result.error?.message ?? null, stdout: result.stdout, stderr: result.stderr }, null, 2) + "\n");
  if (result.error || result.status !== 0) {
    throw new Error(`${file} ${args.join(" ")} failed: ${result.error?.message ?? result.stderr ?? result.stdout ?? result.status}`);
  }
}

function beneath(path: string, parent: string) {
  const canonical = (value: string): string => {
    const absolute = resolve(value);
    return existsSync(absolute) ? realpathSync(absolute) : join(canonical(dirname(absolute)), basename(absolute));
  };
  assert.ok(canonical(path).startsWith(`${canonical(parent)}/`), `${path} escaped ${parent}`);
}

export function inspectNativeBundleResources(executable: string, evidenceRoot: string) {
  const contents = dirname(dirname(executable));
  const directory = join(contents, "Resources");
  let resolved = null;
  let resolutionError = null;
  try { resolved = realpathSync(directory); }
  catch (error) { resolutionError = String(error); }
  const openSpecRuntime = inspectManagedOpenSpecRuntime(join(directory, "openspec"));
  const governance = inspectPackagedSdableGovernance(join(directory, "openspec/package/schemas"));
  const required = ["prompts/manifest.json", "sdable-mcp-host.mjs", "sdable-acp-bridge.mjs", "sdable-cursor-sdk.mjs", "cursor-sdk/manifest.json", openSpecRuntime.cliEntry, "openspec/package/package.json", "openspec/openspec-bundle.json", "third-party-notices/index.json", "git/bin/git", "git/libexec/git-core/git"];
  const entries = required.map(relativePath => {
    const path = join(directory, relativePath);
    try { const file = statSync(path); return { relativePath, regularFile: file.isFile(), sizeBytes: file.size }; }
    catch (error) { return { relativePath, regularFile: false, error: String(error) }; }
  });
  writeFileSync(join(evidenceRoot, "bundle-resources.json"), `${JSON.stringify({ executable, resourcesDirectory: directory, canonicalResourcesDirectory: resolved, resolutionError, governance, entries }, null, 2)}\n`);
  assert.ok(resolved, `Packaged Contents/Resources is inaccessible: ${resolutionError}`);
  beneath(resolved, realpathSync(contents));
  assert.ok(entries.every(entry => entry.regularFile), "Packaged Contents/Resources lacks required files; inspect bundle-resources.json before native startup");
}

export async function prepareNativeProviderBundle({ root, source, providerBundle }: {
  root: string; source: string; providerBundle: string;
}) {
  await stagePreviewTauriRuntime(providerBundle, { sourceRoot: source });
  const helper = process.env.SDABLE_BUNDLE_WRITER_LOCK ?? join(root, "target/debug/bundle-writer-lock");
  assert.ok(existsSync(helper), `Native writer-lease helper is missing: ${helper}`);
  cpSync(helper, join(providerBundle, "service-bundle/bundle-writer-lock"));
  const preview = join(providerBundle, "preview-tauri");
  const nativeBuild = `${providerBundle}-native-build`;
  run("swift", ["build", "--package-path", join(source, "previews/tauri/native"),
    "--scratch-path", nativeBuild, "--configuration", "release", "--product", "process-path"], source, 120_000);
  cpSync(join(nativeBuild, "release/process-path"), join(preview, "process-path"));
  cpSync(join(source, "packages/preview-contracts/src/native-tools.json"), join(preview, "native-tools.json"));
  await signCuaSdkNativeLibraries(preview, "-");
  await writePreviewMaterials(providerBundle, "tauri", "preview-tauri/provider.mjs");
  return join(preview, "provider.mjs");
}

export async function prepareNativePackagedApp({ root, temporary, source, cargoTarget, configPath, identifier, productName, providerBundle, phase, sourceSetup, features = [] }: { root: string; temporary: string; source: string; cargoTarget: string; configPath: string; identifier: string; productName: string; providerBundle?: string; phase: (phase: string) => void; sourceSetup?: (source: string) => void; features?: string[] }) {
  phase("isolated-source");
  mkdirSync(source, { recursive: true });
  run("/usr/bin/rsync", ["-a", "--delete", "--exclude=/.git", "--exclude=/target", "--exclude=/.runtime",
    "--exclude=/dist", "--exclude=.test-results", "--exclude=/apps/desktop/.runtime", "--exclude=/apps/desktop/dist",
    "--exclude=/prototypes/*/dist", "--exclude=/previews/*/.runtime", "--exclude=/previews/*/native/.build",
    "--exclude=/.pnpm-store", "--exclude=/.sdable", "--exclude=/.sdable-state", "--exclude=/.worktrees",
    "--exclude=/node_modules/.pnpm", `${root}/`, `${source}/`], temporary, 180_000);
  run("/bin/cp", ["-c", "-R", join(root, "node_modules/.pnpm"), join(source, "node_modules/.pnpm")], temporary, 180_000);
  sourceSetup?.(source);
  const runtimeStage = join(source, "apps/desktop/.runtime");
  if (!existsSync(runtimeStage)) mkdirSync(runtimeStage);
  assert.ok(lstatSync(runtimeStage).isDirectory() && !lstatSync(runtimeStage).isSymbolicLink(),
    "isolated build staging must be a real temporary directory");
  const installedOpenSpec = join(root, productMaterialFromEnvironment("openspec-runtime", process.env, root).paths.openspec!);
  assert.ok(existsSync(installedOpenSpec), `Packaged OpenSpec resources are unavailable: ${installedOpenSpec}`);
  if (!existsSync(join(runtimeStage, "openspec"))) cpSync(installedOpenSpec, join(runtimeStage, "openspec"), { recursive: true, dereference: true });
  if (providerBundle) await prepareNativeProviderBundle({ root, source, providerBundle });
  const tauriConfigPath = join(source, "apps/desktop/host/tauri.conf.json");
  const tauriConfig = JSON.parse(readFileSync(tauriConfigPath, "utf8"));
  delete tauriConfig.build.beforeBuildCommand;
  writeFileSync(tauriConfigPath, `${JSON.stringify(tauriConfig, null, 2)}\n`);
  phase("isolated-build");
  const isolatedParent = { ...process.env };
  for (const name of [BUILD_CONFIGURATION_FILE_ENV, BUILD_CONFIGURATION_DIGEST_ENV, APPLICATION_CONFIGURATION_FILE_ENV]) {
    delete isolatedParent[name];
  }
  const { resolved } = await resolveApplicationBuildContext({
    repositoryRoot: source, args: ["--env", "test"], parentEnvironment: isolatedParent,
  });
  const buildEnvironment = buildContextEnvironment(isolatedParent, resolved);
  run(process.execPath, ["apps/desktop/scripts/build-app-runtime.ts"], source, 15 * 60_000, buildEnvironment, join(temporary, "build-runtime.log.json"));
  run(process.execPath, ["quality/typecheck.ts"], source, 10 * 60_000, buildEnvironment, join(temporary, "build-typecheck.log.json"));
  run(process.execPath, ["apps/desktop/scripts/build-frontend.ts"], source, 10 * 60_000, { ...buildEnvironment, [debugFrontendEnvironment]: "1" }, join(temporary, "build-frontend.log.json"));
  writeFileSync(configPath, `${JSON.stringify({ identifier, productName }, null, 2)}\n`);
  run(process.execPath, ["apps/desktop/scripts/package-tauri.ts", "app-debug", ...(features.length ? ["--features", features.join(",")] : []), "--config", configPath, "--ci"], source, 30 * 60_000, { ...buildEnvironment, CARGO_TARGET_DIR: cargoTarget }, join(temporary, "build-tauri.log.json"));
  // Tauri rejects an executable path through a symlink on macOS (including /var).
  const executable = join(realpathSync(cargoTarget), "debug/bundle/macos", `${productName}.app`, "Contents/MacOS/sdable-desktop");
  assert.ok(existsSync(executable), `Packaged native executable is missing: ${executable}`);
  inspectNativeBundleResources(executable, temporary);
  return executable;
}
