import { createHash } from "node:crypto";
import { cp, mkdir, readFile, realpath, rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import { dirname, join, relative, sep } from "node:path";

const packagesFor = (binding: string) => [
  { name: "@trycua/cua-driver", version: "0.28.2" },
  { name: binding, version: "0.28.2" },
  { name: "@ubjs/core", version: "0.31.0-3" },
  { name: "@ubjs/node", version: "0.31.0-3" },
] as const;

const ignoredDirectoryNames = new Set(["__tests__", "docs", "documentation", "examples", "test", "tests"]);

function isRuntimePackageFile(path: string): boolean {
  const segments = path.split(sep);
  const name = segments.at(-1) ?? "";
  if (segments.some(segment => ignoredDirectoryNames.has(segment))) return false;
  if (/^readme(?:\.|$)/i.test(name)) return false;
  return true;
}

async function installedPackageRoot(root: string, name: string): Promise<string> {
  const require = createRequire(join(root, "package.json"));
  const search = require.resolve.paths(name);
  if (!search) throw new Error(`Cannot resolve official CUA runtime package: ${name}`);
  for (const base of search) {
    const candidate = join(base, name);
    try {
      return await realpath(candidate);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
  }
  throw new Error(`Required official CUA runtime package is missing: ${name}`);
}

async function packageManifest(directory: string, expectedName: string, expectedVersion: string): Promise<Record<string, unknown>> {
  const manifest = JSON.parse(await readFile(join(directory, "package.json"), "utf8")) as Record<string, unknown>;
  if (manifest.name !== expectedName || manifest.version !== expectedVersion) {
    throw new Error(`Incompatible CUA runtime package ${expectedName}: expected ${expectedVersion}, found ${String(manifest.version)}`);
  }
  return manifest;
}

export async function stageCuaSdkRuntime(
  root: string,
  previewDirectory: string,
  { platform = `${process.platform}-${process.arch}` }: { platform?: string } = {},
): Promise<void> {
  const windows = platform === "win32-x64";
  if (!windows && platform !== "darwin-arm64") {
    throw new Error(`Official CUA SDK staging is unsupported on ${platform}`);
  }
  const binding = windows ? "@trycua/cua-driver-win32-x64-msvc" : "@trycua/cua-driver-darwin-arm64";
  const runtimePackages = packagesFor(binding);
  const manifest = windows ? "distribution.windows-x64.json" : "distribution.json";
  const distribution = JSON.parse(await readFile(join(root, "../../third-party/cua", manifest), "utf8"));
  if (windows && distribution.platform !== platform) throw new Error("Wrong CUA distribution target");
  if (distribution.version !== runtimePackages[0].version || runtimePackages[1].version !== distribution.version) {
    throw new Error(`Official CUA SDK version ${runtimePackages[0].version} does not match Host driver version ${String(distribution.version)}`);
  }

  const sdkRoot = await installedPackageRoot(root, "@trycua/cua-driver");
  const packageRoots = new Map<string, string>([["@trycua/cua-driver", sdkRoot]]);
  const manifests = new Map<string, Record<string, unknown>>();
  for (const expected of runtimePackages) {
    const source = packageRoots.get(expected.name) ?? await installedPackageRoot(sdkRoot, expected.name);
    manifests.set(expected.name, await packageManifest(source, expected.name, expected.version));
    packageRoots.set(expected.name, source);
  }

  const sdkManifest = manifests.get("@trycua/cua-driver")!;
  const sdkDependencies = sdkManifest.dependencies as Record<string, string> | undefined;
  const sdkOptional = sdkManifest.optionalDependencies as Record<string, string> | undefined;
  if (sdkDependencies?.["@ubjs/core"] !== "0.31.0-3" || sdkDependencies?.["@ubjs/node"] !== "0.31.0-3" ||
      sdkOptional?.[binding] !== "0.28.2") {
    throw new Error("Official CUA SDK dependency versions do not match the locked runtime closure");
  }

  const nodeModuleRoot = join(previewDirectory, "node_modules");
  await rm(join(nodeModuleRoot, "@trycua"), { recursive: true, force: true });
  await rm(join(nodeModuleRoot, "@ubjs"), { recursive: true, force: true });
  await mkdir(nodeModuleRoot, { recursive: true });
  for (const expected of runtimePackages) {
    const source = packageRoots.get(expected.name)!;
    const destination = join(nodeModuleRoot, expected.name);
    await mkdir(dirname(destination), { recursive: true });
    await cp(source, destination, {
      recursive: true,
      filter: entry => isRuntimePackageFile(relative(source, entry)),
    });
  }

  const nativePackage = join(nodeModuleRoot, binding);
  const nativeManifest = manifests.get(binding)!;
  if (!Array.isArray(nativeManifest.os) || !nativeManifest.os.includes(windows ? "win32" : "darwin") ||
      !Array.isArray(nativeManifest.cpu) || !nativeManifest.cpu.includes(windows ? "x64" : "arm64")) {
    throw new Error("Official CUA native package does not declare " + platform + " support");
  }
  for (const name of ["cua_driver_node_runtime.node", windows ? "cua_driver_sdk.dll" : "libcua_driver_sdk.dylib"]) {
    try {
      const bytes = await readFile(join(nativePackage, name));
      if (windows && createHash("sha256").update(bytes).digest("hex") !== distribution.files?.[name]) {
        throw new Error("CUA SDK differs from pinned Host archive: " + name);
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") throw new Error(`Official CUA native package is missing ${name}`);
      throw error;
    }
  }

  const licensePath = join(root, "../../third-party/cua/LICENSE.md");
  await cp(licensePath, join(nodeModuleRoot, "@trycua/cua-driver", "LICENSE.md"));
  const mplPath = join(root, "../../tooling/build/resources/licenses/66a3107d5ad6a058.txt");
  await cp(mplPath, join(nativePackage, "LICENSE-MPL-2.0.txt"));
  await cp(mplPath, join(nodeModuleRoot, "@ubjs/core", "LICENSE-MPL-2.0.txt"));
  await cp(mplPath, join(nodeModuleRoot, "@ubjs/node", "LICENSE-MPL-2.0.txt"));
}

export async function cuaSdkNativeLibraries(previewDirectory: string): Promise<string[]> {
  const nativePackage = join(previewDirectory, "node_modules/@trycua/cua-driver-darwin-arm64");
  return [join(nativePackage, "libcua_driver_sdk.dylib"), join(nativePackage, "cua_driver_node_runtime.node")];
}

export async function signCuaSdkNativeLibraries(previewDirectory: string, identity: string): Promise<void> {
  for (const library of await cuaSdkNativeLibraries(previewDirectory)) {
    const signed = spawnSync("/usr/bin/codesign", ["--force", "--sign", identity, library], { encoding: "utf8" });
    if (signed.error || signed.status !== 0) {
      throw new Error(signed.error?.message ?? signed.stderr ?? `Could not sign official CUA SDK library ${library}`);
    }
    const verified = spawnSync("/usr/bin/codesign", ["--verify", "--strict", library], { encoding: "utf8" });
    if (verified.error || verified.status !== 0) {
      throw new Error(verified.error?.message ?? verified.stderr ?? `Could not verify official CUA SDK library ${library}`);
    }
  }
}
