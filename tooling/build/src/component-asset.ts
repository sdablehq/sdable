import { createHash, createPrivateKey, createPublicKey, sign, type KeyObject } from "node:crypto";
import { mkdir, readFile } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { joinArtifactUrl } from "./application-build-context.ts";
import { writeBuildFileIfChanged } from "./build-cache.ts";

export type BinaryComponentId = "tilt" | "cua";
export type ComponentId = BinaryComponentId | "speech" | "kata";
export interface ComponentAsset {
  schemaVersion: 1; version: string; platform: "darwin" | "windows" | "any"; arch: "aarch64" | "x86_64" | "any";
  upstreamUrl: string; url: string; sizeBytes: number; sha256: string;
  binarySha256: string; entry: string; requiredFiles: string[];
  noticesText: string; signature: string;
}

export function componentFiles(id: BinaryComponentId, windows: boolean): string[] {
  if (id === "tilt") return [windows ? "tilt.exe" : "tilt", "LICENSE", "README.md"];
  return windows ? ["cua-driver.exe", "cua-driver-uia.exe", "cua-cursor-theme.exe", "cua_driver_sdk.dll", "LICENSE.md"]
    : ["cua-driver", "LICENSE.md"];
}

// Keep the original Tilt v1 bytes. Signing domains prevent cross-component substitution.
export function componentSigningPayload(id: ComponentId, asset: Omit<ComponentAsset, "signature">): string {
  return ["sdable-" + id + "-asset-v1", String(asset.schemaVersion), asset.version, asset.platform, asset.arch,
    asset.upstreamUrl, String(asset.sizeBytes), asset.sha256, asset.binarySha256, asset.entry, asset.requiredFiles.join(","),
    createHash("sha256").update(asset.noticesText).digest("hex")].join("\n");
}

export function localComponentOutput(catalogUrl: string) {
  const url = new URL(catalogUrl);
  if (url.protocol !== "file:") throw new Error("Local component staging requires a configured file catalog URL");
  const catalog = fileURLToPath(url);
  return { output: dirname(catalog), catalogName: basename(catalog) };
}

export async function componentSigner(path: string | KeyObject | undefined, trusted: string | undefined) {
  if (!path || !trusted?.trim()) throw new Error("Component packaging requires a signing key and trusted public key");
  const key = typeof path === "string" ? createPrivateKey(await readFile(path)) : path;
  const der = createPublicKey(key).export({ type: "spki", format: "der" });
  if (key.asymmetricKeyType !== "ed25519" || trusted.trim() !== der.subarray(-32).toString("base64")) {
    throw new Error("Component signing key does not match the trusted public key");
  }
  return key;
}

export async function publishSignedCatalog(id: ComponentId, unsigned: Omit<ComponentAsset, "signature">,
  key: KeyObject, catalog: string): Promise<ComponentAsset> {
  const signature = sign(null, Buffer.from(componentSigningPayload(id, unsigned)), key).toString("base64");
  const asset = { ...unsigned, signature };
  await mkdir(dirname(catalog), { recursive: true });
  await writeBuildFileIfChanged(catalog, JSON.stringify(asset, null, 2) + "\n");
  return asset;
}

export async function publishComponentAsset(id: BinaryComponentId, options: {
  output: string; catalogName: string; artifactBaseUrl: string; archive: string;
  key: KeyObject; windows: boolean; version: string; upstreamUrl: string;
  sha256: string; binarySha256: string; noticesText: string;
}): Promise<ComponentAsset> {
  const { output, catalogName, artifactBaseUrl, windows, key, version, upstreamUrl, sha256, binarySha256, noticesText } = options;
  const requiredFiles = componentFiles(id, windows);
  const bytes = await readFile(options.archive);
  if (createHash("sha256").update(bytes).digest("hex") !== sha256 || !noticesText.trim() ||
      !/^[0-9a-f]{64}$/.test(binarySha256) || !/^\d+\.\d+\.\d+$/.test(version)) throw new Error("Invalid component release material");
  const artifact = sha256 + (windows ? ".zip" : ".tar.gz");
  const tag = new URL(artifactBaseUrl).pathname.endsWith("/releases/download/") ? [id + "-v" + version] : [];
  const unsigned = {
    schemaVersion: 1, version, platform: windows ? "windows" : "darwin", arch: windows ? "x86_64" : "aarch64",
    upstreamUrl, url: joinArtifactUrl(artifactBaseUrl, ...tag, artifact), sizeBytes: bytes.length, sha256, binarySha256,
    entry: requiredFiles[0]!, requiredFiles, noticesText,
  } as const;
  await mkdir(output, { recursive: true });
  const adjacent = join(output, artifact);
  await writeBuildFileIfChanged(adjacent, bytes);
  if (unsigned.url.startsWith("file:")) {
    const local = fileURLToPath(unsigned.url);
    if (local !== adjacent) {
      await mkdir(dirname(local), { recursive: true });
      await writeBuildFileIfChanged(local, bytes);
    }
  }
  return publishSignedCatalog(id, unsigned, key, join(output, catalogName));
}
