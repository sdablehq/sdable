import { setInterval as interval } from "node:timers/promises";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync } from "node:fs";
import { dirname, basename, join, relative, resolve, sep, isAbsolute } from "node:path";
import { randomUUID } from "node:crypto";
import { stopTree, groupAlive } from "../runner/process-tree.ts";
import { appendHandlingError, errorDiagnostics } from "@sdable/node-operations/error-diagnostics";
import { withBuildOwner } from "@sdable/build-tools/build-cache";
import { publishBytes } from "@sdable/node-operations/publication";

export const browserOwner = "browser-chromium" as const;
export const browserDescriptorEnv = "SDABLE_TEST_BROWSER_DESCRIPTOR";
function playwrightVersion(root: string): string {
  const declared = JSON.parse(readFileSync(join(root, "quality/package.json"), "utf8")).devDependencies.playwright;
  if (typeof declared !== "string" || !/^\d+\.\d+\.\d+$/.test(declared)) throw new Error("browser-chromium requires an exact quality Playwright dependency");
  for (const name of ["playwright", "playwright-core", "@playwright/test"]) {
    const installed = JSON.parse(readFileSync(join(root, "quality/node_modules", name, "package.json"), "utf8")).version;
    if (installed !== declared) throw new Error(`browser-chromium package version mismatch: ${name} expected ${declared}, found ${installed}`);
  }
  return declared;
}
export interface BrowserMaterial {
  owner: typeof browserOwner;
  packageVersion: string;
  browsersPath: string;
  directories: string[];
}
export interface PreparedBrowser { roots: string[]; descriptorPath: string }
export class BrowserMaterialPreparationError extends Error {
  readonly code: "material_input_failed" | "material_input_cancelled";
  readonly data: { owner: typeof browserOwner; stage: string };
  constructor(stage: string, cause: unknown) {
    super(cause instanceof Error ? cause.message : "Browser material preparation failed", { cause });
    const cancelled = cause instanceof Error && cause.name === "AbortError";
    this.name = cancelled ? "AbortError" : "BrowserMaterialPreparationError";
    this.code = cancelled ? "material_input_cancelled" : "material_input_failed";
    this.data = { owner: browserOwner, stage };
  }
}
const aborted = (signal?: AbortSignal) => { if (signal?.aborted) throw new DOMException("Material preparation cancelled", "AbortError"); };

export function rejectLegacyBrowserEnvironment(env: NodeJS.ProcessEnv) {
  for (const key of ["SDABLE_TEST_BROWSER_PATH", "SDABLE_TEST_BROWSER", "PLAYWRIGHT_CHANNEL"]) {
    if (env[key] !== undefined) throw new Error(`Retired browser configuration: ${key}; use browser-chromium material owner`);
  }
}

