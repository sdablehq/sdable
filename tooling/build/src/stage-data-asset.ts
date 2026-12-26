import type { KeyObject } from "node:crypto";
import { lstat, readFile, stat } from "node:fs/promises";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { sha256File, withBuildOwner } from "./build-cache.ts";
import { type ComponentAsset, componentSigner, publishSignedCatalog } from "./component-asset.ts";
import { resolveApplicationBuildContext } from "./application-build-context.ts";

export type DataComponent = "speech" | "kata";
// Production references the pinned upstream. Tests require an explicit local file.
// Only the signed catalog is published, never the weights or Linux distribution.
export async function stageDataAsset(options: {
  id: DataComponent; root: string; material: string; catalog: string; key: KeyObject; environment: "production" | "test";
}) {
  const { id, root, material, catalog, key, environment } = options;
  const asset = await dataAsset(id, root, material, environment);
  await protectDataSource(material, [catalog]);
  return withBuildOwner(catalog, () => publishSignedCatalog(id, asset, key, catalog));
}

// Also covers hard links and case-insensitive aliases of existing destinations.
export async function protectDataSource(material: string, outputs: readonly string[]) {
  const source = await stat(material, { bigint: true });
  for (const output of outputs) {
    const target = await stat(output, { bigint: true }).catch(error => {
      if (hasErrorCode(error, "ENOENT")) return null;
      throw error;
    });
    if (target && source.dev === target.dev && source.ino === target.ino) {
      throw new Error("Publication must not replace source material");
    }
  }
}

export async function dataAsset(id: DataComponent, root: string, material: string, environment: "production" | "test"): Promise<Omit<ComponentAsset, "signature">> {
  const pin = JSON.parse(await readFile(join(root, "third-party", id, "distribution.json"), "utf8"));
  const source = await lstat(material);
  const valid = id === "speech"
    ? /^[A-Za-z0-9._-]+\.gguf$/.test(pin.entry) && /^https:\/\/huggingface\.co\/[\w.-]+\/[\w.-]+\/resolve\/[a-f0-9]{40}\/[A-Za-z0-9._-]+\.gguf$/.test(pin.url) && pin.url.endsWith("/" + pin.entry)
    : pin.entry === "vmlinux" && pin.platform === "darwin-arm64" && /^[0-9a-f]{64}$/.test(pin.binarySha256) &&
      Number.isSafeInteger(pin.binaryBytes) && pin.binaryBytes > 0 && pin.binaryBytes <= 256 * 1024 * 1024 &&
      /^opt\/kata\/share\/kata-containers\/vmlinux-[0-9.-]+$/.test(pin.archiveEntry) &&
      pin.url === "https://github.com/kata-containers/kata-containers/releases/download/" + pin.version + "/kata-static-" + pin.version + "-arm64.tar.zst";
  if (!valid || !source.isFile() || source.size !== pin.sizeBytes || !Number.isSafeInteger(pin.sizeBytes) || pin.sizeBytes <= 0 ||
      !/^[0-9a-f]{64}$/.test(pin.sha256) || !/^\d+\.\d+\.\d+$/.test(pin.version) || !pin.noticesText?.trim() ||
      await sha256File(material) !== pin.sha256) throw new Error(id + " material differs from its pinned distribution");
  return {
    schemaVersion: 1, version: pin.version, platform: id === "kata" ? "darwin" : "any",
    arch: id === "kata" ? "aarch64" : "any", upstreamUrl: pin.url,
    url: environment === "test" ? pathToFileURL(resolve(material)).href : pin.url,
    sha256: pin.sha256, binarySha256: id === "kata" ? pin.binarySha256 : pin.sha256, sizeBytes: pin.sizeBytes,
    entry: pin.entry, requiredFiles: [pin.entry], noticesText: pin.noticesText,
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../../..", import.meta.url));
  const [id, ...args] = process.argv.slice(2);
  if (id !== "speech" && id !== "kata") throw new Error("Expected speech or kata");
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args });
  const { environment, configuration } = resolved.context;
  if (remainingArgs.length !== 2 || remainingArgs[0] !== (id === "kata" ? "--archive" : "--model") || !remainingArgs[1]) {
    throw new Error(id === "kata" ? "Specify --archive FILE" : "Specify the verified GGUF file with --model FILE");
  }
  const source = new URL(configuration.delivery[id].catalogUrl);
  const catalog = environment === "test" ? fileURLToPath(source) : join(root, "third-party", id, ".runtime/dist", basename(source.pathname));
  const key = await componentSigner(process.env.SDABLE_PREVIEW_SIGNING_KEY, configuration.delivery.publicKey);
  await stageDataAsset({ id, root, material: remainingArgs[1], catalog, key, environment });
}
