#!/usr/bin/env node
import { previewInstanceDirectory as instanceDirectory, previewObservationSource, previewObservationSources } from "./observation-source.ts";
import { nativeComputer, NATIVE_DRIVER } from "./cua-computer.ts";
import type { NativeComputerRequest, NativeComputerState } from "./cua-computer.ts";
import { nativeTool, sameNativeScope, validateNativeTarget } from "./cua-native.ts";
import type { NativeScope } from "./cua-native.ts";
import type { CuaCall } from "./cua-sdk.ts";
import { logTail } from "@sdable/service-runtime/runtime-log";
import { openObservation, knownTauriObservation, upsertObservation, replaceObservation, TAURI_OBSERVATION } from "@sdable/service-runtime/observation";
import type { TauriObservation } from "@sdable/service-runtime/observation";
import { withRunOperation } from "@sdable/service-runtime/operation";
import { isolatedTauriStart } from "./startup.ts";

import { realpathSync, existsSync, lstatSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { userShell, loggedServiceCommand, executionScript } from "@sdable/service-runtime/shell";
import { spawnSync } from "node:child_process";

import { spawnRegistered, stopResource, observeResource, groupMembers, processIdentity } from "@sdable/service-runtime/process-group";
import type { ProcessGroupRecord } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";

import { readWindowsStatus } from './windows-status.ts';
import { discoverApplication, executablePath, localWebDriverPort } from "./application-identity.ts";
import { rejectRetiredApplicationPath } from "@sdable/service-runtime/configuration";
import { appendHandlingError, errorMessage, hasErrorCode, isCommitUncertain } from "@sdable/node-operations/error-diagnostics";

const PROTOCOL_VERSION = 1;
const providerDirectory = dirname(fileURLToPath(import.meta.url));

export type PreviewProviderAction =
  | 'probe' | 'start' | 'refresh' | 'present' | 'shutdown' | 'stop'
  | 'capture' | 'releaseComputer' | 'nativeScope' | 'nativeTool' | 'computer';

export interface PreviewProviderRequest {
  runtimeRoot: string;
  instanceKey: string;
  progressPath?: string | undefined;
  worktreePath?: string;
  workingDirectory?: string;
  setupCommand?: string | null | undefined;
  startCommand?: string;
  environment?: Record<string, string>;
  timeoutSeconds?: number;
  windowTitle?: string;
  webdriverPort?: number;
  frontendPort?: number;
  action?: string;
  outputPath?: string;
  inputMode?: string;
  nativeScope?: unknown;
  controlLease?: string;
  arguments?: Record<string, unknown>;
  name?: string;
  mainWindowOnly?: boolean;
  includeWindowState?: boolean;
  nativeDriverSocket?: string;
  beginControl?: boolean;
  resourceContext: ResourceContext;
}

export interface PreviewProviderObservation {
  service: string;
  state: string;
  health: string | null;
}

export interface PreviewProviderResult {
  endpoint?: string | null | undefined;
  nativeSurfaceRef?: string | null;
  observations?: PreviewProviderObservation[];
  [key: string]: unknown;
}

interface ManagedTauriState {
  instanceKey: string;
  path: string;
  owner: ReturnType<typeof openObservation<TauriObservation>>;
  state: TauriObservation & NativeComputerState;
}

type PreviewComputerRequest = PreviewProviderRequest & NativeComputerRequest;

interface NativeRuntimeScope extends NativeScope {
  startedAt: string;
  supervisorPid: number;
  supervisorStartedAt: string;
  executablePath: string;
}

interface WindowStateResult {
  label?: unknown;
  isFullscreen?: unknown;
  applicationIdentifier?: unknown;
  appDataDirectory?: unknown;
  error?: { message?: unknown };
}

function tauriState(value: unknown): TauriObservation & NativeComputerState {
  return value as TauriObservation & NativeComputerState;
}

async function readRequest(): Promise<PreviewProviderRequest> {
  const chunks: Buffer[] = [];
  for await (const chunk of process.stdin) chunks.push(chunk);
  return (chunks.length ? JSON.parse(Buffer.concat(chunks).toString("utf8")) : {}) as PreviewProviderRequest;
}

function reply(result: unknown): void {
  process.stdout.write(`${JSON.stringify({ protocolVersion: PROTOCOL_VERSION, result })}\n`);
}

function retiredForegroundPresent(runtimeRoot: string): boolean {
  try { lstatSync(join(runtimeRoot, "native-foreground.lock")); return true; }
  catch (error) { if (hasErrorCode(error, 'ENOENT')) return false; throw error; }
}

function validateOwner(state:TauriObservation, request:PreviewProviderRequest) {
  if (process.platform !== 'win32') return;
  const expected = request.resourceContext;
  const actual = state.resourceContext;
  if (!expected?.resourceTicket || expected.resourceHostPath !== actual.resourceHostPath ||
      expected.resourceTicket.recordPath !== actual.resourceTicket.recordPath ||
      expected.resourceTicket.generation !== actual.resourceTicket.generation) {
    throw new Error('Tauri Preview resource generation changed');
  }
}

function readState(request: PreviewProviderRequest): TauriObservation {
  const state = tauriState(openObservation<TauriObservation>(previewObservationSource(request).path, TAURI_OBSERVATION, request.instanceKey).snapshot().data);
  validateOwner(state,request);
  if (state.nativeDriver !== NATIVE_DRIVER) throw new Error("Native runtime uses a retired driver; stop and restart Preview");
  return state;
}

function alive(pid: number): boolean {
  try { process.kill(pid, 0); return true; } catch { return false; }
}

function writeState(request: PreviewProviderRequest, state: TauriObservation): ReturnType<typeof openObservation<TauriObservation>> {
  return upsertObservation(previewObservationSource(request).path, TAURI_OBSERVATION, request.instanceKey, state);
}

function managedStates(request: PreviewProviderRequest): ManagedTauriState[] {
  if (process.platform === 'win32') {
    const {path,instanceKey}=previewObservationSource(request);
    const owner=openObservation<TauriObservation>(path,TAURI_OBSERVATION,instanceKey);
    const state=tauriState(owner.snapshot().data);
    validateOwner(state,request);
    return [{path,instanceKey,owner,state}];
  }
  return previewObservationSources(request.runtimeRoot)
    .flatMap(({ path, instanceKey }) => {
      let opened;
      try { opened = knownTauriObservation(path, instanceKey); }
      catch (error) { if (hasErrorCode(error, 'ENOENT')) return []; throw error; }
      return opened ? [{ instanceKey, path, owner: opened, state: tauriState(opened.snapshot().data) }] : [];
    })
    .filter(({ state }) => Number.isInteger(state.pid) && alive(state.pid as number) && state.nativeDriver === NATIVE_DRIVER);
}

function updateManagedState(entry: ManagedTauriState, patch: Partial<TauriObservation>): void {
  entry.state = tauriState(replaceObservation(entry.owner, { ...entry.state, ...patch }));
}

async function ensureComputerSession(entry: ManagedTauriState): Promise<string> {
  if (!entry.state.computerSessionId) {
    const session = await webdriverRequest(entry.state.endpoint as string, "/session", { capabilities: { alwaysMatch: {} } }) as { sessionId: string };
    updateManagedState(entry, { computerSessionId: session.sessionId, computerRevision: entry.state.computerRevision ?? 0 });
  }
  return entry.state.computerSessionId as string;
}

async function controlWindow(entry: ManagedTauriState, action: 'hide' | 'reveal' | 'show'): Promise<void> {
  const sessionId = await ensureComputerSession(entry);
  const operation = action === "hide"
    ? "await target.hide();"
    : action === "reveal" ? "await target.show(); await target.unminimize();"
    : "await target.show(); await target.unminimize(); await target.setFocus();";
  const result = await webdriverRequest(entry.state.endpoint as string, `/session/${sessionId}/execute/async`, {
    script: `const done = arguments[arguments.length - 1]; (async () => { const target = window.__TAURI__.window.getCurrentWindow(); ${operation} done(true); })().catch((error) => done({ error: { name: error?.name ?? 'Error', message: error?.message ?? String(error), stack: error?.stack ?? null } }));`,
    args: [],
  });
  const failure = result as { error?: { message?: string } } | undefined;
  if (result !== true) throw new Error(failure?.error?.message ?? `Could not ${action} Tauri Preview window`, { cause: failure?.error });
}

async function captureWindowState(entry: ManagedTauriState, identity: { pid: number; started: string } | null) {
  if (!identity || !groupMembers(entry.state).some((member) => member.pid === identity.pid) || !entry.state.executablePath) {
    throw new Error("Capture runtime identity is unavailable");
  }
  const sessionId = await ensureComputerSession(entry);
  const result = await webdriverRequest(entry.state.endpoint as string, `/session/${sessionId}/execute/async`, {
    script: "const done = arguments[arguments.length - 1]; (async () => { const target = window.__TAURI__.window.getCurrentWindow(); done({label: target.label, isFullscreen: await target.isFullscreen(), applicationIdentifier: await window.__TAURI__.app.getIdentifier(), appDataDirectory: await window.__TAURI__.path.appDataDir()}); })().catch((error) => done({error: {name: error?.name ?? 'Error', message: error?.message ?? String(error), stack: error?.stack ?? null}}));",
    args: [],
  }) as WindowStateResult;
  if (typeof result?.label !== "string" || !result.label || typeof result.isFullscreen !== "boolean") throw new Error(typeof result?.error?.message === 'string' ? result.error.message : "Tauri window state observation is invalid", { cause: result?.error });
  if (typeof result.applicationIdentifier !== "string" || !result.applicationIdentifier.trim() ||
      typeof result.appDataDirectory !== "string" || !result.appDataDirectory.trim()) {
    throw new Error(typeof result?.error?.message === 'string' ? result.error.message : "Tauri application identity observation is invalid", { cause: result?.error });
  }
  const after = processIdentity(identity.pid, entry.state);
  const supervisor = processIdentity(entry.state.supervisorPid, entry.state);
  if (!after || after.started !== identity.started || supervisor?.started !== entry.state.supervisorStartedAt ||
      !groupMembers(entry.state).some((member) => member.pid === identity.pid)) {
    throw new Error("Preview process generation changed during Capture");
  }
  return {label: result.label, isFullscreen: result.isFullscreen, observedAtMs: Date.now(), runtimeIdentity: {
    instanceKey: entry.instanceKey, pid: identity.pid, startedAt: identity.started,
    supervisorPid: entry.state.supervisorPid, supervisorStartedAt: entry.state.supervisorStartedAt,
    executablePath: entry.state.executablePath,
    applicationIdentifier: result.applicationIdentifier, appDataDirectory: result.appDataDirectory,
  }};
}

async function withNativeForeground<T>(_request: PreviewProviderRequest, operation: () => T | Promise<T>): Promise<T> {
  return operation();
}



async function webdriverReady(endpoint: string): Promise<boolean> {
  if (process.platform === 'win32') {
    return readWindowsStatus(localWebDriverPort(endpoint));
  }
  try {
    const response = await fetch(`${endpoint}/status`, { redirect:'error', signal: AbortSignal.timeout(750) });
    return response.ok;
  } catch {
    return false;
  }
}

async function applicationReady(endpoint: string): Promise<boolean> {
  let sessionId: string | undefined;
  try {
    const session = await webdriverRequest(endpoint, "/session", { capabilities: { alwaysMatch: {} } }) as { sessionId: string };
    sessionId = session.sessionId;
    return await webdriverRequest(endpoint, `/session/${sessionId}/execute/sync`, {
      script: "return document.readyState === 'complete' && document.body && document.body.innerText.trim().length > 0",
      args: [],
    }) === true;
  } catch {
    return false;
  } finally {
    if (sessionId) await fetch(`${endpoint}/session/${sessionId}`, { method: "DELETE" }).catch(() => {});
  }
}

async function waitForWebdriver(endpoint: string, timeoutSeconds: number, registration: ProcessGroupRecord, helperPath: string): Promise<void> {
  const deadline = Date.now() + timeoutSeconds * 1000;
  while (Date.now() < deadline) {
    if (process.platform === 'win32') {
      const before=discoverApplication(registration,endpoint,{required:false});
      if (before && await webdriverReady(endpoint)) {
        const after=discoverApplication(registration,endpoint);
        if (before.pid===after?.pid && before.started===after.started && before.executablePath===after.executablePath) return;
        throw new Error('Tauri Preview listener changed during startup');
      }
    } else if (await webdriverReady(endpoint)) {
      const application = discoverApplication(registration, endpoint, { required: false, helperPath });
      if (application && await applicationReady(endpoint)) return;
    }
    if (!groupMembers(registration).length) throw new Error("Tauri Preview process exited before WebDriver became ready");
    await new Promise((resolve) => setTimeout(resolve, 350));
  }
  throw new Error(`Tauri WebDriver did not become ready at ${endpoint}`);
}

async function start(request: PreviewProviderRequest): Promise<PreviewProviderResult> {
  const deadline = Date.now() + (request.timeoutSeconds as number) * 1000;
  const remaining = () => {
    const value = deadline - Date.now();
    if (value <= 0) throw new Error("Tauri startup budget exhausted");
    return Math.max(1, Math.ceil(value));
  };
  const directory = instanceDirectory(request);
  mkdirSync(directory, { recursive: true });
  const resource = observeResource(request.resourceContext);
  if (resource.phase === 'spawned') {
    const previous = readState(request);
    if (groupMembers(previous).length) { if(previous.endpoint)return refresh(request); throw new Error("Tauri Preview start is unresolved; query or stop before retrying"); }
    throw new Error("Tauri Preview resource has exited; stop the prior generation before retrying");
  }
  if (resource.phase !== 'prepared') throw new Error("Tauri Preview resource generation is not prepared");
  const logPath = join(directory, "runtime.log");
  const endpoint = `http://127.0.0.1:${request.webdriverPort}`;
  const isolated = await isolatedTauriStart({
    workspace: request.worktreePath as string, workingDirectory: request.workingDirectory as string,
    environment: request.environment, startCommand: request.startCommand as string,
    instanceKey: request.instanceKey, frontendPort: request.frontendPort as number, timeoutMs: remaining(),
  }, directory);
  const packagedIdentityPath = join(providerDirectory, "process-path");
  const processIdentityPath = existsSync(packagedIdentityPath) ? packagedIdentityPath : join(directory, "process-path");
  if (process.platform !== "win32" && !existsSync(processIdentityPath)) {
    const compile = spawnSync("/usr/bin/swiftc", [join(providerDirectory, "process-path.swift"), "-o", processIdentityPath], { encoding: "utf8", timeout: remaining() });
    if (compile.error || compile.status !== 0) throw new Error(`Could not compile Tauri process identity adapter: ${compile.error?.message ?? compile.stderr}`, { cause: compile.error });
  }
  const shell = userShell();
  const phaseFile = request.progressPath ?? join(directory, "phase");
  writeFileSync(phaseFile, "prepare");
  const serviceEnvironment = { ...isolated.environment, ...(process.platform==='win32' ? {SDABLE_PREVIEW_READY_PORT:String(request.webdriverPort)} : {TAURI_WEBDRIVER_PORT: String(request.webdriverPort)}), TAURI_CLI_PORT: String(request.frontendPort), SDABLE_PREVIEW_WINDOW_TITLE: request.windowTitle };
  const script = executionScript({ setup: request.setupCommand, start: isolated.command, directory: join(request.worktreePath as string, request.workingDirectory as string), environment: serviceEnvironment as Record<string, string>, phaseFile });
  const runtimeLog = fileURLToPath(new URL('../../../packages/service-runtime/src/runtime-log.ts', import.meta.url));
  const loggedCommand = loggedServiceCommand(runtimeLog, logPath, shell, script);
  let registration: ProcessGroupRecord | undefined;
  let owner: ReturnType<typeof openObservation<TauriObservation>> | undefined;
  try {
    const launched = await spawnRegistered(loggedCommand, {
      cwd: join(request.worktreePath as string, request.workingDirectory as string),
      logPath,
      env: { ...process.env, SHELL: shell },
      resourceContext: request.resourceContext,
    }, (record) => { registration = record; owner = writeState(request, { supervisorPid: record.supervisorPid,
      supervisorStartedAt: record.supervisorStartedAt as string, nativeDriver: NATIVE_DRIVER,
      pid: record.supervisorPid, endpoint: null, humanVisible: false, resourceContext: request.resourceContext }); });
    registration = launched.record;
    await waitForWebdriver(endpoint, remaining() / 1000, registration, processIdentityPath);
    writeFileSync(phaseFile,"readiness");
    const application = discoverApplication(registration, endpoint, { helperPath: processIdentityPath }) as { pid: number; executablePath: string };
    const { pid, executablePath } = application;
    replaceObservation(owner as ReturnType<typeof openObservation<TauriObservation>>, { supervisorPid: registration.supervisorPid,
      supervisorStartedAt: registration.supervisorStartedAt as string, pid, endpoint, executablePath,
      timeoutSeconds: request.timeoutSeconds as number, nativeDriver: NATIVE_DRIVER, ...(process.platform === "win32" ? {} : { processIdentityPath }),
      humanVisible: process.platform === 'win32', windowTitle: request.windowTitle as string, resourceContext: request.resourceContext });
    if (process.platform !== 'win32') await withNativeForeground(request, async () => {
      const target = managedStates(request).find((entry) => entry.instanceKey === request.instanceKey);
      if (!target) throw new Error("Tauri Preview window is unavailable after startup");
      await controlWindow(target, "hide");
    });
    remaining();
  } catch (error) {
    let cleanupError: unknown;
    try {
      stopResource(request.resourceContext);
    } catch (failure) { cleanupError = failure; }
    const output = logTail(logPath);
    const reported = new Error(`SDABLE_SERVICE_PHASE:${readFileSync(phaseFile, "utf8")}\n${errorMessage(error)}${cleanupError ? `\nPreview cleanup failed: ${errorMessage(cleanupError)}` : ""}${output ? `\n\nTauri Preview process output:\n${output}` : ""}`, { cause: error });
    if (cleanupError) appendHandlingError(reported, cleanupError);
    if (isCommitUncertain(error)) Object.assign(reported, { commitUncertain: true });
    throw reported;
  }
  const state = readState(request);
  return { endpoint, nativeSurfaceRef: `pid:${state.pid}`, observations: [{ service: "preview", state: "running", health: "webdriver-ready" }] };
}

async function refresh(request: PreviewProviderRequest): Promise<PreviewProviderResult> {
  const owner = openObservation<TauriObservation>(previewObservationSource(request).path, TAURI_OBSERVATION, request.instanceKey);
  const state = tauriState(owner.snapshot().data);
  validateOwner(state,request);
  const observed = (phase: 'running' | 'starting' | 'exited', pid: number | null = null): PreviewProviderResult => ({ endpoint: phase === "running" ? state.endpoint : null, nativeSurfaceRef: pid ? `pid:${pid}` : null, observations: [{ service: "preview", state: phase === "starting" ? "running" : phase, health: phase === "running" ? "webdriver-ready" : phase === "starting" ? "webdriver-preparing" : null }] });
  const members = groupMembers(state);
  if (!state.endpoint) return observed(members.length ? "starting" : "exited");
  if (!members.length) return observed("exited");
  const application = discoverApplication(state, state.endpoint, { required: false, ...(state.processIdentityPath ? { helperPath: state.processIdentityPath } : {}) });
  const pid = application?.pid;
  const replaced = pid !== state.pid || application?.executablePath !== state.executablePath || !!state.restartingAtMs;
  if (pid && await webdriverReady(state.endpoint) && (!replaced || process.platform==='win32' || await applicationReady(state.endpoint))) {
    if (process.platform==='win32') {
      const fresh=discoverApplication(state,state.endpoint);
      if (fresh?.pid!==pid || fresh.started!==application.started || fresh.executablePath!==application.executablePath)
        throw new Error('Tauri listener changed during refresh');
    }
    if (replaced) {
      const { computerSessionId, computerSurface, foregroundLease, foregroundOwner, restartingAtMs, ...retained } = state;
      replaceObservation(owner, { ...retained, pid, executablePath: application.executablePath, computerRevision: (state.computerRevision ?? 0) + 1 });
      if (process.platform!=='win32' && !state.humanVisible) await withNativeForeground(request, async () => {
        const target = managedStates(request).find((entry) => entry.instanceKey === request.instanceKey);
        if (!target) throw new Error("Tauri Preview window is unavailable after restart");
        await controlWindow(target, "hide");
      });
    }
    return observed("running", pid);
  }
  const restartingAtMs = state.restartingAtMs ?? Date.now();
  if (!state.restartingAtMs) {
    const { computerSessionId, computerSurface, foregroundLease, foregroundOwner, ...retained } = state;
    replaceObservation(owner, { ...retained, pid: null, restartingAtMs });
  }
  if (Date.now() - restartingAtMs >= (state.timeoutSeconds as number) * 1000) {
    throw new Error(`Tauri Preview did not recover within ${state.timeoutSeconds}s after application restart\n${logTail(join(instanceDirectory(request), "runtime.log"))}`);
  }
  return observed("starting");
}

async function present(request: PreviewProviderRequest): Promise<PreviewProviderResult> {
  if(process.platform==='win32') {
    const {pid}=nativeScope(request);
    return {nativeSurfaceRef:'pid:'+pid};
  }
  return withNativeForeground(request, async () => {
    const entries = managedStates(request);
    const target = entries.find((entry) => entry.instanceKey === request.instanceKey);
    if (!target) throw new Error("Tauri Preview window is unavailable for presentation");
    const previous = entries.filter((entry) => entry.instanceKey !== request.instanceKey && entry.state.humanVisible);
    const hidden: ManagedTauriState[] = [];
    try {
      for (const entry of previous) {
        await controlWindow(entry, "hide");
        hidden.push(entry);
      }
      await controlWindow(target, "show");
    } catch (operationError) {
      let recoveryError;
      for (const entry of hidden) {
        try { await controlWindow(entry, "show"); }
        catch (error) { recoveryError ??= error; }
      }
      if (recoveryError) throw Object.assign(new Error(`${errorMessage(operationError)}; Human presentation recovery failed: ${errorMessage(recoveryError)}`, { cause: operationError }), { handlingErrors: [recoveryError] });
      throw operationError;
    }
    for (const entry of previous) updateManagedState(entry, { humanVisible: false });
    updateManagedState(target, { humanVisible: true });
    return { nativeSurfaceRef: `pid:${target.state.pid}`, windowTitle: target.state.windowTitle };
  });
}



async function webdriverRequest(endpoint: string, path: string, body?: unknown): Promise<unknown> {
  const init: RequestInit = {
    method: body === undefined ? "GET" : "POST",
    signal: AbortSignal.timeout(15000),
    ...(body === undefined ? {} : { headers: { "content-type": "application/json" }, body: JSON.stringify(body) }),
  };
  const response = await fetch(`${endpoint}${path}`, init);
  const value = await response.json() as { value?: unknown };
  const failure = value.value as { error?: unknown; message?: unknown } | undefined;
  if (!response.ok || failure?.error) throw new Error(String(failure?.message ?? failure?.error ?? `WebDriver request failed with HTTP ${response.status}`), { cause: value.value ?? value });
  return value.value;
}

async function capture(request: PreviewProviderRequest, driverCall?: CuaCall): Promise<PreviewProviderResult> {
  return computer({ ...request, action: "screenshot", mainWindowOnly: true } as PreviewComputerRequest, driverCall);
}

function nativeScope(request: PreviewProviderRequest): NativeRuntimeScope {
  const target = managedStates(request).find(entry => entry.instanceKey === request.instanceKey);
  if (!target || target.state.nativeDriver !== NATIVE_DRIVER) throw new Error("Native Preview is unavailable; restart Preview");
  const identity = processIdentity(target.state.pid as number, target.state);
  const supervisor = processIdentity(target.state.supervisorPid, target.state);
  if (!identity || !supervisor || (process.platform!=='win32' && supervisor.started !== target.state.supervisorStartedAt) ||
      !groupMembers(target.state).some(member => member.pid === identity.pid && member.started === identity.started)) {
    throw new Error("Native Preview process generation changed; reconnect");
  }
  const current = process.platform === "win32" ? discoverApplication(target.state, target.state.endpoint as string)
    : { pid: identity.pid, started:identity.started, executablePath: executablePath(identity.pid) };
  if (current?.pid !== identity.pid || current.started!==identity.started || current.executablePath !== target.state.executablePath) throw new Error("Native executable changed; reconnect");
  return {pid:identity.pid, startedAt:identity.started, supervisorPid:supervisor.pid,
    supervisorStartedAt:target.state.supervisorStartedAt, executablePath:target.state.executablePath as string};
}

async function callNativeTool(request: PreviewProviderRequest, call?: CuaCall): Promise<unknown> {
  if (!request.controlLease) throw new Error("Native tool requires a control lease");
  const foreground = request.arguments?.delivery_mode === 'foreground' || request.name === 'invoke_menu';
  if (foreground && process.platform === 'win32') throw new Error('Windows foreground control is unavailable');
  const run = async () => {
    const scope = nativeScope(request);
    if (!sameNativeScope(scope, request.nativeScope)) throw new Error("Native Preview generation changed; reconnect");
    const names = (JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'native-tools.json'),'utf8')) as Array<{ name: string }>).map(tool => tool.name);
    validateNativeTarget(request.name as string, request.arguments, scope, names);
    if (foreground) {
      const target = managedStates(request).find(entry => entry.instanceKey === request.instanceKey) as ManagedTauriState;
      if (target.state.foregroundLease && target.state.foregroundLease !== request.controlLease) throw new Error('Native presentation belongs to another control lease');
      updateManagedState(target, {foregroundLease:request.controlLease as string,foregroundOwner:processIdentity(process.ppid)});
    }
    const result = await nativeTool({ name: request.name as string, arguments: request.arguments }, scope, call, names);
    if (!sameNativeScope(nativeScope(request), scope)) throw new Error("Native Preview generation changed during action; do not replay");
    return result;
  };
  return foreground ? withNativeForeground(request, run) : run();
}

