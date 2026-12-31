import { existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { installGitRuntime, resolveSigningIdentity, signApplicationBundle, signGitRuntime } from "./install-git-runtime.ts";

export function resolveProductName(repositoryRoot: string, productRoot: string, options: readonly string[]): string {
  const base = JSON.parse(
    readFileSync(join(productRoot, "host/tauri.conf.json"), "utf8"),
  ) as { productName?: string };
  for (let index = 0; index < options.length; index++) {
    if (options[index] !== "--config") continue;
    const value = options[index + 1];
    if (!value) continue;
    const overlay = value.trim().startsWith("{")
      ? JSON.parse(value) as { productName?: string }
      : JSON.parse(readFileSync(resolve(repositoryRoot, value), "utf8")) as { productName?: string };
    if (overlay.productName) return overlay.productName;
  }
  if (!base.productName) throw new Error("Application product name is not declared");
  return base.productName;
}

export function finalizeApplicationBundle(bundlePath: string, runtimeSource: string, entitlements: string): void {
  const resources = join(bundlePath, "Contents", "Resources");
  const destination = join(resources, "git");
  installGitRuntime(runtimeSource, destination);
  if (process.platform !== "darwin") {
    throw new Error("Managed Git application packaging requires macOS");
  }
  const identity = resolveSigningIdentity(bundlePath);
  signGitRuntime(destination, identity);
  signApplicationBundle(bundlePath, identity, entitlements);
}

export function installerImages(targetRoot: string, profile: string, productName: string): string[] {
  const directory = join(targetRoot, profile, "bundle", "dmg");
  if (!existsSync(directory)) return [];
  return readdirSync(directory)
    .filter(name => name.startsWith(`${productName}_`) && name.endsWith(".dmg"))
    .map(name => join(directory, name));
}

export function patchInstallerImage(image: string, bundlePath: string, productName: string): void {
  const temporary = mkdtempSync(join(tmpdir(), "sdable-installer-"));
  const writable = join(temporary, "writable.dmg");
  const mount = join(temporary, "mount");
  mkdirSync(mount);
  try {
    run("/usr/bin/hdiutil", ["convert", image, "-format", "UDRW", "-o", writable]);
    // Tauri sizes the initial image before the signed Git runtime is installed.
    // UDRW is uncompressed. Leave room for the tools and filesystem metadata.
    const sizeMiB = Math.ceil(statSync(writable).size / (1024 * 1024)) + 128;
    run("/usr/bin/hdiutil", ["resize", "-size", sizeMiB + "m", writable]);
    run("/usr/bin/hdiutil", ["attach", writable, "-nobrowse", "-noverify", "-mountpoint", mount]);
    try {
      const installed = join(mount, `${productName}.app`);
      rmSync(installed, { recursive: true, force: true });
      run("/usr/bin/ditto", [bundlePath, installed]);
      run("/usr/bin/codesign", ["--verify", "--strict", installed]);
      const runtime = join(installed, "Contents", "Resources", "git");
      if (!lstatSync(join(runtime, "bin", "git")).isFile() ||
          !lstatSync(join(runtime, "libexec", "git-core", "git-lfs")).isFile() ||
          !lstatSync(join(runtime, "libexec", "git-core", "git-add")).isSymbolicLink()) {
        throw new Error("Installer image is missing the managed Git runtime layout");
      }
    } finally {
      detach(mount);
    }
    const patched = join(temporary, "patched.dmg");
    run("/usr/bin/hdiutil", ["convert", writable, "-format", "UDZO", "-o", patched]);
    renameSync(patched, image);
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

function detach(mount: string): void {
  const result = spawnSync("/usr/bin/hdiutil", ["detach", mount], { encoding: "utf8" });
  if (result.status === 0) return;
  run("/usr/bin/hdiutil", ["detach", mount, "-force"]);
}

function run(command: string, args: string[]): void {
  const result = spawnSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  if (result.error || result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed: ${result.error?.message ?? result.stderr ?? result.status}`);
  }
}
