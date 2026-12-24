import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { open, lstat, readdir, readFile, readlink } from "node:fs/promises";
import { readFileSync as readFileSyncNode } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";

export interface GitLicenseText {
  readonly path: string;
  readonly sha256: string;
}

export interface GitDistribution {
  readonly schemaVersion: 1;
  readonly version: string;
  readonly platform: "darwin-arm64" | "win32-x64";
  readonly arch: "aarch64" | "x86_64";
  readonly minimumMacOS?: string;
  readonly runtimeSha256?: string;
  readonly directory: string;
  readonly entry: string;
  readonly execPath: string;
  readonly templates: string;
  readonly systemConfig: string;
  readonly url: string;
  readonly archiveBytes: number;
  readonly archiveSha256: string;
  readonly binarySha256: string;
  readonly license: string;
  readonly source: string;
  readonly packagingSource: string;
  readonly licenseTexts: readonly GitLicenseText[];
  readonly requiredEntries: readonly string[];
  readonly excludedEntries: readonly string[];
}

export interface GitRuntimeLayout {
  readonly root: string;
  readonly entry: string;
  readonly execPath: string;
  readonly templates: string;
  readonly systemConfig: string;
}

const digestPattern = /^[a-f0-9]{64}$/;
const versionPattern = /^\d+\.\d+\.\d+$/;
const machOMagics = new Set([0xfeedface, 0xfeedfacf, 0xcafebabe, 0xbebafeca, 0xcafebabf, 0xbfbafeca]);

export function gitDistributionPath(root: string, platform: string): string {
  if (platform === "win32-x64") return join(root, "third-party/git/distribution.windows-x64.json");
  if (platform === "darwin-arm64") return join(root, "third-party/git/distribution.json");
  throw new Error("Unsupported managed Git platform: " + platform);
}

export function readGitDistribution(root: string, platform = process.platform + "-" + process.arch): GitDistribution {
  const path = gitDistributionPath(root, platform);
  let text: string;
  try {
    text = readFileSyncNode(path, "utf8");
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) throw new Error(`Managed Git distribution is missing: ${path}`);
    throw error;
  }
  const distribution = JSON.parse(text) as GitDistribution;
  validateGitDistribution(distribution);
  if (platform !== distribution.platform) throw new Error("Managed Git platform mismatch");
  return distribution;
}

export function validateGitDistribution(distribution: GitDistribution): void {
  const paths = [
    distribution.directory,
    distribution.entry,
    distribution.execPath,
    distribution.templates,
    distribution.systemConfig,
    ...distribution.requiredEntries,
    ...distribution.excludedEntries,
  ];
  const mac = distribution.platform === "darwin-arm64" && distribution.arch === "aarch64" &&
    /^\d+\.\d+(?:\.\d+)?$/.test(distribution.minimumMacOS ?? "") && distribution.url.endsWith("-macOS-arm64.tar.gz");
  const windows = distribution.platform === "win32-x64" && distribution.arch === "x86_64" &&
    distribution.entry === "cmd/git.exe" && distribution.url.endsWith("-windows-x64.tar.gz") &&
    digestPattern.test(distribution.runtimeSha256 ?? "") && distribution.requiredEntries.includes("ucrt64/bin/git.exe");
  if (distribution.schemaVersion !== 1 || !(mac || windows) ||
      !versionPattern.test(distribution.version) ||
      !/^https:\/\/github\.com\/desktop\/dugite-native\/releases\/download\/v[^/]+\/[^/]+\.tar\.gz$/.test(distribution.url) ||
      !distribution.url.includes(`/download/v${distribution.version}/`) ||
      !distribution.url.includes(`-v${distribution.version}-`) ||
      !Number.isSafeInteger(distribution.archiveBytes) ||
      distribution.archiveBytes <= 0 ||
      !digestPattern.test(distribution.archiveSha256) ||
      !digestPattern.test(distribution.binarySha256) ||
      !distribution.license.trim() ||
      !/^https:\/\/github\.com\/git\/git\/tree\/v/.test(distribution.source) ||
      !/^https:\/\/github\.com\/desktop\/dugite-native\/tree\/v/.test(distribution.packagingSource) ||
      !distribution.licenseTexts.length ||
      !distribution.requiredEntries.length) {
    throw new Error("Invalid managed Git distribution declaration");
  }
  for (const value of paths) assertRelativePath(value);
  if (distribution.directory.includes("/")) {
    throw new Error("Managed Git delivered directory must be a single resource-root component");
  }
  const required = new Set(distribution.requiredEntries);
  const excluded = new Set(distribution.excludedEntries);
  if (required.size !== distribution.requiredEntries.length ||
      excluded.size !== distribution.excludedEntries.length ||
      [...required].some(value => excluded.has(value)) ||
      !required.has(distribution.entry)) {
    throw new Error("Managed Git entry declarations conflict");
  }
  const licensePaths = new Set<string>();
  for (const text of distribution.licenseTexts) {
    assertRelativePath(text.path);
    if (licensePaths.has(text.path) || !digestPattern.test(text.sha256)) {
      throw new Error("Invalid managed Git license declaration");
    }
    licensePaths.add(text.path);
  }
}

