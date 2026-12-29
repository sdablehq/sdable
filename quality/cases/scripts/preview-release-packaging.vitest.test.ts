import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, sign, verify } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "vitest";
import { packagePreviewBundle } from "../../../tooling/build/src/package-preview-bundle.ts";
import { signingPayload } from "../../../tooling/build/src/preview-bundle-signature.ts";
import { BUILD_CONFIGURATION_FILE_ENV, type ApplicationBuildContext } from "../../../tooling/build/src/application-build-context.ts";
import { releasePackagingFixture } from "../../fixtures/native/release-packaging.ts";

test("each Preview product publishes an archive with its own version and signature", { timeout: 30_000 }, async t => {
  const { root, write } = releasePackagingFixture(t);
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const signingKey = write("signing.pem", privateKey.export({ type: "pkcs8", format: "pem" }));
  const der = publicKey.export({ type: "spki", format: "der" });
  const trustedPublicKeyContent = der.subarray(der.length - 32).toString("base64");
  const configurationDigest = "a".repeat(64);
  const webManifest = write("previews/web/package.json", JSON.stringify({ version: "0.1.0" }));
  const tauriManifest = write("previews/tauri/package.json", JSON.stringify({ version: "0.1.1" }));
  write("previews/web/stage/service-bundle/entry.mjs", "web-v1");
  write("previews/tauri/stage/preview-tauri/provider.mjs", "tauri-v1");
  const bundle = (id: "web" | "tauri", productManifest: string, environment: "test" | "production" = "test") => packagePreviewBundle({
    id, productManifest, stage: join(root, "previews", id, "stage"), dist: join(root, "previews", id, "dist"),
    cache: join(root, "previews", id, "cache"), entry: id === "web" ? "service-bundle/entry.mjs" : "preview-tauri/provider.mjs",
    protocolVersion: 1, signingKey, trustedPublicKeyContent, environment, configurationDigest,
  });
  const web = await bundle("web", webManifest);
  assert.equal(web.version, "0.1.0");
  const entries = [web];
  const windows = process.platform === "win32";
  if (windows) {
    assert.equal(web.platform, "windows");
    await assert.rejects(bundle("tauri", tauriManifest, "production"), /Unsupported Preview target/);
  }
  await assert.rejects(bundle("tauri", tauriManifest), /Missing CUA material/);
  const sdk = "node_modules/@trycua/cua-driver-" + (windows ? "win32-x64-msvc/" : "darwin-arm64/");
  for (const file of ["cua_driver_node_runtime.node", windows ? "cua_driver_sdk.dll" : "libcua_driver_sdk.dylib"]) {
    write("previews/tauri/stage/preview-tauri/" + sdk + file, "fixture");
  }
  const tauri = await bundle("tauri", tauriManifest);
  assert.equal(tauri.version, "0.1.1");
  entries.push(tauri);
  write("previews/tauri/stage/preview-tauri/cua-driver" + (windows ? ".exe" : ""), "unexpected");
  await assert.rejects(bundle("tauri", tauriManifest), /installed by the Host/);
  write("previews/web/stage/other/cua-driver.exe", "unexpected");
  await assert.rejects(bundle("web", webManifest), /installed by the Host/);
  for (const entry of entries) {
    assert.ok(verify(null, Buffer.from(signingPayload(entry)), publicKey, Buffer.from(entry.signature, "base64")));
    assert.ok(existsSync(join(root, "previews", entry.id, "dist", entry.url)));
  }
});

