import makeFetch from "make-fetch-happen";
import npmPackageArg from "npm-package-arg";
import ssri from "ssri";
import { mkdir, readFile, realpath, rm, writeFile } from "node:fs/promises";
import { isAbsolute, join } from "node:path";
import { registryContainsUrl } from "./registry-closure.ts";
import { loadSelectedNpm, RegistryPackumentCache } from "./selected-npm.ts";

export interface RegistryOperationInput {
  readonly action: "probe" | "install" | "catalog";
  readonly npmPath: string;
  readonly registry: string;
  readonly spec: string;
  readonly workingDirectory: string;
  readonly cache: string;
  readonly expectedIntegrity?: string;
}
export interface RegistryDataArchive { readonly name: string; readonly version: string; readonly integrity: string; readonly url: string; readonly bytes: string; }
export type RegistryOperationResult = { readonly status: "verified"; readonly integrity?: string; readonly archive?: RegistryDataArchive };
interface Manifest { name: string; version: string; dist: { integrity: string; tarball: string }; }
interface LockedPackage { name?: string; version?: string; resolved?: string; integrity?: string; link?: boolean; optional?: boolean; os?: string[]; cpu?: string[]; }
interface PackageLock { packages: Record<string, LockedPackage>; }

export class RegistryOperationError extends Error {
  readonly code = "connector_registry_metadata_invalid";
}
function fail(message: string): never { throw new RegistryOperationError(message); }
function causeDetail(error: unknown): string {
  const value = error as { code?: unknown; statusCode?: unknown; message?: unknown } | null;
  const parts = [
    typeof value?.code === "string" ? value.code : undefined,
    typeof value?.statusCode === "number" ? `HTTP ${value.statusCode}` : undefined,
    typeof value?.message === "string" ? value.message : undefined,
  ].filter((part): part is string => Boolean(part));
  const detail = (parts.join(": ") || "no Registry detail").replace(/\s+/g, " ").trim();
  return detail.length > 400 ? `${detail.slice(0, 397)}...` : detail;
}
export function registryArchiveMatchesIntegrity(bytes: Buffer, integrity: string): boolean {
  try { return Boolean(ssri.checkData(bytes, integrity)); } catch { return false; }
}
function integrityValid(value: unknown): value is string {
  return typeof value === "string" && /^sha512-[A-Za-z0-9+/]{86}==$/.test(value) && Buffer.from(value.slice(7), "base64").length === 64;
}
function selector(spec: string) {
  let parsed;
  try { parsed = npmPackageArg(spec); } catch { fail("Configured Registry package selector is invalid"); }
  if (!["version", "range", "tag"].includes(parsed.type) || !parsed.name || !parsed.escapedName) {
    fail("Configured Registry selected package is not a Registry selector");
  }
  return parsed;
}
function validateInput(value: unknown): RegistryOperationInput {
  const input = value as RegistryOperationInput;
  if (!input || typeof input !== "object" || !["probe", "install", "catalog"].includes(input.action) ||
      [input.npmPath, input.workingDirectory, input.cache].some(path => typeof path !== "string" || !isAbsolute(path)) ||
      typeof input.registry !== "string" || typeof input.spec !== "string" || !registryContainsUrl(input.registry, input.registry.endsWith("/") ? input.registry : `${input.registry}/`)) {
    fail("Registry operation input is invalid");
  }
  if (input.action === "install" && !integrityValid(input.expectedIntegrity)) fail("Registry installation requires its selected package integrity");
  const selected = selector(input.spec);
  if (input.action === "catalog") {
    if (selected.name !== "@sdable/connector-catalog" || selected.type !== "tag" || !["test", "stable"].includes(selected.rawSpec)) {
      fail("Catalog read requires the supported data package and build channel tag");
    }
  } else if (selected.type !== "version") fail("Registry operation requires an exact selected package version");
  return { ...input, registry: input.registry.endsWith("/") ? input.registry : `${input.registry}/` };
}
function parseJson(value: string): unknown {
  try { return JSON.parse(value) as unknown; } catch { fail("Configured Registry package metadata is invalid"); }
}
function validateManifest(value: unknown, registry: string): Manifest {
  const manifest = value as Partial<Manifest> | null;
  if (!manifest || typeof manifest.name !== "string" || typeof manifest.version !== "string" ||
      typeof manifest.dist?.tarball !== "string" || !registryContainsUrl(registry, manifest.dist.tarball) ||
      !manifest.dist.integrity?.trim()) fail("Configured Registry package metadata is outside the configured Registry");
  return manifest as Manifest;
}
export function validateRegistryLock(lock: unknown, registry: string, packageName: string, version: string, expectedIntegrity?: string): readonly LockedPackage[] {
  const packages = (lock as Partial<PackageLock> | null)?.packages;
  const selected = packages?.[`node_modules/${packageName}`];
  if (!packages || selected?.version !== version || (expectedIntegrity !== undefined && selected.integrity !== expectedIntegrity)) {
    fail("Local Connector lock omits its exact selected package or integrity");
  }
  const items: LockedPackage[] = [];
  for (const [name, item] of Object.entries(packages)) {
    if (!name) continue;
    if (!item || item.link || !item.version || !item.integrity?.trim() || typeof item.resolved !== "string" || !registryContainsUrl(registry, item.resolved)) {
      fail("Local Connector dependency is outside the configured Registry");
    }
    items.push(item);
  }
  return items;
}

function platformAllows(constraint: string[] | undefined, current: string): boolean {
  if (!Array.isArray(constraint) || constraint.length === 0) return true;
  if (constraint.includes(`!${current}`)) return false;
  return constraint.includes("any") || constraint.includes(current)
    || constraint.every(value => typeof value === "string" && value.startsWith("!"));
}