export async function browserPreparationCommand(command: string, args: string[], root: string, env: NodeJS.ProcessEnv, signal?: AbortSignal): Promise<string> {
  aborted(signal);
  const child = spawn(command, args, { cwd: root, env, detached: process.platform !== "win32", stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "", stderr = "";
  let force: NodeJS.Timeout | undefined, deadline: NodeJS.Timeout | undefined;
  let rejectPending: (error: unknown) => void = () => {};
  const commandFailure = () => signal?.aborted
    ? new DOMException("Material preparation cancelled", "AbortError")
    : child.exitCode !== null && child.exitCode !== 0
      ? Object.assign(new Error(`Material preparation exited ${child.exitCode}: ${stderr}`), { exitCode: child.exitCode }) : undefined;
  const cleanupFailure = () => Object.assign(new Error("Material preparation process-group or stdio cleanup unconfirmed"), { code: "material_preparation_cleanup_unconfirmed" });
  const terminate = () => {
    stopTree(child);
    force ??= setTimeout(() => stopTree(child, "SIGKILL"), 1000);
    force.unref?.();
    deadline ??= setTimeout(() => {
      const primary = commandFailure(), cleanup = cleanupFailure();
      rejectPending(primary ? appendHandlingError(primary, cleanup) : cleanup);
      child.stdout.destroy();
      child.stderr.destroy();
    }, 2200);
    deadline.unref?.();
  };
  child.stdout.on("data", bytes => { stdout += bytes.toString(); });
  child.stderr.on("data", bytes => { stderr = (stderr + bytes.toString()).slice(-16384); });
  child.once("exit", terminate);
  const closed = new Promise<number | null>((done, fail) => {
    rejectPending = fail;
    child.once("error", fail);
    child.once("close", done);
  });
  signal?.addEventListener("abort", terminate, { once: true });
  if (signal?.aborted) terminate();
  let code: number | null;
  try {
    code = await closed;
    if (groupAlive(child.pid)) {
      stopTree(child, "SIGKILL");
      if (groupAlive(child.pid)) {
        const waitSignal = AbortSignal.timeout(1000);
        try {
          for await (const _tick of interval(25, undefined, { signal: waitSignal })) {
            if (!groupAlive(child.pid)) break;
          }
        } catch (error) {
          if (!(error instanceof Error && error.name === "AbortError" && waitSignal.aborted && error.cause === waitSignal.reason)) throw error;
        }
      }
      if (groupAlive(child.pid)) {
        const primary = commandFailure(), cleanup = cleanupFailure();
        throw primary ? appendHandlingError(primary, cleanup) : cleanup;
      }
    }
  } finally {
    signal?.removeEventListener("abort", terminate);
    child.removeListener("exit", terminate);
    if (force) clearTimeout(force);
    if (deadline) clearTimeout(deadline);
  }
  aborted(signal);
  if (code !== 0) throw Object.assign(new Error(`Material preparation exited ${code}: ${stderr}`), { exitCode: code });
  return stdout;
}

export function completeBrowserSet(names: unknown, platform: NodeJS.Platform = process.platform): boolean {
  const required = new Set(["chromium", "chromium_headless_shell", "ffmpeg"]);
  if (platform === "win32") required.add("winldd");
  if (!Array.isArray(names) || names.length !== required.size) return false;
  for (const name of names) {
    const match = typeof name === "string" && /^([a-z_]+)-\d+$/.exec(name);
    if (!match || !required.delete(match[1]!)) return false;
  }
  return required.size === 0;
}

export function chromiumInstallLocations(output: string): string[] {
  const lines = output.split(/\r?\n/).filter(line => /^\s*Install location:/.test(line));
  const locations = lines.map(line => line.replace(/^\s*Install location:\s*/, "").trim());
  if (!completeBrowserSet(locations.map(file => basename(file))) ||
      locations.some(file => !isAbsolute(file)) || new Set(locations.map(dirname)).size !== 1) {
    throw new Error("Unsupported Playwright chromium install --dry-run output; complete closure was not identified");
  }
  return locations;
}

export async function prepareChromium(root: string, options: { signal?: AbortSignal; env?: NodeJS.ProcessEnv } = {}): Promise<PreparedBrowser> {
  const progress = { stage: "identity" };
  try { return await prepareChromiumMaterial(root, options, progress); }
  catch (error) { throw new BrowserMaterialPreparationError(progress.stage, error); }
}
async function prepareChromiumMaterial(root: string, { signal, env = process.env }: { signal?: AbortSignal; env?: NodeJS.ProcessEnv }, progress: { stage: string }): Promise<PreparedBrowser> {
  root = resolve(root);
  rejectLegacyBrowserEnvironment(env);
  const version = playwrightVersion(root);
  const cli = join(root, "quality/node_modules/playwright-core/cli.js");
  progress.stage = "closure";
  const locations = chromiumInstallLocations(await browserPreparationCommand(process.execPath, [cli, "install", "--dry-run", "chromium"], root, env, signal));
  const parent = join(root, ".runtime/test-inputs");
  mkdirSync(parent, { recursive: true });
  const id = randomUUID();
  const staging = join(parent, `${id}.preparing`);
  const destination = join(parent, id);
  const browsers = join(staging, browserOwner);
  try {
    mkdirSync(browsers, { recursive: true });
    progress.stage = "stage";
    for (const location of locations) {
      aborted(signal);
      if (!existsSync(join(location, "INSTALLATION_COMPLETE"))) continue;
      // Let Playwright install into the private staging root when cloning is unavailable.
      if (process.platform !== "darwin") continue;
      await browserPreparationCommand("cp", ["-c", "-R", location, join(browsers, basename(location))], root, env, signal);
    }
    progress.stage = "install";
    const installEnv = { ...env, PLAYWRIGHT_BROWSERS_PATH: browsers };
    await browserPreparationCommand(process.execPath, [cli, "install", "chromium"], root, installEnv, signal);
    for (const location of locations) {
      const directory = join(browsers, basename(location));
      if (!statSync(directory).isDirectory() || !existsSync(join(directory, "INSTALLATION_COMPLETE"))) throw new Error(`Incomplete browser material: ${basename(location)}`);
    }
    aborted(signal);
    progress.stage = "publication";
    renameSync(staging, destination);
    const relativeRoot = relative(root, destination);
    const descriptorPath = join(relativeRoot, `${browserOwner}.json`);
    const descriptor: BrowserMaterial = { owner: browserOwner, packageVersion: version, browsersPath: join(relativeRoot, browserOwner), directories: locations.map(file => basename(file)) };
    const publish = () => publishBytes(join(root, descriptorPath), `${JSON.stringify(descriptor)}\n`, { mode: "createNew" });
    if (process.platform === "win32") await withBuildOwner(join(root, descriptorPath), publish);
    else publish();
    return { roots: [join(relativeRoot, browserOwner)], descriptorPath };
  } catch (error) {
    const diagnostic = errorDiagnostics(error);
    if (diagnostic.code === "material_preparation_cleanup_unconfirmed" || diagnostic.handlingErrors?.some(item => item.code === "material_preparation_cleanup_unconfirmed")) {
      throw appendHandlingError(error, Object.assign(new Error("Preserved preparation material because process cleanup is unconfirmed"), { data: { staging, destination } }));
    }
    let failure = error;
    for (const directory of [staging, destination]) {
      try { rmSync(directory, { recursive: true, force: true }); }
      catch (cleanup) { failure = appendHandlingError(failure, cleanup); }
    }
    throw failure;
  }
}

export function readChromiumMaterial(root: string, descriptorPath: string): BrowserMaterial {
  root = realpathSync(root);
  const inside = (file: string) => {
    const absolute = realpathSync(resolve(root, file));
    if (!absolute.startsWith(`${root}${sep}`)) throw new Error("Browser material escapes selected source");
    return absolute;
  };
  const descriptor: BrowserMaterial = JSON.parse(readFileSync(inside(descriptorPath), "utf8"));
  if (descriptor.owner !== browserOwner || descriptor.packageVersion !== playwrightVersion(root) || !completeBrowserSet(descriptor.directories) ||
      isAbsolute(descriptor.browsersPath) || descriptor.browsersPath.split(/[\\/]/).includes("..") ||
      !descriptor.browsersPath.startsWith(join(".runtime", "test-inputs") + sep)) throw new Error("Invalid browser-chromium material descriptor");
  const browsers = inside(descriptor.browsersPath);
  for (const directory of descriptor.directories) {
    if (!existsSync(join(inside(join(browsers, directory)), "INSTALLATION_COMPLETE"))) throw new Error(`Incomplete browser material: ${directory}`);
  }
  return descriptor;
}

export function chromiumEnvironment(root: string, descriptorPath: string, env: NodeJS.ProcessEnv = process.env): NodeJS.ProcessEnv {
  rejectLegacyBrowserEnvironment(env);
  const descriptor = readChromiumMaterial(root, descriptorPath);
  return { ...env, [browserDescriptorEnv]: resolve(root, descriptorPath), PLAYWRIGHT_BROWSERS_PATH: resolve(root, descriptor.browsersPath) };
}

export async function ensureChromium(root: string, env: NodeJS.ProcessEnv = process.env, options: { signal?: AbortSignal } = {}): Promise<BrowserMaterial> {
  rejectLegacyBrowserEnvironment(env);
  let descriptor = env[browserDescriptorEnv];
  if (!descriptor) {
    if (env.SDABLE_TEST_FROZEN_SOURCE) throw new Error("Frozen execution requires browser-chromium material descriptor");
    descriptor = (await prepareChromium(root, { env, ...options })).descriptorPath;
  }
  Object.assign(process.env, chromiumEnvironment(root, descriptor, env));
  return readChromiumMaterial(root, descriptor);
}