async function computer(request: PreviewComputerRequest, driverCall?: CuaCall): Promise<PreviewProviderResult> {
  if (existsSync(previewObservationSource(request).path)) readState(request);
  if (request.action !== "screenshot") throw new Error("Retired native action; use original Cua tools");
  {
    if (request.inputMode && !["background", "foreground"].includes(request.inputMode)) throw new Error("Unknown Preview input mode");
    const foreground = request.inputMode === "foreground";
    const operate = async () => {
      const target = managedStates(request).find((entry) => entry.instanceKey === request.instanceKey);
      if (!target) throw new Error("Tauri Preview window is unavailable for Computer control");
      if (!Number.isSafeInteger(target.state.supervisorPid) || !target.state.supervisorStartedAt ||
          !groupMembers(target.state).some((member) => member.pid === target.state.pid)) {
        throw new Error("Preview application no longer belongs to its registered process generation; reconnect after runtime recovery");
      }
      if (request.nativeScope && !sameNativeScope(nativeScope(request), request.nativeScope)) {
        throw new Error("Native Preview generation changed; reconnect");
      }
      const captureIdentity = processIdentity(target.state.pid as number, target.state);
      if (!captureIdentity) throw new Error("Capture process identity unavailable");
      try {
        const surface = await nativeComputer(request, target.state, driverCall);
        const computerRevision = (target.state.computerRevision ?? 0) + 1;
        if (!Number.isSafeInteger(surface.windowId) || surface.pid !== target.state.pid ||
            !(surface.width > 0 && surface.height > 0) || !surface.surface ||
            surface.surface.windowId !== surface.windowId) {
          throw new Error("Native adapter returned an invalid observation identity");
        }
        updateManagedState(target, { computerRevision,
          computerSurface: surface.surface as NonNullable<TauriObservation['computerSurface']> });
        const after = processIdentity(captureIdentity.pid, target.state);
        const supervisor = processIdentity(target.state.supervisorPid, target.state);
        if (!after || after.started !== captureIdentity.started || supervisor?.started !== target.state.supervisorStartedAt ||
            !groupMembers(target.state).some((member) => member.pid === captureIdentity.pid)) {
          throw new Error("Preview process generation changed during Capture");
        }
        const targetObservation = { windowId: surface.windowId, pid: captureIdentity.pid, startedAt: captureIdentity.started,
          instanceKey: target.instanceKey, supervisorPid: target.state.supervisorPid,
          supervisorStartedAt: target.state.supervisorStartedAt, executablePath: target.state.executablePath, observedAtMs: Date.now() };
        let webviewWindowState, windowStateError;
        if (request.includeWindowState) {
          try { webviewWindowState = await captureWindowState(target, captureIdentity); }
          catch (error) { windowStateError = errorMessage(error); }
        }
        const finalIdentity = processIdentity(captureIdentity.pid, target.state);
        if (!finalIdentity || finalIdentity.started !== captureIdentity.started ||
            processIdentity(target.state.supervisorPid, target.state)?.started !== target.state.supervisorStartedAt ||
            !groupMembers(target.state).some((member) => member.pid === captureIdentity.pid)) {
          throw new Error("Preview process generation changed during diagnostics");
        }
        return { outputPath: request.outputPath, imageWidth: surface.width, imageHeight: surface.height,
          url: `tauri://pid/${target.state.pid}/window/${surface.windowId}`, revision: target.state.computerRevision,
          targetObservation, webviewWindowState, windowStateError, actionResults: surface.actionResults, nativeState:surface.nativeState };

      } catch (error) {
        if (isCommitUncertain(error)) throw error;
        updateManagedState(target, { computerSurface: null });
        if (foreground && target.state.foregroundLease === request.controlLease) {
          updateManagedState(target, { interruptedControlLease: request.controlLease as string });
          await restoreComputer(target);
        }
        throw error;
      }
    };
    return foreground ? withNativeForeground(request, operate) : operate();
  }
}

