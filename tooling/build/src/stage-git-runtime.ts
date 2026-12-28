import { publishBytes } from "@sdable/node-operations/publication";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { createWriteStream } from "node:fs";
import { lstat, mkdir, mkdtemp, readFile, readdir, rename, rm, stat } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { spawnSync } from "node:child_process";
import {
  fileDigest,
  inspectGitRuntime,
  readGitDistribution,
  type GitDistribution,
  type GitRuntimeLayout,
} from "./git-runtime.ts";
import { sha256File } from "./build-cache.ts";

export interface GitRuntimeStageOptions {
  readonly repositoryRoot: string;
  readonly output: string;
  readonly cacheRoot?: string;
  readonly distribution?: GitDistribution;
  readonly archive?: string;
  readonly fetchArchive?: typeof fetch;
  readonly platform?: string;
}

export interface GitRuntimeStageResult {
  readonly layout: GitRuntimeLayout;
  readonly version: string;
  readonly cached: boolean;
  readonly archive: string;
}

interface StageMarker {
  readonly schemaVersion: 1;
  readonly distributionDigest: string;
  readonly archiveSha256: string;
  readonly binarySha256: string;
}

export const defaultGitCacheRoot = (homeRoot = homedir()): string =>
  join(homeRoot, "Library/Caches/Sdable-git-runtime");

