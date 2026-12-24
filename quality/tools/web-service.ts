import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { runComponent } from "@sdable/service-runtime/run-path";
import { quote } from "@sdable/service-runtime/shell";
import { template } from "@sdable/service-runtime/configuration";
import { observeResource, stopResource } from "@sdable/service-runtime/process-group";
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
  if (reply.error) throw reply.error;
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
    "require('node:http').createServer((_, res) => res.end('ready')).listen(+process.env.PORT, '127.0.0.1');");
  const one = prepare("one");
  const two = prepare("two");
  const first = call(one, "start");
  assert.equal(first.state, "ready");
  assert.equal(call(one, "query").endpoint, first.endpoint);
  assert.equal(call(one, "start").endpoint, first.endpoint);
  const second = call(two, "start");
  assert.equal(second.state, "ready");
  assert.notEqual(first.endpoint, second.endpoint);
  assert.ok(observeResource(one.resourceContext).members.length > 0);
  if (windows) assert.equal(stopResource(one.resourceContext, false), false);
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
  console.log("Verified staged Web Bundle start, restart query, concurrent servers, conflict and stale ticket rejection");
} finally {
  const errors = [];
  for (const context of active.values()) {
    try { assert.ok(stopResource(context)); } catch (error) { errors.push(error); }
  }
  if (errors.length) throw new AggregateError(errors, "Preview cleanup failed");
  rmSync(runtimeRoot, { recursive: true, force: true, maxRetries: 8 });
}
