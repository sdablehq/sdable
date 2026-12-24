import { requirePreviewTarget } from "./desktop-target.ts";
import { publishBytes } from "@sdable/node-operations/publication";
import { createPublicKey, verify } from "node:crypto";
import { readFileSync, statSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { joinArtifactUrl, resolveApplicationBuildContext } from "./application-build-context.ts";
import { sha256File, withBuildOwner } from "./build-cache.ts";
import {
  signingPayload,
  type PreviewBundleSignatureSource,
} from "./preview-bundle-signature.ts";

export interface PreviewCatalogEntry extends PreviewBundleSignatureSource {
  url: string;
  signature: string;
}
export interface PreviewCatalog { schemaVersion: number; bundles: PreviewCatalogEntry[] }
interface ReleaseConfig {
  packages: Record<string, { component?: string; "include-component-in-tag"?: boolean }>;
}
function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

const root = fileURLToPath(new URL("../../../", import.meta.url));
const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args: process.argv.slice(2) });
const [requested, candidatePath, assetDirectory, outputPath, existingPath] = remainingArgs;
if (!requested || !candidatePath || !assetDirectory || !outputPath) {
  throw new Error("Usage: prepare-preview-release-catalog.ts <preview-id|all> CANDIDATE_CATALOG ASSET_DIR OUTPUT_JSON [EXISTING_CATALOG] [--env test|production]");
}
const versions = Object.fromEntries(["web", "tauri"].map(id => [id,
  JSON.parse(readFileSync(join(root, "previews", id, "package.json"), "utf8")).version as string,
])) as Record<string, string>;
const releaseConfig = JSON.parse(readFileSync(join(root, "release-please-config.json"), "utf8")) as ReleaseConfig;
const selected = requested === "all" ? Object.keys(versions) : [requested];
for (const id of selected) {
  if (!versions[id]) throw new Error(`Unregistered Preview: ${id}`);
  const unit = releaseConfig.packages[`previews/${id}`];
  if (unit?.component !== `preview-${id}` || unit["include-component-in-tag"] === false) {
    throw new Error(`Preview ${id} has no independent Release Please tag`);
  }
}

const rawPublicKey = Buffer.from(resolved.context.configuration.delivery.publicKey, "base64");
if (rawPublicKey.length !== 32) throw new Error("Invalid Preview signing public key");
const publicKey = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), rawPublicKey]),
  format: "der",
  type: "spki",
});

function readCatalog(path: string): PreviewCatalog {
  const catalog: unknown = JSON.parse(readFileSync(path, "utf8"));
  if (!isRecord(catalog) || catalog.schemaVersion !== 1 || !Array.isArray(catalog.bundles)) throw new Error(`Invalid Preview catalog: ${path}`);
  return catalog as unknown as PreviewCatalog;
}

function validateEntry(value: unknown, requireCurrentVersion = true): string {
  if (!isRecord(value)) throw new Error("Invalid signature or identity for Preview unknown");
  const entry = value as unknown as PreviewCatalogEntry;
  if (typeof entry.id !== "string" || typeof entry.version !== "string" || typeof entry.platform !== "string"
    || typeof entry.arch !== "string" || typeof entry.entry !== "string" || typeof entry.signature !== "string"
    || typeof entry.url !== "string" || typeof entry.protocolVersion !== "number"
    || !versions[entry.id] || (requireCurrentVersion && entry.version !== versions[entry.id]) ||
    !/^\d+\.\d+\.\d+$/.test(entry.version) ||
    !Number.isSafeInteger(entry.sizeBytes) || entry.sizeBytes <= 0 ||
    !/^[a-f0-9]{64}$/.test(entry.sha256 ?? "") ||
    !verify(null, Buffer.from(signingPayload(entry)), publicKey, Buffer.from(entry.signature ?? "", "base64"))) {
    throw new Error(`Invalid signature or identity for Preview ${entry?.id ?? "unknown"}`);
  }
  return `${entry.id}:${entry.platform}:${entry.arch}`;
}

function immutableUrl(entry: PreviewCatalogEntry, assetName: string): string {
  const component = releaseConfig.packages[`previews/${entry.id}`]?.component;
  if (!component) throw new Error(`Unregistered Preview: ${entry.id}`);
  const publishing = resolved.context.configuration.publishing.preview;
  if (!publishing) throw new Error("Preview publishing is disabled by this build configuration");
  return joinArtifactUrl(publishing.artifactBaseUrl, `${component}-v${entry.version}`, assetName);
}

const entries = new Map<string, PreviewCatalogEntry>();
if (existingPath) {
  for (const entry of readCatalog(existingPath).bundles) {
    const key = validateEntry(entry, false);
    const name = decodeURIComponent(new URL(entry.url).pathname.split("/").at(-1) ?? "");
    if (entry.url !== immutableUrl(entry, name) || entries.has(key)) throw new Error(`Invalid existing Preview catalog entry: ${key}`);
    entries.set(key, entry);
  }
}

const candidate = readCatalog(candidatePath);
const newKeys = new Set<string>();
for (const entry of candidate.bundles) {
  if (!selected.includes(entry.id)) continue;
  const key = validateEntry(entry);
  requirePreviewTarget(entry.id, entry.platform, entry.arch);
  if (newKeys.has(key)) throw new Error(`Duplicate candidate Preview: ${key}`);
  newKeys.add(key);
  const assetName = entry.url;
  if (!assetName || assetName !== basename(assetName) || assetName === "." || assetName === "..") {
    throw new Error(`Candidate ${key} needs a local archive filename`);
  }
  const asset = join(assetDirectory, assetName);
  if (statSync(asset).size !== entry.sizeBytes || await sha256File(asset) !== entry.sha256) {
    throw new Error(`Preview archive differs from signed catalog entry: ${assetName}`);
  }
  entries.set(key, { ...entry, url: immutableUrl(entry, assetName) });
}
for (const id of selected) {
  if (![...newKeys].some(key => key.startsWith(`${id}:`))) throw new Error(`No candidate archive for ${id}`);
}
const urls = new Set<string>();
for (const entry of entries.values()) {
  if (urls.has(entry.url)) throw new Error("Duplicate Preview release asset: " + entry.url);
  urls.add(entry.url);
}
const bundles = [...entries.entries()].sort(([left], [right]) => left.localeCompare(right)).map(([, entry]) => entry);
await withBuildOwner(outputPath, () => publishBytes(outputPath, JSON.stringify({ schemaVersion: 1, bundles }, null, 2) + "\n", { mode: "createNew" }));
console.log(`Prepared ${bundles.length} signed Preview catalog entries at ${outputPath}; no upload or publication occurred.`);
