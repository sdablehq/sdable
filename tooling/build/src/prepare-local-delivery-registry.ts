import { createHash } from "node:crypto";
import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { realpathSync, writeFileSync } from "node:fs";
import { appendHandlingError } from "@sdable/node-operations/error-diagnostics";
import { basename, join, resolve } from "node:path";
import { prepareConnectorCatalog, validateConnectorCatalog } from "./connector-catalog.ts";
import { spawnSync } from "node:child_process";
import type { ApplicationBuildContext } from "./application-build-context.ts";
import { executeRegistryOperation, registryArchiveMatchesIntegrity, validateRegistryLock } from "../../../apps/desktop/sidecars/npm/registry-operation.ts";

interface LockedPackage { name?: string; version?: string; resolved?: string; integrity?: string; link?: boolean }
interface PackageLock { packages: Record<string, LockedPackage> }
interface PackedPackage { name: string; version: string; filename: string; integrity: string }
interface Distribution { integrity: string }
export interface LocalRegistryPreparationOptions {
  readonly allowUpstream?: boolean;
  readonly upstreamRegistry?: string;
  readonly registryUserconfig?: string;
  readonly codexTarball?: string;
  readonly claudeTarball?: string;
}

export async function verifyPreparedDependencyArchive(path: string, integrity: string): Promise<void> {
  if (!registryArchiveMatchesIntegrity(await readFile(path), integrity)) {
    throw new Error("Prepared dependency differs from its resolved integrity");
  }
}

export const validateLocalRegistryLock = validateRegistryLock;

