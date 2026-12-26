import { buildCommand } from "../package-manager.ts";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import type { ChangedPath } from "./git.ts";
import { nativeOwners, type NativeTarget } from "./native.ts";

export const repositoryRoot = resolve(fileURLToPath(new URL("../../../../", import.meta.url)));
const versionPattern = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const productIds = ["app", "preview-web", "preview-tauri", "connector-catalog"] as const;

interface Delivery { id: string; upstreamVersion?: string; nativeTargets?: NativeTarget[]; resources?: string[] }
interface PackageManifest {
  name: string;
  version?: string;
  dependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  sdableDelivery?: Delivery;
}
interface WorkspaceEntry { name: string; path: string }
interface ReleasePackage { component: string; "release-type": string; "version-file"?: string; "initial-version"?: string; "include-component-in-tag"?: boolean; versioning?: string; prerelease?: boolean; "prerelease-type"?: string; "extra-files"?: { type: string; path: string; jsonpath: string }[] }
interface ReleaseConfig { "separate-pull-requests": boolean; packages: Record<string, ReleasePackage> }
export interface WorkspacePackage { name: string; root: string; manifest: PackageManifest; workspaceDependencies: string[] }
export interface ReleaseProduct { id: string; root: string; version: string; manifest: PackageManifest; nativeTargets: NativeTarget[]; resources: string[] }
export interface ReleaseFramework {
  root: string;
  packages: Map<string, WorkspacePackage>;
  products: Map<string, ReleaseProduct>;
  native: Map<string, Set<string>>;
  config: ReleaseConfig;
}
export interface ReleaseImpact { validationSet: string[]; unknown: string[]; causes: Record<string, string[]> }

function json<T>(path: string): T { return JSON.parse(readFileSync(path, "utf8")) as T; }
function slash(path: string): string { return path.split(sep).join("/"); }
function within(path: string, directory: string): boolean { return path === directory || path.startsWith(`${directory}/`); }
function requireEqual(actual: unknown, expected: unknown, label: string): void {
  if (actual !== expected) throw new Error(`${label}: expected ${expected}, got ${actual ?? "missing"}`);
}
function requireExtra(entry: ReleasePackage, type: string, path: string, jsonpath: string): void {
  if (!entry["extra-files"]?.some(file => file.type === type && file.path === path && file.jsonpath === jsonpath)) {
    throw new Error(`${entry.component}: Release Please does not update ${path} ${jsonpath}`);
  }
}

function workspaceEntries(root: string): WorkspaceEntry[] {
  const { command, args } = buildCommand("pnpm", ["-r", "list", "--depth", "-1", "--json"]);
  const result = spawnSync(command, args, { cwd: root, encoding: "utf8", windowsHide: true });
  if (result.error || result.status !== 0) throw new Error(`pnpm workspace discovery failed: ${result.stderr || result.error}`);
  return (JSON.parse(result.stdout) as WorkspaceEntry[]).filter(entry => resolve(entry.path) !== resolve(root));
}

function parsePackages(root: string, entries: WorkspaceEntry[]): Map<string, WorkspacePackage> {
  const packages = new Map<string, WorkspacePackage>();
  for (const entry of entries) {
    const path = slash(relative(root, entry.path));
    if (path.startsWith("../") || path === "") throw new Error(`Workspace package outside repository: ${entry.path}`);
    const manifest = json<PackageManifest>(join(entry.path, "package.json"));
    if (!manifest.name || packages.has(manifest.name)) throw new Error(`Missing or duplicate workspace name: ${path}`);
    packages.set(manifest.name, { name: manifest.name, root: path, manifest, workspaceDependencies: [] });
  }
  for (const pkg of packages.values()) {
    const declared = { ...pkg.manifest.dependencies, ...pkg.manifest.devDependencies, ...pkg.manifest.optionalDependencies };
    pkg.workspaceDependencies = Object.entries(declared).filter(([name, spec]) => {
      if (!packages.has(name)) return false;
      if (!spec.startsWith("workspace:")) throw new Error(`${pkg.name}: local ${name} must use workspace: dependency`);
      return true;
    }).map(([name]) => name);
  }
  return packages;
}

function productFrom(pkg: WorkspacePackage, root: string): ReleaseProduct | undefined {
  const delivery = pkg.manifest.sdableDelivery;
  if (!delivery) return undefined;
  if (!productIds.includes(delivery.id as typeof productIds[number])) throw new Error(`${pkg.name}: unknown sdableDelivery id ${delivery.id}`);
  if (!pkg.manifest.version || !versionPattern.test(pkg.manifest.version)) throw new Error(`${delivery.id}: invalid product version`);
  const targets = delivery.nativeTargets ?? [];
  const resources = delivery.resources ?? [];
  for (const path of resources) {
    const absolute = resolve(root, pkg.root, path);
    if (!absolute.startsWith(`${root}${sep}`) || !existsSync(absolute)) throw new Error(`${delivery.id}: missing resource ${path}`);
  }
  return { id: delivery.id, root: pkg.root, version: pkg.manifest.version, manifest: pkg.manifest, nativeTargets: targets, resources };
}

