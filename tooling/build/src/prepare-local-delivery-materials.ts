import { createPublicKey, verify } from "node:crypto";
import { readFile, stat } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { sha256File } from "./build-cache.ts";
import { signingPayload } from "./preview-bundle-signature.ts";
import type { PreviewCatalogEntry } from "./prepare-preview-release-catalog.ts";
import { tiltAssetSigningPayload, type TiltAsset } from "../../../third-party/tilt/scripts/tilt-asset.ts";
import type { ApplicationBuildContext } from "./application-build-context.ts";

export interface LocalComponentInputs {
  readonly tiltCatalog?: string;
  readonly webCatalog?: string;
  readonly tauriCatalog?: string;
}
export interface LocalMaterialFile { readonly source: string; readonly destination: string; readonly sha256: string; readonly sizeBytes: number }
export interface LocalComponentPreparation {
  readonly archives: readonly LocalMaterialFile[];
  readonly catalogs: readonly { readonly destination: string; readonly value: unknown }[];
}

export async function prepareLocalComponents(
  root: string, context: ApplicationBuildContext, inputs: LocalComponentInputs = {},
): Promise<LocalComponentPreparation> {
  const raw = Buffer.from(context.configuration.delivery.publicKey, "base64");
  if (raw.length !== 32) throw new Error("Component public key format is invalid");
  const publicKey = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw]), format: "der", type: "spki" });
  const archives: LocalMaterialFile[] = [];
  const catalogs: Array<{ destination: string; value: unknown }> = [];

  async function archive(catalogPath: string, url: string, size: number, sha256: string, destinationBase: string): Promise<string> {
    const name = basename(url.includes(":") ? decodeURIComponent(new URL(url).pathname) : url);
    if (!name || name === "." || name === "..") throw new Error("Component archive filename is invalid");
    const source = join(dirname(catalogPath), name);
    if (!Number.isSafeInteger(size) || size <= 0 || !/^[a-f0-9]{64}$/.test(sha256) ||
        (await stat(source)).size !== size || await sha256File(source) !== sha256) throw new Error("Component archive differs from its signed identity");
    const urlBase = new URL(destinationBase);
    const destination = new URL(`${sha256}.tar.gz`, urlBase);
    if (destination.protocol !== "file:") throw new Error("Local component publication requires configured file locations");
    archives.push({ source, destination: fileURLToPath(destination), sha256, sizeBytes: size });
    return destination.href;
  }

  const tiltCatalog = inputs.tiltCatalog ?? fileURLToPath(context.configuration.delivery.tilt.catalogUrl);
  const tilt = JSON.parse(await readFile(tiltCatalog, "utf8")) as TiltAsset;
  const distribution = JSON.parse(await readFile(join(root, "third-party/tilt/distribution.json"), "utf8")) as { version: string; archiveSha256: string; binarySha256: string };
  if (tilt.schemaVersion !== 1 || tilt.version !== distribution.version || tilt.platform !== "darwin" || tilt.arch !== "aarch64" ||
      tilt.sha256 !== distribution.archiveSha256 || tilt.binarySha256 !== distribution.binarySha256 || tilt.entry !== "tilt" ||
      JSON.stringify(tilt.requiredFiles) !== JSON.stringify(["tilt", "LICENSE", "README.md"]) || typeof tilt.noticesText !== "string" ||
      !verify(null, Buffer.from(tiltAssetSigningPayload(tilt)), publicKey, Buffer.from(tilt.signature, "base64"))) {
    throw new Error("Tilt catalog signature or declared material identity is invalid");
  }
  const tiltUrl = await archive(tiltCatalog, tilt.url, tilt.sizeBytes, tilt.sha256, context.configuration.publishing.tilt.artifactBaseUrl);
  catalogs.push({ destination: fileURLToPath(context.configuration.delivery.tilt.catalogUrl), value: { ...tilt, url: tiltUrl } });

  const previewDelivery = context.configuration.delivery.preview;
  const previewPublishing = context.configuration.publishing.preview;
  if (!previewDelivery || !previewPublishing) throw new Error("Local Preview delivery configuration is required");
  const bundles: PreviewCatalogEntry[] = [];
  for (const id of ["web", "tauri"] as const) {
    const catalogPath = (id === "web" ? inputs.webCatalog : inputs.tauriCatalog) ?? join(root, `previews/${id}/.runtime/dist/catalog-v1.json`);
    const catalog = JSON.parse(await readFile(catalogPath, "utf8")) as { schemaVersion: number; bundles: PreviewCatalogEntry[] };
    const version = (JSON.parse(await readFile(join(root, `previews/${id}/package.json`), "utf8")) as { version: string }).version;
    const entry = catalog.bundles?.find(value => value.id === id);
    if (catalog.schemaVersion !== 1 || !entry || catalog.bundles.length !== 1 || entry.version !== version ||
        entry.platform !== "darwin" || entry.arch !== "aarch64" || entry.protocolVersion !== 1 ||
        entry.entry !== (id === "web" ? "service-bundle/entry.mjs" : "preview-tauri/provider.mjs") ||
        !verify(null, Buffer.from(signingPayload(entry)), publicKey, Buffer.from(entry.signature, "base64"))) {
      throw new Error(`Preview ${id} catalog signature or declared material identity is invalid`);
    }
    const url = await archive(catalogPath, entry.url, entry.sizeBytes, entry.sha256, previewPublishing.artifactBaseUrl);
    bundles.push({ ...entry, url });
  }
  catalogs.push({ destination: fileURLToPath(previewDelivery.catalogUrl), value: { schemaVersion: 1, bundles } });
  return { archives, catalogs };
}
