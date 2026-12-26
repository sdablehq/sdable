import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, existsSync, realpathSync, readFileSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { runComponent } from "@sdable/service-runtime/run-path";
import { quote } from "@sdable/service-runtime/shell";
import { template } from "@sdable/service-runtime/configuration";
import { listenerIdentity, observeResource, stopResource } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";
import { stageWebService } from "../../previews/web/scripts/composition.ts";

const windows = process.platform === "win32";
const suffix = windows ? ".exe" : "";
const resourceHostPath = resolve("target/debug/sdable-desktop" + suffix);
const runtimeRoot = mkdtempSync(join(tmpdir(), "sdable 服务 "));
const workspace = join(runtimeRoot, "project ' one");
const service = join(runtimeRoot, "service-bundle");
const helper = "bundle-writer-lock" + suffix;
const active = new Map<string, ResourceContext>();
function prepare(serviceId: string, revision = 1) {
  const runId = "attempt::" + serviceId;
  const runDirectory = join(runtimeRoot, "attempts", runComponent(runId));
  const scope = { projectId: "fixture", serviceId, attemptId: "attempt", runtimeRevision: revision,
    runGeneration: "test-" + revision, workspace, runDirectory, recordPath: join(runDirectory, "resource-owner.json") };
  const reply = spawnSync(resourceHostPath, ["--sdable-resource-cli"], { encoding: "utf8", timeout: 15000,
    input: JSON.stringify({ protocolVersion: 1, action: "prepare", scope }) });
  if (reply.error) throw reply.error;
  assert.equal(reply.status, 0, reply.stdout);
  const resourceContext: ResourceContext = { resourceHostPath, resourceTicket: JSON.parse(reply.stdout).result };
  active.set(serviceId, resourceContext);
  const configuration = { ...template("web"), execution: { kind: "hostProcess" }, setup: "", timeoutSeconds: 15,
    start: quote(process.execPath.replaceAll("\\", "/")) + " server.cjs" };
  return { protocolVersion: 1, bundleId: "web", configuration, serviceId, runId, runDirectory,
    runtimeRoot, workspace, resourceContext };
}

