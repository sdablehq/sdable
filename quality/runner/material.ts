import { chmodSync, closeSync, copyFileSync, existsSync, lstatSync, mkdirSync, openSync, readFileSync, readSync, readdirSync, readlinkSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import os from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";

import type { BinaryLike } from "node:crypto";
import { applicationBuildRuntimeFiles } from "./application-build.ts";
import type { ResolvedApplicationBuildContext } from "../../tooling/build/src/application-build-context.ts";
import type { ResourceBudget, MaterialDefinition, FrozenMaterial, MaterialArtifacts, EnvironmentBinding } from "./types.ts";

const excluded = new Set([".git", ".test-results", "node_modules", "target", "dist", ".runtime"]);
const sha = (bytes: BinaryLike) => createHash("sha256").update(bytes).digest("hex");

export function gitBasis(root: string) {
  const revision = spawnSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" });
  const dirty = spawnSync("git", ["status", "--porcelain"], { cwd: root, encoding: "utf8" });
  return { revision: revision.status === 0 ? revision.stdout.trim() : "unknown", workingTreeDirty: dirty.status !== 0 || Boolean(dirty.stdout.trim()) };
}

function cloneDirectory(from: string, to: string) {
  if (!existsSync(from)) return false;
  if (process.platform !== "darwin") throw new Error("Frozen large artifacts require copy-on-write support on this platform");
  const result = spawnSync("cp", ["-c", "-R", from, to], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`Cannot clone frozen artifacts: ${result.stderr || result.error?.message}`);
  return true;
}

function workspaceNodeModules(root: string): string[] {
  const rootReal = realpathSync(root);
  if (!existsSync(path.join(root, "pnpm-workspace.yaml"))) return [];
  const listed = spawnSync("pnpm", ["-r", "list", "--depth", "-1", "--json"], { cwd: root, encoding: "utf8", maxBuffer: 8 * 1024 * 1024 });
  if (listed.status !== 0) throw new Error(`Cannot enumerate pnpm workspace roots: ${listed.stderr || listed.error?.message}`);
  const projects = JSON.parse(listed.stdout) as { path?: unknown }[];
  const paths = new Set<string>();
  for (const { path: project } of projects) {
    if (typeof project !== "string" || !path.isAbsolute(project)) continue;
    const relativeProject = path.relative(rootReal, path.resolve(project));
    if (relativeProject === "" || relativeProject === ".." || relativeProject.startsWith(`..${path.sep}`) || path.isAbsolute(relativeProject)) continue;
    const modules = path.join(relativeProject, "node_modules");
    if (existsSync(path.join(root, modules))) paths.add(modules);
  }
  return [...paths].sort();
}

function hashTree(root: string, { allowedRoot = root } = {}) {
  const entries: ({ path: string; link: string } | { path: string; digest: string })[] = [];
  const chunk = Buffer.allocUnsafe(1024 * 1024);
  const allowedReal = realpathSync(allowedRoot);
  const walk = (directory: string, relative = ""): void => {
    for (const name of readdirSync(directory).sort()) {
      const subpath = path.join(relative, name);
      const file = path.join(directory, name);
      const stat = lstatSync(file);
      if (stat.isDirectory()) { walk(file, subpath); continue; }
      if (stat.isSymbolicLink()) {
        const resolved = realpathSync(file);
        if (resolved !== allowedReal && !resolved.startsWith(`${allowedReal}${path.sep}`)) throw new Error(`Frozen artifact link escapes selected material: ${subpath}`);
        entries.push({ path: subpath, link: readlinkSync(file) });
        continue;
      }
      if (!stat.isFile()) throw new Error(`Unsupported frozen artifact: ${subpath}`);
      const digest = createHash("sha256");
      const descriptor = openSync(file, "r");
      try { let read; while ((read = readSync(descriptor, chunk, 0, chunk.length, null)) > 0) digest.update(chunk.subarray(0, read)); }
      finally { closeSync(descriptor); }
      entries.push({ path: subpath, digest: digest.digest("hex") });
    }
  };
  walk(root);
  return { digest: sha(JSON.stringify(entries)), fileCount: entries.length };
}

function sourceEntries(root: string) {
  const files = spawnSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], { cwd: root, encoding: "buffer", maxBuffer: 32 * 1024 * 1024 });
  if (files.status !== 0) throw new Error(`Cannot enumerate frozen source: ${files.stderr?.toString() ?? files.error?.message}`);
  const entries = files.stdout.toString().split("\0").filter(Boolean).filter(name => !name.split("/").some(part => excluded.has(part)));
  return [...new Set(entries)].sort();
}

