#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { AgentConfiguration, AgentConnectorStatus, AgentEventPage, AgentMetadataCache, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";
import type { OpenSpecRuntimeStatus } from "../../apps/desktop/src/types/semantics.ts";
import assert from "node:assert/strict";

import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { cpSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import { prepareResourceFromHost } from "../fixtures/native/resource-owner.ts";
import { observeResource, stopResource } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";

if (process.env.SDABLE_SESSION_QUEUE_NATIVE !== "1") {
  throw new Error("Set SDABLE_SESSION_QUEUE_NATIVE=1 to run the isolated native Provider test");
}
delete process.env.SDABLE_NATIVE_ACCEPTANCE;

const root = resolve(import.meta.dirname, "../..");
const provider = join(root, productMaterialFromEnvironment("preview-tauri", process.env, root).paths.stage!, "preview-tauri/provider.mjs");
const temporary = mkdtempSync(join(tmpdir(), "sdable-session-queue-native-"));
process.stdout.write(`Observation directory: ${temporary}\n`);
const attemptId = `session-queue-${randomUUID()}`;
const instanceKey = `${attemptId}::tauri`;
const resourceHostPath = process.env.SDABLE_TEST_RESOURCE_HOST;
assert.ok(resourceHostPath && isAbsolute(resourceHostPath), "SDABLE_TEST_RESOURCE_HOST must name an absolute built Host executable");
const connectorPath = process.env.SDABLE_SESSION_QUEUE_CONNECTOR_DIR;
assert.ok(connectorPath && isAbsolute(connectorPath), "SDABLE_SESSION_QUEUE_CONNECTOR_DIR must name an absolute installed Codex connector directory");
const connectorSource = realpathSync(connectorPath);
assert.ok(lstatSync(connectorSource).isDirectory(), "Connector source must be the complete installation directory");
const baseIdentifier = `com.sdable.desktop.queuetest.${randomUUID().replaceAll("-", "")}`;
const sourceIdentifier = JSON.parse(readFileSync(join(root, "apps/desktop/host/tauri.conf.json"), "utf8")).identifier;
const identifier = `${sourceIdentifier}.preview.p${createHash("sha256").update(instanceKey).digest("hex").slice(0, 16)}`;
const projectPath = join(temporary, "project");
const configPath = join(temporary, "tauri.conf.json");
const requestBase = { runtimeRoot: temporary, instanceKey };
const parentModel = process.env.SDABLE_SESSION_QUEUE_MODEL ?? "gpt-6-sol";
const startupSeconds = Number(process.env.SDABLE_SESSION_QUEUE_STARTUP_SECONDS ?? 240);
assert.ok(Number.isInteger(startupSeconds) && startupSeconds > 0 && startupSeconds <= 900, "Invalid Queue startup budget");
const heading = `Isolated subagent smoke ${randomUUID().slice(0, 8)}`;
writeFileSync(configPath, JSON.stringify({ identifier: baseIdentifier, productName: "Sdable Session Queue Native Test" }));

function git(...args: string[]) {
  const result = spawnSync("git", args, { cwd: projectPath, encoding: "utf8" });
  if (result.status !== 0) throw new Error(`Temporary Git project: ${result.stderr}`);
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

function providerCall(action: string, request: Record<string, unknown>, timeout = 60_000) {
  const call = spawnSync(process.execPath, [provider, action], {
    cwd: root, input: JSON.stringify(request), encoding: "utf8", timeout,
  });
  if (call.status !== 0) throw new Error(`${action}: ${call.stderr || `exit ${call.status}`}`);
  return JSON.parse(call.stdout).result;
}



import { webdriver, evaluate, invoke, waitPreparation } from "./native-webdriver.ts";

let resourceContext: ResourceContext | undefined;
let activeNative: { endpoint: string; sessionId: string } | undefined;
let stopIndex = 0;
async function saveDiagnostics(label: string) {
  if (!activeNative) return;
  try {
    const diagnostics = await invoke<{ content: string; hasMore: boolean }>(activeNative.endpoint, activeNative.sessionId, "read_host_diagnostics", { cursor: null }, 5_000);
    writeFileSync(join(temporary, `diagnostics-${label}.json`), JSON.stringify(diagnostics, null, 2));
    writeFileSync(join(temporary, `agent-observations-${label}.log`), diagnostics.content.split("\n").filter(line => line.includes("agentTiming") || line.includes("agentWarmup")).join("\n"));
  } catch (error) {
    writeFileSync(join(temporary, `diagnostics-${label}-error.txt`), String(error));
  }
}
function stopOwned() {
  if (!resourceContext) return;
  const stopped = stopResource(resourceContext);
  const observation = observeResource(resourceContext);
  writeFileSync(join(temporary, `resource-stop-${++stopIndex}.json`), JSON.stringify({ stopped, observation }, null, 2));
  assert.equal(stopped, true, "Host resource owner did not confirm stop");
  assert.equal(observation.phase, "stopped");
  assert.equal(observation.members.length, 0);
  resourceContext = undefined;
  activeNative = undefined;
}

try {
  const mkdir = spawnSync("mkdir", ["-p", projectPath]);
  if (mkdir.status !== 0) throw new Error("Could not create temporary project");
  git("init", "-b", "main");
  writeFileSync(join(projectPath, "README.md"), `# ${heading}\n\nRead-only Agent verification fixture.\n`);
  git("add", "README.md");
  git("-c", "user.name=Sdable Native Test", "-c", "user.email=native-test@invalid.example", "commit", "-m", "Initial fixture");
  const request = {
    ...requestBase, worktreePath: root, workingDirectory: ".",
    startCommand: `SDABLE_AGENT_TIMING=1 pnpm tauri dev --no-watch --config '${configPath}'`,
    environment: { VITE_SDABLE_TEST_AUTOMATION: "1" }, timeoutSeconds: startupSeconds,
    frontendPort: await port(),
    windowTitle: "Sdable Session Queue Native Test",
  };
  async function startOwned() {
    resourceContext = prepareResourceFromHost({ runtimeRoot: temporary, workspace: root, attemptId, serviceId: "tauri", resourceHostPath: resourceHostPath! }).context;
    const lifecycle = providerCall("start", { ...request, resourceContext, webdriverPort: await port() }, (startupSeconds + 60) * 1000);
    assert.ok(lifecycle.endpoint && lifecycle.nativeSurfaceRef);
    const endpoint = lifecycle.endpoint as string;
    const sessionId = (await webdriver<{ sessionId: string }>(endpoint, "/session", { capabilities: { alwaysMatch: {} } })).sessionId;
    await webdriver(endpoint, `/session/${sessionId}/timeouts`, { script: 7 * 60_000 });
    activeNative = { endpoint, sessionId };
    return { endpoint, sessionId };
  }
  let { endpoint, sessionId } = await startOwned();
  const identity = await evaluate<{ identifier: string; appData: string }>(endpoint, sessionId,
    "return {identifier: await window.__TAURI__.app.getIdentifier(), appData: await window.__TAURI__.path.appDataDir()};");
  assert.equal(identity.identifier, identifier, "Tauri identity is not isolated");
  assert.ok(identity.appData.replace(/\/$/, "").endsWith(`/${identifier}`));
  assert.ok(!identity.appData.includes("/com.sdable.desktop/"));
  assert.deepEqual(await invoke<StartupDiagnostic[]>(endpoint, sessionId, "get_startup_diagnostics"), []);

  const connectorDestination = join(identity.appData, "agent-connectors", "codex");
  mkdirSync(join(identity.appData, "agent-connectors"), { recursive: true });
  const artifactDigest = (directory: string) => createHash("sha256").update(readFileSync(join(directory, "artifact.json"))).digest("hex");
  const sourceDigest = artifactDigest(connectorSource);
  cpSync(connectorSource, connectorDestination, { recursive: true, dereference: true, errorOnExist: true, force: false });
  assert.equal(artifactDigest(connectorDestination), sourceDigest);
  assert.equal(artifactDigest(connectorSource), sourceDigest, "Connector publication changed during copy");
  writeFileSync(join(temporary, "connector-copy.json"), JSON.stringify({ source: connectorSource, destination: connectorDestination, artifactSha256: sourceDigest, authority: "production get_agent_connector_status decides readiness" }, null, 2));

  const project = await invoke<Project>(endpoint, sessionId, "register_project", { sourcePath: projectPath, consentConfirmed: true });
  assert.equal(realpathSync(project.sourcePath), realpathSync(projectPath));
  assert.ok(project.managementPath.startsWith(identity.appData));
  const initialProjectStatus = gitStatus();
  const initialReadme = readFileSync(join(projectPath, "README.md"), "utf8");
  const connector = await invoke<AgentConnectorStatus>(endpoint, sessionId, "get_agent_connector_status", { adapter: "codex" });
  writeFileSync(join(temporary, "connector-status.json"), JSON.stringify({ adapter: connector.adapter, state: connector.state, version: connector.version }, null, 2));
  assert.equal(connector.state, "ready", "Production must verify the copied connector");
  const discoveredNode = await invoke<OpenSpecRuntimeStatus>(endpoint, sessionId, "probe_openspec_runtime", {}, 120_000);
  const nodeCandidate = [discoveredNode.node, ...discoveredNode.nodeCandidates].find(node => node.available && node.supported && node.command);
  assert.ok(nodeCandidate?.command, "Settings Node discovery found no supported executable");
  const selectedNode = await invoke<OpenSpecRuntimeStatus>(endpoint, sessionId, "select_node_runtime", { command: nodeCandidate.command }, 120_000);
  assert.ok(selectedNode.node.available && selectedNode.node.supported && selectedNode.node.command, "Selected Node runtime is not ready");
  writeFileSync(join(temporary, "node-setup.json"), JSON.stringify({ discovered: nodeCandidate, selected: selectedNode.node, selection: selectedNode.nodeSelection }, null, 2));
  const configuration = await invoke<AgentConfiguration>(endpoint, sessionId, "use_system_agent_executable", { adapter: "codex" });
  const initialCatalog = await invoke<AgentMetadataCache>(endpoint, sessionId, "get_agent_catalog");
  const definition = initialCatalog.definitions.find(item => item.adapter === "codex");
  const runtimeId = configuration.runtimeSelections.codex ?? definition?.runtimeOptions[0]?.id;
  writeFileSync(join(temporary, "runtime-selection.json"), JSON.stringify({ selection: configuration.runtimeSelections.codex ?? null, options: definition?.runtimeOptions ?? [] }, null, 2));
  assert.ok(runtimeId && definition?.runtimeOptions.some(option => option.id === runtimeId), "Codex runtime option unavailable");
  await invoke(endpoint, sessionId, "check_agent_runtime", { adapter: "codex", optionId: runtimeId }, 120_000);
  let availability: NonNullable<AgentMetadataCache["connectionLayers"]>[number]["availability"]["options"][number] | undefined;
  await playwrightExpect.poll(async () => {
    const catalog = await invoke<AgentMetadataCache>(endpoint, sessionId, "get_agent_catalog");
    availability = catalog.connectionLayers?.find(item => item.adapter === "codex")?.availability.options.find(item => item.id === runtimeId);
    if (availability?.available) return true;
    return false;
  }, { timeout: 12000, intervals: [200] }).toBe(true).finally(() => writeFileSync(join(temporary, "runtime-setup.json"), JSON.stringify({ runtimeId, availability }, null, 2)));
  assert.ok(availability?.available, "Codex executable discovery did not report available");
  await invoke(endpoint, sessionId, "set_agent_authentication_selection", { adapter: "codex", authenticationId: "account" });
  const authentication = await invoke<{ authenticationId: string; state: string }>(endpoint, sessionId, "refresh_agent_account_authentication", { adapter: "codex" }, 120_000);
  writeFileSync(join(temporary, "authentication.json"), JSON.stringify(authentication, null, 2));
  assert.equal(authentication.authenticationId, "account");
  assert.equal(authentication.state, "ready", "Existing Codex account is not ready");
  const preparation = await invoke(endpoint, sessionId, "prepare_agent_target", { adapter: "codex" }, 120_000);
  writeFileSync(join(temporary, "agent-preparation.json"), JSON.stringify({ preparation }, null, 2));
  assert.equal(preparation, "connected", "Codex Agent target did not connect");
  await invoke(endpoint, sessionId, "refresh_agent_models", { adapter: "codex" }, 120_000);
  let entry!: AgentMetadataCache["entries"][string];
  await playwrightExpect.poll(async () => {
    const catalog = await invoke<AgentMetadataCache>(endpoint, sessionId, "get_agent_catalog");
    const current = catalog.entries?.codex;
    if (current?.models?.length) { entry = current; return true; }
    return false;
  }, { timeout: 30000, intervals: [1000] }).toBe(true);
  assert.ok(entry?.runtimeFingerprint, "connected Codex catalog unavailable");
  const parentChoice = entry.models.find(item => item.id === parentModel);
  assert.ok(parentChoice,
    `Exact models unavailable; no substitution: ${JSON.stringify(entry.models.map(item => item.id))}`);
  const intents = await invoke<IntentProjection>(endpoint, sessionId, "get_agent_intents");
  await invoke(endpoint, sessionId, "save_agent_intents", {
    expectedRevision: intents.configuration.revision,
    configuration: { defaultSelections: [{
      agent: "codex", model: parentModel,
      reasoningEffort: parentChoice.defaultReasoningEffort ?? null, serviceTier: null, managedExecutionPermission: "requestApproval",
    }], intents: {}, subagentModelPreference: "balanced" },
  });

  const ids = [randomUUID(), randomUUID(), randomUUID()];
  const prompts = [
    "Read README.md and report its first heading exactly. Do not use tools except read-only file inspection, and do not write files.",
    "Reply exactly QUEUE_SECOND, without using tools.",
    "Reply exactly QUEUE_THIRD, without using tools.",
  ];
  const first = await invoke<{ session: AgentSession }>(endpoint, sessionId, "start_and_send_agent_message", {
    projectId: project.id, sessionSpace: "changes", subject: null,
    trigger: "changesNewSession", adapter: "codex", model: parentModel,
    reasoningEffort: parentChoice.defaultReasoningEffort ?? null, serviceTier: null,
    content: prompts[0], images: [], outputLocale: "en-US", permissionMode: "requestApproval",
    turnId: ids[0], messageSource: "composer", messageTitle: null,
  }, 120_000);
  assert.ok(first.session?.id, "first admission returned no Session");
  const input = (content: string) => ({ model: parentModel, reasoningEffort: parentChoice.defaultReasoningEffort ?? null,
    serviceTier: null, content, images: [], outputLocale: "en-US", permissionMode: "requestApproval" });

  let firstActive = false;
  await playwrightExpect.poll(async () => {
    const turn = (await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id })).find(item => item.id === ids[0]);
    if (turn && (turn.status === "starting" || turn.status === "running")) { firstActive = true; return true; }
    if (turn && ["completed", "failed", "interrupted"].includes(turn.status)) return true;
    return false;
  }, { timeout: 90_000, intervals: [100] }).toBe(true);
  assert.ok(firstActive, "The first Turn was not observed active before enqueue");
  const enqueueObservations: unknown[] = [];
  for (const [turnId, content] of [[ids[1], prompts[1]], [ids[2], prompts[2]]] as const) {
    assert.ok(turnId && content, "queued message identity and content are required");
    await invoke(endpoint, sessionId, "enqueue_session_message", { sessionId: first.session.id, turnId, input: input(content) });
    const queue = await invoke<{ messages: Array<{ turnId: string; state: string }> }>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
    const turns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
    const firstTurn = turns.find(item => item.id === ids[0]);
    enqueueObservations.push({ time: new Date().toISOString(), turnId, queue, firstTurn });
    writeFileSync(join(temporary, "enqueue-observations.json"), JSON.stringify(enqueueObservations, null, 2));
    assert.equal(queue.messages.find(message => message.turnId === turnId)?.state, "pending", "Message was not observed pending");
    assert.ok(firstTurn && (firstTurn.status === "starting" || firstTurn.status === "running"), "First Turn was not active after enqueue");
  }
  const observations: unknown[] = [];
  let turns: AgentTurn[] = [];

  await playwrightExpect.poll(async () => {
    turns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
    const queue = await invoke(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
    observations.push({ time: new Date().toISOString(), turns: turns.map(t => ({ id: t.id, status: t.status, startedAtMs: t.startedAtMs, finishedAtMs: t.finishedAtMs })), queue });
    if (ids.every(id => turns.some(t => t.id === id && ["completed", "failed", "interrupted"].includes(t.status)))) return true;
    return false;
  }, { timeout: 7 * 60_000, intervals: [2000] }).toBe(true).finally(() => writeFileSync(join(temporary, "observations.json"), JSON.stringify(observations, null, 2)));
  for (const id of ids) assert.equal(turns.filter(t => t.id === id).length, 1, `Turn ${id} must occur once`);
  for (const id of ids) assert.equal(turns.find(t => t.id === id)?.status, "completed", `Turn ${id} did not complete`);
  const ordered = ids.map(id => {
    const turn = turns.find(item => item.id === id);
    assert.ok(turn, `Turn ${id} is missing`);
    return turn;
  });
  for (let index = 1; index < ordered.length; index++) {
    const previous = ordered[index - 1], current = ordered[index];
    assert.ok(previous && current, "ordered Turns are missing");
    assert.ok(current.startedAtMs >= (previous.finishedAtMs ?? Infinity), "Turns overlap or are out of order");
  }
  const events = await invoke<AgentEventPage>(endpoint, sessionId, "list_agent_events", { sessionId: first.session.id });
  for (const marker of [heading, "QUEUE_SECOND", "QUEUE_THIRD"]) assert.ok(events.messages.some(e => e.kind === "assistantMessage" && e.content.includes(marker)), `missing real Provider output ${marker}`);
  const directRejections: unknown[] = [];
  for (const messageSource of [null, "composer"] as const) {
    const rejectedTurnId = randomUUID();
    await assert.rejects(invoke(endpoint, sessionId, "send_agent_message", {
      sessionId: first.session.id, turnId: rejectedTurnId, ...input("Reply DIRECT_BYPASS"),
      messageSource, messageTitle: null, definitionTarget: null,
    }), /Ordinary messages must use enqueue_session_message/);
    const queue = await invoke<{ messages: Array<{ turnId: string }> }>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
    const currentTurns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
    assert.ok(!queue.messages.some(message => message.turnId === rejectedTurnId));
    assert.ok(!currentTurns.some(turn => turn.id === rejectedTurnId));
    directRejections.push({ messageSource, rejectedTurnId, queue, turns: currentTurns });
  }
  writeFileSync(join(temporary, "direct-entry-rejections.json"), JSON.stringify(directRejections, null, 2));

  async function prepareWorkspaceAfterRestart(endpoint: string, sessionId: string) {
    await waitPreparation(endpoint, sessionId);
    await invoke(endpoint, sessionId, "prepare_project", { projectId: project.id });
    await waitPreparation(endpoint, sessionId, "get_project_preparation", { projectId: project.id });
    await invoke(endpoint, sessionId, "start_workspace_agent_discovery");

    await playwrightExpect.poll(async () => {
      const catalog = await invoke<AgentMetadataCache>(endpoint, sessionId, "get_agent_catalog");
      if (catalog.entries?.codex?.models.some(model => model.id === parentModel)) return true;
      return false;
    }, { timeout: 120_000, intervals: [500] }).toBe(true);

  }

  const runningId = randomUUID(), retainedId = randomUUID();
  await invoke(endpoint, sessionId, "enqueue_session_message", { sessionId: first.session.id, turnId: runningId,
    input: input("Read README.md and explain its heading in detail. Do not write files or use the network.") });

  let active = false;
  await playwrightExpect.poll(async () => {
    const current = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
    const running = current.find(t => t.id === runningId);
    if (running && (running.status === "starting" || running.status === "running")) { active = true; return true; }
    if (running && ["completed", "failed", "interrupted"].includes(running.status)) return true;
    return false;
  }, { timeout: 90_000, intervals: [100] }).toBe(true);
  assert.ok(active, "No live Turn observed for the pause scenario");
  await invoke(endpoint, sessionId, "enqueue_session_message", { sessionId: first.session.id, turnId: retainedId, input: input("Reply exactly QUEUE_RESUMED without using tools.") });
  type Queue = { pauseReason?: string | null; error: string | null; messages: Array<{ turnId: string; state: string }> };
  const beforeStop = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  assert.equal(beforeStop.messages.find(m => m.turnId === retainedId)?.state, "pending", "No pending message observed before cancellation");
  await invoke(endpoint, sessionId, "cancel_agent_turn", { sessionId: first.session.id });

  let paused = beforeStop;
  await playwrightExpect.poll(async () => {
    paused = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
    if (paused.messages.find(m => m.turnId === retainedId)?.state === "suspended") return true;
    return false;
  }, { timeout: 60_000, intervals: [200] }).toBe(true);
  assert.equal(paused.messages.find(m => m.turnId === retainedId)?.state, "suspended");
  writeFileSync(join(temporary, "pause-before-restart.json"), JSON.stringify({ beforeStop, paused }, null, 2));
  await saveDiagnostics("before-cancel-restart");
  stopOwned();
  ({ endpoint, sessionId } = await startOwned());
  await prepareWorkspaceAfterRestart(endpoint, sessionId);
  const restartedIdentity = await evaluate<{ identifier: string }>(endpoint, sessionId, "return {identifier: await window.__TAURI__.app.getIdentifier()};");
  assert.equal(restartedIdentity.identifier, identifier);
  const afterRestart = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  assert.equal(afterRestart.messages.find(m => m.turnId === retainedId)?.state, "suspended");
  await new Promise(resolve => setTimeout(resolve, 12_000));
  const beforeResume = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  assert.equal(beforeResume.messages.find(m => m.turnId === retainedId)?.state, "suspended");
  assert.ok(!(await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id })).some(t => t.id === retainedId), "Retained message was dispatched without explicit resume");
  await invoke(endpoint, sessionId, "resume_session_messages", { sessionId: first.session.id });

  let resumed: AgentTurn | undefined;
  await playwrightExpect.poll(async () => {
    resumed = (await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id })).find(t => t.id === retainedId);
    if (resumed && ["completed", "failed", "interrupted"].includes(resumed.status)) return true;
    return false;
  }, { timeout: 7 * 60_000, intervals: [2000] }).toBe(true).finally(() => writeFileSync(join(temporary, "restart-resume.json"), JSON.stringify({ afterRestart, beforeResume, resumed }, null, 2)));
  assert.equal(resumed?.status, "completed", "Retained Turn did not complete after explicit resume");

  const lossRunningId = randomUUID(), lossPendingId = randomUUID();
  await invoke(endpoint, sessionId, "enqueue_session_message", { sessionId: first.session.id, turnId: lossRunningId,
    input: input("Read README.md and explain its heading in detail. Do not write files or use the network.") });

  let lossActive = false;
  await playwrightExpect.poll(async () => {
    const running = (await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id })).find(t => t.id === lossRunningId);
    if (running && (running.status === "starting" || running.status === "running")) { lossActive = true; return true; }
    if (running && ["completed", "failed", "interrupted"].includes(running.status)) return true;
    return false;
  }, { timeout: 90_000, intervals: [100] }).toBe(true);
  assert.ok(lossActive, "No live Turn observed for the Pending restart scenario");
  await invoke(endpoint, sessionId, "enqueue_session_message", { sessionId: first.session.id, turnId: lossPendingId,
    input: input("Reply exactly QUEUE_AFTER_HOST_LOSS without using tools.") });
  const lossPending = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  const lossTurns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
  const lossRunning = lossTurns.find(t => t.id === lossRunningId);
  writeFileSync(join(temporary, "host-loss-before-stop.json"), JSON.stringify({ lossRunningId, lossPendingId, lossPending, lossTurns }, null, 2));
  assert.equal(lossPending.messages.find(m => m.turnId === lossPendingId)?.state, "pending", "No Pending message observed before Host stop");
  assert.ok(lossRunning && (lossRunning.status === "starting" || lossRunning.status === "running"), "Turn settled before Host stop");
  assert.ok(!lossTurns.some(t => t.id === lossPendingId), "Pending message already has a Turn before Host stop");
  await saveDiagnostics("before-host-loss");
  stopOwned();
  ({ endpoint, sessionId } = await startOwned());
  await prepareWorkspaceAfterRestart(endpoint, sessionId);
  const lossIdentity = await evaluate<{ identifier: string; appData: string }>(endpoint, sessionId,
    "return {identifier: await window.__TAURI__.app.getIdentifier(), appData: await window.__TAURI__.path.appDataDir()};");
  assert.equal(lossIdentity.identifier, identifier);
  assert.equal(lossIdentity.appData, identity.appData);
  const lossAfterRestart = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  writeFileSync(join(temporary, "host-loss-after-restart.json"), JSON.stringify({ lossIdentity, lossAfterRestart }, null, 2));
  assert.equal(lossAfterRestart.messages.find(m => m.turnId === lossPendingId)?.state, "suspended", "Pending message was not retained as Suspended");
  await new Promise(resolve => setTimeout(resolve, 12_000));
  const lossBeforeResume = await invoke<Queue>(endpoint, sessionId, "list_session_messages", { sessionId: first.session.id });
  const lossBeforeTurns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
  writeFileSync(join(temporary, "host-loss-before-resume.json"), JSON.stringify({ lossBeforeResume, lossBeforeTurns }, null, 2));
  assert.equal(lossBeforeResume.messages.find(m => m.turnId === lossPendingId)?.state, "suspended");
  assert.ok(!lossBeforeTurns.some(t => t.id === lossPendingId), "Pending message was dispatched without explicit resume");
  await invoke(endpoint, sessionId, "resume_session_messages", { sessionId: first.session.id });

  let lossResumedTurns: AgentTurn[] = [];
  await playwrightExpect.poll(async () => {
    lossResumedTurns = (await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id })).filter(t => t.id === lossPendingId);
    if (lossResumedTurns.some(t => ["completed", "failed", "interrupted"].includes(t.status))) return true;
    return false;
  }, { timeout: 7 * 60_000, intervals: [2000] }).toBe(true).finally(() => writeFileSync(join(temporary, "host-loss-after-resume.json"), JSON.stringify({ lossResumedTurns }, null, 2)));
  assert.equal(lossResumedTurns.length, 1, "Resumed message did not create exactly one Turn");
  assert.equal(lossResumedTurns[0]?.status, "completed", "Resumed message did not complete");
  await new Promise(resolve => setTimeout(resolve, 12_000));
  const lossFinalAllTurns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: first.session.id });
  const lossFinalTurns = lossFinalAllTurns.filter(t => t.id === lossPendingId);
  writeFileSync(join(temporary, "host-loss-final-turns.json"), JSON.stringify(lossFinalAllTurns, null, 2));
  assert.equal(lossFinalTurns.length, 1, "Resumed message was dispatched more than once");
  assert.equal(lossFinalTurns[0]?.status, "completed");
  const existingTurnIds = new Set(lossBeforeTurns.map(t => t.id));
  assert.deepEqual(lossFinalAllTurns.filter(t => !existingTurnIds.has(t.id)).map(t => t.id), [lossPendingId], "Unexpected additional Turn after resume");
  assert.equal(gitStatus(), initialProjectStatus);
  assert.equal(readFileSync(join(projectPath, "README.md"), "utf8"), initialReadme);
  const diagnostics = await invoke<{ content: string; hasMore: boolean }>(endpoint, sessionId, "read_host_diagnostics", { cursor: null });
  writeFileSync(join(temporary, "agent-timing.log"), diagnostics.content.split("\n").filter(line => line.includes("agentTiming")).join("\n"));
  writeFileSync(join(temporary, "result.json"), JSON.stringify({ timingLog: join(temporary, "agent-timing.log"), timingLogHasMore: diagnostics.hasMore, boundary: "isolated native Tauri IPC and real Codex; queue and owned Host stop/restart", identifier, projectId: project.id, sessionId: first.session.id, turnIds: ids, hostLossRunningId: lossRunningId, hostLossPendingId: lossPendingId, observations: join(temporary, "observations.json"), limitations: "Does not prove UI, arbitrary crash modes, failure/retry, warmup or graceful application exit cleanup." }, null, 2));
  process.stdout.write(`Result: ${join(temporary, "result.json")}\n`);
} finally {
  await saveDiagnostics("final");
  stopOwned();
}
function gitStatus() {
  const result = spawnSync("git", ["status", "--porcelain"], { cwd: projectPath, encoding: "utf8" });
  if (result.status !== 0) throw new Error(`Temporary Git status: ${result.stderr}`);
  return result.stdout.trim();
}
