import { writeJsonAtomic, withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { chmod, copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const digest = (bytes: Uint8Array): string => createHash("sha256").update(bytes).digest("hex");

interface CuaDistribution {
  version: string;
  url: string;
  archiveSha256: string;
  binarySha256: string;
  platform: string;
}

export async function stageCuaDriver({
  root = projectRoot,
  destination,
  fetchArchive = fetch,
  platform = `${process.platform}-${process.arch}`,
}: {
  root?: string;
  destination: string;
  fetchArchive?: typeof fetch;
  platform?: string;
}): Promise<void> {
  return withBuildOwner(join(root, ".runtime/cache/cua-stage"), async () => {
  const distribution = JSON.parse(
    await readFile(join(root, "third-party/cua/distribution.json"), "utf8"),
  ) as CuaDistribution;
  const { version, url, archiveSha256, binarySha256 } = distribution;
  if (platform !== "darwin-arm64" || distribution.platform !== platform || !/^\d+\.\d+\.\d+$/.test(version) ||
      ![archiveSha256, binarySha256].every(value => /^[a-f0-9]{64}$/.test(value)) ||
      url !== `https://github.com/trycua/cua/releases/download/cua-driver-rs-v${version}/cua-driver-rs-${version}-darwin-arm64.tar.gz`) {
    throw new Error("Invalid Cua distribution or unsupported platform");
  }
  const cache = join(root, ".runtime/cache/cua");
  await mkdir(cache, { recursive: true });
  const archive = join(cache, `${archiveSha256}.tar.gz`);
  let bytes: Buffer | undefined;
  try { bytes = await readFile(archive); } catch (error) { if (!hasErrorCode(error, "ENOENT")) throw error; }
  if (!bytes || digest(bytes) !== archiveSha256) {
    const response = await fetchArchive(url, { signal: AbortSignal.timeout(120_000) });
    if (!response.ok) throw new Error(`Cua download failed: HTTP ${response.status}`);
    bytes = Buffer.from(await response.arrayBuffer());
    if (digest(bytes) !== archiveSha256) throw new Error("Cua archive checksum mismatch");
    await writeFile(archive, bytes);
  }
  const temporary = await mkdtemp(join(cache, "extract-"));
  try {
    const member = `cua-driver-rs-${version}-darwin-arm64/cua-driver`;
    const extraction = spawnSync("/usr/bin/tar", ["-xzf", archive, "-C", temporary, member], { encoding: "utf8", timeout: 30_000 });
    if (extraction.status !== 0) throw new Error(`Cua extraction failed: ${extraction.stderr}`);
    const binary = join(temporary, member);
    if (digest(await readFile(binary)) !== binarySha256) throw new Error("Cua binary checksum mismatch");
    await mkdir(destination, { recursive: true });
    await copyFile(binary, join(destination, "cua-driver"));
    await chmod(join(destination, "cua-driver"), 0o755);
    await copyFile(join(root, "third-party/cua/LICENSE.md"), join(destination, "LICENSE.cua.md"));
    await writeJsonAtomic(join(destination, "cua-distribution.json"), distribution);
  } finally { await rm(temporary, { recursive: true, force: true }); }
  });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await stageCuaDriver({ destination: join(projectRoot, ".runtime/stage/preview-tauri") });
}