export function workspaceSourceDigest(root: string) {
  const rootReal = realpathSync(root);
  const manifest = [];
  for (const name of sourceEntries(root)) {
    const file = path.join(root, name);
    const stat = lstatSync(file, { throwIfNoEntry: false });
    if (!stat || (!stat.isFile() && !stat.isSymbolicLink())) continue;
    const real = realpathSync(file);
    if (real !== rootReal && !real.startsWith(`${rootReal}${path.sep}`)) throw new Error(`Source symlink escapes repository: ${name}`);
    manifest.push({ path: name, digest: sha(readFileSync(file)) });
  }
  return sha(JSON.stringify(manifest));
}

export function freezeMaterial(root: string, directory: string, definitions: MaterialDefinition[] = [], { helperPath, applicationBuild, generatedRuntimeFiles = new Map(), expectedSourceDigest, materialInputRoots = [], materialInputFiles = [], materialInputPlacements = {}, environmentBindings = [] }: {
  helperPath?: string; applicationBuild?: ResolvedApplicationBuildContext | undefined; generatedRuntimeFiles?: ReadonlyMap<string, Uint8Array>; expectedSourceDigest?: string | undefined; materialInputRoots?: readonly string[]; materialInputFiles?: readonly string[]; materialInputPlacements?: Readonly<Record<string, string>>; environmentBindings?: EnvironmentBinding[];
} = {}): FrozenMaterial {
  const source = path.join(directory, "material", "source");
  mkdirSync(source, { recursive: true });
  const entries = sourceEntries(root);
  const manifest = [];
  const rootReal = realpathSync(root);
  for (const name of entries) {
    const from = path.join(root, name);
    const stat = lstatSync(from, { throwIfNoEntry: false });
    if (!stat) continue;
    if (!stat.isFile() && !stat.isSymbolicLink()) continue;
    const target = realpathSync(from);
    if (target !== rootReal && !target.startsWith(`${rootReal}${path.sep}`)) throw new Error(`Source symlink escapes repository: ${name}`);
    const before = readFileSync(from);
    const to = path.join(source, name);
    mkdirSync(path.dirname(to), { recursive: true });
    writeFileSync(to, before, { mode: stat.mode });
    const frozen = readFileSync(to);
    const after = readFileSync(from);
    if (!before.equals(frozen) || !before.equals(after)) throw new Error(`Source changed during freeze: ${name}`);
    manifest.push({ path: name, digest: sha(frozen) });
  }
  if (expectedSourceDigest && sha(JSON.stringify(manifest)) !== expectedSourceDigest) throw new Error("Source changed after preparing generated runtime inputs");
  const dependencyClone = cloneDirectory(path.join(root, "node_modules"), path.join(source, "node_modules"));
  const workspaceDependencyPaths = workspaceNodeModules(root);
  const runtimePaths = new Set<string>(materialInputRoots);
  const needsNpmRegistry = definitions.some(definition => definition.materialInputs?.includes("desktop-build"));
  const runtimeFiles = new Set<string>([...materialInputFiles, ...(applicationBuild ? applicationBuildRuntimeFiles(root, applicationBuild, needsNpmRegistry) : [])]);
  for (const name of [...runtimePaths, ...runtimeFiles]) {
    if (path.isAbsolute(name) || name.split(/[\\/]/).includes("..")) throw new Error(`Declared material input escapes repository: ${name}`);
  }
  for (const name of generatedRuntimeFiles.keys()) {
    if (!runtimeFiles.has(name)) throw new Error(`Generated runtime input was not selected for this material: ${name}`);
  }
  if (runtimePaths.size || runtimeFiles.size) mkdirSync(source, { recursive: true });
  const artifacts: MaterialArtifacts = {};
  if (environmentBindings.length) artifacts.environmentBindings = environmentBindings;
  for (const relative of workspaceDependencyPaths) {
    const from = path.join(root, relative);
    const to = path.join(source, relative);
    mkdirSync(path.dirname(to), { recursive: true });
    if (cloneDirectory(from, to)) {
      (artifacts.runtime ??= []).push({ kind: "cow-snapshot", path: relative, ...hashTree(to, { allowedRoot: source }) });
    }
  }
  for (const name of runtimePaths) {
    const from = path.join(root, name);
    const consumerPath = materialInputPlacements[name] ?? name;
    if (path.isAbsolute(consumerPath) || consumerPath.split(/[\\/]/).includes("..")) throw new Error("Owner placement escapes material");
    const to = path.join(source, name);
    mkdirSync(path.dirname(to), { recursive: true });
    if (materialInputRoots.includes(name) && (!lstatSync(from).isDirectory() || !realpathSync(from).startsWith(`${rootReal}${path.sep}`))) throw new Error(`Owner material root escapes selected source: ${name}`);
    const before = materialInputRoots.includes(name) ? hashTree(from).digest : undefined;
    if (cloneDirectory(from, to)) {
      const frozen = hashTree(to, { allowedRoot: source });
      if (before && (frozen.digest !== before || hashTree(from).digest !== before)) throw new Error(`Owner material changed during freeze: ${name}`);
      (artifacts.runtime ??= []).push({ kind: "cow-snapshot", path: name, ...frozen });
    }
  }
  for (const name of [...runtimeFiles].sort()) {
    if ([...runtimePaths].some(directory => name === directory || name.startsWith(`${directory}${path.sep}`))) continue;
    const from = path.join(root, name);
    const generated = generatedRuntimeFiles.get(name);
    const sourceExists = existsSync(from);
    if (!sourceExists && !generated) continue;
    if (sourceExists) {
      const selected = realpathSync(from);
      if (!selected.startsWith(`${rootReal}${path.sep}`) || !statSync(from).isFile()) throw new Error(`Runtime input must be a file inside selected source: ${name}`);
    }
    const consumerPath = materialInputPlacements[name] ?? name;
    if (path.isAbsolute(consumerPath) || consumerPath.split(/[\\/]/).includes("..")) throw new Error("Owner placement escapes material");
    const to = path.join(source, name);
    const before = generated ? Buffer.from(generated) : readFileSync(from);
    if (generated && sourceExists && !before.equals(readFileSync(from))) throw new Error(`Generated runtime input changed before freezing: ${name}`);
    mkdirSync(path.dirname(to), { recursive: true });
    writeFileSync(to, before, { mode: sourceExists ? statSync(from).mode : 0o644 });
    const frozen = readFileSync(to);
    if (!before.equals(frozen) || sourceExists && !before.equals(readFileSync(from))) throw new Error(`Runtime resource changed while freezing: ${name}`);
    (artifacts.runtime ??= []).push({ kind: "file-copy", path: name, digest: sha(frozen), fileCount: 1 });
  }
  const placed: string[] = [];
  for (const [name, consumer] of Object.entries(materialInputPlacements)) {
    if (path.isAbsolute(consumer) || consumer.split(/[\\/]/).includes("..") || !consumer.split(path.sep).includes(".runtime")) throw new Error("Invalid static material placement");
    if (placed.some(previous => consumer === previous || consumer.startsWith(previous + path.sep) || previous.startsWith(consumer + path.sep))) throw new Error("Conflicting owner placements");
    const original = path.join(source, name), destination = path.join(source, consumer);
    if (existsSync(destination)) throw new Error(`Owner placement would overwrite material: ${consumer}`);
    mkdirSync(path.dirname(destination), { recursive: true });
    if (statSync(original).isDirectory()) {
      cloneDirectory(original, destination);
      if (hashTree(original, { allowedRoot: source }).digest !== hashTree(destination, { allowedRoot: source }).digest) throw new Error("Owner placement differs from frozen snapshot");
    } else {
      copyFileSync(original, destination);
      if (!readFileSync(original).equals(readFileSync(destination))) throw new Error("Owner placement differs from frozen snapshot");
    }
    placed.push(consumer);
  }
  const freezeTool = (name: string, from: string) => {
    if (!existsSync(from) || !statSync(from).isFile()) throw new Error(`Required runner tool unavailable: ${name}`);
    const to = path.join(source, ".runner-tools", name);
    mkdirSync(path.dirname(to), { recursive: true });
    copyFileSync(from, to);
    chmodSync(to, statSync(from).mode);
    const digest = sha(readFileSync(to));
    if (sha(readFileSync(from)) !== digest) throw new Error(`Runner tool changed while freezing: ${name}`);
    (artifacts.tools ??= []).push({ path: `.runner-tools/${name}`, digest, sizeBytes: statSync(to).size });
  };
  if (helperPath) freezeTool("bundle-writer-lock", helperPath);
  if (dependencyClone) artifacts.dependencies = { kind: "cow-snapshot", path: "node_modules", nodeVersion: process.version, ...hashTree(path.join(source, "node_modules"), { allowedRoot: source }) };
  const afterFiles = spawnSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], { cwd: root, encoding: "buffer", maxBuffer: 32 * 1024 * 1024 });
  if (afterFiles.status !== 0) throw new Error("Cannot verify source set after freeze");
  const afterEntries = afterFiles.stdout.toString().split("\0").filter(Boolean).filter(name => !name.split("/").some(part => excluded.has(part)) && lstatSync(path.join(root, name), { throwIfNoEntry: false }));
  if (JSON.stringify(afterEntries.sort()) !== JSON.stringify(manifest.map(item => item.path).sort())) throw new Error("Source file set changed while freezing material");
  for (const item of manifest) if (sha(readFileSync(path.join(root, item.path))) !== item.digest) throw new Error(`Source changed after freeze copy: ${item.path}`);
  const revision = gitBasis(root).revision;
  const objectPath = spawnSync("git", ["rev-parse", "--path-format=absolute", "--git-path", "objects"], { cwd: root, encoding: "utf8" });
  if (revision === "unknown" || objectPath.status !== 0) throw new Error("Cannot pin Git basis for frozen source");
  const git = (args: string[]) => {
    const result = spawnSync("git", ["-C", source, ...args], { encoding: "utf8" });
    if (result.status !== 0) throw new Error(`Cannot prepare frozen Git basis: ${result.stderr}`);
  };
  git(["init", "-q"]);
  mkdirSync(path.join(source, ".git", "objects", "info"), { recursive: true });
  writeFileSync(path.join(source, ".git", "objects", "info", "alternates"), `${objectPath.stdout.trim()}\n`);
  git(["update-ref", "refs/heads/frozen", revision]);
  git(["symbolic-ref", "HEAD", "refs/heads/frozen"]);
  git(["read-tree", "--empty"]);
  if (manifest.length) {
    const staged = spawnSync("git", ["-C", source, "add", "--force", "--pathspec-from-file=-", "--pathspec-file-nul"], {
      input: Buffer.from(`${manifest.map(item => item.path).join("\0")}\0`), encoding: "utf8",
    });
    if (staged.status !== 0) throw new Error(`Cannot index frozen source: ${staged.stderr ?? staged.error?.message}`);
  }
  const indexed = spawnSync("git", ["-C", source, "ls-files", "-z"], { encoding: "buffer" });
  if (indexed.status !== 0) throw new Error("Cannot verify frozen Git index");
  const indexedPaths = indexed.stdout.toString().split("\0").filter(Boolean).sort();
  if (JSON.stringify(indexedPaths) !== JSON.stringify(manifest.map(item => item.path).sort())) throw new Error("Frozen Git index differs from the copied source manifest");
  const digest = sha(JSON.stringify({ manifest, runtime: artifacts.runtime ?? [], targetBundles: artifacts.targetBundles ?? [], tools: artifacts.tools ?? [], dependencies: artifacts.dependencies ?? null, environmentBindings: artifacts.environmentBindings ?? [] }));
  writeFileSync(path.join(directory, "material", "manifest.json"), `${JSON.stringify({ digest, files: manifest, artifacts }, null, 2)}\n`);
  return { digest, revision, directory: source, fileCount: manifest.length, artifacts, dependencyRoot: dependencyClone ? path.join(source, "node_modules") : null };
}

