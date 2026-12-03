import { repositoryPath, repositoryRoot } from "../../config/test-paths.ts";
import { cuaFixtureSources } from "../../fixtures/native/cua-driver-source.ts";
import { previewObservationSource } from "../../../previews/tauri/src/observation-source.ts";
import { openObservation, upsertObservation, TAURI_OBSERVATION, SERVICE_OBSERVATION, type TauriObservation, type ServiceObservation } from "@sdable/service-runtime/observation";
import { stageCuaFixture } from "../../fixtures/native/stage-cua-fixture.ts";
import assert from "node:assert/strict";
import { chmodSync, cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { createServer } from "node:net";
import { once } from "node:events";
import { afterAll, beforeAll } from "vitest";
import { stagePreviewTauriRuntime } from "../../../previews/tauri/scripts/stage-preview-tauri.ts";
import { test, type PrepareResource } from "../../fixtures/native/resource-host.ts";
import { spawnRegistered, stopResource } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";

let fixtureBundle: string;
let provider: string;
beforeAll(async () => {
fixtureBundle = mkdtempSync(join(tmpdir(), "sdable-cua-provider-"));
await stagePreviewTauriRuntime(fixtureBundle, { sourceRoot: repositoryRoot });
const identityHelper = join(fixtureBundle, "preview-tauri/process-path");
writeFileSync(identityHelper, `#!/usr/bin/env node\nprocess.stdout.write(JSON.stringify({executablePath: process.execPath}));\n`);
chmodSync(identityHelper, 0o755);
if (!process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK) {
  const writerBuild = spawnSync("cargo", ["build", "-p", "sdable-core", "--bin", "bundle-writer-lock"], { encoding: "utf8" });
  assert.equal(writerBuild.status, 0, writerBuild.stderr);
}
cpSync(process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK ?? join(resolve(process.env.CARGO_TARGET_DIR ?? "target"), "debug/bundle-writer-lock"), join(fixtureBundle, "service-bundle/bundle-writer-lock"));
await stageCuaFixture(join(fixtureBundle, "preview-tauri"));
provider = join(fixtureBundle,"preview-tauri/provider.mjs");
}, 120_000);
afterAll(()=>{ if (fixtureBundle) rmSync(fixtureBundle,{recursive:true,force:true}); });
function serializeRequest(request: Record<string,unknown>) { return JSON.stringify({...request,nativeDriverSocket:request.runtimeRoot}); }

function call(action: string, request: Record<string, unknown>) {
  const result = spawnSync(process.execPath, [provider, action], {
    input: serializeRequest(request),
    encoding: "utf8",
    timeout: 10_000,
  });
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout).result;
}

const owners = new Map<string, ResourceContext>();
const ownerKey = (runtimeRoot: string, instanceKey: string) => `${runtimeRoot}/${instanceKey}`;

function stopFixtures(runtimeRoot: string) {
  for (const [key, context] of owners) {
    if (key.startsWith(`${runtimeRoot}/`)) {
      stopResource(context);
      owners.delete(key);
    }
  }
}

function writeProcessData(runtimeRoot: string, instanceKey: string, data: TauriObservation) {
  cuaFixtureSources(runtimeRoot).writeObservation(instanceKey, data);
}

async function writeProcess(preparedResource: PrepareResource, runtimeRoot: string, instanceKey: string, humanVisible: boolean, endpoint: string,
  command = "exec /bin/sleep 60") {
  const key = ownerKey(runtimeRoot, instanceKey);
  const previous = owners.get(key);
  if (previous) assert.equal(stopResource(previous), true);
  const [attemptId, serviceId] = instanceKey.split("::");
  assert.ok(attemptId && serviceId);
  const { runDirectory, context } = preparedResource(runtimeRoot, runtimeRoot, attemptId, serviceId);
  const { record } = await spawnRegistered(command, {
    cwd: runtimeRoot, env: process.env, logPath: join(runDirectory, "runtime.log"), resourceContext: context,
  }, () => {});
  owners.set(key, context);
  writeProcessData(runtimeRoot, instanceKey, {
    ...record,
    pid: record.supervisorPid,
    endpoint,
    nativeDriver: "cua-0.28.2",
    executablePath: command === "exec /bin/sleep 60" ? "/bin/sleep" : process.execPath,
    humanVisible,
    windowTitle: `Sdable Preview — ${instanceKey}`,
  });
  return record;
}