export function gitRuntimeLayout(runtimeRoot: string, distribution: GitDistribution): GitRuntimeLayout {
  return Object.freeze({
    root: runtimeRoot,
    entry: join(runtimeRoot, distribution.entry),
    execPath: join(runtimeRoot, distribution.execPath),
    templates: join(runtimeRoot, distribution.templates),
    systemConfig: join(runtimeRoot, distribution.systemConfig),
  });
}

export async function inspectGitRuntime(
  runtimeRoot: string,
  {
    distribution,
    verifySignatures = false,
    verifyMaterialDigest = true,
  }: { distribution: GitDistribution; verifySignatures?: boolean; verifyMaterialDigest?: boolean },
): Promise<GitRuntimeLayout> {
  const layout = gitRuntimeLayout(runtimeRoot, distribution);
  const rootMetadata = await lstat(layout.root);
  if (!rootMetadata.isDirectory() || rootMetadata.isSymbolicLink()) {
    throw new Error(`Managed Git runtime is not a directory: ${layout.root}`);
  }
  for (const relativePath of distribution.requiredEntries) {
    await inspectRequiredEntry(layout.root, relativePath, distribution);
  }
  for (const [label, path, kind] of [
    ["execution path", layout.execPath, "directory"],
    ["templates", layout.templates, "directory"],
    ["system configuration", layout.systemConfig, "file"],
  ] as const) {
    const metadata = await lstat(path).catch(error => {
      throw new Error(`Managed Git ${label} is unavailable: ${path}`, { cause: error });
    });
    if ((kind === "directory" && (!metadata.isDirectory() || metadata.isSymbolicLink())) ||
        (kind === "file" && !metadata.isFile())) {
      throw new Error(`Managed Git ${label} has an unexpected entry type: ${path}`);
    }
  }
  await verifyTreeSymlinks(layout.root, layout.root);
  if (verifyMaterialDigest) {
    const entryDigest = await fileDigest(layout.entry);
    if (entryDigest !== distribution.binarySha256) {
      throw new Error(`Managed Git executable differs from the locked distribution: ${layout.entry}`);
    }
  }
  const entryMetadata = await lstat(layout.entry);
  if (distribution.platform === "win32-x64" && verifyMaterialDigest &&
      await fileDigest(join(runtimeRoot, "ucrt64/bin/git.exe")) !== distribution.runtimeSha256) {
    throw new Error("Managed Git runtime executable differs from the locked distribution");
  }
  if (distribution.platform === "darwin-arm64" && (entryMetadata.mode & 0o111) === 0) {
    throw new Error(`Managed Git executable is not executable: ${layout.entry}`);
  }
  if (verifySignatures) await verifyRuntimeSignatures(layout);
  return layout;
}

export async function fileDigest(path: string): Promise<string> {
  const hash = createHash("sha256");
  hash.update(await readFile(path));
  return hash.digest("hex");
}