export function currentArtifactIssues(root: string, artifacts: MaterialArtifacts = {}, cache = new Map<string, string>(), env = process.env) {
  const issues: string[] = [];
  const check = (name: string, file: string, expected: string, tree = false, allowedRoot = file) => {
    try {
      const key = `${tree ? "tree" : "file"}:${file}:${allowedRoot}`;
      if (!cache.has(key)) cache.set(key, tree ? hashTree(file, { allowedRoot }).digest : sha(readFileSync(file)));
      if (cache.get(key) !== expected) issues.push(`运行材料已变化：${name}`);
    } catch { issues.push(`无法核对运行材料：${name}`); }
  };
  for (const artifact of [...(artifacts.runtime ?? []), ...(artifacts.targetBundles ?? [])]) {
    const file = path.resolve(root, artifact.path);
    if (!file.startsWith(`${path.resolve(root)}${path.sep}`)) { issues.push("运行材料路径超出仓库"); continue; }
    check(artifact.path, file, artifact.digest, artifact.kind === "cow-snapshot");
  }
  if (artifacts.dependencies) {
    const item = artifacts.dependencies;
    if (item.path !== "node_modules") issues.push("依赖材料路径无效");
    else check("node_modules", path.join(root, item.path), item.digest, true, root);
    if (item.nodeVersion !== process.version) issues.push("Node 运行版本已变化");
  }
  for (const binding of artifacts.environmentBindings ?? []) {
    const value = env[binding.name];
    if (binding.kind === "file" || binding.kind === "frozen-file") {
      if (!value) issues.push(`缺少运行环境：${binding.name}`);
      else check(binding.name, path.resolve(root, value), binding.digest);
    } else if (binding.kind === "missing" && !value) {
    } else issues.push(`外部环境未核对：${binding.name}`);
  }
  for (const item of artifacts.tools ?? []) {
    const name = path.basename(item.path);
    const file = name === "cargo-nextest" ? env.SDABLE_NEXTEST_PATH ?? path.join(root, ".test-results/tools/cargo-nextest")
      : name === "bundle-writer-lock" ? env.SDABLE_BUNDLE_WRITER_LOCK ?? path.resolve(root, env.CARGO_TARGET_DIR ?? "target", "debug/bundle-writer-lock") : null;
    if (!file) issues.push(`无法核对工具：${name}`);
    else check(name, path.resolve(root, file), item.digest);
  }
  return issues;
}

