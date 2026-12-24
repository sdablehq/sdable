import { withWriterLease } from "@sdable/node-operations/writer-lease";
import { buildWriterLock } from "./writer-lock-helper.ts";
import { fileURLToPath } from "node:url";
import { publishBuildOutput } from "@sdable/node-operations/publication";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { createHash, type Hash } from "node:crypto";
import { chmodSync, createReadStream, existsSync } from "node:fs";
import type { Stats } from "node:fs";
import { lstat, mkdir, readFile, readdir, readlink, rm, rmdir, unlink } from "node:fs/promises";
import { basename, isAbsolute, join, relative, resolve, sep } from "node:path";

interface BuildInput { path: string; label: string }
interface BuildTree {
  files: Map<string, { mode: number }>;
  directories: Set<string>;
}

export async function digestBuildInputs({ namespace, values = [], paths = [] }: {
  namespace: string;
  values?: ReadonlyArray<readonly [string, unknown]>;
  paths?: ReadonlyArray<string | BuildInput>;
}): Promise<string> {
  const hash = createHash("sha256");
  append(hash, "namespace", namespace);
  for (const [name, value] of values) append(hash, `value:${name}`, String(value));
  for (const input of paths) {
    const entry = typeof input === "string" ? { path: input, label: basename(input) } : input;
    await hashPath(hash, entry.path, entry.label);
  }
  return hash.digest("hex");
}

export async function sha256File(path: string): Promise<string> {
  const hash = createHash("sha256");
  await pipeFileIntoHash(hash, path);
  return hash.digest("hex");
}

export async function readJsonIfPresent<T = unknown>(
  path: string,
  { invalid = "throw" }: { invalid?: "throw" | "miss" } = {},
): Promise<T | null> {
  try {
    return JSON.parse(await readFile(path, "utf8")) as T;
  } catch (error) {
    if (hasErrorCode(error, "ENOENT") || (invalid === "miss" && error instanceof SyntaxError)) return null;
    throw error;
  }
}

export async function withBuildOwner<T>(path: string, body: () => T | Promise<T>): Promise<T> {
  return withWriterLease(path, body, {
    helperPath: process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(fileURLToPath(new URL("../../..", import.meta.url))),
    waitMs: 300000,
  });
}

export async function writeJsonAtomic(path: string, value: unknown): Promise<void> {
  return withBuildOwner(path, () => publishBuildOutput(path, `${JSON.stringify(value, null, 2)}\n`, {
    mode: existsSync(path) ? "replace" : "createNew",
  }));
}

export async function writeBuildFileIfChanged(
  path: string,
  value: string | Uint8Array,
  { mode }: { mode?: number } = {},
): Promise<boolean> {
  const bytes = Buffer.isBuffer(value) ? value : Buffer.from(value);
  let current: Stats | undefined;
  try {
    current = await lstat(path);
    if (!current.isFile()) throw new Error(`Build output is not a regular file: ${path}`);
    if ((await readFile(path)).equals(bytes)) {
      if (mode !== undefined && (current.mode & 0o777) !== mode) {
        chmodSync(path, mode);
        return true;
      }
      return false;
    }
  } catch (error) {
    if (!hasErrorCode(error, "ENOENT")) throw error;
  }
  publishBuildOutput(path, bytes, { mode: current ? "replace" : "createNew" });
  chmodSync(path, mode ?? (current ? current.mode & 0o777 : 0o644));
  return true;
}