export function inspectReleaseFramework(root = repositoryRoot, options: { readonly native?: boolean } = {}): ReleaseFramework {
  const packages = parsePackages(root, workspaceEntries(root));
  const products = new Map<string, ReleaseProduct>();
  for (const pkg of packages.values()) {
    const product = productFrom(pkg, root);
    if (product) {
      if (products.has(product.id)) throw new Error(`Duplicate product identity ${product.id}`);
      products.set(product.id, product);
    }
  }
  for (const id of productIds) if (!products.has(id)) throw new Error(`Missing product ${id}`);
  const config = json<ReleaseConfig>(join(root, "release-please-config.json"));
  const releaseManifest = json<Record<string, string>>(join(root, ".release-please-manifest.json"));
  requireEqual(config["separate-pull-requests"], true, "Independent Release PRs");
  for (const product of products.values()) {
    const entry = config.packages[product.root];
    if (!entry) throw new Error(`${product.id}: Release Please root is missing: ${product.root}`);
    requireEqual(entry.component, product.id, `${product.id} Release Please component`);
    if (product.id === "app") requireEqual(entry["include-component-in-tag"], false, "App tag identity");
    else if (entry["include-component-in-tag"] === false) throw new Error(`${product.id}: component tag must remain enabled`);
    requireEqual(entry["release-type"], "simple", `${product.id} release type`);
    requireEqual(entry["version-file"], "version.txt", `${product.id} version file`);
    requireEqual(readFileSync(join(root, product.root, "version.txt"), "utf8").trim(), product.version, `${product.root}/version.txt version`);
    requireExtra(entry, "json", `/${product.root}/package.json`, "$.version");
    if (product.id === "app") {
      requireExtra(entry, "json", `/${product.root}/host/tauri.conf.json`, "$.version");
      requireExtra(entry, "toml", `/${product.root}/host/Cargo.toml`, "$.package.version");
      requireEqual(json<{ version: string }>(join(root, product.root, "host/tauri.conf.json")).version, product.version, `${product.root}/host/tauri.conf.json version`);
      requireEqual(readFileSync(join(root, product.root, "host/Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)?.[1], product.version, `${product.root}/host/Cargo.toml version`);
      requireEqual(readFileSync(join(root, "Cargo.lock"), "utf8").match(/\[\[package\]\]\r?\nname = "sdable-desktop"\r?\nversion = "([^"]+)"/)?.[1], product.version, "Cargo.lock version");
    }
    if (!existsSync(join(root, product.root, "CHANGELOG.md"))) throw new Error(`${product.id}: missing changelog`);
    const releaseVersion = releaseManifest[product.root] ?? entry["initial-version"];
    requireEqual(releaseVersion, product.version, `.release-please-manifest.json ${product.root} version`);
  }
  for (const key of Object.keys(config.packages)) if (![...products.values()].some(product => product.root === key)) throw new Error(`Unregistered Release Please root ${key}`);
  for (const key of Object.keys(releaseManifest)) if (!config.packages[key]) throw new Error(`Unregistered Release Please manifest root ${key}`);
  const native = options.native === false ? new Map<string, Set<string>>() : nativeOwners(root, [...products.values()]);
  return { root, packages, products, native, config };
}

function consumers(name: string, framework: ReleaseFramework): Set<string> {
  const reachable = new Set([name]);
  const pending = [name];
  while (pending.length) {
    const dependency = pending.pop()!;
    for (const pkg of framework.packages.values()) {
      if (pkg.workspaceDependencies.includes(dependency) && !reachable.has(pkg.name)) {
        reachable.add(pkg.name);
        pending.push(pkg.name);
      }
    }
  }
  return new Set([...framework.products.values()].filter(product => {
    const pkg = [...framework.packages.values()].find(item => item.root === product.root);
    return pkg && reachable.has(pkg.name);
  }).map(product => product.id));
}

function isGovernance(path: string): boolean {
  return /^(docs|openspec|\.codex|\.github)\//.test(path) || /^(README|AGENTS|LICENSE|NOTICE)(\.|$)/.test(path)
    || /^(release-please-config\.json|\.release-please-manifest\.json)$/.test(path)
    || path === ".gitignore";
}

function pathOwners(path: string, framework: ReleaseFramework): Set<string> | undefined {
  const direct = new Set<string>();
  for (const product of framework.products.values()) {
    for (const resource of product.resources) {
      const location = slash(relative(framework.root, resolve(framework.root, product.root, resource)));
      if (within(path, location)) direct.add(product.id);
    }
  }
  if (isGovernance(path) && !direct.size) return new Set();
  if (/^(package\.json|pnpm-workspace\.yaml|pnpm-lock\.yaml|Cargo\.toml|Cargo\.lock|tsconfig[^/]*\.json)$/.test(path) || path.startsWith("scripts/") || path.startsWith("config/")) {
    return new Set(framework.products.keys());
  }
  for (const product of framework.products.values()) {
    if (path === `${product.root}/version.txt` || path === `${product.root}/CHANGELOG.md`) return new Set();
  }
  let owningPackage: WorkspacePackage | undefined;
  for (const pkg of framework.packages.values()) if (within(path, pkg.root) && (!owningPackage || pkg.root.length > owningPackage.root.length)) owningPackage = pkg;
  if (owningPackage) for (const id of consumers(owningPackage.name, framework)) direct.add(id);
  for (const [root, ids] of framework.native) if (within(path, root)) for (const id of ids) direct.add(id);
  if (direct.size) return direct;
  if (owningPackage) return new Set();
  if (path.startsWith("quality/")) return new Set(framework.products.keys());
  return undefined;
}

export function deriveReleaseSets(changes: ChangedPath[], framework: ReleaseFramework, baseline?: ReleaseFramework): ReleaseImpact {
  const validation = new Set<string>();
  const unknown: string[] = [];
  const causes: Record<string, string[]> = {};
  for (const change of changes) {
    for (const [path, view] of [[change.before, baseline], [change.after, framework]] as const) {
      if (!path) continue;
      if (!view) continue;
      const owners = pathOwners(path, view);
      if (!owners) { unknown.push(path); continue; }
      for (const id of owners) {
        validation.add(id);
        (causes[id] ??= []).push(`${change.status}:${path}`);
      }
    }
  }
  return { validationSet: [...validation].sort(), unknown: [...new Set(unknown)].sort(), causes };
}