async function writeServiceObservation(preparedResource: PrepareResource, runtimeRoot: string, instanceKey: string) {
  const [attemptId, serviceId] = instanceKey.split("::");
  assert.ok(attemptId && serviceId);
  const { runDirectory, context } = preparedResource(runtimeRoot, runtimeRoot, attemptId, serviceId);
  const { record } = await spawnRegistered("exec /bin/sleep 60", {
    cwd: runtimeRoot, env: process.env, logPath: join(runDirectory, "runtime.log"), resourceContext: context,
  }, () => {});
  owners.set(ownerKey(runtimeRoot, instanceKey), context);
  const source = previewObservationSource({ runtimeRoot, instanceKey });
  upsertObservation<ServiceObservation>(source.path, SERVICE_OBSERVATION, instanceKey,
    { ...record, runId: instanceKey, endpoint: null, shell: "/bin/sh", ready: false });
}

async function availablePort() {
  const server = createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  assert.ok(address && typeof address === "object");
  await server[Symbol.asyncDispose]();
  return address.port;
}

async function fakeWebdriver(failAction?: "hide" | "show" | "state" | "identity") {
  const port = await availablePort();
  const child = spawn(process.execPath, [repositoryPath("quality/fixtures/native/fake-tauri-webdriver.ts"), String(port), failAction ?? ""], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  await once(child.stdout, "data");
  return { child, endpoint: `http://127.0.0.1:${port}` };
}


function readProcess(runtimeRoot: string, instanceKey: string) {
  const source = previewObservationSource({ runtimeRoot, instanceKey });
  return openObservation<TauriObservation>(source.path, TAURI_OBSERVATION, instanceKey).snapshot().data;
}

test("Tauri Preview presentation selects one instance", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-window-"));
  const webdriver = await fakeWebdriver();
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", true, webdriver.endpoint);
    await writeProcess(preparedResource, runtimeRoot, "attempt-b::desktop", false, webdriver.endpoint);
    await writeServiceObservation(preparedResource, runtimeRoot, "attempt-c::web");
    const result = call("present", { runtimeRoot, instanceKey: "attempt-b::desktop" });

    assert.equal(result.windowTitle, "Sdable Preview — attempt-b::desktop");
    assert.equal(readProcess(runtimeRoot, "attempt-a::desktop").humanVisible, false);
    assert.equal(readProcess(runtimeRoot, "attempt-b::desktop").humanVisible, true);
  } finally {
    webdriver.child.kill();
    stopFixtures(runtimeRoot); rmSync(runtimeRoot, { recursive: true, force: true });
  }
});

test("Tauri Preview presentation restores the selected window when the target cannot be shown", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-window-"));
  const previousWebdriver = await fakeWebdriver();
  const targetWebdriver = await fakeWebdriver("show");
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", false, targetWebdriver.endpoint);
    await writeProcess(preparedResource, runtimeRoot, "attempt-b::desktop", true, previousWebdriver.endpoint);

    const result = spawnSync(process.execPath, [provider, "present"], {
      input: serializeRequest({ runtimeRoot, instanceKey: "attempt-a::desktop" }),
      encoding: "utf8",
      timeout: 10_000,
    });

    assert.notEqual(result.status, 0);
    assert.equal(readProcess(runtimeRoot, "attempt-a::desktop").humanVisible, false);
    assert.equal(readProcess(runtimeRoot, "attempt-b::desktop").humanVisible, true);
    assert.equal(existsSync(join(runtimeRoot, "native-foreground.lock")), false);
  } finally {
    previousWebdriver.child.kill();
    targetWebdriver.child.kill();
    stopFixtures(runtimeRoot); rmSync(runtimeRoot, { recursive: true, force: true });
  }
});

test("Tauri native Computer restores the Human presentation after adapter failure", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-window-"));
  const webdriver = await fakeWebdriver();
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", false, webdriver.endpoint);
    await writeProcess(preparedResource, runtimeRoot, "attempt-b::desktop", true, webdriver.endpoint);
    writeFileSync(join(runtimeRoot,"driver-test.json"), JSON.stringify({fail:true}));

    const result = spawnSync(process.execPath, [provider, "computer"], {
      input: serializeRequest({ runtimeRoot, instanceKey: "attempt-a::desktop", action: "screenshot", inputMode: "foreground", controlLease: "test-lease", outputPath: join(runtimeRoot, "observation.png") }),
      encoding: "utf8",
      timeout: 10_000,
    });

    assert.notEqual(result.status, 0);
    assert.equal(readProcess(runtimeRoot, "attempt-a::desktop").humanVisible, false);
    assert.equal(readProcess(runtimeRoot, "attempt-b::desktop").humanVisible, true);
    assert.equal(existsSync(join(runtimeRoot, "native-foreground.lock")), false);
  } finally {
    webdriver.child.kill();
    stopFixtures(runtimeRoot); rmSync(runtimeRoot, { recursive: true, force: true });
  }
});