async function inspectRequiredEntry(
  root: string,
  relativePath: string,
  distribution: GitDistribution,
): Promise<void> {
  const path = join(root, relativePath);
  const metadata = await lstat(path).catch(error => {
    throw new Error(`Managed Git ${distribution.version} is missing ${relativePath}`, { cause: error });
  });
  if (metadata.isSymbolicLink()) {
    if (distribution.platform === "win32-x64") throw new Error("Unexpected Windows Git link: " + relativePath);
    const target = await readlink(path);
    const resolved = resolve(join(path, "..", target));
    if (isAbsolute(target) || !within(root, resolved)) {
      throw new Error(`Managed Git entry escapes its runtime directory: ${relativePath} -> ${target}`);
    }
    const targetMetadata = await lstat(resolved).catch(error => {
      throw new Error(`Managed Git link ${relativePath} has no target`, { cause: error });
    });
    if (!targetMetadata.isFile()) {
      throw new Error(`Managed Git link ${relativePath} does not resolve to a regular file`);
    }
    return;
  }
  if (!metadata.isFile()) {
    throw new Error(`Managed Git entry is not a regular file: ${relativePath}`);
  }
}

async function verifyTreeSymlinks(root: string, directory: string): Promise<void> {
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    const metadata = await lstat(path);
    if (metadata.isSymbolicLink()) {
      const target = await readlink(path);
      const resolved = resolve(join(path, "..", target));
      if (isAbsolute(target) || !within(root, resolved)) {
        throw new Error(`Managed Git runtime contains a link outside its directory: ${relative(root, path)}`);
      }
      const targetMetadata = await lstat(resolved).catch(error => {
        throw new Error(`Managed Git runtime link has no target: ${relative(root, path)}`, { cause: error });
      });
      if (!targetMetadata.isFile()) {
        throw new Error(`Managed Git runtime link does not resolve to a file: ${relative(root, path)}`);
      }
    } else if (metadata.isDirectory()) {
      await verifyTreeSymlinks(root, path);
    } else if (!metadata.isFile()) {
      throw new Error(`Managed Git runtime contains an unsupported entry: ${relative(root, path)}`);
    }
  }
}

async function verifyRuntimeSignatures(layout: GitRuntimeLayout): Promise<void> {
  if (process.platform !== "darwin") {
    throw new Error("Managed Git signature verification requires macOS");
  }
  await verifyMachOSignatures(layout.root);
}

export function verifyCodeSignature(path: string): void {
  const result = spawnSync("/usr/bin/codesign", ["--verify", "--strict", "--verbose=2", path], {
    encoding: "utf8",
  });
  if (result.error) {
    throw new Error(`Could not verify the signature of ${path}`, { cause: result.error });
  }
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim();
    throw new Error(`Invalid code signature for ${path}${detail ? `: ${detail}` : ""}`);
  }
}

async function verifyMachOSignatures(directory: string): Promise<void> {
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      await verifyMachOSignatures(path);
    } else if (entry.isFile() && await isMachO(path)) {
      verifyCodeSignature(path);
    }
  }
}

async function isMachO(path: string): Promise<boolean> {
  const handle = await open(path, "r");
  try {
    const header = Buffer.alloc(4);
    const { bytesRead } = await handle.read(header, 0, 4, 0);
    return bytesRead === 4 && isMachOMagic(header);
  } finally {
    await handle.close();
  }
}

function isMachOMagic(header: Buffer): boolean {
  return machOMagics.has(header.readUInt32BE(0)) || machOMagics.has(header.readUInt32LE(0));
}

function assertRelativePath(value: string): void {
  if (!value || value.includes(":") || value.includes("//") || isAbsolute(value) || value.split(/[\\/]/).includes("..") ||
      value.split(/[\\/]/).includes(".") || value.includes("\\") || value.endsWith("/")) {
    throw new Error(`Managed Git path is not a safe relative path: ${value}`);
  }
}

function within(root: string, path: string): boolean {
  const relativePath = relative(resolve(root), resolve(path));
  return relativePath !== "" && relativePath !== ".." && !relativePath.startsWith(`..${sep}`) && !isAbsolute(relativePath);
}