async function restoreComputer(target: ManagedTauriState): Promise<void> {
  if (!target.state.humanVisible) await controlWindow(target, "hide");
  updateManagedState(target, { foregroundLease: null, foregroundOwner: null, computerSurface: null });
}

async function releaseComputer(request: PreviewProviderRequest): Promise<PreviewProviderResult> {
  return withNativeForeground(request, async () => {
    const target = managedStates(request).find((entry) => entry.instanceKey === request.instanceKey);
    if (!target) return {};
    if (request.beginControl) updateManagedState(target, { interruptedControlLease: null, computerSurface: null });
    if (!target.state.foregroundLease) {
      updateManagedState(target, { computerSurface: null });
      return {};
    }
    if (!request.beginControl && (!request.controlLease || target.state.foregroundLease !== request.controlLease)) return {};
    await restoreComputer(target);
    return {};
  });
}

async function executeOwned(action: PreviewProviderAction, request: PreviewProviderRequest, driverCall?: CuaCall): Promise<unknown> {
  if (action === "start") return (await start(request));
  if (action === "refresh") return (await refresh(request));
  if (action === "present") return (await present(request));
  if (action === "shutdown" || action === "stop") {
    throw new Error("Preview resource stop is owned by the Host");
  }
  if (action === "capture") return (await capture(request, driverCall));
  if (action === "releaseComputer") return (await releaseComputer(request));
  if (action === "nativeScope") return nativeScope(request);
  if (action === "nativeTool") return callNativeTool(request, driverCall);
  if (action === "computer") return (await computer(request as PreviewComputerRequest, driverCall));
  throw new Error(`Unknown Tauri Preview provider action: ${action}`);
}