test("Tauri background Computer leaves Human presentation unchanged", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-window-"));
  const webdriver = await fakeWebdriver("show");
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", false, webdriver.endpoint);
    await writeProcess(preparedResource, runtimeRoot, "attempt-b::desktop", true, webdriver.endpoint);
    const outputPath = join(runtimeRoot, "observation.png");

    const result = call("computer", {
      runtimeRoot,
      instanceKey: "attempt-a::desktop",
      action: "screenshot",
      outputPath,
    });

    assert.equal(result.url, `tauri://pid/${readProcess(runtimeRoot, "attempt-a::desktop").pid}/window/42`);
    assert.equal(result.imageWidth, 10);
    assert.equal(result.imageHeight, 10);
    assert.equal(readProcess(runtimeRoot, "attempt-a::desktop").humanVisible, false);
    assert.equal(readProcess(runtimeRoot, "attempt-b::desktop").humanVisible, true);
    assert.equal(existsSync(join(runtimeRoot, "native-foreground.lock")), false);
  } finally {
    webdriver.child.kill();
    stopFixtures(runtimeRoot); rmSync(runtimeRoot, { recursive: true, force: true });
  }
});

test("native Capture returns separately timed window facts without activating presentation", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-facts-"));
  const webdriver = await fakeWebdriver("show");
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", false, webdriver.endpoint);
    const before = Date.now();
    const result = call("capture", {runtimeRoot, instanceKey:"attempt-a::desktop", includeWindowState:true,outputPath:join(runtimeRoot,"capture.png")});
    assert.equal(result.url, `tauri://pid/${readProcess(runtimeRoot, "attempt-a::desktop").pid}/window/42`);
    assert.equal(result.imageWidth, 10);
    assert.equal(result.imageHeight, 10);
    assert.equal(result.webviewWindowState.label, "main");
    assert.equal(result.webviewWindowState.isFullscreen, true);
    assert.ok(result.webviewWindowState.observedAtMs >= before);
    assert.equal(result.webviewWindowState.runtimeIdentity.pid, readProcess(runtimeRoot, "attempt-a::desktop").pid);
    assert.equal(result.webviewWindowState.runtimeIdentity.instanceKey, "attempt-a::desktop");
    assert.equal(result.webviewWindowState.runtimeIdentity.executablePath, "/bin/sleep");
    assert.equal(result.webviewWindowState.runtimeIdentity.applicationIdentifier, "test.preview");
    assert.equal(result.webviewWindowState.runtimeIdentity.appDataDirectory, "/isolated/test.preview");
    assert.ok(result.webviewWindowState.runtimeIdentity.startedAt);
    assert.equal(result.webviewWindowState.runtimeIdentity.supervisorStartedAt, readProcess(runtimeRoot,"attempt-a::desktop").supervisorStartedAt);
    assert.equal(readProcess(runtimeRoot,"attempt-a::desktop").humanVisible, false);
    assert.equal(existsSync(join(runtimeRoot,"native-foreground.lock")), false);
  } finally { webdriver.child.kill(); stopFixtures(runtimeRoot); rmSync(runtimeRoot,{recursive:true,force:true}); }
});

test("invalid optional native state retains Capture without inventing a fullscreen value", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-facts-failure-"));
  const webdriver = await fakeWebdriver("state");
  try {
    await writeProcess(preparedResource, runtimeRoot, "attempt-a::desktop", false, webdriver.endpoint);
    const result = spawnSync(process.execPath,[provider,"capture"],{input:serializeRequest({runtimeRoot,instanceKey:"attempt-a::desktop",includeWindowState:true,outputPath:join(runtimeRoot,"capture.png")}),encoding:"utf8"});
    assert.equal(result.status,0);
    const capture = JSON.parse(result.stdout).result;
    assert.equal(capture.webviewWindowState, undefined);
    assert.match(capture.windowStateError,/state observation is invalid/);
    assert.equal(capture.targetObservation.pid, readProcess(runtimeRoot, "attempt-a::desktop").pid);
    assert.equal(readProcess(runtimeRoot,"attempt-a::desktop").humanVisible,false);
  } finally { webdriver.child.kill(); stopFixtures(runtimeRoot); rmSync(runtimeRoot,{recursive:true,force:true}); }
});

