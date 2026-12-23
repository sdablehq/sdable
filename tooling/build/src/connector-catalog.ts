import { spawnSync } from "node:child_process";
import { readFileSync, mkdtempSync, rmSync, writeFileSync, cpSync, mkdirSync, lstatSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { Ajv } from "ajv";
import { list as listArchive } from "tar";
import type { ApplicationConfiguration } from "./application-configuration.ts";
type CatalogBuildConfiguration = Pick<ApplicationConfiguration, "environment" | "connectors">;

export interface CatalogEntry {
  adapter: "codex" | "claude"; package: string; version: string; entry: string;
  integrity: string; releaseNotes: string; upstreamVersion: string | null;
  verifiedAgainst: { hostVersion: string; clientVersion: string; capabilities: string[]; evidence: string }[] | null;
}
export interface ConnectorCatalog { schemaVersion: 1; connectors: CatalogEntry[] }
export interface VerifiedConnectorArtifact { entry: CatalogEntry; archive: string }
export type ConnectorCompatibilityVerifier = (artifacts: readonly VerifiedConnectorArtifact[], configuration: CatalogBuildConfiguration) => Promise<void>;
export function validateConnectorCatalog(root: string, value: unknown): asserts value is ConnectorCatalog {
  const schema: unknown = JSON.parse(readFileSync(join(root, "connectors/catalog/catalog.schema.json"), "utf8"));
  const validate = new Ajv({ strict: true, allErrors: true, useDefaults: false, coerceTypes: false, removeAdditional: false }).compile<ConnectorCatalog>(schema as object);
  if (!validate(value)) throw new Error(`connectorCatalogInvalid: ${JSON.stringify(validate.errors)}`);
  if (new Set(value.connectors.map(entry => entry.adapter)).size !== value.connectors.length) throw new Error("connectorCatalogInvalid: duplicate adapter");
}
export type NpmCommand = (args: string[], cwd: string) => string;
const npmCommand: NpmCommand = (args, cwd) => {
  if (args[0] === "publish" || args[0] === "dist-tag") {
    const result = spawnSync("npm", args, { cwd, stdio: "inherit" });
    if (result.error || result.status !== 0) throw new Error("connectorCatalogPublishFailed: npm command failed; verify remote state before retrying");
    return "";
  }
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.toLowerCase().startsWith("npm_config_")));
  const userConfig = join(cwd, ".npm-user-config");
  const globalConfig = join(cwd, ".npm-global-config");
  writeFileSync(userConfig, ""); writeFileSync(globalConfig, "");
  const result = spawnSync("npm", args, { cwd, env: { ...env, NPM_CONFIG_USERCONFIG: userConfig, NPM_CONFIG_GLOBALCONFIG: globalConfig, NPM_CONFIG_CACHE: join(cwd, ".npm-cache") }, encoding: "utf8", maxBuffer: 8 * 1024 * 1024 });
  if (result.error || result.status !== 0) throw new Error("connectorCatalogPublishFailed: npm command failed; verify remote state before retrying");
  return result.stdout;
};
interface Metadata { name: string; version: string; dist: { integrity: string; tarball: string } }
function metadata(command: NpmCommand, packageSpec: string, registry: string, cwd: string): Metadata {
  return JSON.parse(command(["view", packageSpec, "--json", "--registry", registry, "--prefer-online"], cwd)) as Metadata;
}
export function connectorCatalogIntegrity(archive: string): string {
  return `sha512-${createHash("sha512").update(readFileSync(archive)).digest("base64")}`;
}
function registryMetadata(command: NpmCommand, spec: string, registry: string, cwd: string): Metadata {
  const actual = metadata(command, spec, registry, cwd);
  const location = new URL(actual.dist.tarball);
  const base = new URL(registry);
  if (location.origin !== base.origin || location.username || location.password || location.search || location.hash || !location.pathname.startsWith(base.pathname)) throw new Error("connectorCatalogMaterialChanged: artifact leaves the selected Registry");
  return actual;
}
function packedArchive(command: NpmCommand, spec: string | undefined, directory: string, registry?: string): string {
  const args = ["pack", ...(spec ? [spec] : []), "--ignore-scripts", "--json", "--pack-destination", directory];
  if (registry) args.push("--registry", registry, "--prefer-online", "--cache", join(directory, ".npm-cache"));
  const result = JSON.parse(command(args, directory)) as { filename: string }[];
  const filename = result.length === 1 ? result[0]?.filename : undefined;
  if (!filename || !/^[A-Za-z0-9@._-]+\.tgz$/.test(filename)) throw new Error("connectorCatalogInvalid: unexpected archive result");
  const archive = join(directory, filename);
  if (!lstatSync(archive).isFile()) throw new Error("connectorCatalogInvalid: archive is not a regular file");
  return archive;
}
export function catalogArchiveFiles(archive: string): Map<string, Buffer> {
  const files = new Map<string, Buffer>();
  const allowed = ["package/package.json", "package/catalog.json", "package/catalog.schema.json", "package/LICENSE"];
  let total = 0;
  listArchive({ file: archive, sync: true, strict: true, onReadEntry(entry) {
    if (entry.type !== "File" || !allowed.includes(entry.path) || files.has(entry.path) || entry.size > 8 * 1024 * 1024 || total + entry.size > 8 * 1024 * 1024) throw new Error("connectorCatalogInvalid: unsafe data archive members");
    total += entry.size;
    const chunks: Buffer[] = [];
    files.set(entry.path, Buffer.alloc(0));
    entry.on("data", (chunk: Buffer) => chunks.push(chunk));
    entry.on("end", () => files.set(entry.path, Buffer.concat(chunks)));
  } });
  if (files.size !== allowed.length) throw new Error("connectorCatalogInvalid: incomplete data archive");
  return files;
}
function verifyCatalogArchive(root: string, archive: string, version: string, input: ConnectorCatalog): void {
  const files = catalogArchiveFiles(archive);
  if (files.size !== 4) throw new Error("connectorCatalogInvalid: incomplete data package");
  const manifest = JSON.parse(files.get("package/package.json")!.toString("utf8")) as Record<string, unknown>;
  if (manifest.name !== "@sdable/connector-catalog" || manifest.version !== version || ["scripts", "bin", "main", "exports", "dependencies", "optionalDependencies", "peerDependencies", "bundledDependencies"].some(key => key in manifest)) throw new Error("connectorCatalogInvalid: package must contain only data");
  const catalog: unknown = JSON.parse(files.get("package/catalog.json")!.toString("utf8"));
  validateConnectorCatalog(root, catalog);
  if (JSON.stringify(catalog) !== JSON.stringify(input) || !files.get("package/catalog.schema.json")!.equals(readFileSync(join(root, "connectors/catalog/catalog.schema.json")))) throw new Error("connectorCatalogMaterialChanged: data package differs from validated input");
}
function verifyEntry(command: NpmCommand, entry: CatalogEntry, registry: string, cwd: string): VerifiedConnectorArtifact {
  const actual = registryMetadata(command, `${entry.package}@${entry.version}`, registry, cwd);
  if (actual.name !== entry.package || actual.version !== entry.version || actual.dist.integrity !== entry.integrity) throw new Error("connectorCatalogMaterialChanged: exact Connector identity differs from the verified input");
  const directory = mkdtempSync(join(cwd, "entry-readback-"));
  try {
    const archive = packedArchive(command, actual.dist.tarball, directory, registry);
    if (connectorCatalogIntegrity(archive) !== entry.integrity) throw new Error("connectorCatalogMaterialChanged: Connector archive differs from the verified input");
    const result = spawnSync("tar", ["-xOf", archive, "package/package.json"], { encoding: "utf8", maxBuffer: 1024 * 1024 });
    if (result.status !== 0) throw new Error("connectorCatalogInvalid: Connector archive has no readable manifest");
    const manifest = JSON.parse(result.stdout) as Record<string, unknown>;
    if (manifest.name !== entry.package || manifest.version !== entry.version) throw new Error("connectorCatalogMaterialChanged: Connector archive identity differs");
    return { entry: structuredClone(entry), archive };
  } catch (error) { rmSync(directory, { recursive: true, force: true }); throw error; }
}
export function prepareConnectorCatalog(root: string, input: unknown, version: string, configuration: CatalogBuildConfiguration, command: NpmCommand = npmCommand): { directory: string; archive: string; artifacts: VerifiedConnectorArtifact[]; cleanup: () => void } {
  validateConnectorCatalog(root, input);
  if (!/^\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?$/.test(version)) throw new Error("connectorCatalogInvalid: exact package version required");
  const directory = mkdtempSync(join(tmpdir(), "sdable-connector-catalog-"));
  const cleanup = () => rmSync(directory, { recursive: true, force: true });
  try {
    const artifacts = input.connectors.map(entry => verifyEntry(command, entry, configuration.connectors.npmRegistry, directory));
    const source = JSON.parse(readFileSync(join(root, "connectors/catalog/package.json"), "utf8")) as Record<string, unknown>;
    const manifest = { name: source.name, version, license: source.license, files: source.files, publishConfig: { access: "public", registry: configuration.connectors.npmRegistry, tag: "candidate" } };
    writeFileSync(join(directory, "package.json"), JSON.stringify(manifest));
    writeFileSync(join(directory, "catalog.json"), JSON.stringify(input));
    for (const name of ["catalog.schema.json", "LICENSE"]) cpSync(join(root, "connectors/catalog", name), join(directory, name));
    const archive = packedArchive(command, undefined, directory);
    verifyCatalogArchive(root, archive, version, input);
    return { directory, archive, artifacts, cleanup };
  } catch (error) { cleanup(); throw error; }
}
export async function publishConnectorCatalog(root: string, input: unknown, version: string, configuration: CatalogBuildConfiguration, verifyCompatibility: ConnectorCompatibilityVerifier, command: NpmCommand = npmCommand, reviewedArchive?: string): Promise<void> {
  if (typeof verifyCompatibility !== "function") throw new Error("connectorCompatibilityUnavailable: an actual compatibility validation owner is required before publication");
  const prepared = prepareConnectorCatalog(root, input, version, configuration, command);
  const registry = configuration.connectors.npmRegistry;
  const name = configuration.connectors.catalogPackage;
  try {
    const integrity = connectorCatalogIntegrity(prepared.archive);
    if (reviewedArchive !== undefined && connectorCatalogIntegrity(reviewedArchive) !== integrity) {
      throw new Error("connectorCatalogMaterialChanged: prepared catalog differs from the reviewed archive");
    }
    await verifyCompatibility(prepared.artifacts, structuredClone(configuration));
    command(["publish", prepared.archive, "--ignore-scripts", "--access", "public", "--tag", "candidate", "--registry", registry], prepared.directory);
    const actual = registryMetadata(command, `${name}@${version}`, registry, prepared.directory);
    if (actual.name !== name || actual.version !== version || actual.dist.integrity !== integrity) throw new Error("connectorCatalogMaterialChanged: published catalog identity differs");
    const readbackDirectory = join(prepared.directory, "catalog-readback");
    mkdirSync(readbackDirectory);
    const receivedArchive = packedArchive(command, actual.dist.tarball, readbackDirectory, registry);
    if (connectorCatalogIntegrity(receivedArchive) !== integrity) throw new Error("connectorCatalogMaterialChanged: readback archive differs");
    verifyCatalogArchive(root, receivedArchive, version, input as ConnectorCatalog);
    for (const entry of (input as ConnectorCatalog).connectors) verifyEntry(command, entry, registry, prepared.directory);
    let promotionError: unknown;
    try { command(["dist-tag", "add", `${name}@${version}`, configuration.connectors.catalogTag, "--registry", registry], prepared.directory); }
    catch (error) { promotionError = error; }
    const tags = JSON.parse(command(["view", name, "dist-tags", "--json", "--registry", registry, "--prefer-online"], prepared.directory)) as Record<string, string>;
    if (tags[configuration.connectors.catalogTag] !== version) throw promotionError ?? new Error(`connectorCatalogPromotionFailed: ${configuration.connectors.catalogTag} readback differs`);
  } finally { prepared.cleanup(); }
}