export async function syncBuildTreeIfChanged(
  sourceDir: string,
  destinationDir: string,
  { exclude = [] }: { exclude?: string[] } = {},
): Promise<{ written: number; removed: number; modeUpdated: number }> {
  const sourceRoot = resolve(sourceDir);
  const destinationRoot = resolve(destinationDir);
  if (sourceRoot === destinationRoot || sourceRoot.startsWith(`${destinationRoot}${sep}`) ||
      destinationRoot.startsWith(`${sourceRoot}${sep}`)) throw new Error("Build trees must not overlap");
  const ignored = new Set(exclude);
  for (const path of ignored) {
    if (!path || isAbsolute(path) || path === "." || path.split(/[\\/]/).includes("..") ||
        path.includes("\\") || path !== relative(".", path)) throw new Error(`Invalid excluded build path: ${path}`);
  }
  const source = await scanBuildTree(sourceRoot);
  if (!source) throw new Error(`Build source tree is missing: ${sourceRoot}`);
  const destination = await scanBuildTree(destinationRoot, { missing: true });
  for (const path of ignored) {
    if (source.directories.has(path) || destination?.directories.has(path)) {
      throw new Error(`Excluded build path is a directory: ${path}`);
    }
    source.files.delete(path);
    destination?.files.delete(path);
  }

  const prior = destination ?? { files: new Map(), directories: new Set([""]) };
  let created = false;
  const result = { written: 0, removed: 0, modeUpdated: 0 };
  try {
    if (!destination) {
      created = true;
      await mkdir(destinationRoot, { recursive: true });
    }
    const conflicting = [
      ...[...source.files.keys()].filter(path => prior.directories.has(path)),
      ...[...source.directories].filter(path => path && prior.files.has(path)),
    ].sort((left, right) => depth(left) - depth(right));
    for (const path of conflicting) {
      const target = join(destinationRoot, path);
      if (await pathExists(target)) {
        await rm(target, { recursive: true });
        result.removed++;
      }
    }
    for (const path of [...source.directories].filter(Boolean).sort((left, right) => depth(left) - depth(right))) {
      if (!prior.directories.has(path)) await mkdir(join(destinationRoot, path), { recursive: true });
    }
    for (const [path, metadata] of source.files) {
      const target = join(destinationRoot, path);
      if (prior.files.has(path) && (prior.files.get(path).mode & 0o777) !== metadata.mode) result.modeUpdated++;
      if (await writeBuildFileIfChanged(target, await readFile(join(sourceRoot, path)), { mode: metadata.mode })) result.written++;
    }
    for (const path of prior.files.keys()) {
      if (!source.files.has(path) && !source.directories.has(path) && !ignored.has(path) &&
          await pathExists(join(destinationRoot, path))) {
        await unlink(join(destinationRoot, path));
        result.removed++;
      }
    }
    for (const path of [...prior.directories].filter(Boolean).sort((left, right) => depth(right) - depth(left))) {
      if (!source.directories.has(path) && !source.files.has(path) && await pathExists(join(destinationRoot, path))) {
        await rmdir(join(destinationRoot, path));
        result.removed++;
      }
    }
    return result;
  } catch (error) {
    if (created) await rm(destinationRoot, { recursive: true, force: true });
    throw error;
  }
}

export async function buildOutputFiles(root: string): Promise<string[]> {
  const tree = await scanBuildTree(root);
  if (!tree) throw new Error(`Build output tree is unavailable: ${root}`);
  return [...tree.files.keys()].sort();
}

async function scanBuildTree(root: string, { missing = false }: { missing?: boolean } = {}): Promise<BuildTree | null> {
  let metadata: Stats;
  try { metadata = await lstat(root); }
  catch (error) {
    if (missing && hasErrorCode(error, "ENOENT")) return null;
    throw error;
  }
  if (!metadata.isDirectory()) throw new Error(`Build output tree is not a directory: ${root}`);
  const tree: BuildTree = { files: new Map(), directories: new Set([""]) };
  async function visit(directory: string): Promise<void> {
    const entries = await readdir(join(root, directory), { withFileTypes: true });
    entries.sort((left, right) => left.name.localeCompare(right.name));
    for (const entry of entries) {
      const path = directory ? `${directory}/${entry.name}` : entry.name;
      const entryMetadata = await lstat(join(root, path));
      if (entryMetadata.isDirectory()) {
        tree.directories.add(path);
        await visit(path);
      } else if (entryMetadata.isFile()) tree.files.set(path, { mode: entryMetadata.mode & 0o777 });
      else throw new Error(`Build tree contains a non-regular entry: ${join(root, path)}`);
    }
  }
  await visit("");
  return tree;
}

function depth(path: string): number { return path.split("/").length; }

async function pathExists(path: string): Promise<boolean> {
  try { await lstat(path); return true; }
  catch (error) { if (hasErrorCode(error, "ENOENT") || hasErrorCode(error, "ENOTDIR")) return false; throw error; }
}

async function hashPath(hash: Hash, path: string, label: string): Promise<void> {
  const metadata = await lstat(path);
  if (metadata.isSymbolicLink()) {
    append(hash, `link:${label}`, await readlink(path));
    return;
  }
  if (metadata.isDirectory()) {
    append(hash, `directory:${label}`, "");
    const entries = await readdir(path, { withFileTypes: true });
    entries.sort((left, right) => left.name.localeCompare(right.name));
    for (const entry of entries) await hashPath(hash, join(path, entry.name), `${label}/${entry.name}`);
    return;
  }
  if (!metadata.isFile()) throw new Error(`unsupported build input: ${path}`);
  append(hash, `file:${label}`, `${metadata.mode & 0o777}:${metadata.size}`);
  await pipeFileIntoHash(hash, path);
}

function append(hash: Hash, label: string, value: string): void {
  hash.update(`${Buffer.byteLength(label)}:${label}${Buffer.byteLength(value)}:`);
  hash.update(value);
}

function pipeFileIntoHash(hash: Hash, path: string): Promise<void> {
  return new Promise<void>((resolve, reject) => {
    const stream = createReadStream(path);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("error", reject);
    stream.on("end", resolve);
  });
}