test("missing optional application identity remains diagnostic and a stable retry recovers", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-identity-"));
  const invalid = await fakeWebdriver("identity");
  const valid = await fakeWebdriver();
  try {
    const instanceKey = "attempt-a::desktop";
    const request = {runtimeRoot, instanceKey, includeWindowState:true,outputPath:join(runtimeRoot,"capture.png")};
    await writeProcess(preparedResource, runtimeRoot, instanceKey, false, invalid.endpoint);
    const result = spawnSync(process.execPath,[provider,"capture"],{input:serializeRequest(request),encoding:"utf8"});
    assert.equal(result.status, 0);
    const capture = JSON.parse(result.stdout).result;
    assert.equal(capture.webviewWindowState, undefined);
    assert.match(capture.windowStateError, /application identity observation is invalid/);
    assert.equal(capture.targetObservation.pid, readProcess(runtimeRoot, instanceKey).pid);
    assert.equal(readProcess(runtimeRoot,instanceKey).humanVisible,false);
    await writeProcess(preparedResource, runtimeRoot, instanceKey, false, valid.endpoint);
    assert.equal(call("capture",request).webviewWindowState.runtimeIdentity.applicationIdentifier,"test.preview");
  } finally {
    invalid.child.kill(); valid.child.kill(); stopFixtures(runtimeRoot); rmSync(runtimeRoot,{recursive:true,force:true});
  }
});

test("process exit during the image rejects mixed-generation Capture", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-capture-exit-"));
  const webdriver = await fakeWebdriver();
  try {
    const instanceKey = "attempt-a::desktop";
    await writeProcess(preparedResource, runtimeRoot, instanceKey, false, webdriver.endpoint);
    writeFileSync(join(runtimeRoot,"driver-test.json"), JSON.stringify({killTarget:true}));
    const request = {runtimeRoot,instanceKey,includeWindowState:true,outputPath:join(runtimeRoot,"capture.png")};
    const result = spawnSync(process.execPath,[provider,"capture"],{input:serializeRequest(request),encoding:"utf8"});
    assert.notEqual(result.status,0);
    assert.match(result.stderr,/runtime identity is unavailable|generation changed/);
    rmSync(join(runtimeRoot,"driver-test.json"));
    await writeProcess(preparedResource, runtimeRoot,instanceKey,false,webdriver.endpoint);
    assert.equal(call("capture",request).webviewWindowState.runtimeIdentity.pid,readProcess(runtimeRoot,instanceKey).pid);
  } finally { webdriver.child.kill(); stopFixtures(runtimeRoot); rmSync(runtimeRoot,{recursive:true,force:true}); }
});


test("unversioned Tauri observation is rejected without changing its source", { timeout: 60_000 }, async ({ preparedResource }) => {
  const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable-tauri-legacy-"));
  const webdriver = await fakeWebdriver();
  try {
    const instanceKey = "attempt-a::desktop";
    await writeProcess(preparedResource, runtimeRoot, instanceKey, false, webdriver.endpoint);
    const { path } = previewObservationSource({ runtimeRoot, instanceKey });
    const legacy = JSON.stringify(readProcess(runtimeRoot, instanceKey));
    writeFileSync(path, legacy);
    const request = { runtimeRoot, instanceKey, action: "screenshot", outputPath: join(runtimeRoot, "observation.png") };
    for (const action of ["refresh", "present", "capture"]) {
      const result = spawnSync(process.execPath, [provider, action], {
        input: serializeRequest(request), encoding: "utf8", timeout: 10_000,
      });
      assert.notEqual(result.status, 0);
      assert.match(result.stderr, /Invalid Bundle observation header|managed envelope is missing/);
      assert.equal(readFileSync(path, "utf8"), legacy);
    }
  } finally { webdriver.child.kill(); stopFixtures(runtimeRoot); rmSync(runtimeRoot, { recursive: true, force: true }); }
});