export async function execute(action: PreviewProviderAction, request: PreviewProviderRequest, driverCall?: CuaCall): Promise<PreviewProviderResult> {
  if (action === "probe") return ({ available: process.platform === "darwin", ready: process.platform === "darwin", command: process.argv[1], runtimeVersion: "1", kernelReady: true, error: process.platform === "darwin" ? null : "Tauri Preview currently requires macOS" });
  if (action === "start") rejectRetiredApplicationPath(request);
  if (typeof request?.runtimeRoot !== "string" || !isAbsolute(request.runtimeRoot)) {
    throw new Error("Tauri Preview runtimeRoot must be an absolute Host-owned path");
  }
  if(process.platform==='win32') {
    // The dispatcher already holds the per-run lock. No cross-instance
    // foreground state or reusable driver channel is used on Windows.
    if(action==='releaseComputer') return {};
    if(!['start','refresh','present','nativeScope'].includes(action)) throw new Error('Windows requires private Host control');
    return await executeOwned(action,request) as PreviewProviderResult;
  }
  return withRunOperation(request.runtimeRoot, async () => {
    if (retiredForegroundPresent(request.runtimeRoot)) {
      throw new Error("Retired native foreground receipt prevents Preview control");
    }
    return await executeOwned(action, request, driverCall) as PreviewProviderResult;
  }, { runtimeRoot: request.runtimeRoot });
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  readRequest().then(request => execute(process.argv[2] as PreviewProviderAction, request)).then(reply).catch((error: unknown) => { process.stderr.write(`${error instanceof Error ? error.stack ?? error.message : String(error)}\n`); process.exitCode = 1; });
}
