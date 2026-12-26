import { createPublicKey, verify } from "node:crypto";
import { readFile, stat } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { desktopTarget } from "./desktop-target.ts";
import { sha256File } from "./build-cache.ts";
import { dataAsset } from "./stage-data-asset.ts";
import { signingPayload } from "./preview-bundle-signature.ts";
import type { PreviewCatalogEntry } from "./prepare-preview-release-catalog.ts";
import { componentFiles, componentSigningPayload, type ComponentAsset, type BinaryComponentId } from "./component-asset.ts";
import type { ApplicationBuildContext } from "./application-build-context.ts";

export interface LocalComponentInputs {
  readonly tiltCatalog?: string;
  readonly cuaCatalog?: string;
  readonly kataArchive?: string;
  readonly kataCatalog?: string;
  readonly speechCatalog?: string;
  readonly speechModel?: string;
  readonly withCua?: boolean;
  readonly webCatalog?: string;
  readonly tauriCatalog?: string;
}
export interface LocalMaterialFile { readonly source: string; readonly destination: string; readonly sha256: string; readonly sizeBytes: number }
export interface LocalComponentPreparation {
  readonly archives: readonly LocalMaterialFile[];
  readonly catalogs: readonly { readonly destination: string; readonly value: unknown }[];
}

export async function prepareLocalComponents(
  root: string, context: ApplicationBuildContext, inputs: LocalComponentInputs = {}, target = desktopTarget(),
): Promise<LocalComponentPreparation> {
  const raw = Buffer.from(context.configuration.delivery.publicKey, "base64");
  if (raw.length !== 32) throw new Error("Component public key format is invalid");
  const publicKey = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw]), format: "der", type: "spki" });
  const archives: LocalMaterialFile[] = [];
  const catalogs: Array<{ destination: string; value: unknown }> = [];

  async function archive(catalogPath: string, url: string, size: number, sha256: string, destinationBase: string, extension = ".tar.gz"): Promise<string> {
    const name = basename(url.includes(":") ? decodeURIComponent(new URL(url).pathname) : url);
    if (!name || name === "." || name === "..") throw new Error("Component archive filename is invalid");
    const source = join(dirname(catalogPath), name);
    if (!Number.isSafeInteger(size) || size <= 0 || !/^[a-f0-9]{64}$/.test(sha256) ||
        (await stat(source)).size !== size || await sha256File(source) !== sha256) throw new Error("Component archive differs from its signed identity");
    const urlBase = new URL(destinationBase);
    const destination = new URL(`${sha256}${extension}`, urlBase);
    if (destination.protocol !== "file:") throw new Error("Local component publication requires configured file locations");
    archives.push({ source, destination: fileURLToPath(destination), sha256, sizeBytes: size });
    return destination.href;
  }

  const windows = target.platform === "windows";
  async function prepareComponent(id: BinaryComponentId, input?: string) {
    const destination = fileURLToPath(context.configuration.delivery[id].catalogUrl);
    const catalog = input ?? destination;
    const asset = JSON.parse(await readFile(catalog, "utf8")) as ComponentAsset;
    const files = componentFiles(id, windows);
    const path = join(root, "third-party", id, windows ? "distribution.windows-x64.json" : "distribution.json");
    const pin = JSON.parse(await readFile(path, "utf8"));
    const binary = pin.files?.[files[0]!] ?? pin.binarySha256;
    if (asset.schemaVersion !== 1 || asset.version !== pin.version || asset.platform !== target.platform ||
        asset.arch !== target.arch || asset.upstreamUrl !== pin.url || pin.platform !== target.nodeOS + "-" + target.nodeArch ||
        asset.sha256 !== pin.archiveSha256 || asset.binarySha256 !== binary || asset.entry !== files[0] ||
        JSON.stringify(asset.requiredFiles) !== JSON.stringify(files) || !asset.noticesText?.trim() ||
        (id === "cua" && (asset.sizeBytes !== pin.sizeBytes || asset.noticesText !== await readFile(join(root, "third-party/cua/LICENSE.md"), "utf8"))) ||
        !verify(null, Buffer.from(componentSigningPayload(id, asset)), publicKey, Buffer.from(asset.signature, "base64"))) {
      throw new Error(id + " catalog signature or declared material identity is invalid");
    }
    const url = await archive(catalog, asset.url, asset.sizeBytes, asset.sha256,
      context.configuration.publishing[id].artifactBaseUrl, windows ? ".zip" : ".tar.gz");
    catalogs.push({ destination, value: { ...asset, url } });
  }
  await prepareComponent("tilt", inputs.tiltCatalog);
  if (inputs.withCua || inputs.cuaCatalog) await prepareComponent("cua", inputs.cuaCatalog);

  for (const [id, catalog, file] of [
    ["speech", inputs.speechCatalog, inputs.speechModel], ["kata", inputs.kataCatalog, inputs.kataArchive],
  ] as const) {
    if (!file && !catalog) continue;
    if (id === "kata" && windows) throw new Error("Kata is only available for macOS arm64");
    if (!file) throw new Error("Specify the local " + id + " material explicitly");
    const destination = fileURLToPath(context.configuration.delivery[id].catalogUrl);
    const asset = JSON.parse(await readFile(catalog ?? destination, "utf8")) as ComponentAsset;
    const expected = await dataAsset(id, root, file, "test");
    // A signed catalog must never supply a local file path on behalf of the user.
    if (!verify(null, Buffer.from(componentSigningPayload(id, expected)), publicKey, Buffer.from(asset.signature, "base64")) ||
        Object.entries(expected).some(([key, value]) => key !== "url" && JSON.stringify(asset[key as keyof ComponentAsset]) !== JSON.stringify(value))) {
      throw new Error("Data catalog signature or declared material identity is invalid");
    }
    catalogs.push({ destination, value: { ...expected, signature: asset.signature } });
  }

  const previewDelivery = context.configuration.delivery.preview;
  const previewPublishing = context.configuration.publishing.preview;
  if (!previewDelivery || !previewPublishing) throw new Error("Local Preview delivery configuration is required");
  const bundles: PreviewCatalogEntry[] = [];
  const products = windows ? ["web"] as const : ["web", "tauri"] as const;
  for (const id of products) {
    const catalogPath = (id === "web" ? inputs.webCatalog : inputs.tauriCatalog) ?? join(root, `previews/${id}/.runtime/dist/catalog-v1.json`);
    const catalog = JSON.parse(await readFile(catalogPath, "utf8")) as { schemaVersion: number; bundles: PreviewCatalogEntry[] };
    const version = (JSON.parse(await readFile(join(root, `previews/${id}/package.json`), "utf8")) as { version: string }).version;
    const entry = catalog.bundles?.find(value => value.id === id);
    if (catalog.schemaVersion !== 1 || !entry || catalog.bundles.length !== 1 || entry.version !== version ||
        entry.platform !== target.platform || entry.arch !== target.arch || entry.protocolVersion !== 1 ||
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