export async function stageGitRuntime({
  repositoryRoot,
  output,
  cacheRoot = defaultGitCacheRoot(),
  distribution = readGitDistribution(repositoryRoot),
  archive,
  fetchArchive = fetch,
  platform = `${process.platform}-${process.arch}`,
}: GitRuntimeStageOptions): Promise<GitRuntimeStageResult> {
  if (platform !== distribution.platform) {
    throw new Error(`Managed Git requires ${distribution.platform}; this build targets ${platform}`);
  }
  const distributionDigest = await sha256File(join(repositoryRoot, "third-party/git/distribution.json"));
  const markerPath = join(dirname(output), "git-stage.json");
  if (await isCurrent(output, markerPath, distribution, distributionDigest)) {
    return { layout: await inspectGitRuntime(output, { distribution }), version: distribution.version, cached: true, archive: "" };
  }

  await verifyLicenseTexts(repositoryRoot, distribution);
  const resolvedArchive = archive
    ? await verifyArchive(archive, distribution)
    : await obtainArchive(cacheRoot, distribution, fetchArchive);
  const parent = dirname(output);
  await mkdir(parent, { recursive: true });
  const staging = await mkdtemp(join(parent, ".git-staging-"));
  try {
    await extractArchive(resolvedArchive, staging, distribution);
    await pruneRuntime(staging, distribution);
    await inspectGitRuntime(staging, { distribution });
    await publishRuntime(staging, output, markerPath, distribution, distributionDigest);
    return {
      layout: await inspectGitRuntime(output, { distribution }),
      version: distribution.version,
      cached: false,
      archive: resolvedArchive,
    };
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}

export async function verifyGitArchive(path: string, distribution: GitDistribution): Promise<void> {
  const metadata = await stat(path);
  if (!metadata.isFile() || metadata.size !== distribution.archiveBytes) {
    throw new Error(`Managed Git archive size does not match the locked distribution: ${path}`);
  }
  if (await sha256File(path) !== distribution.archiveSha256) {
    throw new Error(`Managed Git archive checksum does not match the locked distribution: ${path}`);
  }
}

async function verifyArchive(path: string, distribution: GitDistribution): Promise<string> {
  await verifyGitArchive(path, distribution);
  return resolve(path);
}

async function obtainArchive(
  cacheRoot: string,
  distribution: GitDistribution,
  fetchArchive: typeof fetch,
): Promise<string> {
  await mkdir(cacheRoot, { recursive: true });
  const archive = join(cacheRoot, `${distribution.archiveSha256}.tar.gz`);
  if (await archiveMatches(archive, distribution)) return archive;
  const temporary = await mkdtemp(join(cacheRoot, ".download-"));
  const download = join(temporary, "git.tar.gz");
  try {
    const response = await fetchArchive(distribution.url, { signal: AbortSignal.timeout(120_000) });
    if (!response.ok || !response.body) {
      throw new Error(`Managed Git download failed: HTTP ${response.status}`);
    }
    await pipeline(Readable.fromWeb(response.body as never), createWriteStream(download));
    await verifyGitArchive(download, distribution);
    await rename(download, archive);
    return archive;
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
}

async function archiveMatches(path: string, distribution: GitDistribution): Promise<boolean> {
  try {
    await stat(path);
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return false;
    throw error;
  }
  try {
    await verifyGitArchive(path, distribution);
    return true;
  } catch {
    return false;
  }
}

async function extractArchive(archive: string, staging: string, distribution: GitDistribution): Promise<void> {
  const include = [
    distribution.entry,
    distribution.execPath,
    distribution.templates,
    distribution.systemConfig,
  ].map(value => `./${value}`);
  const result = spawnSync("/usr/bin/tar", ["-xzf", archive, "-C", staging, ...include], {
    encoding: "utf8",
  });
  if (result.error) {
    throw new Error("Could not extract the managed Git archive", { cause: result.error });
  }
  if (result.status !== 0) {
    throw new Error(`Managed Git extraction failed: ${(result.stderr || "").trim()}`);
  }
}

async function pruneRuntime(staging: string, distribution: GitDistribution): Promise<void> {
  const excluded = new Set(distribution.excludedEntries);
  const execPath = join(staging, distribution.execPath);
  for (const entry of await readdir(execPath, { withFileTypes: true })) {
    const relativePath = `${distribution.execPath}/${entry.name}`;
    const keep = (entry.name === "git" || entry.name.startsWith("git-")) && !excluded.has(relativePath);
    if (!keep) await rm(join(execPath, entry.name), { recursive: true, force: true });
  }
  const remaining = new Set(await readdir(execPath));
  for (const required of distribution.requiredEntries) {
    const prefix = `${distribution.execPath}/`;
    if (required.startsWith(prefix) && !remaining.has(required.slice(prefix.length))) {
      throw new Error(`Managed Git archive is missing ${required}`);
    }
  }
}

async function verifyLicenseTexts(repositoryRoot: string, distribution: GitDistribution): Promise<void> {
  for (const text of distribution.licenseTexts) {
    const path = join(repositoryRoot, "third-party/git/texts", text.path);
    if (await fileDigest(path) !== text.sha256) {
      throw new Error(`Managed Git license text differs from its locked source: ${text.path}`);
    }
  }
}

async function isCurrent(
  output: string,
  markerPath: string,
  distribution: GitDistribution,
  distributionDigest: string,
): Promise<boolean> {
  let marker: StageMarker;
  try {
    marker = JSON.parse(await readFile(markerPath, "utf8")) as StageMarker;
  } catch {
    return false;
  }
  if (marker.schemaVersion !== 1 ||
      marker.distributionDigest !== distributionDigest ||
      marker.archiveSha256 !== distribution.archiveSha256 ||
      marker.binarySha256 !== distribution.binarySha256) {
    return false;
  }
  try {
    await inspectGitRuntime(output, { distribution });
    return true;
  } catch {
    return false;
  }
}

async function publishRuntime(
  staging: string,
  output: string,
  markerPath: string,
  distribution: GitDistribution,
  distributionDigest: string,
): Promise<void> {
  const backup = `${output}.previous`;
  await rm(backup, { recursive: true, force: true });
  if (await pathExists(output)) {
    const metadata = await lstat(output);
    if (!metadata.isDirectory() || metadata.isSymbolicLink()) {
      throw new Error(`Refusing to replace a non-directory Git runtime: ${output}`);
    }
    // The previous manifest shipped the same archive without its LFS client.
    // Validate that exact layout and its ownership marker before upgrading.
    let owned = await inspectGitRuntime(output, { distribution }).then(() => true).catch(() => false);
    if (!owned && distribution.lfs && !await pathExists(join(output, distribution.lfs.entry))) {
      const previous = await readFile(markerPath, "utf8").then(text => JSON.parse(text) as StageMarker).catch(() => null);
      if (previous?.schemaVersion === 1 &&
          previous.distributionDigest === "8af2fbeb64d7e9cd633465b78f60585f20b2f71ab3e74293fdc6c06a2c0e46a4" &&
          previous.archiveSha256 === distribution.archiveSha256 && previous.binarySha256 === distribution.binarySha256) {
        const { lfs: _client, ...legacy } = distribution;
        owned = await inspectGitRuntime(output, { distribution: legacy }).then(() => true).catch(() => false);
      }
    }
    if (!owned) {
      throw new Error(`Refusing to replace an unowned Git runtime directory: ${output}`);
    }
    await rename(output, backup);
  }
  try {
    await rename(staging, output);
  } catch (error) {
    if (await pathExists(backup)) await rename(backup, output);
    throw error;
  }
  await rm(backup, { recursive: true, force: true });
  const marker: StageMarker = {
    schemaVersion: 1,
    distributionDigest,
    archiveSha256: distribution.archiveSha256,
    binarySha256: distribution.binarySha256,
  };
  publishBytes(markerPath, `${JSON.stringify(marker, null, 2)}\n`, {
    mode: await pathExists(markerPath) ? "replace" : "createNew",
  });
}

async function pathExists(path: string): Promise<boolean> {
  try {
    await lstat(path);
    return true;
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return false;
    throw error;
  }
}

export async function stageGitRuntimeForApplication(
  repositoryRoot: string,
  productRoot: string,
  options: Omit<GitRuntimeStageOptions, "repositoryRoot" | "output"> = {},
): Promise<GitRuntimeStageResult> {
  return stageGitRuntime({
    repositoryRoot,
    output: join(productRoot, ".runtime", "git"),
    ...options,
  });
}
