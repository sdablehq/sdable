import assert from "node:assert/strict";
import { createHash, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { existsSync } from "node:fs";
import { link, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { test, type TestContext } from "vitest";
import type { ApplicationBuildContext } from "./application-build-context.ts";
import { prepareLocalDelivery } from "./prepare-local-delivery.ts";
import { prepareLocalComponents } from "./prepare-local-delivery-materials.ts";
import { stageSpeechAsset } from "./stage-speech-asset.ts";
import { excludeEmbeddedComponents } from "./component-materials.ts";
import { signingPayload } from "./preview-bundle-signature.ts";
import { componentSigningPayload } from "./component-asset.ts";
import { tiltAssetSigningPayload } from "../../../third-party/tilt/scripts/tilt-asset.ts";

const sha256 = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

async function fixture(t: TestContext) {
  const root = await mkdtemp(join(tmpdir(), "sdable-local-delivery-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  const directoryOrigin = "http://127.0.0.1:4873";
  const registry = directoryOrigin + "/";
  async function file(path: string, bytes: string | Buffer) {
    const absolute = join(root, path);
    await mkdir(dirname(absolute), { recursive: true });
    await writeFile(absolute, bytes);
    return absolute;
  }
  const { privateKey } = generateKeyPairSync("ed25519");
  const publicKey = createPublicKey(privateKey).export({ format: "der", type: "spki" }).subarray(-32).toString("base64");
  const output = (name: string) => pathToFileURL(join(root, ".runtime/local-delivery", name)).href;
  const configuration: ApplicationBuildContext["configuration"] = {
    schemaVersion: 1, environment: "test",
    delivery: { speech: { catalogUrl: output("speech/catalog.json") }, cua: { catalogUrl: output("cua/catalog.json") }, tilt: { catalogUrl: output("tilt/catalog.json") }, preview: { catalogUrl: output("preview/catalog.json") },
      publicKey, connectTimeoutSeconds: 15, requestTimeoutSeconds: 120 },
    updater: { enabled: false, requestTimeoutSeconds: 300 },
    connectors: { npmRegistry: registry, catalogPackage: "@sdable/connector-catalog", catalogTag: "test", checkIntervalSeconds: 21600 },
    publishing: { cua: { artifactBaseUrl: output("cua") + "/" }, tilt: { artifactBaseUrl: `${output("tilt")}/` }, preview: { artifactBaseUrl: `${output("preview")}/` },
      updater: { artifactBaseUrl: `${directoryOrigin}/updater/` } },
  };
  const context: ApplicationBuildContext = {
    schemaVersion: 1, environment: "test", inputDigest: "1".repeat(64), configuration,
    hostConfigurationFile: join(root, "host.json"), tauriConfigurationFile: join(root, "tauri.json"),
    tauriConfiguration: { bundle: { createUpdaterArtifacts: false }, plugins: { updater: {
      pubkey: "", endpoints: [], dangerousInsecureTransportProtocol: false,
    } } },
  };
  const tiltBytes = Buffer.from("isolated Tilt signature fixture");
  const tiltBasis = { schemaVersion: 1 as const, version: "0.37.7", platform: "darwin" as const, arch: "aarch64" as const,
    upstreamUrl: "https://upstream.example.invalid/tilt", url: "tilt.tar.gz", sizeBytes: tiltBytes.length,
    sha256: sha256(tiltBytes), binarySha256: sha256(Buffer.from("fixture binary")), entry: "tilt" as const,
    requiredFiles: ["tilt", "LICENSE", "README.md"] as ["tilt", "LICENSE", "README.md"], noticesText: "fixture notices",
  };
  await file("third-party/tilt/distribution.json", JSON.stringify({ version: tiltBasis.version, url: tiltBasis.upstreamUrl, platform: "darwin-arm64",
    archiveSha256: tiltBasis.sha256, binarySha256: tiltBasis.binarySha256 }));
  const tiltCatalog = fileURLToPath(context.configuration.delivery.tilt.catalogUrl);
  const tiltArchive = await file(".runtime/local-delivery/tilt/tilt.tar.gz", tiltBytes);
  await file(".runtime/local-delivery/tilt/catalog.json", JSON.stringify({ ...tiltBasis,
    signature: sign(null, Buffer.from(tiltAssetSigningPayload(tiltBasis)), privateKey).toString("base64") }));
  for (const id of ["web", "tauri"] as const) {
    const bytes = Buffer.from(`isolated Preview ${id} signature fixture`);
    const basis = { id, version: "0.1.1", platform: "darwin", arch: "aarch64", protocolVersion: 1,
      entry: id === "web" ? "service-bundle/entry.mjs" : "preview-tauri/provider.mjs", sizeBytes: bytes.length, sha256: sha256(bytes) };
    await file(`previews/${id}/package.json`, JSON.stringify({ version: basis.version }));
    await file(`previews/${id}/.runtime/dist/${id}.tar.gz`, bytes);
    await file(`previews/${id}/.runtime/dist/catalog-v1.json`, JSON.stringify({ schemaVersion: 1, bundles: [{ ...basis,
      url: `${id}.tar.gz`, signature: sign(null, Buffer.from(signingPayload(basis)), privateKey).toString("base64") }] }));
  }
  async function signedCua() {
    const bytes = Buffer.from("isolated CUA signature fixture");
    const basis = { ...tiltBasis, version: "0.28.2", entry: "cua-driver", requiredFiles: ["cua-driver", "LICENSE.md"],
      upstreamUrl: "https://upstream.example.invalid/cua.tar.gz", url: "cua.tar.gz", sizeBytes: bytes.length, sha256: sha256(bytes) };
    await file("third-party/cua/distribution.json", JSON.stringify({ version: basis.version, url: basis.upstreamUrl,
      platform: "darwin-arm64", archiveSha256: basis.sha256, binarySha256: basis.binarySha256, sizeBytes: basis.sizeBytes }));
    await file("third-party/cua/LICENSE.md", basis.noticesText);
    await file("import/cua.tar.gz", bytes);
    return file("import/catalog.json", JSON.stringify({ ...basis,
      signature: sign(null, Buffer.from(componentSigningPayload("cua", basis)), privateKey).toString("base64") }));
  }
  return { file, privateKey, root, context, tiltArchive, tiltBytes, tiltCatalog, signedCua };
}

test("component preparation reuses signed payloads and rejects tampering before publishing an index", { timeout: 30_000 }, async t => {
  const input = await fixture(t);
  const prepared = await prepareLocalComponents(input.root, input.context);
  assert.equal(prepared.archives.length, 3);
  assert.equal(prepared.catalogs.length, 2);
  assert.equal(input.tiltCatalog, fileURLToPath(input.context.configuration.delivery.tilt.catalogUrl));
  assert.ok(prepared.archives.every(item => item.destination.includes(item.sha256)));
  assert.equal(existsSync(fileURLToPath(input.context.configuration.delivery.tilt.catalogUrl)), true);
  await writeFile(input.tiltArchive, "tampered archive");
  await assert.rejects(prepareLocalComponents(input.root, input.context), /signed identity/);
  await writeFile(input.tiltArchive, input.tiltBytes);
  const catalog = JSON.parse(await readFile(input.tiltCatalog, "utf8"));
  catalog.noticesText += " tampered signed text";
  await writeFile(input.tiltCatalog, JSON.stringify(catalog));
  await assert.rejects(prepareLocalComponents(input.root, input.context), /signature/);
});

test("local delivery only requires CUA materials on explicit request", async t => {
  const { root, context, signedCua } = await fixture(t);
  const result = await prepareLocalDelivery({ repositoryRoot: root, context });
  assert.equal(JSON.parse(await readFile(result.reportFile, "utf8")).status, "complete");
  assert.equal(existsSync(join(root, ".runtime/local-delivery/cua")), false);
  await assert.rejects(prepareLocalDelivery({ repositoryRoot: root, context, withCua: true }),
    /Local delivery preparation failed at components/);
  const cuaCatalog = await signedCua();
  await prepareLocalDelivery({ repositoryRoot: root, context, cuaCatalog });
  const installed = JSON.parse(await readFile(fileURLToPath(context.configuration.delivery.cua.catalogUrl), "utf8"));
  assert.equal(installed.entry, "cua-driver");
  await prepareLocalDelivery({ repositoryRoot: root, context, withCua: true });
  await writeFile(cuaCatalog, JSON.stringify({ ...installed, signature: "invalid" }));
  await assert.rejects(prepareLocalComponents(root, context, { cuaCatalog }), /signature/);
});

test("speech uses one signed catalog for both targets, leaving the verified weights outside publication", async t => {
  const { root, context, file, privateKey } = await fixture(t);
  const bytes = Buffer.from("test weights");
  const model = await file("model.gguf", bytes);
  const catalog = join(root, "speech.json");
  const pin = { entry: "model.gguf", version: "1.0.0", sizeBytes: bytes.length, sha256: sha256(bytes),
    url: "https://huggingface.co/test/model/resolve/" + "a".repeat(40) + "/model.gguf", noticesText: "test" };
  await file("third-party/speech/distribution.json", JSON.stringify(pin));
  const options = { root, model, catalog, key: privateKey, environment: "production" } as const;
  const signed = await stageSpeechAsset(options);
  assert.equal(signed.url, pin.url);
  assert.equal(JSON.stringify(signed).includes(root), false);
  assert.deepEqual([signed.platform, signed.arch], ["any", "any"]);
  const inputs = { speechCatalog: catalog, speechModel: model };
  const result = await prepareLocalComponents(root, context, inputs);
  assert.equal(result.archives.length, 3);
  const destination = fileURLToPath(context.configuration.delivery.speech.catalogUrl);
  assert.deepEqual(result.catalogs.find(item => item.destination === destination)?.value,
    { ...signed, url: pathToFileURL(model).href });
  const alias = join(root, "weights-alias.json");
  await link(model, alias);
  await assert.rejects(stageSpeechAsset({ ...options, catalog: alias }), /replace source/);
  const configuration = { ...context.configuration, delivery: { ...context.configuration.delivery,
    speech: { catalogUrl: pathToFileURL(alias).href } } };
  await assert.rejects(prepareLocalDelivery({ repositoryRoot: root, context: { ...context, configuration }, ...inputs }),
    (error: Error) => String(error.cause).includes("replace source"));
  assert.deepEqual(await readFile(alias), bytes);
  for (const invalid of [{ ...signed, signature: "invalid" }, { ...signed, platform: "windows" }]) {
    await writeFile(catalog, JSON.stringify(invalid));
    await assert.rejects(prepareLocalComponents(root, context, inputs), /signature/);
  }
  await writeFile(model, Buffer.alloc(bytes.length));
  await assert.rejects(stageSpeechAsset(options), /pinned/);
  for (const path of ["resources/model.GGUF", "resources\\tilt.exe", "preview-web/tilt"]) {
    assert.throws(() => excludeEmbeddedComponents([path]));
  }
});