test("Preview release catalog verifies with the selected configuration public key", { timeout: 30_000 }, t => {
  const { root, write } = releasePackagingFixture(t);
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const publicKeyContent = publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("base64");
  const asset = write("preview-dist/bundle.tar.gz", "fixture signed Preview archive");
  const assetBytes = readFileSync(asset);
  const version = (JSON.parse(readFileSync(resolve("previews/web/package.json"), "utf8")) as { version: string }).version;
  const basis = {
    id: "web", version, protocolVersion: 1, platform: "darwin", arch: "aarch64",
    sizeBytes: assetBytes.length, sha256: createHash("sha256").update(assetBytes).digest("hex"),
    entry: "service-bundle/entry.mjs",
  };
  const candidate = write("preview-dist/candidate.json", JSON.stringify({
    schemaVersion: 1,
    bundles: [{ ...basis, url: "bundle.tar.gz", signature: sign(null, Buffer.from(signingPayload(basis)), privateKey).toString("base64") }],
  }));
  const hostConfigurationFile = write("host.json", JSON.stringify({ schemaVersion: 1, environment: "test" }));
  const tauri = { bundle: { createUpdaterArtifacts: false }, plugins: { updater: { pubkey: "fixture", endpoints: [], dangerousInsecureTransportProtocol: false } } };
  const tauriConfigurationFile = write("tauri.json", JSON.stringify(tauri));
  const context: ApplicationBuildContext = {
    schemaVersion: 1, environment: "test", inputDigest: "d".repeat(64),
    hostConfigurationFile, tauriConfigurationFile,
    configuration: {
      schemaVersion: 1, environment: "test",
      delivery: { speech: { catalogUrl: "https://fixture.example/speech.json" }, cua: { catalogUrl: "https://fixture.example/cua.json" }, tilt: { catalogUrl: "https://fixture.example/tilt.json" }, kata: { catalogUrl: "https://fixture.example/kata.json" }, preview: { catalogUrl: "https://fixture.example/catalog.json" }, publicKey: publicKeyContent, connectTimeoutSeconds: 15, requestTimeoutSeconds: 60 },
      updater: { enabled: false, requestTimeoutSeconds: 300 },
      connectors: { catalogPackage: "@sdable/connector-catalog", catalogTag: "test", checkIntervalSeconds: 21600, npmRegistry: "https://registry.npmjs.org/" },
      publishing: {
        tilt: { artifactBaseUrl: "https://fixture.example/tilt/" },
        cua: { artifactBaseUrl: "https://fixture.example/cua/" },
        preview: { artifactBaseUrl: "https://fixture.example/preview/" },
        updater: { artifactBaseUrl: "https://fixture.example/app/" },
      },
    },
    tauriConfiguration: tauri,
  };
  const contextFile = write("build-context.json", JSON.stringify(context));
  const output = join(root, "published-catalog.json");
  const result = spawnSync(process.execPath, [resolve("tooling/build/src/prepare-preview-release-catalog.ts"), "web", candidate, join(root, "preview-dist"), output], {
    encoding: "utf8",
    env: { ...process.env, [BUILD_CONFIGURATION_FILE_ENV]: contextFile },
  });
  assert.equal(result.status, 0, result.stderr);
  const catalog = JSON.parse(readFileSync(output, "utf8")) as { bundles: Array<{ url: string; signature: string }> };
  assert.equal(catalog.bundles.length, 1);
  assert.equal(catalog.bundles[0]!.url, `https://fixture.example/preview/preview-web-v${version}/bundle.tar.gz`);
  assert.equal(catalog.bundles[0]!.signature, sign(null, Buffer.from(signingPayload(basis)), privateKey).toString("base64"));
  const publish = (name: string, existing: string, assetName: string, arch = "x86_64") => {
    const windows = { ...basis, platform: "windows", arch };
    const artifact = { ...windows, url: assetName, signature: sign(null, Buffer.from(signingPayload(windows)), privateKey).toString("base64") };
    const next = write(name + ".json", JSON.stringify({ schemaVersion: 1, bundles: [artifact] }));
    const path = join(root, name + "-catalog.json");
    const run = spawnSync(process.execPath, [resolve("tooling/build/src/prepare-preview-release-catalog.ts"), "web", next, join(root, "preview-dist"), path, existing], {
      encoding: "utf8", env: { ...process.env, [BUILD_CONFIGURATION_FILE_ENV]: contextFile },
    });
    return { run, path };
  };
  const conflict = publish("conflict", output, "bundle.tar.gz");
  assert.match(conflict.run.stderr, /Duplicate Preview release asset/);
  assert.equal(existsSync(conflict.path), false);
  write("preview-dist/windows.tar.gz", assetBytes);
  const wrong = publish("wrong", output, "windows.tar.gz", "aarch64");
  assert.match(wrong.run.stderr, /Unsupported Preview target/);
  assert.equal(existsSync(wrong.path), false);
  const merged = publish("windows", output, "windows.tar.gz");
  assert.equal(merged.run.status, 0, merged.run.stderr);
  const again = publish("repeat", merged.path, "windows.tar.gz");
  assert.equal(again.run.status, 0, again.run.stderr);
  const combined = JSON.parse(readFileSync(again.path, "utf8")) as typeof catalog;
  assert.equal(combined.bundles.length, 2);
  assert.deepEqual(combined.bundles[0], catalog.bundles[0]);
  assert.equal(combined.bundles[1]!.url, "https://fixture.example/preview/preview-web-v" + version + "/windows.tar.gz");
});
