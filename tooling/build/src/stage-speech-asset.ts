import type { KeyObject } from "node:crypto";
import { lstat, readFile, stat } from "node:fs/promises";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { sha256File, withBuildOwner } from "./build-cache.ts";
import { type ComponentAsset, componentSigner, publishSignedCatalog } from "./component-asset.ts";
import { resolveApplicationBuildContext } from "./application-build-context.ts";

// The production catalog points to the pinned upstream weights. Never mirror an
// 811 MiB model into the App, test catalog, repository or release artifacts.
export async function stageSpeechAsset(options: {
  root: string; model: string; catalog: string; key: KeyObject; environment: "production" | "test";
}) {
  const { root, model, catalog, key, environment } = options;
  const asset = await speechAsset(root, model, environment);
  await protectSpeechSource(model, [catalog]);
  return withBuildOwner(catalog, () => publishSignedCatalog("speech", asset, key, catalog));
}

// Also covers hard links and case-insensitive aliases of existing destinations.
export async function protectSpeechSource(model: string, outputs: readonly string[]) {
  const source = await stat(model, { bigint: true });
  for (const output of outputs) {
    const target = await stat(output, { bigint: true }).catch(error => {
      if (hasErrorCode(error, "ENOENT")) return null;
      throw error;
    });
    if (target && source.dev === target.dev && source.ino === target.ino) {
      throw new Error("Publication must not replace source weights");
    }
  }
}

export async function speechAsset(root: string, model: string, environment: "production" | "test"): Promise<Omit<ComponentAsset, "signature">> {
  const pin = JSON.parse(await readFile(join(root, "third-party/speech/distribution.json"), "utf8"));
  const source = await lstat(model);
  if (!source.isFile() || source.size !== pin.sizeBytes || !Number.isSafeInteger(pin.sizeBytes) || pin.sizeBytes <= 0 ||
      !/^[0-9a-f]{64}$/.test(pin.sha256) || !/^\d+\.\d+\.\d+$/.test(pin.version) ||
      !/^[A-Za-z0-9._-]+\.gguf$/.test(pin.entry) || !pin.noticesText?.trim() ||
      !/^https:\/\/huggingface\.co\/[\w.-]+\/[\w.-]+\/resolve\/[a-f0-9]{40}\/[A-Za-z0-9._-]+\.gguf$/.test(pin.url) ||
      !pin.url.endsWith("/" + pin.entry) || await sha256File(model) !== pin.sha256) {
    throw new Error("Speech model differs from its pinned distribution");
  }
  return {
    schemaVersion: 1, version: pin.version, platform: "any", arch: "any", upstreamUrl: pin.url,
    url: environment === "test" ? pathToFileURL(resolve(model)).href : pin.url,
    sha256: pin.sha256, binarySha256: pin.sha256, sizeBytes: pin.sizeBytes,
    entry: pin.entry, requiredFiles: [pin.entry], noticesText: pin.noticesText,
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../../..", import.meta.url));
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args: process.argv.slice(2) });
  const { environment, configuration } = resolved.context;
  if (remainingArgs.length !== 2 || remainingArgs[0] !== "--model" || !remainingArgs[1]) {
    throw new Error("Specify the verified GGUF file with --model FILE");
  }
  const source = new URL(configuration.delivery.speech.catalogUrl);
  const catalog = environment === "test" ? fileURLToPath(source) : join(root, "third-party/speech/.runtime/dist", basename(source.pathname));
  const key = await componentSigner(process.env.SDABLE_PREVIEW_SIGNING_KEY, configuration.delivery.publicKey);
  await stageSpeechAsset({ root, model: remainingArgs[1], catalog, key, environment });
}
