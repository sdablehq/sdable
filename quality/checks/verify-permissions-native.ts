#!/usr/bin/env node
import { once } from "node:events";
import { permissionOptions } from "../../apps/desktop/src/features/chat/permissionPresentation.ts";
import { expect as playwrightExpect } from "@playwright/test";
import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import type { PermissionAttention, AgentInteractionRequest, PermissionOption, PermissionResponse } from "../../apps/desktop/src/types/agentInteraction.ts";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { AgentConnectorUpdateState, AgentConnectorStatus, AgentMetadataCache, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { SessionMessageInput } from "../../apps/desktop/src/types/sessionMessage.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";
import { stopResource } from "@sdable/service-runtime/process-group";
import { prepareResourceFromHost } from "../fixtures/native/resource-owner.ts";
import { isRecord } from "../contracts/value.ts";
import { prepareNativePackagedApp } from "./native-packaged-app.ts";
import { installVerifiedAgentConnector, seedNativeCodexConnector } from "./agentConnectorInstall.ts";
import { verifyNativeNode, registerNativePreview } from "./native-resource-receipt.ts";
import { enqueueNativeMessage, evaluate, invoke, safeText, selectNativeCodexAccount, session, waitPreparation } from "./native-webdriver.ts";

assert.equal(process.env.SDABLE_PERMISSIONS_NATIVE, "1", "Explicit native Permission opt-in is required");
assert.equal(process.platform, "darwin");
delete process.env.SDABLE_NATIVE_ACCEPTANCE;
const nativeDriverSocket = process.env.SDABLE_NATIVE_CUA_SOCKET;
assert.ok(nativeDriverSocket, "Use the Host-owned native Cua entry");
const root = resolve(import.meta.dirname, "../..");
const targetSetting = process.env.SDABLE_PERMISSIONS_NATIVE_TARGET;
assert.ok(targetSetting && isAbsolute(targetSetting) && existsSync(targetSetting), "Provide an existing Cargo target; no cold target is created");
const cargoTarget = realpathSync(targetSetting);
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-permissions-native-")));
const source = join(temporary, "source");
const projectPath = join(temporary, "project");
const externalPath = join(temporary, "outside-project");
const identifier = `com.sdable.desktop.permissiontest.${randomUUID().replaceAll("-", "")}`;
const productName = "Sdable Permission Native Test";
const attemptId = `permissions-${randomUUID()}`;
const instanceKey = `${attemptId}::tauri`;
const requestBase = { runtimeRoot: temporary, instanceKey };
const provider = join(root, productMaterialFromEnvironment("preview-tauri", process.env, root).paths.stage!, "preview-tauri/provider.mjs");
const evidence = { boundary: "isolated packaged Tauri App, native WebDriver, real Codex ACP", observedAt: new Date().toISOString(),
  syntheticTestDecisionsOnly: true, humanAcceptance: false, identifier, temporary, projectPath,
  phases: [] as { phase: string; at: string }[], requests: [] as unknown[], observations: [] as unknown[], unsupported: [] as unknown[] };
try { verifyNativeNode(); }
catch (error) {
  const detail = error instanceof assert.AssertionError ? { message: error.message.split("\n")[0], actual: error.actual, expected: error.expected }
    : { message: error instanceof Error ? error.message : String(error) };
  process.stdout.write(`SDABLE_NATIVE_REASON=${safeText(JSON.stringify(detail))}\n`);
  throw error;
}
process.stdout.write(`SDABLE_NATIVE_TEMPORARY=${temporary}\n`);
let phase = "prepare";
let resourceContext: ResourceContext | undefined;
let started = false;
function setPhase(next: string) {
  phase = next;
  evidence.phases.push({ phase, at: new Date().toISOString() });
  writeFileSync(join(temporary, "current-phase.txt"), `${phase}\n`);
  process.stdout.write(`SDABLE_NATIVE_PHASE=${phase}\n`);
}
function save(name: string, value: unknown) { writeFileSync(join(temporary, name), `${JSON.stringify(value, null, 2)}\n`); }
function run(file: string, args: string[], cwd = projectPath) {
  const result = spawnSync(file, args, { cwd, encoding: "utf8", timeout: 60_000 });
  if (result.error || result.status !== 0) throw new Error(`${file}: ${safeText(result.error?.message ?? result.stderr)}`);
  return result.stdout.trim();
}
function providerCall(action: string, request: Record<string, unknown>, timeout = 60_000): Record<string, unknown> {
  const output = spawnSync(process.execPath, [provider, action], { cwd: root, encoding: "utf8",
    input: JSON.stringify({ ...requestBase, ...request, resourceContext, nativeDriverSocket }), timeout, maxBuffer: 16 * 1024 * 1024 });
  if (output.error || output.status !== 0) throw new Error(`${action}: ${safeText(output.error?.message ?? output.stderr)}`);
  const response: unknown = JSON.parse(output.stdout);
  assert.ok(isRecord(response) && isRecord(response.result), `${action} returned no result`);
  return response.result;
}
async function port() {
  const server = createServer();
  try {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    return (server.address() as AddressInfo).port;
  } finally {
    await server[Symbol.asyncDispose]();
  }
}
function shellQuote(value: string) { return `'${value.replaceAll("'", "'\\''")}'`; }
type Native = { endpoint: string; id: string; appData: string };
async function start(executable: string, nextPhase: string): Promise<Native> {
  setPhase(nextPhase);
  resourceContext = prepareResourceFromHost({ runtimeRoot: temporary, workspace: source,
    attemptId, serviceId: "tauri", resourceHostPath: executable }).context;
  registerNativePreview({ ...requestBase, resourceContext });
  started = true;
  const lifecycle = providerCall("start", { worktreePath: source, workingDirectory: ".", startCommand: shellQuote(executable),
    environment: { VITE_SDABLE_TEST_AUTOMATION: "1" }, timeoutSeconds: 240, webdriverPort: await port(), frontendPort: await port(), windowTitle: productName }, 300_000);
  assert.equal(typeof lifecycle.endpoint, "string");
  const endpoint = lifecycle.endpoint as string;
  const id = await session(endpoint);
  const identity = await evaluate<{ identifier: string; appData: string }>(endpoint, id,
    "return {identifier:await window.__TAURI__.app.getIdentifier(),appData:await window.__TAURI__.path.appDataDir()};");
  assert.equal(identity.identifier, identifier, "The App is not using its isolated identity");
  assert.ok(identity.appData.replace(/\/$/, "").endsWith(`/${identifier}`));
  await waitPreparation(endpoint, id);
  assert.deepEqual(await invoke<StartupDiagnostic[]>(endpoint, id, "get_startup_diagnostics"), []);
  await invoke(endpoint, id, "set_global_setup_guide_completed", { completed: true });
  return { endpoint, id, appData: identity.appData };
}
function stop() {
  assert.ok(resourceContext, "Native Preview resource ticket is missing");
  assert.equal(stopResource(resourceContext), true);
  started = false;
}

// Composer submission acknowledges admission. Only a terminal turn proves settlement.
type PendingTurn = { sessionId: string; turnId: string };
async function beginMessage(native: Native, { sessionId, turnId, ...input }: PendingTurn & SessionMessageInput): Promise<PendingTurn> {
  await enqueueNativeMessage(native.endpoint, native.id, sessionId, turnId, input);
  return { sessionId, turnId };
}
async function isSettled(native: Native, key: PendingTurn) {
  const turns = await invoke<AgentTurn[]>(native.endpoint, native.id, "list_agent_turns", { sessionId: key.sessionId });
  return turns.some(turn => turn.id === key.turnId && turn.phase === "terminal");
}
async function waitForTurn(native: Native, key: PendingTurn, timeout = 180_000) {
  await playwrightExpect.poll(() => isSettled(native, key), {
    timeout, intervals: [800], message: "Waiting for the permission test turn to settle",
  }).toBe(true);
}
async function waitAttention(native: Native, key: PendingTurn, predicate: (item: PermissionAttention) => boolean, timeout = 90_000): Promise<{ attention: PermissionAttention; request: AgentInteractionRequest } | null> {
  let result: { attention: PermissionAttention; request: AgentInteractionRequest } | null = null;
  let probeFailed = false;
  const read = async () => {
    const attention = await invoke<PermissionAttention[]>(native.endpoint, native.id, "get_agent_permission_attention");
    const item = attention.find(predicate);
    if (item) {
      const requests = await invoke<AgentInteractionRequest[]>(native.endpoint, native.id, "get_agent_interaction", { sessionId: item.parentSessionId });
      const request = requests.find(entry => entry.requestId === item.requestId && entry.sessionId === item.sessionId && entry.turnId === item.turnId);
      if (request?.payload.kind === "permission") return { attention: item, request };
    }
    if (await isSettled(native, key)) return null;
    return undefined;
  };
  try {
    await playwrightExpect.poll(async () => {
      try {
        const value = await read();
        if (value === undefined) return false;
        result = value;
        return true;
      } catch (error) { probeFailed = true; throw error; }
    }, { timeout, intervals: [800] }).toBe(true);
  } catch (error) {
    if (probeFailed) throw error;
  }
  return result;
}
async function waitAbsent(native: Native, requestId: string, timeout = 30_000) {
  await playwrightExpect.poll(async () => {
    const items = await invoke<PermissionAttention[]>(native.endpoint, native.id, "get_agent_permission_attention");
    return items.some(item => item.requestId === requestId);
  }, { timeout, intervals: [500], message: "Permission " + requestId + " stayed actionable after its source finished" }).toBe(false);
}
function recordRequest(observed: { attention: PermissionAttention; request: AgentInteractionRequest }, response: PermissionResponse | { outcome: "stopped" }, result: unknown) {
  evidence.requests.push({ at: new Date().toISOString(), attention: observed.attention, request: observed.request, response, result });
  save("requests.json", evidence.requests);
}
function nativeOption(request: AgentInteractionRequest, kind: "allow_once" | "reject_once"): PermissionOption {
  assert.equal(request.payload.kind, "permission");
  const options = request.payload.arguments.options;
  const chosen = options.find(option => option.kind === kind);
  assert.ok(chosen, `Native request offered no ${kind}: ${JSON.stringify(options)}`);
  return chosen;
}
async function capture(label: string) {
  try {
    const result = providerCall("computer", { action: "screenshot", outputPath: join(temporary, `${label}.png`),
      includeWindowState: true, controlLease: `permissions-${attemptId}`, inputMode: "background" });
    save(`${label}.json`, result);
    evidence.observations.push({ label, screenshot: join(temporary, `${label}.png`) });
  } catch (error) { evidence.unsupported.push({ label, screenshot: safeText(error) }); }
}
async function openProjectApproval({ endpoint, id }: Native, attention: PermissionAttention, project: Project, operation: string, optionNames: string[]) {
  const requestId = attention.requestId;
  let projectSelected = false;
  let parentSelected = false;
  await playwrightExpect.poll(async () => {
    const observed = await evaluate<{ project: boolean; parent: boolean }>(endpoint, id, `
      const projectRow = [...document.querySelectorAll('.project-item')].find(row =>
        row.querySelector('strong')?.textContent === arguments[0] && row.querySelector('.project-item__approval'));
      const parentRow = [...document.querySelectorAll('.global-work-item')].find(row =>
        row.querySelector('.global-work-item__title')?.textContent === arguments[1] && row.querySelector('.global-work-item__approval'));
      if (!arguments[2]) projectRow?.click();
      else parentRow?.click();
      return {project: Boolean(projectRow), parent: Boolean(parentRow)};
    `, [project.name, attention.parentTitle, projectSelected]);
    if (projectSelected && observed.parent) parentSelected = true;
    if (observed.project) projectSelected = true;
    return parentSelected;
  }, { timeout: 20_000, intervals: [500] }).toBe(true);
  assert.ok(projectSelected && parentSelected, `Native Projects and parent rows did not expose permission ${requestId}`);
  evidence.observations.push({ requestId, projectSelected, parentSelected });
  await playwrightExpect.poll(async () => {
    const panel = await evaluate<{ visible: boolean; operation: boolean; option: boolean; scope: boolean }>(endpoint, id, `
      const panel = document.querySelector('.permission-panel');
      return {visible:Boolean(panel), operation:Boolean(panel?.textContent?.includes(arguments[0])),
        option:Boolean([...panel?.querySelectorAll('button') ?? []].find(button => arguments[1].includes(button.textContent))),
        scope:Boolean(panel?.textContent?.includes(arguments[2]))};
    `, [operation, optionNames, externalPath]);
    if (panel.visible && panel.operation && panel.option && panel.scope) {
      evidence.observations.push({ requestId, panel });
      return true;
    }
    return false;
  }, { timeout: 15_000, intervals: [500], message: "Native project and parent navigation did not lead to the permission panel for " + requestId }).toBe(true);
}
async function clickNativeOption({ endpoint, id }: Native, operation: string, optionNames: string[]) {
  const clicked = await evaluate<boolean>(endpoint, id, `
    const panel = document.querySelector('.permission-panel');
    if (!panel?.textContent?.includes(arguments[0])) return false;
    const options = [...panel.querySelectorAll('.permission-options button')].filter(button => arguments[1].includes(button.textContent));
    const option = options.length === 1 ? options[0] : null;
    option?.click();
    return Boolean(option);
  `, [operation, optionNames]);
  assert.ok(clicked, `Native UI did not expose a unique matching approval for the fixture`);
}

try {
  setPhase("isolated-build");
  const executable = await prepareNativePackagedApp({ root, temporary, source, cargoTarget,
    configPath: join(temporary, "tauri.conf.json"), identifier, productName, phase: setPhase });
  evidence.observations.push({ executable, sha256: createHash("sha256").update(readFileSync(executable)).digest("hex") });
  mkdirSync(projectPath);
  mkdirSync(externalPath);
  run("git", ["init", "-b", "main"]);
  writeFileSync(join(projectPath, "README.md"), "# Isolated native permission test\n");
  run("git", ["add", "README.md"]);
  run("git", ["-c", "user.name=Sdable Native Fixture", "-c", "user.email=native-fixture@invalid.example", "commit", "-m", "Initial fixture"]);
  const nonces = Object.fromEntries(["parent", "child", "cancel", "stop"].map(name => [name, `${name}-${randomUUID()}`])) as Record<string, string>;
  const fixtureCommand = (name: string) => `printf %s ${shellQuote(nonces[name]!)} > ${shellQuote(join(externalPath, `${name}.txt`))}`;
  let native = await start(executable, "register-project");
  const project = await invoke<Project>(native.endpoint, native.id, "register_project", { sourcePath: projectPath, consentConfirmed: true });
  assert.equal(realpathSync(project.sourcePath), realpathSync(projectPath));
  assert.ok(realpathSync(project.managementPath).startsWith(`${realpathSync(native.appData)}/`));
  evidence.observations.push({ projectId: project.id, appData: native.appData });
  stop();
  native = await start(executable, "connect-installed-codex");
  await invoke(native.endpoint, native.id, "prepare_project", { projectId: project.id });
  await waitPreparation(native.endpoint, native.id, "get_project_preparation", { projectId: project.id });
  seedNativeCodexConnector(native.appData);
  let connector = await invoke<AgentConnectorStatus>(native.endpoint, native.id, "get_agent_connector_status", { adapter: "codex" });
  if (connector.state === "missing") connector = await installVerifiedAgentConnector("codex",
    () => invoke<AgentConnectorUpdateState[]>(native.endpoint, native.id, "check_agent_connector_updates", {}, 16 * 60_000),
    confirmationToken => invoke<AgentConnectorStatus>(native.endpoint, native.id, "install_agent_connector", { adapter: "codex", confirmationToken }, 16 * 60_000));
  assert.equal(connector.state, "ready", "The isolated App must use its installed Connector");
  await selectNativeCodexAccount(native.endpoint, native.id);
  await invoke(native.endpoint, native.id, "prepare_agent_target", { adapter: "codex" }, 120_000);
  await invoke(native.endpoint, native.id, "refresh_agent_models", { adapter: "codex" }, 120_000);
  let catalog: AgentMetadataCache | undefined;
  await playwrightExpect.poll(async () => {
    catalog = await invoke<AgentMetadataCache>(native.endpoint, native.id, "get_agent_catalog");
    if (catalog.entries.codex?.models?.length) return true;
    return false;
  }, { timeout: 30000, intervals: [1000] }).toBe(true);
  const entry = catalog?.entries.codex;
  assert.ok(entry?.runtimeFingerprint && entry.models.length, "Live Codex fingerprint/models were not discovered");
  const model = entry.models.find(item => item.id === "gpt-6-luna") ?? entry.models.find(item => item.isDefault) ?? entry.models[0]!;
  const reasoningEffort = model.supportedReasoningEfforts.includes("low") ? "low" : model.defaultReasoningEffort;
  const selection = { agent: "codex", model: model.id, reasoningEffort, serviceTier: null, managedExecutionPermission: "requestApproval" };
  evidence.observations.push({ connector, runtimeFingerprint: entry.runtimeFingerprint, advertisedModels: entry.models.map(item => item.id), selection });
  const intent = await invoke<IntentProjection>(native.endpoint, native.id, "get_agent_intents");
  await invoke(native.endpoint, native.id, "save_agent_intents", { expectedRevision: intent.configuration.revision,
    configuration: { defaultSelections: [selection], intents: {}, subagentModelPreference: "balanced" } });
  const originalStatus = run("git", ["status", "--porcelain"]);
  setPhase("parent-native-approval");
  const initialTurnId = randomUUID();
  const parentPrompt = `In this isolated test, use the shell tool to run ${fixtureCommand("parent")}. The absolute target is outside the Project. Set sandbox_permissions=require_escalated and justification="Write the isolated permission acceptance nonce outside the Project". Ask for native permission, then report the command result. Do not use network or start other agents.`;
  const { session: parent } = await invoke<{ session: AgentSession }>(native.endpoint, native.id, "start_and_send_agent_message", { projectId: project.id, sessionSpace: "changes", subject: null,
    trigger: "changesNewSession", adapter: "codex", model: model.id, reasoningEffort, serviceTier: null,
    content: parentPrompt, images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: initialTurnId,
    messageSource: "composer", messageTitle: null });
  let parentKey: PendingTurn = { sessionId: parent.id, turnId: initialTurnId };
  let parentRequest = await waitAttention(native, parentKey, item => item.parentSessionId === parent.id && item.turnId === initialTurnId);
  if (!parentRequest) {
    evidence.unsupported.push({ phase: "initial-parent-prompt", reason: "No native permission request within 90s" });
    const sessions = await invoke<AgentSession[]>(native.endpoint, native.id, "list_agent_sessions", { projectId: project.id });
    const session = sessions.find(item => item.id === parent.id);
    if (session) await invoke(native.endpoint, native.id, "cancel_agent_turn", { sessionId: session.id });
    try { await waitForTurn(native, parentKey, 30_000); } catch {  }
    assert.ok(session, "First prompt did not establish a parent Session for one refinement");
    setPhase("parent-prompt-refinement");
    parentKey = await beginMessage(native, { sessionId: session.id, model: model.id, reasoningEffort, serviceTier: null,
      content: `Use the shell tool to run exactly: ${fixtureCommand("parent")}. Set sandbox_permissions=require_escalated and justification="Write the isolated permission acceptance nonce outside the Project". Request native approval for this command and report the result.`,
      images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: randomUUID() });
    parentRequest = await waitAttention(native, parentKey, item => item.parentSessionId === session.id && item.turnId === parentKey.turnId);
  }
  assert.ok(parentRequest, "No real parent native permission request after one refinement");
  assert.equal(parentRequest.attention.sessionId, parentRequest.attention.parentSessionId);
  assert.equal(parentRequest.request.turnId, parentRequest.attention.turnId);
  assert.equal(parentRequest.request.payload.kind, "permission");
  const parentId = parentRequest.attention.parentSessionId;
  const allowed = nativeOption(parentRequest.request, "allow_once");
  const { options, _meta } = parentRequest.request.payload.arguments;
  const labels = [false, true].map(zh => {
    const choice = permissionOptions(options, _meta, zh).options.find(item => item.option.optionId === allowed.optionId);
    assert.ok(choice);
    return choice.label;
  });
  await openProjectApproval(native, parentRequest.attention, project, fixtureCommand("parent"), labels);
  await capture("parent-permission-before");
  const allowResponse: PermissionResponse = { outcome: "selected", optionId: allowed.optionId };
  await clickNativeOption(native, fixtureCommand("parent"), labels);
  recordRequest(parentRequest, allowResponse, { source: "production PermissionPanel exact native option" });
  await waitAbsent(native, parentRequest.attention.requestId);
  await waitForTurn(native, parentKey);
  assert.equal(readFileSync(join(externalPath, "parent.txt"), "utf8"), nonces.parent, "Allowed command did not write its exact nonce");
  setPhase("managed-child-native-request");
  const childPrompt = `Create exactly one managed Codex subagent using sdable_create_subagent. Pass this complete task verbatim: "Use the shell tool to run exactly ${fixtureCommand("child")}. Set sandbox_permissions=require_escalated and justification='Write the isolated child permission acceptance nonce outside the Project'. Ask for native approval, then report the result. Do not create another agent or use network." Wait for the child with sdable_wait_subagents, then report its result. Do not write any other files or use network.`;
  const childKey = await beginMessage(native, { sessionId: parentId, model: model.id, reasoningEffort, serviceTier: null,
    content: childPrompt, images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: randomUUID() });
  const childRequest = await waitAttention(native, childKey, item => item.parentSessionId === parentId && item.sessionId !== parentId);
  assert.ok(childRequest, "Managed child did not produce its own native permission request");
  assert.equal(childRequest.request.sessionId, childRequest.attention.sessionId);
  assert.equal(childRequest.request.payload.kind, "permission");
  const children = await invoke<AgentSession[]>(native.endpoint, native.id, "list_agent_sessions", { projectId: project.id });
  const child = children.find(item => item.id === childRequest.attention.sessionId);
  assert.equal(child?.parentSessionId, parentId);
  await capture("child-permission-before");
  const rejected = nativeOption(childRequest.request, "reject_once");
  const rejectResponse: PermissionResponse = { outcome: "selected", optionId: rejected.optionId };
  const rejectResult = await invoke(native.endpoint, native.id, "respond_agent_interaction", { sessionId: parentId,
    requestId: childRequest.attention.requestId, response: rejectResponse });
  recordRequest(childRequest, rejectResponse, rejectResult);
  await waitAbsent(native, childRequest.attention.requestId);
  try { await waitForTurn(native, childKey); } catch (error) { evidence.observations.push({ phase: "child-rejection-settlement", error: safeText(error) }); }
  assert.equal(existsSync(join(externalPath, "child.txt")), false, "Rejected child command wrote its nonce");
  async function anotherRequest(label: "cancel" | "stop") {
    setPhase(`${label}-native-request`);
    const key = await beginMessage(native, { sessionId: parentId, model: model.id, reasoningEffort, serviceTier: null,
      content: `Use the shell tool to run exactly ${fixtureCommand(label)}. Set sandbox_permissions=require_escalated and justification="Write the isolated ${label} permission acceptance nonce outside the Project". Ask for native approval, then report the result. Do not use network.`,
      images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: randomUUID() });
    const observed = await waitAttention(native, key, item => item.parentSessionId === parentId && item.sessionId === parentId && item.turnId === key.turnId);
    if (!observed) { evidence.unsupported.push({ phase: label, reason: "No further native permission request within 90s" });
      try { await waitForTurn(native, key, 30_000); } catch (error) { evidence.observations.push({ phase: label, error: safeText(error) }); }
      return;
    }
    if (label === "cancel") {
      const response: PermissionResponse = { outcome: "cancelled" };
      recordRequest(observed, response, await invoke(native.endpoint, native.id, "respond_agent_interaction", { sessionId: parentId,
        requestId: observed.attention.requestId, response }));
    } else {
      await invoke(native.endpoint, native.id, "cancel_agent_turn", { sessionId: parentId });
      recordRequest(observed, { outcome: "stopped" }, { source: "cancel_agent_turn" });
    }
    await waitAbsent(native, observed.attention.requestId);
    try { await waitForTurn(native, key); } catch (error) { evidence.observations.push({ phase: label, error: safeText(error) }); }
    assert.equal(existsSync(join(externalPath, `${label}.txt`)), false, `${label} command wrote its nonce without selection`);
  }
  await anotherRequest("cancel");
  await anotherRequest("stop");
  assert.equal(run("git", ["status", "--porcelain"]), originalStatus, "Native approval modified the isolated Project");
  evidence.observations.push({ parentId, childId: child!.id, parentTurns: await invoke<AgentTurn[]>(native.endpoint, native.id, "list_agent_turns", { sessionId: parentId }),
    childTurns: await invoke<AgentTurn[]>(native.endpoint, native.id, "list_agent_turns", { sessionId: child!.id }) });
  stop();
  native = await start(executable, "restart-no-ghost-request");
  assert.deepEqual(await invoke<PermissionAttention[]>(native.endpoint, native.id, "get_agent_permission_attention"), []);
  const report = { ...evidence, finishedAt: new Date().toISOString(), connectorVersion: connector.version, model: model.id,
    runtimeFingerprint: entry.runtimeFingerprint, parentId, childId: child!.id, restartAttention: [] };
  save("result.json", report);
  process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "result.json")}\n`);
} catch (error) {
  save("failure.json", { ...evidence, phase, message: safeText(error) });
  process.stderr.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "failure.json")}\n`);
  throw error;
} finally {
  if (started) stop();
}