export function parseMacAvailablePercent(output: string | null | undefined) {
  const match = /System-wide memory free percentage:\s*(\d+(?:\.\d+)?)%/.exec(output ?? "");
  const value = Number(match?.[1]);
  return match && Number.isFinite(value) && value >= 0 && value <= 100 ? value : null;
}

export function parseLinuxAvailableMb(output: string | null | undefined) {
  const match = /^MemAvailable:\s*(\d+)\s+kB/m.exec(output ?? "");
  const value = Number(match?.[1]);
  return match && Number.isSafeInteger(value) ? Math.floor(value / 1024) : null;
}

export function resourceBudget(workers: number, system: { platform?: string; totalMb?: number; freeMb?: number; parallelism?: number; memoryPressureOutput?: string; linuxMeminfo?: string } = {}): ResourceBudget {
  const platform = system.platform ?? process.platform;
  const totalMb = system.totalMb ?? Math.floor(os.totalmem() / 1024 / 1024);
  const freeMb = system.freeMb ?? Math.floor(os.freemem() / 1024 / 1024);
  const parallelism = system.parallelism ?? os.availableParallelism();
  let availableMb = null;
  if (platform === "darwin") {
    let output = system.memoryPressureOutput;
    if (output === undefined) {
      const sample = spawnSync("/usr/bin/memory_pressure", ["-Q"], { encoding: "utf8", timeout: 3000 });
      output = sample.status === 0 ? sample.stdout : "";
    }
    const percent = parseMacAvailablePercent(output);
    if (percent !== null) availableMb = Math.floor(totalMb * percent / 100);
  } else if (platform === "linux") {
    let output = system.linuxMeminfo;
    if (output === undefined) {
      try { output = readFileSync("/proc/meminfo", "utf8"); } catch { output = ""; }
    }
    availableMb = parseLinuxAvailableMb(output);
  }
  availableMb ??= freeMb;
  const memoryMb = Math.max(1, Math.floor(Math.min(totalMb, availableMb) * 0.6));
  const cpu = Math.max(1, Math.min(parallelism, workers));
  return { cpu, memoryMb, providerSlots: Math.max(1, Number(process.env.SDABLE_TEST_PROVIDER_SLOTS ?? 1)), providerCalls: Number(process.env.SDABLE_TEST_PROVIDER_CALLS ?? 100), workers: cpu };
}
