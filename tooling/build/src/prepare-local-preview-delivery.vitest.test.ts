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
import { stageDataAsset } from "./stage-data-asset.ts";
import { excludeEmbeddedComponents } from "./component-materials.ts";
import { signingPayload } from "./preview-bundle-signature.ts";
import { desktopTarget } from "./desktop-target.ts";
import { componentFiles, componentSigningPayload } from "./component-asset.ts";
import { tiltAssetSigningPayload } from "../../../third-party/tilt/scripts/tilt-asset.ts";

const sha256 = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

async function fixture(t: TestContext, target = desktopTarget()) {
  const { platform, arch } = target;
  const windows = platform === "windows";
  const pin = windows ? "distribution.windows-x64.json" : "distribution.json";
  const os = target.nodeOS + "-" + target.nodeArch;
  const suffix = windows ? ".zip" : ".tar.gz";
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
    delivery: { kata: { catalogUrl: output("kata/catalog.json") }, speech: { catalogUrl: output("speech/catalog.json") }, cua: { catalogUrl: output("cua/catalog.json") }, tilt: { catalogUrl: output("tilt/catalog.json") }, preview: { catalogUrl: output("preview/catalog.json") },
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
  const tiltBasis = { schemaVersion: 1 as const, version: "0.37.7", platform, arch,
    upstreamUrl: "https://upstream.example.invalid/tilt", url: "tilt" + suffix, sizeBytes: tiltBytes.length,
    sha256: sha256(tiltBytes), binarySha256: sha256(Buffer.from("fixture binary")), entry: windows ? "tilt.exe" : "tilt",
    requiredFiles: componentFiles("tilt", windows), noticesText: "fixture notices",
  };
  await file("third-party/tilt/" + pin, JSON.stringify({ version: tiltBasis.version, url: tiltBasis.upstreamUrl, platform: os,
    archiveSha256: tiltBasis.sha256, binarySha256: tiltBasis.binarySha256 }));
  const tiltCatalog = fileURLToPath(context.configuration.delivery.tilt.catalogUrl);
  const tiltArchive = await file(".runtime/local-delivery/tilt/" + tiltBasis.url, tiltBytes);
  await file(".runtime/local-delivery/tilt/catalog.json", JSON.stringify({ ...tiltBasis,
    signature: sign(null, Buffer.from(tiltAssetSigningPayload(tiltBasis)), privateKey).toString("base64") }));
  for (const id of ["web", "tauri"] as const) {
    const bytes = Buffer.from(`isolated Preview ${id} signature fixture`);
    const basis = { id, version: "0.1.1", platform, arch, protocolVersion: 1,
      entry: id === "web" ? "service-bundle/entry.mjs" : "preview-tauri/provider.mjs", sizeBytes: bytes.length, sha256: sha256(bytes) };
    await file(`previews/${id}/package.json`, JSON.stringify({ version: basis.version }));
    await file(`previews/${id}/.runtime/dist/${id}.tar.gz`, bytes);
    await file(`previews/${id}/.runtime/dist/catalog-v1.json`, JSON.stringify({ schemaVersion: 1, bundles: [{ ...basis,
      url: `${id}.tar.gz`, signature: sign(null, Buffer.from(signingPayload(basis)), privateKey).toString("base64") }] }));
  }
  async function signedCua() {
    const bytes = Buffer.from("isolated CUA signature fixture");
    const basis = { ...tiltBasis, version: "0.28.2", entry: windows ? "cua-driver.exe" : "cua-driver", requiredFiles: componentFiles("cua", windows),
      upstreamUrl: "https://upstream.example.invalid/cua.tar.gz", url: "cua" + suffix, sizeBytes: bytes.length, sha256: sha256(bytes) };
    await file("third-party/cua/" + pin, JSON.stringify({ version: basis.version, url: basis.upstreamUrl,
      platform: os, archiveSha256: basis.sha256, ...(windows ? { files: { [basis.entry]: basis.binarySha256 } } : { binarySha256: basis.binarySha256 }), sizeBytes: basis.sizeBytes }));
    await file("third-party/cua/LICENSE.md", basis.noticesText);
    await file("import/" + basis.url, bytes);
    return file("import/catalog.json", JSON.stringify({ ...basis,
      signature: sign(null, Buffer.from(componentSigningPayload("cua", basis)), privateKey).toString("base64") }));
  }
  return { file, privateKey, root, context, tiltArchive, tiltBytes, tiltCatalog, signedCua };
}

test("component preparation reuses signed payloads and rejects tampering before publishing an index", { timeout: 30_000 }, async t => {
  const input = await fixture(t);
  const prepared = await prepareLocalComponents(input.root, input.context);
  assert.equal(prepared.archives.length, process.platform === "win32" ? 2 : 3);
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
  assert.equal(installed.entry, process.platform === "win32" ? "cua-driver.exe" : "cua-driver");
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
  const options = { id: "speech", root, material: model, catalog, key: privateKey, environment: "production" } as const;
  const signed = await stageDataAsset(options);
  assert.equal(signed.url, pin.url);
  assert.equal(JSON.stringify(signed).includes(root), false);
  assert.deepEqual([signed.platform, signed.arch], ["any", "any"]);
  const inputs = { speechCatalog: catalog, speechModel: model };
  const result = await prepareLocalComponents(root, context, inputs);
  assert.equal(result.archives.length, process.platform === "win32" ? 2 : 3);
  const destination = fileURLToPath(context.configuration.delivery.speech.catalogUrl);
  assert.deepEqual(result.catalogs.find(item => item.destination === destination)?.value,
    { ...signed, url: pathToFileURL(model).href });
  const alias = join(root, "weights-alias.json");
  await link(model, alias);
  await assert.rejects(stageDataAsset({ ...options, catalog: alias }), /replace source/);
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
  await assert.rejects(stageDataAsset(options), /pinned/);
  for (const path of ["resources/vmlinux", "resources/vmlinux.container", "cache/" + "a".repeat(64) + ".tar.zst", "preview-web/kata-static-3.28.0-arm64.tar.zst", "resources/model.GGUF", "resources\\tilt.exe", "preview-web/tilt"]) {
    assert.throws(() => excludeEmbeddedComponents([path]));
  }
});

test("Kata signs only a pinned macOS archive and never copies its bytes into delivery", async t => {
  const target = desktopTarget("darwin", "arm64");
  const { root, context, file, privateKey } = await fixture(t, target);
  const bytes = Buffer.from("Kata archive fixture");
  const material = await file("kata.tar.zst", bytes);
  const catalog = join(root, "kata.json");
  const pin = JSON.parse(await readFile(new URL("../../../third-party/kata/distribution.json", import.meta.url), "utf8"));
  await file("third-party/kata/distribution.json", JSON.stringify({ ...pin, sizeBytes: bytes.length, sha256: sha256(bytes) }));
  const options = { id: "kata", root, material, catalog, key: privateKey, environment: "production" } as const;
  const signed = await stageDataAsset(options);
  assert.deepEqual([signed.platform, signed.arch, signed.url, signed.binarySha256], ["darwin", "aarch64", pin.url, pin.binarySha256]);
  assert.equal(JSON.stringify(signed).includes(root), false);
  const inputs = { kataCatalog: catalog, kataArchive: material };
  const result = await prepareLocalComponents(root, context, inputs, target);
  assert.equal(result.archives.length, 3);
  const destination = fileURLToPath(context.configuration.delivery.kata.catalogUrl);
  assert.deepEqual(result.catalogs.find(item => item.destination === destination)?.value,
    { ...signed, url: pathToFileURL(material).href });
  await assert.rejects(prepareLocalComponents(root, context, { kataCatalog: catalog }, target), /explicitly/);
  const windows = desktopTarget("win32", "x64");
  const other = await fixture(t, windows);
  await assert.rejects(prepareLocalComponents(other.root, other.context, inputs, windows), /macOS arm64/);
  const signature = sign(null, Buffer.from(componentSigningPayload("speech", signed)), privateKey).toString("base64");
  await writeFile(catalog, JSON.stringify({ ...signed, signature }));
  await assert.rejects(prepareLocalComponents(root, context, inputs, target), /signature/);
  await writeFile(material, Buffer.alloc(bytes.length));
  await assert.rejects(stageDataAsset(options), /pinned distribution/);
});

test("signed Windows staging selects both ZIPs and only the supported Web bundle", async t => {
  const target = desktopTarget("win32", "x64");
  const { root, context, signedCua } = await fixture(t, target);
  const cuaCatalog = await signedCua();
  const { archives, catalogs } = await prepareLocalComponents(root, context, { cuaCatalog }, target);
  assert.equal(archives.filter(item => item.destination.endsWith(".zip")).length, 2);
  assert.equal(archives.length, 3);
  assert.equal(catalogs.length, 3);
  assert.ok(!archives.some(item => item.source.includes("tauri")));
  const other = await fixture(t, desktopTarget("darwin", "arm64"));
  await assert.rejects(prepareLocalComponents(root, context, { cuaCatalog: await other.signedCua() }, target), /signature/);
});