export function registryArchiveRequiredOnHost(item: LockedPackage): boolean {
  return item.optional !== true
    || (platformAllows(item.os, process.platform) && platformAllows(item.cpu, process.arch));
}

export async function executeRegistryOperation(value: unknown): Promise<RegistryOperationResult> {
  const supplied = validateInput(value);
  await mkdir(supplied.workingDirectory, { recursive: true });
  const input = { ...supplied, workingDirectory: await realpath(supplied.workingDirectory) };
  const selected = selector(input.spec);
  const cachePath = join(input.cache, "_cacache");
  await rm(cachePath, { recursive: true, force: true });
  await mkdir(cachePath, { recursive: true });
  let npm;
  try { npm = await loadSelectedNpm(input.npmPath); } catch { fail("Selected npm resolver is unavailable"); }
  async function safeFetch(url: string, accept: string, integrity?: string): Promise<Buffer> {
    if (!registryContainsUrl(input.registry, url)) fail("Configured Registry package source is outside the configured Registry");
    try {
      const response = await makeFetch(url, { redirect: "error", retry: { retries: 0 }, timeout: 30_000,
        cache: "reload", cachePath, headers: { accept }, noProxy: "*", ...(integrity ? { integrity, algorithms: [ssri.parse(integrity)!.pickAlgorithm()] } : {}) });
      if (response.status === 404) throw Object.assign(new Error("Configured Registry package material is unavailable"), { code: "E404" });
      if (!response.ok) fail("Configured Registry package material is unavailable");
      return await response.buffer();
    } catch (error) {
      if (error instanceof RegistryOperationError || (error as { code?: string })?.code === "E404") throw error;
      fail("Configured Registry package material could not be fetched without redirecting or changing integrity");
    }
  }
  const packumentCache = new RegistryPackumentCache(async url => parseJson((await safeFetch(url, "application/json")).toString("utf8")));
  const options = { path: input.workingDirectory, cache: cachePath, registry: input.registry,
    packumentCache, offline: true, git: false, ignoreScripts: true, audit: false, fund: false,
    updateNotifier: false, workspaces: false, fetchRetries: 0, omit: ["dev"],
    allowGit: "none", allowRemote: "none", allowFile: "none", allowDirectory: "none" };
  let root: Manifest;
  try { root = validateManifest(await npm.pacote.manifest(input.spec, options), input.registry); }
  catch (error) { if (error instanceof RegistryOperationError) throw error; throw new RegistryOperationError(`Configured Registry selected package could not be resolved: ${causeDetail(error)}`, { cause: error }); }
  if (root.name !== selected.name || (input.action !== "catalog" && root.version !== selected.rawSpec)) fail("Configured Registry selected package identity changed");
  if (!integrityValid(root.dist.integrity)) fail("Configured Registry selected package integrity is invalid");
  if (input.action === "probe") return { status: "verified", integrity: root.dist.integrity };
  if (input.action === "catalog") {
    const bytes = await safeFetch(root.dist.tarball, "application/octet-stream", root.dist.integrity);
    if (bytes.length > 8 * 1024 * 1024) fail("Catalog archive exceeds supported data material");
    return { status: "verified", archive: { name: root.name, version: root.version,
      integrity: root.dist.integrity, url: root.dist.tarball, bytes: bytes.toString("base64") } };
  }
  if (root.dist.integrity !== input.expectedIntegrity) fail("Configured Registry selected package integrity changed");
  await rm(join(input.workingDirectory, "package-lock.json"), { force: true });
  await rm(join(input.workingDirectory, "node_modules"), { recursive: true, force: true });
  await writeFile(join(input.workingDirectory, "package.json"), JSON.stringify({ name: "sdable-registry-installation", version: "0.0.0", private: true, dependencies: { [selected.name!]: selected.rawSpec } }));
  try { await new npm.Arborist({ ...options, packageLockOnly: true }).reify(); }
  catch (error) { if (error instanceof RegistryOperationError) throw error; throw new RegistryOperationError(`Offline npm resolution failed; dependency is unavailable or declares a non-Registry source: ${causeDetail(error)}`, { cause: error }); }
  const lock = parseJson(await readFile(join(input.workingDirectory, "package-lock.json"), "utf8"));
  const packages = validateRegistryLock(lock, input.registry, selected.name!, selected.rawSpec, input.expectedIntegrity);
  const tarballs = new Map<string, string>();
  for (const item of packages) {
    if (!registryArchiveRequiredOnHost(item)) continue;
    if (tarballs.has(item.resolved!) && tarballs.get(item.resolved!) !== item.integrity) fail("Configured Registry tarball has conflicting integrity");
    tarballs.set(item.resolved!, item.integrity!);
  }
  for (const [url, integrity] of tarballs) await safeFetch(url, "application/octet-stream", integrity);
  try {
    const cleanOptions = { ...options, allowRemote: "all", packageLock: true, save: false };
    const clean = new npm.Arborist(cleanOptions);
    await clean.loadVirtual();
    const virtual = new Map(clean.virtualTree.inventory);
    await clean.buildIdealTree();
    if (npm.validateLockfile(virtual, clean.idealTree.inventory).length) fail("Offline npm installation lock is inconsistent");
    await clean.reify(cleanOptions);
  } catch (error) {
    if (error instanceof RegistryOperationError) throw error;
    throw new RegistryOperationError(`Offline npm clean installation failed; verified cache material is unavailable: ${causeDetail(error)}`, { cause: error });
  }
  return { status: "verified" };
}