export async function prepareLocalRegistry(
  root: string, context: ApplicationBuildContext, stage: string, options: LocalRegistryPreparationOptions = {},
): Promise<readonly { readonly destination: string; readonly value: unknown }[]> {
  const registry = context.configuration.connectors.npmRegistry;
  const config = new URL(registry);
  if (context.environment !== "test") throw new Error("Local Registry preparation requires test configuration");
  if (Boolean(options.allowUpstream) !== Boolean(options.upstreamRegistry)) throw new Error("Upstream preparation requires both allow-upstream and an explicit Registry");
  if (options.upstreamRegistry) {
    const upstream = new URL(options.upstreamRegistry);
    if (upstream.protocol !== "https:" || upstream.username || upstream.password || upstream.hash) throw new Error("Upstream Registry must be explicit public HTTPS");
  }
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => {
    const key = name.toLowerCase();
    return !key.startsWith("npm_config_") && !["http_proxy", "https_proxy", "all_proxy", "no_proxy", "npm_token", "node_auth_token"].includes(key);
  }));
  await mkdir(stage, { recursive: true });
  const emptyUserconfig = join(stage, "npm-empty-userconfig");
  const globalconfig = join(stage, "npm-globalconfig");
  const localUserconfig = join(stage, "npm-local-userconfig");
  await rm(localUserconfig, { force: true });
  await writeFile(emptyUserconfig, "", { mode: 0o600 });
  await writeFile(globalconfig, "", { mode: 0o600 });
  let credentials = "";
  if (options.registryUserconfig) {
    const prefix = `//${config.host}${config.pathname}`;
    const supplied = await readFile(options.registryUserconfig, "utf8");
    credentials = supplied.split(/\r?\n/).filter(line => {
      const key = line.split("=", 1)[0]?.trim();
      return key !== undefined && ["_authToken", "_auth", "username", "_password", "email", "always-auth"].some(field => key === `${prefix}:${field}`);
    }).join("\n");
    if (!credentials || credentials.includes("${")) throw new Error("Preparation requires explicit credentials scoped to the configured local Registry");
  }
  await writeFile(localUserconfig, `${credentials}\n`, { mode: 0o600 });
  let failure: unknown;
  try {
  function npm(args: readonly string[], cwd: string, registryUrl: string, userconfig = emptyUserconfig, allowFailure = false): string | undefined {
    const actualCwd = realpathSync(cwd);
    writeFileSync(join(cwd, ".npmrc"), "");
    const invocation = [...args, "--registry", registryUrl, "--userconfig", userconfig, "--globalconfig", globalconfig,
      "--cache", join(actualCwd, "npm-cache"), "--prefix", actualCwd, "--workspaces=false", "--fetch-retries=0", "--fetch-timeout=30000", "--update-notifier=false", "--audit=false", "--fund=false", "--ignore-scripts"];
    const result = spawnSync("npm", invocation, { cwd: actualCwd, env, encoding: "utf8", timeout: 120_000, maxBuffer: 16 * 1024 * 1024 });
    if (result.error || result.status !== 0) {
      if (allowFailure) return undefined;
      throw new Error(`Local preparation npm ${args[0]} failed; required Registry or package is unavailable`);
    }
    return result.stdout;
  }
  const npmPath = spawnSync("/usr/bin/which", ["npm"], { env, encoding: "utf8" }).stdout?.trim();
  if (!npmPath) throw new Error("Local preparation requires an explicit available npm executable");
  let probeIndex = 0;
  async function distribution(spec: string): Promise<Distribution | undefined> {
    const workingDirectory = join(stage, `registry-probe-${probeIndex++}`);
    try {
      const result = await executeRegistryOperation({ action: "probe", npmPath, registry, spec, workingDirectory,
        cache: join(workingDirectory, "npm-cache") });
      return { integrity: result.integrity! };
    } catch { return undefined; }
  }
  const declaration: unknown = JSON.parse(await readFile(join(root, "connectors/catalog/catalog.json"), "utf8"));
  validateConnectorCatalog(root, declaration);
  if (declaration.connectors.length !== 2 ||
      new Set(declaration.connectors.map(item => item.adapter)).size !== 2 ||
      declaration.connectors.some(item => !["codex", "claude"].includes(item.adapter))) throw new Error("Local preparation requires the complete declared Connector directory");

  async function pack(spec: string, registryUrl: string, directory: string): Promise<PackedPackage & { path: string }> {
    await mkdir(directory, { recursive: true });
    const result = JSON.parse(npm(["pack", spec, "--ignore-scripts", "--json", "--pack-destination", directory], directory, registryUrl)!) as PackedPackage[];
    if (result.length !== 1 || !result[0] || basename(result[0].filename) !== result[0].filename) throw new Error("Prepared npm package identity is invalid");
    const item = result[0];
    const path = join(directory, item.filename);
    const manifestRead = spawnSync("/usr/bin/tar", ["-xOf", path, "package/package.json"], { encoding: "utf8", maxBuffer: 1024 * 1024 });
    if (manifestRead.error || manifestRead.status !== 0) throw new Error("Prepared npm tarball omits its package manifest");
    const manifest = JSON.parse(manifestRead.stdout) as { name: string; version: string; private?: boolean; publishConfig?: Record<string, unknown> };
    if (manifest.name !== item.name || manifest.version !== item.version || manifest.private) {
      throw new Error("Prepared npm tarball identity is invalid or private");
    }
    const allowedPublishConfig = ["access", "registry", "tag", "provenance", "ignore"];
    if (Object.keys(manifest.publishConfig ?? {}).some(key => !allowedPublishConfig.includes(key))) {
      throw new Error(`Prepared npm tarball has unsupported publish configuration: ${item.name}@${item.version}`);
    }
    const integrity = `sha512-${createHash("sha512").update(await readFile(path)).digest("base64")}`;
    if (item.integrity !== integrity) throw new Error("Prepared npm tarball differs from npm integrity");
    return { ...item, path };
  }
  async function publish(item: PackedPackage & { path: string }): Promise<void> {
    const existing = await distribution(`${item.name}@${item.version}`);
    if (existing) {
      if (existing.integrity !== item.integrity) throw new Error("Local Registry already has different bytes for an immutable package version");
      return;
    }
    if (!credentials) throw new Error("Publishing prepared packages requires explicit local Registry credentials");
    npm(["publish", item.path, "--ignore-scripts", "--access", "public", "--provenance=false", "--tag", "sdable-local"], stage, registry, localUserconfig);
    if ((await distribution(`${item.name}@${item.version}`))?.integrity !== item.integrity) throw new Error("Published local npm package did not read back with its integrity");
  }

  for (const item of declaration.connectors) {
    const spec = `${item.package}@${item.version}`;
    const packageStage = join(stage, item.adapter);
    await mkdir(packageStage, { recursive: true });
    if (options.allowUpstream) {
      const localTarball = item.adapter === "codex" ? options.codexTarball : options.claudeTarball;
      const packed = await pack(localTarball ? resolve(root, localTarball) : spec, options.upstreamRegistry!, join(packageStage, "tarballs"));
      if (packed.name !== item.package || packed.version !== item.version) throw new Error("Connector tarball differs from its declared package identity");
      const resolveStage = join(packageStage, "upstream-resolution");
      await mkdir(resolveStage, { recursive: true });
      await writeFile(join(resolveStage, "package.json"), '{"name":"sdable-local-preparation","version":"0.0.0","private":true}\n');
      npm(["install", packed.path, "--package-lock-only", "--ignore-scripts", "--omit=dev", "--no-audit", "--no-fund", "--save-exact"], resolveStage, options.upstreamRegistry!);
      const lock = JSON.parse(await readFile(join(resolveStage, "package-lock.json"), "utf8")) as PackageLock;
      for (const [name, dependency] of Object.entries(lock.packages)) {
        if (!name || name === `node_modules/${item.package}`) continue;
        const packageName = dependency.name ?? name.slice(name.lastIndexOf("node_modules/") + "node_modules/".length);
        if (!dependency.version || !dependency.integrity || !dependency.resolved?.startsWith("https://")) throw new Error("Upstream dependency is not pinned public npm material");
        const tarball = await pack(`${packageName}@${dependency.version}`, options.upstreamRegistry!, join(packageStage, "tarballs"));
        await verifyPreparedDependencyArchive(tarball.path, dependency.integrity);
        await publish(tarball);
      }
      await publish(packed);
    }
    const selected = await distribution(spec);
    if (!selected) throw new Error("Required Connector package is absent from the local Registry; explicit upstream preparation is disabled");
    const verification = join(packageStage, "local-verification");
    await rm(verification, { recursive: true, force: true });
    await executeRegistryOperation({ action: "install", npmPath, registry, spec, workingDirectory: verification,
      cache: join(verification, "npm-cache"), expectedIntegrity: selected.integrity });
    if (selected.integrity !== item.integrity) throw new Error("Prepared Connector integrity differs from the declared directory");
  }
  const product = JSON.parse(await readFile(join(root, "connectors/catalog/package.json"), "utf8")) as { version: string };
  const prepared = prepareConnectorCatalog(root, declaration, product.version, context.configuration,
    (args, cwd) => npm(args, cwd, registry)!);
  try {
    const packed = await pack(prepared.archive, registry, join(stage, "directory-tarball"));
    await publish(packed);
    const tags = JSON.parse(npm(["view", packed.name, "dist-tags", "--json", "--prefer-online"], stage, registry)!) as Record<string, string>;
    if (tags[context.configuration.connectors.catalogTag] !== packed.version) {
      if (!credentials) throw new Error("Publishing the prepared local directory tag requires explicit Registry credentials");
      npm(["dist-tag", "add", `${packed.name}@${packed.version}`, context.configuration.connectors.catalogTag], stage, registry, localUserconfig);
    }
    const workingDirectory = join(stage, "directory-readback");
    const result = await executeRegistryOperation({ action: "catalog", npmPath, registry,
      spec: `${packed.name}@${context.configuration.connectors.catalogTag}`, workingDirectory, cache: join(workingDirectory, "cache") });
    if (result.archive?.integrity !== packed.integrity || result.archive.version !== packed.version ||
        !Buffer.from(result.archive.bytes, "base64").equals(await readFile(prepared.archive))) {
      throw new Error("Prepared local directory did not read back as the verified data package");
    }
  } finally { prepared.cleanup(); }
  return [];
  } catch (error) { failure = error; throw error; }
  finally {
    try { await rm(localUserconfig, { force: true }); }
    catch (secondary) { if (failure !== undefined) throw appendHandlingError(failure, secondary); throw secondary; }
  }
}
