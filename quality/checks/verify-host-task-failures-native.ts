#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, statfsSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { prepareNativePackagedApp } from "./native-packaged-app.ts";
import { evaluate, invoke, safeText, session, waitPreparation } from "./native-webdriver.ts";
import { diagnosticFidelityAgentLive, diagnosticIoFaultRef } from "./diagnostic-fidelity-agent-live.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";

if (process.env.SDABLE_HOST_TASK_FAILURES_NATIVE !== "1") {
  throw new Error("Set SDABLE_HOST_TASK_FAILURES_NATIVE=1 for this isolated packaged App acceptance");
}
const root = resolve(import.meta.dirname, "../..");
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-host-tasks-native-")));
const suffix = randomUUID().replaceAll("-", "");
const identifier = `com.sdable.desktop.hosttaskstest.${suffix}`;
const resources = join(temporary, `host-task-failures-${suffix}`);
mkdirSync(resources);
const source = join(temporary, "source");
const cargoTarget = join(temporary, "cargo-target");
const productName = `Sdable Host Tasks ${suffix.slice(0, 8)}`;
const evidence: Record<string, unknown> = {
  boundary: "isolated debug packaged App with real WebView IPC/App task receiver plus real Codex refusal and injected MCP IO-to-Human diagnostics; no real native Preview Provider",
  observedAt: new Date().toISOString(), identifier, temporary,
};
process.stdout.write(`SDABLE_NATIVE_TEMPORARY=${temporary}\n`);
let executable = "", phase = "prepare";
let running: NativeRun | undefined;
function save(name: string, value: unknown) {
  writeFileSync(join(resources, name), `${JSON.stringify(value, null, 2)}\n`);
}
function setPhase(value: string) {
  phase = value;
  writeFileSync(join(resources, "current-phase.txt"), `${value}\n`);
}
function diskBudget() {
  const disk = statfsSync(temporary);
  const available = disk.bavail * disk.bsize;
  assert.ok(available >= 10 * 1024 ** 3,
    `Only ${(available / 1024 ** 3).toFixed(1)} GiB free; this isolated build requires at least 10 GiB without cleanup`);
  evidence.diskBefore = { availableBytes: available, estimatedAdditionalBudgetBytes: 6 * 1024 ** 3 };
}
async function freePort() {
  const server = createServer();
  try {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    return (server.address() as AddressInfo).port;
  } finally {
    await server[Symbol.asyncDispose]();
  }
}
type Generation = "first" | "restart";
type Identity = { identifier: string; appData: string; executable: string; pid: number; startedAt: string; generation: Generation };
type ProcessResult = { pid: number; code: number | null; signal: NodeJS.Signals | null; launchError?: string };
type NativeRun = { child: ChildProcess; endpoint: string; id: string; identity: Identity; generation: Generation; result: Promise<ProcessResult> };
async function waitFor<T>(label: string, probe: () => Promise<T | undefined>, budget = 120_000): Promise<T> {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await probe();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: budget, intervals: [100], message: label }).toBe(true);
  return result;
}
function appEnvironment(generation: Generation, port: number): NodeJS.ProcessEnv {
  const environment: NodeJS.ProcessEnv = {};
  for (const key of ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL"]) {
    if (process.env[key] !== undefined) environment[key] = process.env[key];
  }
  return { ...environment, TAURI_WEBDRIVER_PORT: String(port), VITE_SDABLE_TEST_AUTOMATION: "1",
    SDABLE_HOST_TASK_FAILURES_NATIVE: "1", SDABLE_HOST_TASK_NATIVE_IDENTIFIER: identifier,
    SDABLE_HOST_TASK_NATIVE_RESOURCE_DIR: resources, SDABLE_HOST_TASK_NATIVE_EXECUTABLE: executable,
    SDABLE_HOST_TASK_NATIVE_GENERATION: generation,
  };
}
async function start(generation: Generation): Promise<NativeRun> {
  setPhase(`start-${generation}`);
  const port = await freePort(), endpoint = `http://127.0.0.1:${port}`;
  const child = spawn(executable, [], { cwd: source, env: appEnvironment(generation, port), stdio: ["ignore", "ignore", "ignore"] });
  const result = new Promise<ProcessResult>(resolveResult => {
    child.once("error", error => resolveResult({ pid: child.pid ?? 0, code: null, signal: null, launchError: safeText(error) }));
    child.once("close", (code, signal) => {
      writeFileSync(join(resources, `process-${generation}.log`), "stderr/stdout disconnected; evidence comes from IPC/local diagnostics/copy\n");
      resolveResult({ pid: child.pid ?? 0, code, signal });
    });
  });
  assert.ok(child.pid, "Isolated packaged App did not receive a main PID");
  running = { child, endpoint, id: "", generation, result, identity: { identifier, appData: "", executable, pid: child.pid, startedAt: "", generation } };
  const identity = await waitFor("actual Host identity", async () => {
    const path = join(resources, `identity-${generation}.json`);
    if (child.exitCode !== null || child.signalCode !== null) throw new Error("Isolated App exited before identity publication");
    return existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) as Identity : undefined;
  });
  assert.equal(identity.identifier, identifier);
  assert.equal(identity.pid, child.pid);
  assert.equal(realpathSync(identity.executable), realpathSync(executable));
  assert.ok(identity.appData.replace(/\/$/, "").endsWith(`/${identifier}`));
  assert.ok(identity.startedAt);
  const id = await waitFor("real native WebDriver", async () => {
    if (child.exitCode !== null || child.signalCode !== null) throw new Error("Isolated App exited before WebDriver readiness");
    try { return await session(endpoint); } catch { return undefined; }
  });
  running = { child, endpoint, id, identity, generation, result };
  type WebviewReadiness = { url: string; readyState: string; hasGlobal: boolean; hasInternals: boolean; identifierFunction: boolean; appDataFunction: boolean };
  const transitions: WebviewReadiness[] = [];
  let last: WebviewReadiness | undefined, omittedTransitions = 0;
  const observedAt = Date.now();
  try {
    await waitFor("actual native WebView API", async () => {
      if (child.exitCode !== null || child.signalCode !== null) throw new Error("Isolated App exited before WebView API readiness");
      const observation = await Promise.race([
        evaluate<WebviewReadiness>(endpoint, id,
          "return {url:location.href, readyState:document.readyState, hasGlobal:typeof window.__TAURI__ !== 'undefined', hasInternals:typeof window.__TAURI_INTERNALS__ !== 'undefined', identifierFunction:typeof window.__TAURI__?.app?.getIdentifier === 'function', appDataFunction:typeof window.__TAURI__?.path?.appDataDir === 'function'};", [], 5_000),
        result.then(() => { throw new Error("Isolated App exited during WebView API observation"); }),
      ]);
      if (JSON.stringify(last) !== JSON.stringify(observation)) {
        if (transitions.length < 64) transitions.push(observation); else omittedTransitions++;
      }
      last = observation;
      return observation.url === "tauri://localhost" && observation.readyState === "complete"
        && observation.identifierFunction && observation.appDataFunction ? observation : undefined;
    });
  } finally {
    save(`webview-readiness-${generation}.json`, { transitions, last, omittedTransitions,
      elapsedMs: Date.now() - observedAt,
      limit: "Earlier undefined failures did not record their URL; a blank page has not been reproduced" });
  }
  const webIdentity = await evaluate<{ identifier: string; appData: string }>(endpoint, id,
    "return {identifier: await window.__TAURI__.app.getIdentifier(), appData: await window.__TAURI__.path.appDataDir()};");
  assert.equal(webIdentity.identifier, identity.identifier);
  assert.equal(webIdentity.appData.replace(/\/$/, ""), identity.appData.replace(/\/$/, ""));
  save(`identity-observed-${generation}.json`, { host: identity, webView: webIdentity });
  await waitPreparation(endpoint, id);
  return running;
}
type Failure = { code: number; error?: string; message: string; data: { errorId: string; technicalDetail?: string; [key:string]:unknown } };
async function requestFailure(native: NativeRun) {
  const error = await evaluate<Failure>(native.endpoint, native.id, `
    try {
      const value = await window.__TAURI_INTERNALS__.invoke('get_change_projection',
        {projectId: 'native-acceptance-missing-project', changeId: 'native-acceptance-missing-change'});
      if (value?.code !== undefined && value.code !== 0) return value;
      return {unexpectedSuccess: true};
    } catch (error) {
      return {code:error.code,error:error.error,message:error.message,
        data:error.data};
    }`);
  assert.ok(typeof error.code === "number" && error.code !== 0);
  assert.ok(typeof error.data?.errorId === "string" && error.data.errorId.length > 0);
  save("request-failure.json", error);
  return error;
}
type LogBatch = { source: string; cursor: unknown; content: string; hasMore: boolean; error: string | null };
type LogRecord = { kind?: string; code?: number; processId?: number; data?: { errorId?: string; scenario?: string; context?: { operation?: string } } };
async function diagnosticLog(native: NativeRun): Promise<LogRecord[]> {
  let cursor: unknown = null;
  let content = "";
  for (let index = 0; index < 32; index++) {
    const batch = await invoke<LogBatch>(native.endpoint, native.id, "read_host_diagnostics", { cursor });
    assert.equal(batch.error, null, "Host diagnostic attachment must be readable");
    assert.equal(batch.source, "hostDiagnostics");
    content += batch.content;
    if (!batch.hasMore) return content.split("\n").filter(Boolean).map(line => JSON.parse(line) as LogRecord);
    cursor = batch.cursor;
  }
  throw new Error("Host diagnostic attachment exceeded its bounded read budget");
}
const backgroundOperation = "native_host_task_failure_acceptance";
async function backgroundFailure(native: NativeRun) {
  setPhase("background-failure");
  writeFileSync(join(resources, "inject-first"), "explicit first-run acceptance\n");
  const diagnostic = await waitFor("App-owned background diagnostic", async () => {
    const diagnostics = await invoke<StartupDiagnostic[]>(native.endpoint, native.id, "get_startup_diagnostics");
    return diagnostics.find(item => item.scenario === "hostTaskPanicked"
      && item.technicalDetail.includes("isolated Host background failure acceptance"));
  });
  assert.ok(diagnostic.id);
  const records = await diagnosticLog(native);
  const owned = records.filter(item => item.kind === "structuredFailure"
    && item.data?.context?.operation === backgroundOperation);
  assert.equal(owned.length, 1);
  assert.equal(owned[0]!.data?.errorId, diagnostic.id);
  assert.equal(owned[0]!.code, diagnostic.code);
  assert.equal(owned[0]!.processId, native.identity.pid);
  save("background-failure.json", { diagnostic, records: owned, rawPanicCount: records.filter(item => item.kind === "panicObservation").length });
  return diagnostic;
}
async function nativeIoCopy(native: NativeRun) {
  const diagnostic = await waitFor("actual native IO source diagnostic", async () => {
    const values = await invoke<StartupDiagnostic[]>(native.endpoint,native.id,"get_startup_diagnostics");
    return values.find(item => (item.data as {context?:{operation?:string}})?.context?.operation === "native_diagnostic_io_acceptance");
  });
  const data = diagnostic.data as {sources:Array<{rawOsError?:number}>;errorId:string;context:Record<string,unknown>};
  assert.ok(data.sources.some(source => typeof source.rawOsError === "number"));
  assert.equal(data.context.connection,"isolated-native-io");
  const records = await diagnosticLog(native);
  const record = records.find(record => record.data?.errorId === data.errorId);
  assert.ok(record);
  await waitFor("visible original error copy action", async () => evaluate(native.endpoint,native.id, `
    const section = Array.from(document.querySelectorAll('.error-projection')).find(node => node.textContent.includes(arguments[0]));
    const button = section?.querySelector('.error-copy button');
    if (!button) return undefined;
    button.click(); return true;`, [data.errorId]));
  await waitFor("native clipboard copy completion", async () => {
    const copied = spawnSync('/usr/bin/pbpaste',[],{encoding:'utf8'});
    if (copied.status !== 0 || !copied.stdout.includes(data.errorId)) return undefined;
    const value = JSON.parse(copied.stdout) as {code:number;errorId:string;diagnosticData:string};
    const original = JSON.parse(value.diagnosticData);
    assert.equal(value.errorId,data.errorId);
    assert.equal(value.code,diagnostic.code);
    assert.deepEqual(original.sources,data.sources);
    assert.deepEqual(original.context,data.context);
    save('native-original-copy.json',value);
    return true;
  });
  save('native-io-source-log-copy.json',{diagnostic,record});
  return {errorId:data.errorId,code:diagnostic.code,sources:data.sources,stderr:'not connected'};
}
async function businessState(native: NativeRun) {
  const projects = await invoke<unknown[]>(native.endpoint, native.id, "list_projects");
  const exit = await invoke<unknown>(native.endpoint, native.id, "get_app_exit_request");
  assert.deepEqual(projects, [], "Diagnostic fixture must not create business Projects");
  assert.equal(exit, null, "A diagnostic attachment must not invent an exit request");
  return { projects, exit };
}
async function normalExit(native: NativeRun) {
  setPhase(`normal-exit-${native.generation}`);
  writeFileSync(join(resources, `exit-${native.generation}`), "request ordinary App ExitRequested\n");
  let result!: Awaited<typeof native.result>;
  await playwrightExpect.poll(async () => {
    result = await native.result;
    return true;
  }, { timeout: 90_000, message: "Normal isolated App exit did not finish within 90 s" }).toBe(true);
  save(`exit-${native.generation}.json`, result);
  assert.equal(result.pid, native.identity.pid);
  assert.equal(result.launchError, undefined);
  assert.equal(result.signal, null, "Normal exit must not be inferred from a termination signal");
  assert.equal(result.code, 0, "The actual isolated App must exit normally");
  if (running === native) running = undefined;
  return result;
}
try {
  diskBudget();
  setPhase("isolated-build");
  process.env.CARGO_PROFILE_DEV_DEBUG = "0";
  process.env.CARGO_PROFILE_TEST_DEBUG = "0";
  process.env.CARGO_INCREMENTAL = "0";
  executable = await prepareNativePackagedApp({ root, temporary, source, cargoTarget,
    configPath: join(temporary, "tauri.conf.json"), identifier, productName, phase: setPhase,
    features: ["native-acceptance-test-support"],
    sourceSetup: copiedSource => {
      const relativePath = 'apps/desktop/host/src/commands/session/agent_context/mod.rs';
      const file = join(copiedSource,relativePath);
      const original = readFileSync(file,'utf8');
      const anchor = '            read(\n                &arguments.reference,';
      assert.equal(original.split(anchor).length,2,'Fault injection must match exactly one current read_context handler');
      const missing = join(temporary,'deliberately-missing-mcp-original');
      assert.equal(existsSync(missing),false);
      const addition = `            if arguments.reference == ${JSON.stringify(diagnosticIoFaultRef)} {\n                return Err(sdable_core::error::ErrorScope::named("agentToolFailed").source(std::fs::File::open(${JSON.stringify(missing)}).expect_err("isolated missing file must stay absent")).into());\n            }\n`;
      const injected = original.replace(anchor,addition+anchor);
      writeFileSync(file,injected);
      const digest = (text:string)=>createHash('sha256').update(text).digest('hex');
      evidence.mcpFaultInjection = {relativePath,ref:diagnosticIoFaultRef,beforeSha256:digest(original),afterSha256:digest(injected),addedSource:addition,
        boundary:'Test-only copied handler injects a real missing-file IO error. Proves actual bridge/Provider/Host notification propagation, not an unchanged read_context business producer fault.'};
      save('mcp-fault-injection.json',evidence.mcpFaultInjection);
    } });
  const first = await start("first");
  const baseline = await businessState(first);
  evidence.firstIdentity = first.identity;
  evidence.requestFailure = await requestFailure(first);
  evidence.backgroundFailure = await backgroundFailure(first);
  evidence.nativeIoCopy = await nativeIoCopy(first);
  const diagnostic = evidence.backgroundFailure as StartupDiagnostic;
  const responsive = await businessState(first);
  assert.deepEqual(responsive, baseline);
  save("independent-request-after-failure.json", responsive);
  evidence.firstExit = await normalExit(first);
  const restarted = await start("restart");
  assert.equal(restarted.identity.appData, first.identity.appData);
  assert.notEqual(restarted.identity.pid, first.identity.pid);
  evidence.restartIdentity = restarted.identity;
  const restored = await invoke<StartupDiagnostic[]>(restarted.endpoint, restarted.id, "get_startup_diagnostics");
  const occurrence = restored.find(item => item.id === diagnostic.id);
  assert.equal(occurrence, undefined, "Prior-run history must not become a current diagnostic or notification");
  const records = await diagnosticLog(restarted);
  const background = records.filter(item => item.kind === "structuredFailure" && item.data?.context?.operation === backgroundOperation);
  assert.equal(background.length, 1, "Restart must not replay the prior background work");
  assert.equal(background[0]!.data?.errorId, diagnostic.id);
  assert.equal(background[0]!.processId, first.identity.pid);
  const restartedState = await businessState(restarted);
  assert.deepEqual(restartedState, baseline);
  save("restart-no-replay.json", { occurrence, background, business: restartedState,
    limit: "Empty isolated business inventory; this does not prove real Agent, failed Turn saving or native Provider cleanup" });
  evidence.nativeStatus = "passed";
  setPhase("real-codex-tool");
  try {
    const proof = await diagnosticFidelityAgentLive(restarted,identifier,temporary);
    evidence.realAgent = proof;
    const faultRecords = (await diagnosticLog(restarted)).filter(record=>record.data?.errorId===proof.exception.errorId);
    assert.ok(faultRecords.length>0,'Pure MCP exception reaches the existing bounded diagnostic log');
    save('mcp-exception-source-log.json',{errorId:proof.exception.errorId,records:faultRecords});
  }
  catch (error) { evidence.realAgent = {status:"failed",provider:"codex",message:safeText(error)}; }
  evidence.restartExit = await normalExit(restarted);
  assert.equal((evidence.realAgent as {status:string}).status,"passed","Real Agent proof did not complete; see retained Provider evidence");
  evidence.status = "passed";
  setPhase("passed");
} catch (error) {
  evidence.status = "failed";
  evidence.failure = { phase, message: safeText(error) };
  if (running) {
    const owned = running;
    evidence.ownedProcessAtFailure = { pid: owned.child.pid, generation: owned.generation };
    try {
      if (owned.child.exitCode === null && owned.child.signalCode === null) {
        writeFileSync(join(resources, `exit-${owned.generation}`), "failure cleanup: normal isolated exit only\n");
      }
      let actual!: Awaited<typeof owned.result>;
      await playwrightExpect.poll(async () => {
        actual = await owned.result;
        return true;
      }, { timeout: 60_000, message: "Failure cleanup did not finish normal isolated exit within 60 s" }).toBe(true);
      evidence.failureCleanupExit = actual;
      save(`failure-cleanup-exit-${owned.generation}.json`, actual);
      if (running === owned) running = undefined;
    } catch (cleanupError) {
      evidence.failureCleanupError = safeText(cleanupError);
    }
  }
  throw error;
} finally {
  save("host-task-failures-native.json", evidence);
  process.stdout.write(`SDABLE_HOST_TASK_NATIVE_EVIDENCE=${join(resources, "host-task-failures-native.json")}\n`);
}
