import assert from "node:assert/strict";
import { cp, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import os from "node:os";
import path from "node:path";
import { onTestFinished, test, vi } from "vitest";
import {
  APPLICATION_CONFIGURATION_FILE_ENV,
  BUILD_CONFIGURATION_DIGEST_ENV,
  BUILD_CONFIGURATION_FILE_ENV,
  buildContextEnvironment,
  appendTauriConfiguration,
  joinArtifactUrl,
  resolveApplicationBuildContext,
  readApplicationBuildContext,
} from "./application-build-context.ts";
import { ApplicationConfigurationError, parseEnvironmentArguments } from "./application-configuration.ts";

test("environment selection is explicit, inherited and stripped before native commands", { timeout: 30_000 }, () => {
  assert.deepEqual(parseEnvironmentArguments(["pnpm", "build"]), { environment: "test", args: ["pnpm", "build"] });
  assert.deepEqual(parseEnvironmentArguments(["pnpm", "build", "--env", "production"]), { environment: "production", args: ["pnpm", "build"] });
  assert.deepEqual(parseEnvironmentArguments(["--env=test", "tauri", "build"], { parentEnvironment: "test", internal: true }), { environment: "test", args: ["tauri", "build"] });
});

test("Tauri and artifact adapters use only the resolved overlay and publishing base", { timeout: 30_000 }, () => {
  const context = { tauriConfigurationFile: "/build/tauri.json" } as Parameters<typeof appendTauriConfiguration>[1];
  assert.deepEqual(appendTauriConfiguration(["build", "--", "--timings"], context), ["build", "--config", "/build/tauri.json", "--", "--timings"]);
  assert.equal(joinArtifactUrl("http://127.0.0.1:43180/app", "v1.2.3", "App Archive.tar.gz"), "http://127.0.0.1:43180/app/v1.2.3/App%20Archive.tar.gz");
});

test("nested build steps reuse the parent's frozen configuration and reject environment conflicts", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-application-build-context-"));
  try {
    const contextFile = path.join(root, "build-context.json");
    const hostConfigurationFile = path.join(root, "host.json");
    const tauriConfigurationFile = path.join(root, "tauri.json");
    const inputDigest = "a".repeat(64);
    await writeFile(contextFile, JSON.stringify({
      schemaVersion: 1,
      environment: "test",
      inputDigest,
      hostConfigurationFile,
      tauriConfigurationFile,
      configuration: { schemaVersion: 1, environment: "test", publishing: { preview: { artifactBaseUrl: "file:///tmp/" } } },
      tauriConfiguration: { bundle: { createUpdaterArtifacts: false }, plugins: { updater: { pubkey: "", endpoints: [], dangerousInsecureTransportProtocol: false } } },
    }));

    const inheritedEnvironment = { [BUILD_CONFIGURATION_FILE_ENV]: contextFile };
    const { resolved, remainingArgs } = await resolveApplicationBuildContext({
      repositoryRoot: root,
      args: ["--env=test", "pnpm", "--filter", "@sdable/preview-web", "build"],
      parentEnvironment: inheritedEnvironment,
    });
    assert.equal(resolved.contextFile, contextFile);
    assert.equal(resolved.context.inputDigest, inputDigest);
    assert.deepEqual(remainingArgs, ["pnpm", "--filter", "@sdable/preview-web", "build"]);

    const childEnvironment = buildContextEnvironment({}, resolved);
    assert.equal(childEnvironment[BUILD_CONFIGURATION_FILE_ENV], contextFile);
    assert.equal(childEnvironment[BUILD_CONFIGURATION_DIGEST_ENV], inputDigest);
    assert.equal(childEnvironment[APPLICATION_CONFIGURATION_FILE_ENV], hostConfigurationFile);

    await assert.rejects(
      resolveApplicationBuildContext({
        repositoryRoot: root,
        args: ["--env", "production", "pnpm", "build"],
        parentEnvironment: inheritedEnvironment,
      }),
      /environment_argument|conflicts with its parent/i,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("an explicitly empty parent environment does not inherit the process context", { timeout: 30_000 }, async () => {
  onTestFinished(() => { vi.unstubAllEnvs(); });
  vi.stubEnv(BUILD_CONFIGURATION_FILE_ENV, "/missing-parent-context/build-context.json");
  await assert.rejects(
    resolveApplicationBuildContext({
      repositoryRoot: "/missing-application-configuration-root",
      args: ["--env=test"],
      parentEnvironment: {},
    }),
    error => error instanceof ApplicationConfigurationError && error.data.reason === "input_missing",
  );
});

test("copied build contexts resolve configuration files beside the copied context", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-application-build-context-copy-"));
  try {
    const source = path.join(root, "source");
    const copy = path.join(root, "copy");
    await mkdir(source);
    await writeFile(path.join(source, "host.json"), JSON.stringify({ marker: "source" }));
    await writeFile(path.join(source, "tauri.json"), JSON.stringify({ marker: "source" }));
    const contextFile = path.join(source, "build-context.json");
    await writeFile(contextFile, JSON.stringify({
      schemaVersion: 1,
      environment: "test",
      inputDigest: "b".repeat(64),
      hostConfigurationFile: "host.json",
      tauriConfigurationFile: "tauri.json",
      configuration: { schemaVersion: 1, environment: "test" },
      tauriConfiguration: { bundle: { createUpdaterArtifacts: false } },
    }));
    await cp(source, copy, { recursive: true });
    await writeFile(path.join(copy, "host.json"), JSON.stringify({ marker: "copy" }));
    await writeFile(path.join(copy, "tauri.json"), JSON.stringify({ marker: "copy" }));

    const context = readApplicationBuildContext(path.join(copy, "build-context.json"));
    assert.equal(context.hostConfigurationFile, path.join(copy, "host.json"));
    assert.equal(context.tauriConfigurationFile, path.join(copy, "tauri.json"));
    assert.deepEqual(JSON.parse(await readFile(context.hostConfigurationFile, "utf8")), { marker: "copy" });
    assert.deepEqual(JSON.parse(await readFile(context.tauriConfigurationFile, "utf8")), { marker: "copy" });
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});


test("producer publishes isolated complete contexts and retries an interrupted publication", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-application-build-context-portable-"));
  try {
    await mkdir(path.join(root, "config/environments"), { recursive: true });
    const publicKeyPath = path.join(root, "public-key.txt");
    await writeFile(publicKeyPath, Buffer.alloc(32).toString("base64"));
    await writeFile(path.join(root, "config/defaults.json"), JSON.stringify({
      delivery: { connectTimeoutSeconds: 5, requestTimeoutSeconds: 20 },
      updater: { requestTimeoutSeconds: 30 },
      connectors: { catalogPackage: "@sdable/connector-catalog", checkIntervalSeconds: 21600 },
    }));
    await writeFile(path.join(root, "config/environments/test.json"), JSON.stringify({
      delivery: {
        tilt: { catalogUrl: pathToFileURL(path.join(root, "tilt.json")).href },
        cua: { catalogUrl: pathToFileURL(path.join(root, "cua.json")).href },
        speech: { catalogUrl: pathToFileURL(path.join(root, "speech.json")).href },
        preview: { catalogUrl: pathToFileURL(path.join(root, "preview.json")).href },
        publicKeyFile: "public-key.txt",
      },
      updater: { enabled: false },
      connectors: {
        catalogTag: "test",
        npmRegistry: "https://registry.npmjs.org/",
      },
      publishing: {
        tilt: { artifactBaseUrl: pathToFileURL(path.join(root, "tilt-artifacts") + "/").href },
        cua: { artifactBaseUrl: pathToFileURL(path.join(root, "cua-artifacts") + "/").href },
        preview: { artifactBaseUrl: pathToFileURL(path.join(root, "preview-artifacts") + "/").href },
        updater: { artifactBaseUrl: "http://127.0.0.1:43180/updater/" },
      },
    }));
    await writeFile(path.join(root, "config/environments/production.json"), JSON.stringify({
      delivery: {
        tilt: { catalogUrl: "https://release.example/tilt/catalog.json" },
        cua: { catalogUrl: "https://release.example/cua/catalog.json" },
        speech: { catalogUrl: "https://release.example/speech/catalog.json" },
        preview: { catalogUrl: "https://release.example/preview/catalog.json" },
        publicKeyFile: "public-key.txt",
      },
      updater: { enabled: false },
      connectors: {
        catalogTag: "stable",
        npmRegistry: "https://registry.npmjs.org/",
      },
      publishing: {
        tilt: { artifactBaseUrl: "https://release.example/tilt/" },
        cua: { artifactBaseUrl: "https://release.example/cua/" },
        preview: { artifactBaseUrl: "https://release.example/preview/" },
        updater: { artifactBaseUrl: "https://release.example/updater/" },
      },
    }));

    const concurrent = await Promise.all(Array.from({ length: 4 }, () => resolveApplicationBuildContext({
      repositoryRoot: root, args: ["--env=test"], parentEnvironment: {},
    })));
    const first = concurrent[0]!;
    for (const result of concurrent) {
      assert.equal(result.resolved.contextFile, first.resolved.contextFile);
      assert.equal(result.resolved.context.inputDigest, first.resolved.context.inputDigest);
    }
    const firstDirectory = path.dirname(first.resolved.contextFile);
    assert.deepEqual((await readdir(firstDirectory)).sort(), ["build-context.json", "host.json", "tauri.json"]);
    const firstSerialized = JSON.parse(await readFile(first.resolved.contextFile, "utf8"));
    assert.equal(firstSerialized.hostConfigurationFile, "host.json");
    assert.equal(firstSerialized.tauriConfigurationFile, "tauri.json");
    assert.equal(firstSerialized.environment, "test");
    assert.equal(JSON.parse(await readFile(first.resolved.context.hostConfigurationFile, "utf8")).delivery.requestTimeoutSeconds, 20);

    await writeFile(first.resolved.contextFile, JSON.stringify({
      ...first.resolved.context,
      hostConfigurationFile: first.resolved.context.hostConfigurationFile,
      tauriConfigurationFile: first.resolved.context.tauriConfigurationFile,
    }));
    const reused = await resolveApplicationBuildContext({ repositoryRoot: root, args: ["--env=test"], parentEnvironment: {} });
    const reusedSerialized = JSON.parse(await readFile(reused.resolved.contextFile, "utf8"));
    assert.equal(reusedSerialized.hostConfigurationFile, "host.json");
    assert.equal(reusedSerialized.tauriConfigurationFile, "tauri.json");
    assert.equal(reused.resolved.context.hostConfigurationFile, path.join(path.dirname(reused.resolved.contextFile), "host.json"));
    assert.equal(reused.resolved.context.tauriConfigurationFile, path.join(path.dirname(reused.resolved.contextFile), "tauri.json"));

    await writeFile(path.join(root, "config/environments/test.json"), JSON.stringify({
      delivery: {
        tilt: { catalogUrl: pathToFileURL(path.join(root, "tilt.json")).href },
        cua: { catalogUrl: pathToFileURL(path.join(root, "cua.json")).href },
        speech: { catalogUrl: pathToFileURL(path.join(root, "speech.json")).href },
        preview: { catalogUrl: pathToFileURL(path.join(root, "preview.json")).href },
        publicKeyFile: "public-key.txt",
        requestTimeoutSeconds: 60,
      },
      updater: { enabled: false },
      connectors: {
        catalogTag: "test",
        npmRegistry: "https://registry.npmjs.org/",
      },
      publishing: {
        tilt: { artifactBaseUrl: pathToFileURL(path.join(root, "tilt-artifacts") + "/").href },
        cua: { artifactBaseUrl: pathToFileURL(path.join(root, "cua-artifacts") + "/").href },
        preview: { artifactBaseUrl: pathToFileURL(path.join(root, "preview-artifacts") + "/").href },
        updater: { artifactBaseUrl: "http://127.0.0.1:43180/updater/" },
      },
    }));
    const changed = await resolveApplicationBuildContext({ repositoryRoot: root, args: ["--env=test"], parentEnvironment: {} });
    assert.notEqual(changed.resolved.context.inputDigest, first.resolved.context.inputDigest);
    assert.notEqual(changed.resolved.contextFile, first.resolved.contextFile);
    assert.equal(JSON.parse(await readFile(changed.resolved.context.hostConfigurationFile, "utf8")).delivery.requestTimeoutSeconds, 60);

    const production = await resolveApplicationBuildContext({ repositoryRoot: root, args: ["--env=production"], parentEnvironment: {} });
    assert.equal(production.resolved.context.environment, "production");
    assert.notEqual(production.resolved.context.inputDigest, changed.resolved.context.inputDigest);
    assert.notEqual(production.resolved.contextFile, changed.resolved.contextFile);
    assert.equal(path.basename(path.dirname(path.dirname(production.resolved.contextFile))), "production");
    assert.equal(JSON.parse(await readFile(production.resolved.context.hostConfigurationFile, "utf8")).delivery.preview.catalogUrl, "https://release.example/preview/catalog.json");

    await rm(changed.resolved.context.tauriConfigurationFile);
    await rm(changed.resolved.contextFile);
    await writeFile(changed.resolved.context.hostConfigurationFile, JSON.stringify({ interrupted: true }));
    const recovered = await resolveApplicationBuildContext({ repositoryRoot: root, args: ["--env=test"], parentEnvironment: {} });
    assert.equal(recovered.resolved.contextFile, changed.resolved.contextFile);
    assert.deepEqual((await readdir(path.dirname(recovered.resolved.contextFile))).sort(), ["build-context.json", "host.json", "tauri.json"]);
    assert.equal(JSON.parse(await readFile(recovered.resolved.context.hostConfigurationFile, "utf8")).delivery.requestTimeoutSeconds, 60);
    assert.equal(JSON.parse(await readFile(recovered.resolved.context.tauriConfigurationFile, "utf8")).plugins.updater.endpoints.length, 0);
    assert.equal(JSON.parse(await readFile(recovered.resolved.contextFile, "utf8")).environment, "test");

    const testDirectories = (await readdir(path.join(root, ".runtime/application-configuration/test"))).sort();
    await writeFile(path.join(root, "config/environments/test.json"), JSON.stringify({
      delivery: {
        tilt: { catalogUrl: pathToFileURL(path.join(root, "tilt.json")).href },
        cua: { catalogUrl: pathToFileURL(path.join(root, "cua.json")).href },
        speech: { catalogUrl: pathToFileURL(path.join(root, "speech.json")).href },
        preview: { catalogUrl: pathToFileURL(path.join(root, "preview.json")).href },
        publicKeyFile: "public-key.txt",
      },
      updater: { enabled: false },
      connectors: {
        catalogTag: "test",
        npmRegistry: "https://not-loopback.example/npm/",
      },
      publishing: {
        tilt: { artifactBaseUrl: pathToFileURL(path.join(root, "tilt-artifacts") + "/").href },
        cua: { artifactBaseUrl: pathToFileURL(path.join(root, "cua-artifacts") + "/").href },
        preview: { artifactBaseUrl: pathToFileURL(path.join(root, "preview-artifacts") + "/").href },
        updater: { artifactBaseUrl: "http://127.0.0.1:43180/updater/" },
      },
    }));
    await assert.rejects(
      resolveApplicationBuildContext({ repositoryRoot: root, args: ["--env=test"], parentEnvironment: {} }),
      error => error instanceof ApplicationConfigurationError && error.data.reason === "source_invalid",
    );
    assert.deepEqual((await readdir(path.join(root, ".runtime/application-configuration/test"))).sort(), testDirectories);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
