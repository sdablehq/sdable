import { windowsDriverFiles } from "./cua-materials.ts";
import { verifyX64Image } from "./windows-release.ts";
import { writeBuildFileIfChanged, writeJsonAtomic, withBuildOwner } from "./build-cache.ts";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { chmod, copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const digest = (bytes: Uint8Array): string => createHash("sha256").update(bytes).digest("hex");

interface CuaDistribution {
  version: string;
  url: string;
  archiveSha256: string;
  sizeBytes: number;
  binarySha256?: string;
  files?: Record<string, string>;
  platform: string;
}

export async function stageCuaDriver({
  root = projectRoot,
  destination,
  fetchArchive = fetch,
  publishArchive = false,
  platform = `${process.platform}-${process.arch}`,
}: {
  root?: string;
  destination: string;
  fetchArchive?: typeof fetch;
  platform?: string;
  publishArchive?: boolean;
}): Promise<void> {
  return withBuildOwner(join(root, ".runtime/cache/cua-stage"), async () => {
    const windows = platform === "win32-x64";
    const manifest = windows ? "distribution.windows-x64.json" : "distribution.json";
    const distribution = JSON.parse(await readFile(join(root, "third-party/cua", manifest), "utf8")) as CuaDistribution;
    const { version, url, archiveSha256 } = distribution;
    const extension = windows ? "zip" : "tar.gz";
    const folder = `cua-driver-rs-${version}-${windows ? "windows-x86_64" : "darwin-arm64"}`;
    const names = windows ? windowsDriverFiles : ["cua-driver"];
    const hashes: Record<string, string | undefined> | undefined = windows ? distribution.files : { "cua-driver": distribution.binarySha256 };
    if ((!windows && platform !== "darwin-arm64") || distribution.platform !== platform || !/^\d+\.\d+\.\d+$/.test(version) ||
        !hashes || Object.keys(hashes).length !== names.length ||
        ![archiveSha256, ...names.map(name => hashes[name])].every(value => value && /^[a-f0-9]{64}$/.test(value)) ||
        url !== `https://github.com/trycua/cua/releases/download/cua-driver-rs-v${version}/${folder}.${extension}`) {
      throw new Error("Invalid Cua distribution or unsupported platform");
    }
    const cache = join(root, ".runtime/cache/cua");
    await mkdir(cache, { recursive: true });
    const archive = join(cache, `${archiveSha256}.${extension}`);
    let bytes: Buffer | undefined;
    try { bytes = await readFile(archive); } catch (error) { if (!hasErrorCode(error, "ENOENT")) throw error; }
    if (!bytes || digest(bytes) !== archiveSha256) {
      const response = await fetchArchive(url, { signal: AbortSignal.timeout(120_000) });
      if (!response.ok) throw new Error(`Cua download failed: HTTP ${response.status}`);
      bytes = Buffer.from(await response.arrayBuffer());
      if (bytes.length !== distribution.sizeBytes || digest(bytes) !== archiveSha256) throw new Error("Cua archive checksum mismatch");
      await writeFile(archive, bytes);
    }
    if (bytes.length !== distribution.sizeBytes) throw new Error("Cua archive size mismatch");
    const system = process.env.SystemRoot;
    if (process.platform === "win32" && (!system || !isAbsolute(system))) throw new Error("Missing Windows system directory");
    const tar = process.platform === "win32" ? join(system!, "System32/tar.exe") : "/usr/bin/tar";
    // Stream only the allowlisted members. Nothing is staged until the entire set verifies.
    const verified = names.map(name => {
      const result = spawnSync(tar, ["-xOf", archive, folder + "/" + name], { timeout: 30000, maxBuffer: 128 * 1024 * 1024 });
      if (result.error || result.status !== 0) throw new Error("Cua extraction failed: " + name, { cause: result.error });
      if (digest(result.stdout) !== hashes[name]) throw new Error("Cua binary checksum mismatch: " + name);
      if (windows) verifyX64Image(result.stdout);
      return { name, bytes: result.stdout };
    });
    await mkdir(destination, { recursive: true });
    for (const file of verified) await writeFile(join(destination, file.name), file.bytes);
    if (!windows) await chmod(join(destination, "cua-driver"), 0o755);
    await copyFile(join(root, "third-party/cua/LICENSE.md"), join(destination, "LICENSE.cua.md"));
    await writeJsonAtomic(join(destination, "cua-distribution.json"), distribution);
    if (publishArchive) await writeBuildFileIfChanged(join(destination, "driver.archive"), bytes);
  });
}

export async function prepareLocalCua(root = projectRoot, platform = process.platform + "-" + process.arch) {
  const destination = join(root, ".runtime/local-delivery/cua", platform);
  await stageCuaDriver({ root, destination, platform, publishArchive: true });
  const pin = JSON.parse(await readFile(join(destination, "cua-distribution.json"), "utf8")) as CuaDistribution;
  return { version: pin.version, driver: join(destination, platform === "win32-x64" ? "cua-driver.exe" : "cua-driver") };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await prepareLocalCua();