function call(request: ReturnType<typeof prepare>, action: string) {
  const reply = spawnSync(resourceHostPath, ["--sdable-web-contract", process.execPath, join(service, "entry.mjs")], {
    input: JSON.stringify({ ...request, action }), encoding: "utf8", timeout: 40000,
    env: { ...process.env, ZDOTDIR: workspace },
  });
  if (reply.error) {
    const phases = reply.stderr?.split(/\r?\n/).filter(line => /^Web (contract|relay) [a-z=]+$/.test(line));
    console.error("Web contract phases", action, phases, observeResource(request.resourceContext).phase);
    throw reply.error;
  }
  if (!reply.stdout) throw new Error("Bundle did not respond: " + reply.stderr.slice(-500));
  const envelope = JSON.parse(reply.stdout);
  if (reply.status !== 0 || envelope.error) throw new Error(envelope.error ?? "Bundle failed");
  return envelope.result as { state: string; endpoint: string };
}
try {
  mkdirSync(workspace);
  await stageWebService(runtimeRoot);
  copyFileSync(resolve(process.env.CARGO_TARGET_DIR ?? "target", "debug", helper), join(service, helper));
  writeFileSync(join(workspace, "server.cjs"),
    `const server = require('node:http').createServer((req, res) => {
      res.end('ready');
      if (req.url === '/retire') {
        server.close(() => require('node:fs').writeFileSync('retired', 'yes'));
        setTimeout(() => {}, 60000);
      }
    }).listen(+process.env.PORT, '127.0.0.1');`);
  // This staged bundle has no isolation runtime on either host. A request for
  // isolation must not acquire a local process even when Git Bash is installed.
  const isolated = prepare("isolated");
  const noRuntime = { ...isolated, configuration: { ...isolated.configuration,
    execution: template("web", "darwin").execution } };
  assert.equal(noRuntime.configuration.execution.kind, "appleContainer");
  assert.deepEqual(call(noRuntime, "probe"), { ready: false, error: "Apple container runtime unavailable" });
  assert.throws(() => call(noRuntime, "start"), /Apple container runtime unavailable/);
  if (process.platform === "darwin") {
    const runner = join(runtimeRoot, "preview-host", "sdable-preview-host");
    mkdirSync(join(runtimeRoot, "preview-host"), { recursive: true });
    writeFileSync(runner, "");
    assert.deepEqual(call(noRuntime, "probe"), { ready: false,
      error: "Install the Kata kernel in Settings before starting an isolated Web service" });
    assert.throws(() => call(noRuntime, "start"), /Install the Kata kernel/);
    const withKernel = { ...noRuntime, hostKernel: { path: join(runtimeRoot, "vmlinux"), bytes: 1, sha256: "a".repeat(64) } };
    const unavailable = { ready: false, error: "Apple container runtime unavailable" };
    assert.deepEqual(call(withKernel, "probe"), unavailable);
    chmodSync(runner, 0o700);
    for (const ready of [false, true]) {
      const response = JSON.stringify({ protocolVersion: 1, result: { kernelReady: true, ready } });
      writeFileSync(runner, `#!/bin/sh
[ "$1" = probe ] && [ -n "$3" ] || exit 1
echo '${response}'
`);
      assert.deepEqual(call(withKernel, "probe"), ready ? { ready: true, error: null } : unavailable);
    }
    assert.equal(observeResource(isolated.resourceContext).phase, "prepared");
    withKernel.hostKernel.path = "vmlinux";
    assert.deepEqual(call(withKernel, "probe"), { ready: false, error: "Invalid Host kernel material" });
    rmSync(runner);
  }
  assert.equal(observeResource(isolated.resourceContext).phase, "prepared");
  assert.ok(stopResource(isolated.resourceContext));
  const one = prepare("one");
  const two = prepare("two");
  const first = call(one, "start");
  assert.equal(first.state, "ready");
  assert.equal(call(one, "query").endpoint, first.endpoint);
  assert.equal(call(one, "start").endpoint, first.endpoint);
  const path = join(one.runDirectory, "observation.json");
  const original = readFileSync(path);
  const observation = JSON.parse(original.toString("utf8"));
  for (const altered of [{ ...observation, schemaVersion: 99 }, { ...observation, owner: { ...observation.owner, instanceKey: two.runId } }]) {
    const bytes = JSON.stringify(altered);
    writeFileSync(path, bytes);
    try {
      assert.throws(() => call(one, "query"), altered.schemaVersion === 99 ? /FutureVersion/ : /kind, owner, or revision mismatch/);
      assert.equal(readFileSync(path, "utf8"), bytes);
    } finally { writeFileSync(path, original); }
  }
  const second = call(two, "start");
  assert.equal(second.state, "ready");
  assert.notEqual(first.endpoint, second.endpoint);
  assert.ok(observeResource(one.resourceContext).members.length > 0);
  if (windows) {
    const owned = listenerIdentity(one, Number(new URL(first.endpoint).port));
    assert.ok(owned);
    assert.equal(realpathSync(owned.executablePath).toLowerCase(), realpathSync(process.execPath).toLowerCase());
    assert.throws(() => listenerIdentity(one, Number(new URL(second.endpoint).port)));
    await (await fetch(first.endpoint + "/retire", { headers: { connection: "close" } })).text();
    const retired = join(workspace, "retired");
    const deadline = Date.now() + 5000;
    while (!existsSync(retired) && Date.now() < deadline) await delay(50);
    assert.ok(existsSync(retired));
    assert.equal(call(one, "query").state, "starting");
    const foreign = createServer((_, response) => response.end("ready"));
    foreign.listen(Number(new URL(first.endpoint).port), "127.0.0.1");
    await once(foreign, "listening");
    try {
      assert.throws(() => call(one, "query"), /process generation|listener/i);
      assert.throws(() => call(one, "start"), /process generation|listener/i);
    } finally { foreign.close(); }
    assert.equal(stopResource(one.resourceContext, false), false);
  }
  assert.ok(stopResource(one.resourceContext));
  assert.equal(call(one, "query").state, "stopped");
  const replacement = prepare("one", 2);
  assert.throws(() => stopResource(one.resourceContext));
  replacement.configuration.start += " --occupied";
  replacement.configuration.setup = "export PORT=" + new URL(second.endpoint).port;
  // The child must fail on the occupied port, leaving the peer alive.
  assert.throws(() => call(replacement, "start"), /exited during/);
  assert.equal(observeResource(replacement.resourceContext).phase, "stopped");
  assert.equal(await (await fetch(second.endpoint, { signal: AbortSignal.timeout(3000) })).text(), "ready");
  assert.ok(stopResource(two.resourceContext));
  assert.ok(stopResource(two.resourceContext));
  const pending = prepare("cancel");
  pending.configuration.start = quote(process.execPath.replaceAll("\\", "/")) + " waiting.cjs";
  writeFileSync(join(workspace, "waiting.cjs"), "setTimeout(() => {}, 45000);");
  const launch = spawn(resourceHostPath, ["--sdable-web-contract", process.execPath, join(service, "entry.mjs")], {
    env: { ...process.env, ZDOTDIR: workspace }, windowsHide: true, timeout: 40000,
  });
  const exited = once(launch, "close");
  let reply = "";
  launch.stdout.on("data", bytes => { reply += String(bytes); });
  launch.stderr.resume();
  launch.stdin.end(JSON.stringify({ ...pending, action: "start" }));
  const deadline = Date.now() + 12000;
  while (observeResource(pending.resourceContext).phase === "prepared" && Date.now() < deadline) await delay(100);
  assert.equal(observeResource(pending.resourceContext).phase, "spawned");
  assert.ok(stopResource(pending.resourceContext));
  const [status] = await exited;
  assert.equal(status, 1);
  assert.match(JSON.parse(reply).error, /exited during/);
  assert.equal(observeResource(pending.resourceContext).phase, "stopped");
  console.log("Verified Web Bundle lifecycle, cancellation, restart, concurrent servers, port conflict, version and ownership rejection");
} finally {
  const errors = [];
  for (const context of active.values()) {
    try { assert.ok(stopResource(context)); } catch (error) { errors.push(error); }
  }
  if (errors.length) throw new AggregateError(errors, "Preview cleanup failed");
  rmSync(runtimeRoot, { recursive: true, force: true, maxRetries: 8 });
}
