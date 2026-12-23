#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import { isolateCodexAuthentication } from "./native-facts-material.ts";
import { verifyAgentNativeFacts } from "./verify-agent-native-facts.ts";
import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { Change } from "../../apps/desktop/src/types/change.ts";
import type { ChangeQueryPage } from "../../apps/desktop/src/types/changeQuery.ts";
import type { HistoryEvent, HistoryPage, HistoryNodePage, HistoryStepPage } from "../../apps/desktop/src/types/history.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { AgentConnectorUpdateState, AgentConnectorStatus, AgentMetadataCache, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";
import errorCatalog from "../../contracts/errors/catalog.json" with { type: "json" };
import assert from "node:assert/strict";
import { selectNativeCodexAccount, startNativeTurn, evaluate, reloadNativeDocument, invoke, session, safeText, waitPreparation, webdriver } from "./native-webdriver.ts";
import { verifyChatDraftHistory, verifyDraftContinuation, verifyPreparation } from "./native-history-continuation.ts";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { verifyNativeNode, registerNativePreview } from "./native-resource-receipt.ts";
import { installVerifiedAgentConnector, seedNativeCodexConnector } from "./agentConnectorInstall.ts";
import { prepareResourceFromHost } from '../fixtures/native/resource-owner.ts';
import { stopResource } from '@sdable/service-runtime/process-group';
import type { ResourceContext } from '@sdable/service-runtime/resource-types';
import { inspectNativeBundleResources, prepareNativePackagedApp } from "./native-packaged-app.ts";

if (process.env.SDABLE_CHANGE_HISTORY_NATIVE !== "1" && process.env.SDABLE_AGENT_NATIVE_FACTS !== "1") {
  throw new Error("Set SDABLE_CHANGE_HISTORY_NATIVE=1 to run the isolated native Provider test");
}
delete process.env.SDABLE_NATIVE_ACCEPTANCE;
const nativeDriverSocket = process.env.SDABLE_NATIVE_CUA_SOCKET;
assert.ok(nativeDriverSocket, "Run native acceptance through the Host-owned Cua socket");

const nativeMode = process.env.SDABLE_AGENT_NATIVE_FACTS === "1" ? "facts" : process.env.SDABLE_HISTORY_NATIVE_MODE ?? "provider";
assert.ok(nativeMode === "local" || nativeMode === "provider" || nativeMode === "facts", "Unknown history native test mode");
const localOnly = nativeMode === "local";
const root = resolve(import.meta.dirname, "../..");
const provider = join(root, productMaterialFromEnvironment("preview-tauri", process.env, root).paths.stage!, "preview-tauri/provider.mjs");
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-history-native-")));
process.stdout.write(`SDABLE_NATIVE_TEMPORARY=${temporary}\n`);
function setPhase(phase: string) { writeFileSync(join(temporary, "current-phase.txt"), `${phase}\n`); }
setPhase("prepare");
const attemptId = `change-history-${randomUUID()}`;
const instanceKey = `${attemptId}::tauri`;
// Retries can opt into a previously built isolated test bundle. Each attempt
// still has its own project, control lease, evidence and native driver.
const prepared = process.env.SDABLE_HISTORY_NATIVE_PREPARED;
const buildRoot = prepared ? realpathSync(prepared) : temporary;
const identifier: string = prepared ? JSON.parse(readFileSync(join(buildRoot, "tauri.conf.json"), "utf8")).identifier
  : "com.sdable.desktop.historytest." + randomUUID().replaceAll("-", "");
assert.match(identifier, /^com\.sdable\.desktop\.historytest\.[a-f0-9]{32}$/);
const source = join(buildRoot, "source");
const cargoTarget = join(temporary, "cargo-target");
let bundledExecutable: string;
const projectPath = join(temporary, "project");
const configPath = join(temporary, "tauri.conf.json");
const requestBase = { runtimeRoot: temporary, instanceKey };
verifyNativeNode();
let resourceContext: ResourceContext | undefined;

function shellQuote(value: string) { return `'${String(value).replaceAll("'", "'\\''")}'`; }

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
    cwd: root, input: JSON.stringify({ ...request, nativeDriverSocket }), encoding: "utf8", timeout,
  });
  if (call.status !== 0) throw new Error(`${action}: ${call.stderr || `exit ${call.status}`}`);
  return JSON.parse(call.stdout).result;
}

async function identity(endpoint: string, sessionId: string) {
  const result = await evaluate<{ identifier: string; appData: string }>(endpoint, sessionId,
    "return {identifier: await window.__TAURI__.app.getIdentifier(), appData: await window.__TAURI__.path.appDataDir()};");
  assert.equal(result.identifier, identifier, "Tauri merged config did not isolate the application identifier");
  assert.ok(result.appData.replace(/\/$/, "").endsWith(`/${identifier}`), `unexpected AppData directory: ${result.appData}`);
  assert.ok(!result.appData.includes("/com.sdable.desktop/"), "default AppData must never be used");
  return result;
}

// The isolated test bundle can lack the desktop driver's production bundle
// identity. Its own WebDriver can still capture the verified native WebView.
async function captureNativeView(endpoint: string, id: string, outputPath: string, controlLease: string) {
  await identity(endpoint, id);
  try {
    const captured = providerCall("computer", { ...requestBase, resourceContext, action: "screenshot",
      outputPath, includeWindowState: true, controlLease, inputMode: "background" });
    return { source: "desktop", captured };
  } catch (error) {
    if (!(error instanceof Error) || !error.message.startsWith("computer: Error: Cua bundle_identity unavailable")) throw error;
    const png = Buffer.from(await webdriver<string>(endpoint, `/session/${id}/screenshot`), "base64");
    assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
    assert.ok(width > 0 && height > 0);
    writeFileSync(outputPath, png);
    return { source: "native-webview", width, height, desktopCaptureUnavailable: safeText(error.message.split("\n")[0]) };
  }
}

type NativeHistoryView = {
  theme: string; width: number; historyWidth: number; axisWidth: string; axisBackground: string;
  cards: Array<{ id: string | null; borders: string[]; borderStyle: string; padding: string[]; text: string }>;
};

async function observeHistory(endpoint: string, id: string, project: Project, title: string, changeId: string, actionId: string, expectAction = true) {
  setPhase("native-history-view");
  async function waitFor(script: string, args: unknown[], label: string) {
    setPhase("native-history-view: " + label);
    await playwrightExpect.poll(() => evaluate<boolean>(endpoint, id, script, args),
      { timeout: 60_000, intervals: [150], message: "Native history view did not reach " + label }).toBeTruthy();
  }
  await invoke(endpoint, id, "set_global_setup_guide_completed", { completed: true });
  await reloadNativeDocument(endpoint, id);
  await waitFor(`const item = [...document.querySelectorAll('.project-item')].find(node => node.querySelector('small')?.textContent === arguments[0]); if (!item) return false; item.click(); return true;`, [project.sourcePath], "Project entry");
  await waitFor(`const board = document.querySelector('.desk-rail [data-section="ship"]');
    if (!board || board.disabled || document.querySelector('.project-opening-dialog')) return false;
    if (board.getAttribute('aria-current') !== 'page') board.click();
    return true;`, [], "Delivery board");
  await waitFor(`const title = [...document.querySelectorAll('.board-card__title')].find(node => node.textContent === arguments[0]); const item = title?.closest('button'); if (!item) return false; item.click(); return true;`, [title], "Change Detail");
  await waitFor(`const tab = document.getElementById(arguments[0] + '-tab-history'); if (!tab) return false; tab.click(); return true;`, [changeId], "History tab");
  await waitFor(`return [...document.querySelectorAll('[data-node-id]')].some(node => node.dataset.nodeId === arguments[0]);`, [actionId], "real projected action");
  const views: NativeHistoryView[] = [];
  const captures: string[] = [];
  for (const [width, theme] of [[1440, "light"], [1440, "dark"], [1024, "light"], [1024, "dark"]] as const) {
    setPhase(`resize-${width}-${theme}`);
    await evaluate(endpoint, id, `
      const api = window.__TAURI__.window;
      await api.getCurrentWindow().setSize(new api.LogicalSize(arguments[0], 900));
      const oldValue = localStorage.getItem('sdable.theme');
      localStorage.setItem('sdable.theme', arguments[1]);
      window.dispatchEvent(new StorageEvent('storage', { key: 'sdable.theme', oldValue, newValue: arguments[1], storageArea: localStorage }));
      return true;
    `, [width, theme]);
    // A background WebView can suspend animation frames. Wait for the actual
    // window and theme state before measuring the rendered history.
    await waitFor(`return window.innerWidth === arguments[0] && document.documentElement.dataset.theme === arguments[1];`,
      [width, theme], `${width}px ${theme}`);
    const view = await evaluate<NativeHistoryView>(endpoint, id, `
      const history = document.querySelector('.execution-decisions');
      const track = history.querySelector('.execution-decisions__track');
      const target = [...track.querySelectorAll('.execution-decisions__event')].find(node => node.dataset.nodeId === arguments[0]);
      const axis = getComputedStyle(target, '::before');
      return { theme: document.documentElement.dataset.theme, width: innerWidth, historyWidth: history.getBoundingClientRect().width,
        axisWidth: axis.width, axisBackground: axis.backgroundColor,
        cards: [...track.querySelectorAll('.execution-decisions__card')].map(card => { const style = getComputedStyle(card); return {
          id: card.closest('[data-node-id]').dataset.nodeId,
          borders: [style.borderTopWidth, style.borderRightWidth, style.borderBottomWidth, style.borderLeftWidth], borderStyle: style.borderStyle,
          padding: [style.paddingTop, style.paddingRight, style.paddingBottom, style.paddingLeft], text: card.textContent,
        }; }) };
    `, [actionId]);
    assert.equal(view.theme, theme);
    assert.equal(view.axisWidth, "1px");
    assert.notEqual(view.axisBackground, "rgba(0, 0, 0, 0)");
    assert.ok(view.cards.length > 0);
    for (const card of view.cards) {
      assert.deepEqual(card.borders, ["1px", "1px", "1px", "1px"]);
      assert.equal(card.borderStyle, "solid");
      const padding = view.historyWidth <= 720 ? "12px" : "16px";
      assert.deepEqual(card.padding, [padding, padding, padding, padding]);
    }
    const actionCard = view.cards.find(card => card.id === actionId);
    assert.ok(actionCard);
    if (expectAction) assert.match(actionCard.text, /实际耗时|Actual duration/);
    const path = join(temporary, `history-${width}-${theme}.png`);
    setPhase(`capture-${width}-${theme}`);
    const captured = await captureNativeView(endpoint, id, path, `history-${attemptId}`);
    writeFileSync(join(temporary, `history-${width}-${theme}.json`), JSON.stringify({ view, captured }, null, 2));
    captures.push(path);
    views.push(view);
  }
  await evaluate(endpoint, id, `const node = [...document.querySelectorAll('[data-node-id]')].find(node => node.dataset.nodeId === arguments[0]); const toggle = node.querySelector('.execution-decisions__toggle'); toggle.focus(); toggle.click(); return true;`, [actionId]);
  await waitFor(`const node = [...document.querySelectorAll('[data-node-id]')].find(node => node.dataset.nodeId === arguments[0]);
    return Boolean(node?.querySelector('.execution-decisions__record-body') &&
      (!arguments[1] || node.querySelector('.execution-decisions__steps [data-step-id]')));`, [actionId, expectAction], "source detail and recorded steps");
  const detail = await evaluate<{ expanded: boolean; focused: boolean; steps: number; source: string }>(endpoint, id, `
    const node = [...document.querySelectorAll('[data-node-id]')].find(node => node.dataset.nodeId === arguments[0]);
    const toggle = node.querySelector('.execution-decisions__toggle');
    return { expanded: toggle.getAttribute('aria-expanded') === 'true', focused: document.activeElement === toggle,
      steps: node.querySelectorAll('.execution-decisions__steps [data-step-id]').length, source: node.querySelector('.execution-decisions__record-body').textContent };
  `, [actionId]);
  assert.ok(detail.expanded && detail.focused);
  if (expectAction) assert.ok(detail.steps > 0);
  else assert.ok(detail.source.includes(title), "Creation details must show the original draft title");
  return { boundary: "Real native Detail with production IPC, preference input, actual window resizing and source reading", views, captures, detail };
}

let started = false;
async function verifyStaleCursor(endpoint: string, sessionId: string, project: Project, created: Change, history: HistoryPage) {
  const versionFailure = await evaluate<{ code: number; message: string; module: string | null; scenario: string | null } | null>(endpoint, sessionId, `
    try {
      await window.__TAURI_INTERNALS__.invoke('get_change_history', {
        projectId: arguments[0], changeId: arguments[1],
        query: { limit: 30, cursor: { projectId: arguments[0], changeId: arguments[1], historyVersion: arguments[2], afterSequence: 0 } },
      });
      return null;
    } catch (error) {
      return { code: error.code, message: error.message,
        module: error.data?.module ?? null, scenario: error.data?.scenario ?? null };
    }
  `, [project.id, created.id, history.historyVersion + 1]);
  assert.ok(versionFailure, "Host accepted a cursor from another history version");
  assert.equal(versionFailure.code, errorCatalog.historyVersionChanged.code, "Core failure identity was lost at the Host boundary");
  const recoveredHistory = await invoke<HistoryPage>(endpoint, sessionId, "get_change_history", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  assert.deepEqual(recoveredHistory, history, "Failed read or retry mutated the historical projection");
  return versionFailure;
}

let isolatedAuth: ReturnType<typeof isolateCodexAuthentication> | undefined;
try {
  if (nativeMode === "facts") {
    isolatedAuth = isolateCodexAuthentication(temporary);
    assert.ok(process.env.SDABLE_CODEX_EXECUTABLE, "Pass the approved current Codex executable");
  }
  if (prepared) {
    setPhase("prepared-native-resources");
    const manifest = JSON.parse(readFileSync(join(buildRoot, "bundle-resources.json"), "utf8"));
    bundledExecutable = realpathSync(manifest.executable);
    assert.equal(bundledExecutable, join(buildRoot, "cargo-target/debug/bundle/macos/Sdable History Native Test.app/Contents/MacOS/sdable-desktop"));
    const sha256 = createHash("sha256").update(readFileSync(bundledExecutable)).digest("hex");
    assert.equal(sha256, process.env.SDABLE_HISTORY_NATIVE_SHA256, "Prepared native executable does not match its pinned digest");
    inspectNativeBundleResources(bundledExecutable, temporary);
    writeFileSync(join(temporary, "prepared.json"), JSON.stringify({ buildRoot, identifier, sha256 }));
  } else bundledExecutable = await prepareNativePackagedApp({
    root, temporary, source, cargoTarget, configPath, identifier,
    productName: "Sdable History Native Test", phase: setPhase,
  });
  const mkdir = spawnSync("mkdir", ["-p", projectPath]);
  if (mkdir.status !== 0) throw new Error("Could not create temporary project");
  git("init", "-b", "main");
  writeFileSync(join(projectPath, "README.md"), "# Isolated history test\n");
  git("add", "README.md");
  git("-c", "user.name=Sdable Native Test", "-c", "user.email=native-test@invalid.example", "commit", "-m", "Initial fixture");

  async function start(phase = "native-start") {
    setPhase(phase);
    resourceContext = prepareResourceFromHost({
      runtimeRoot: temporary, workspace: source, attemptId, serviceId: 'tauri',
      resourceHostPath: bundledExecutable,
    }).context;
    registerNativePreview({ ...requestBase, resourceContext });
    const request = {
      ...requestBase, resourceContext, worktreePath: source, workingDirectory: ".",
      startCommand: shellQuote(bundledExecutable),
      environment: { VITE_SDABLE_TEST_AUTOMATION: "1", ...(isolatedAuth ? {
        CODEX_HOME: isolatedAuth.directory,
        PATH: `${resolve(process.env.SDABLE_CODEX_EXECUTABLE!, "..")}:${process.env.PATH ?? "/usr/bin:/bin"}`,
      } : {}) }, timeoutSeconds: 240,
      webdriverPort: await port(), frontendPort: await port(),
      windowTitle: "Sdable History Native Test",
    };
    const lifecycle = providerCall("start", request, 300_000);
    started = true;
    assert.ok(lifecycle.endpoint && lifecycle.nativeSurfaceRef);
    return lifecycle.endpoint;
  }

  let endpoint = await start();
  let sessionId = await session(endpoint);
  const app = await identity(endpoint, sessionId);
  process.stdout.write(`${JSON.stringify({ phase: "isolated-native-ready", identifier, appData: app.appData, temporary })}\n`);
  await waitPreparation(endpoint, sessionId);
  const diagnostics = await invoke<StartupDiagnostic[]>(endpoint, sessionId, "get_startup_diagnostics");
  assert.deepEqual(diagnostics, [], "isolated native Host did not initialize cleanly");
  const project = await invoke<Project>(endpoint, sessionId, "register_project", { sourcePath: projectPath, consentConfirmed: true });
  assert.ok(project.id, `register_project returned no Project identity: ${JSON.stringify(Object.keys(project ?? {}))}`);
  assert.equal(realpathSync(project.sourcePath), realpathSync(projectPath));
  assert.ok(project.managementPath.startsWith(app.appData), "Project management store escaped the isolated profile");
  assert.ok(realpathSync(project.sdablePath).startsWith(realpathSync(projectPath)), "Project data escaped the temporary Git project");
  setPhase("project-preparation");
  await waitPreparation(endpoint, sessionId, "get_project_preparation", { projectId: project.id });
  if (localOnly) {
    const title = `Local native history ${randomUUID().slice(0, 8)}`;
    const commandId = randomUUID();
    const created = await invoke<Change>(endpoint, sessionId, "create_change", {
      projectId: project.id, title, commandId,
      description: "Explicit isolated local history test input. No Definition confirmation or Accept.", outputLocale: "en-US",
    });
    assert.equal(created.stage, "Draft");
    const args = {projectId:project.id,changeId:created.id,query:{limit:30,cursor:null}};
    const main = await invoke<HistoryNodePage>(endpoint, sessionId, "get_change_history_nodes", args);
    const raw = await invoke<HistoryPage>(endpoint, sessionId, "get_change_history", args);
    assert.equal(main.nextCursor, null);
    assert.equal(raw.nextCursor, null);
    assert.equal(main.items.length, 2);
    const node = main.items.find(item => item.content.kind === "event" && item.content.eventKind === "changeCreated");
    const creation = main.items.find(item => item.content.kind === "action" && item.content.key === "defineChange"
      && item.content.executionId === `draft-creation:${commandId}`);
    assert.ok(node && creation);
    assert.equal(creation.result, "succeeded");
    assert.equal(creation.stepCount, 7);
    assert.deepEqual(raw.items.map(item => item.kind), [
      "changeCreated", "actionStarted", ...Array(creation.stepCount).fill("actionStepRecorded"), "actionSettled",
    ]);
    assert.equal(node.anchorEventId, raw.items[0]!.eventId);
    assert.equal(creation.anchorEventId, raw.items.at(-1)!.eventId);
    await verifyStaleCursor(endpoint, sessionId, project, created, raw);
    const detailArgs = {projectId:project.id,changeId:created.id,eventId:node.anchorEventId,historyVersion:main.historyVersion};
    const detail = await invoke<HistoryEvent>(endpoint, sessionId, "get_change_history_detail", detailArgs);
    const nativeVisual = await observeHistory(endpoint, sessionId, project, title, created.id, node.id, false);
    assert.ok(resourceContext);assert.equal(stopResource(resourceContext),true);started=false;
    endpoint = await start("local-restart");sessionId=await session(endpoint);await identity(endpoint,sessionId);await waitPreparation(endpoint,sessionId);
    await invoke(endpoint,sessionId,"prepare_project",{projectId:project.id});
    await waitPreparation(endpoint,sessionId,"get_project_preparation",{projectId:project.id});
    const mainAfter = await invoke<HistoryNodePage>(endpoint,sessionId,"get_change_history_nodes",args);
    const rawAfter = await invoke<HistoryPage>(endpoint,sessionId,"get_change_history",args);
    const detailAfter = await invoke<HistoryEvent>(endpoint,sessionId,"get_change_history_detail",detailArgs);
    assert.deepEqual(mainAfter,main);assert.deepEqual(rawAfter,raw);assert.deepEqual(detailAfter,detail);
    const result = {boundary:"isolated packaged native App; production Change-created IPC, real Detail, themes and window widths; managed stop/restart readback; no Provider",identifier,appData:app.appData,temporaryProject:projectPath,changeId:created.id,node,nativeVisual,detailEqualAfterRestart:true};
    writeFileSync(join(temporary,"result.json"),JSON.stringify(result,null,2));
    process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary,"result.json")}\n`);
  } else {
  setPhase("agent-connection");
  seedNativeCodexConnector(app.appData);
  const connector = await invoke<AgentConnectorStatus>(endpoint, sessionId, "get_agent_connector_status", { adapter: "codex" });
  if (connector.state !== "ready") {
    setPhase("agent-connector-install");
    const installed = await installVerifiedAgentConnector("codex",
      async () => {
        const updates = await invoke<AgentConnectorUpdateState[]>(endpoint, sessionId, "check_agent_connector_updates", {}, 16 * 60_000);
        return updates;
      },
      confirmationToken => invoke<AgentConnectorStatus>(endpoint, sessionId, "install_agent_connector", { adapter: "codex", confirmationToken }, 16 * 60_000));
    process.stdout.write(`${JSON.stringify({ phase: "agent-connector-install", state: installed?.state ?? null, version: installed?.version ?? null })}\n`);
  }
  const readyConnector = await invoke<AgentConnectorStatus>(endpoint, sessionId, "get_agent_connector_status", { adapter: "codex" });
  assert.equal(readyConnector.state, "ready", "isolated Codex connector installation did not reach ready");
  async function preparedCatalog() {
    await selectNativeCodexAccount(endpoint, sessionId);
    await invoke(endpoint, sessionId, "prepare_agent_target", { adapter: "codex" }, 120_000);
    await invoke(endpoint, sessionId, "refresh_agent_models", { adapter: "codex" }, 120_000);
    let entry!: AgentMetadataCache["entries"][string];
    await playwrightExpect.poll(async () => {
      const catalog = await invoke<AgentMetadataCache>(endpoint, sessionId, "get_agent_catalog");
      const current = catalog.entries?.codex;
      if (!current?.runtimeFingerprint || !current.models?.length) return false;
      entry = current;
      return true;
    }, { timeout: 30_000, intervals: [1000], message: "Connected Codex model catalog unavailable" }).toBe(true);
    return entry;
  }
  const entry = await preparedCatalog();
  const model = entry.models.find(item => item.isDefault) ?? entry.models[0]!;
  const intents = await invoke<IntentProjection>(endpoint, sessionId, "get_agent_intents");
  const selection = { agent: "codex", model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null, managedExecutionPermission: "requestApproval" };
  await invoke(endpoint, sessionId, "save_agent_intents", {
    expectedRevision: intents.configuration.revision,
    configuration: { defaultSelections: [selection], intents: {} },
  });

  if (nativeMode === "facts") {
    writeFileSync(join(temporary, "agent-runtime.json"), JSON.stringify({ runtimeFingerprint: entry.runtimeFingerprint, model: model.id, connector: readyConnector }, null, 2));
    const result = await verifyAgentNativeFacts({ endpoint, webSessionId: sessionId, project, temporary, selection,
      phase: setPhase,
      restart: async () => {
        assert.ok(resourceContext); assert.equal(stopResource(resourceContext), true); started = false;
        return start("facts-restart");
      },
      checkIdentity: identity,
      capture: name => captureNativeView(endpoint, sessionId, join(temporary, `${name}.png`), `facts-${attemptId}`),
    });
    writeFileSync(join(temporary, "result.json"), JSON.stringify(result, null, 2));
    process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "result.json")}\n`);
  } else {
  const title = `Native history ${randomUUID().slice(0, 8)}`;
  const creationId = randomUUID();
  const created = await invoke<Change>(endpoint, sessionId, "create_change", {
    projectId: project.id, title, commandId: creationId,
    description: "Isolated history projection test input. No Definition or execution is authorized.",
    outputLocale: "en-US",
  });
  assert.equal(created.stage, "Draft");
  const beforeAgent = await invoke<HistoryNodePage>(endpoint, sessionId, "get_change_history_nodes", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  assert.equal(beforeAgent.nextCursor, null);
  setPhase("agent-turn");
  const turnId = randomUUID();
  const turn = await startNativeTurn(endpoint, sessionId, {
    projectId: project.id, sessionSpace: "changes", subject: { kind: "change", changeId: created.id },
    trigger: "changeNewSession", adapter: "codex", model: model.id,
    reasoningEffort: selection.reasoningEffort, serviceTier: null,
    content: "This is an isolated native history test. Call sdable_get_openspec_definition_instructions exactly once to prepare the current Draft's Definition instructions, then summarize what the tool returned and end the Turn. This authorizes preparation only. Read and transmit only this temporary Project context, its managed Definition worktree, and the built-in instructions returned by this tool; do not access other user projects or the Harness source checkout. Do not write a Definition review, confirm Definition, run or Accept the Change, edit project source, or invoke terminal tools.",
    images: [], outputLocale: "en-US", permissionMode: "requestApproval",
    turnId, messageSource: "composer", messageTitle: null,
  });
  assert.equal(turn.turn?.id, turnId);
  assert.equal(turn.turn?.status, "completed", "Provider Turn did not settle before restart");
  setPhase("agent-preparation-receipt");
  const preparation = await verifyPreparation(endpoint, sessionId, turn.turn);
  const turnsBefore = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: turn.session.id });
  assert.deepEqual(turnsBefore.map(item => [item.id, item.status]), [[turnId, "completed"]]);
  const page = await invoke<ChangeQueryPage>(endpoint, sessionId, "query_changes", {
    projectId: project.id, query: { limit: 50 },
  });
  const afterAgent = page.items.find(item => item.change?.id === created.id)?.change;
  assert.ok(afterAgent);
  assert.equal(afterAgent.stage, "Draft", "Preparation must not approve or run the Change");
  assert.equal(afterAgent.revision, created.revision);
  const history = await invoke<HistoryPage>(endpoint, sessionId, "get_change_history", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  assert.equal(history.nextCursor, null, "This bounded one-Turn test exceeded its admitted history window");
  const kinds = new Set(history.items.map(item => item.kind));
  for (const kind of ["changeCreated", "actionStarted", "actionStepRecorded", "actionSettled"]) assert.ok(kinds.has(kind), `Real Agent path did not produce ${kind}`);
  assert.ok(!kinds.has("definitionConfirmed") && !kinds.has("acceptRequested"));
  const main = await invoke<HistoryNodePage>(endpoint, sessionId, "get_change_history_nodes", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  // Preparing a revision records a Turn receipt. It must not create or settle a
  // second Define Change action without a proposal and Human confirmation.
  assert.deepEqual(main.items, beforeAgent.items, "Preparation changed the Draft timeline");
  const action = main.items.find(node => node.content.kind === "action" && node.content.key === "defineChange"
    && node.content.executionId === `draft-creation:${creationId}` && node.endRecorded);
  assert.ok(action, "Missing creation action for this exact Draft command");
  assert.equal(action.result, "succeeded");
  assert.equal(action.stepCount, 7);
  assert.equal(action.timeKind, "longRunning");
  assert.equal(action.lane, "system");
  assert.ok(action.endAtMs !== null && action.durationMs !== null);
  const steps = await invoke<HistoryStepPage>(endpoint, sessionId, "get_change_history_steps", {
    projectId: project.id, changeId: created.id, query: { historyVersion: main.historyVersion, nodeId: action.id, limit: 100, cursor: null },
  });
  assert.equal(steps.items.length, action.stepCount);
  assert.equal(steps.nextCursor, null);
  assert.ok(!main.items.some(node => node.content.kind === "action" && node.content.key === "agentTurn"), "Normal Agent Turn must remain available only in raw history");
  const event = history.items.find(item => item.eventId === action.anchorEventId);
  assert.ok(event, "Projected action anchor must identify a real source event");
  const versionFailure = await verifyStaleCursor(endpoint, sessionId, project, created, history);
  const nativeVisual = await observeHistory(endpoint, sessionId, project, title, created.id, action.id);
  const detail = await invoke<HistoryEvent & { summary?: { eventId?: string } }>(endpoint, sessionId, "get_change_history_detail", {
    projectId: project.id, changeId: created.id, eventId: event.eventId,
    historyVersion: history.historyVersion,
  });
  assert.equal(detail.summary?.eventId ?? detail.eventId, event.eventId);

  const draftTitle = `Native conversation ${randomUUID()}`;
  setPhase("agent-create-draft");
  const draftTurnId = randomUUID();
  const draftTurn = await startNativeTurn(endpoint, sessionId, {
    projectId: project.id, sessionSpace: "changes", subject: null,
    trigger: "changesNewSession", adapter: "codex", model: model.id,
    reasoningEffort: selection.reasoningEffort, serviceTier: null,
    content: `Create exactly one simple Draft Change using sdable_create_change. Exact title: ${draftTitle}. Description: Isolated current Project conversation. Do not edit files, run a Change, or Accept anything.`,
    images: [], outputLocale: "en-US", permissionMode: "requestApproval",
    turnId: draftTurnId, messageSource: "composer", messageTitle: null,
  });
  assert.equal(draftTurn.turn?.status, "completed");
  assert.ok(draftTurn.session.providerSessionId && draftTurn.session.providerWorkspace);
  const drafts = await invoke<ChangeQueryPage>(endpoint, sessionId, "query_changes", { projectId: project.id, query: { limit: 50 } });
  const firstDraft = drafts.items.find(item => item.change?.title === draftTitle)?.change;
  assert.equal(firstDraft?.stage, "Draft");
  const draftHistory = await verifyChatDraftHistory(endpoint, sessionId, project.id, firstDraft.id);

  assert.ok(resourceContext, 'Native Preview Host resource ticket is missing');
  assert.equal(stopResource(resourceContext), true);
  started = false;
  endpoint = await start("restart-native-start");
  sessionId = await session(endpoint);
  await identity(endpoint, sessionId);
  await waitPreparation(endpoint, sessionId);
  setPhase("restart-readback");
  const projectsAfter = await invoke<Project[]>(endpoint, sessionId, "list_projects");
  assert.ok(projectsAfter.some(item => item.id === project.id));
  await invoke(endpoint, sessionId, "prepare_project", { projectId: project.id });
  const preparationAfter = await waitPreparation(endpoint, sessionId, "get_project_preparation", { projectId: project.id });
  const pageAfter = await invoke<ChangeQueryPage>(endpoint, sessionId, "query_changes", { projectId: project.id, query: { limit: 50 } });
  const createdAfter = pageAfter.items.find(item => item.change?.id === created.id)?.change;
  assert.ok(createdAfter);
  assert.equal(createdAfter.stage, "Draft", "restart must not auto-run the Change");
  assert.equal(createdAfter.revision, created.revision);
  const turnsAfter = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: turn.session.id });
  assert.deepEqual(turnsAfter.map(item => [item.id, item.status]), [[turnId, "completed"]], "restart must not dispatch a new Turn");
  const historyAfter = await invoke<HistoryPage>(endpoint, sessionId, "get_change_history", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  assert.equal(historyAfter.historyVersion, history.historyVersion);
  assert.deepEqual(historyAfter.items.map(item => item.kind), history.items.map(item => item.kind), "restart must not append an automatic event");
  const mainAfter = await invoke<HistoryNodePage>(endpoint, sessionId, "get_change_history_nodes", {
    projectId: project.id, changeId: created.id, query: { limit: 100, cursor: null },
  });
  assert.deepEqual(mainAfter.items, main.items, "restart must preserve the read-only projection of the same facts");
  assert.deepEqual(historyAfter.items.map(item => [item.eventId, item.sequence]), history.items.map(item => [item.eventId, item.sequence]));
  const detailAfter = await invoke<HistoryEvent>(endpoint, sessionId, "get_change_history_detail", {
    projectId: project.id, changeId: created.id, eventId: event.eventId,
    historyVersion: historyAfter.historyVersion,
  });
  assert.deepEqual(detailAfter, detail);
  assert.deepEqual(await verifyPreparation(endpoint, sessionId, turnsAfter[0]!), preparation);
  assert.deepEqual(await verifyChatDraftHistory(endpoint, sessionId, project.id, firstDraft.id), draftHistory);
  const restoredCatalog = await preparedCatalog();
  assert.ok(restoredCatalog.models.some(item => item.id === model.id), "Original model unavailable after restart");
  setPhase("agent-continue-draft");
  const continuation = await verifyDraftContinuation(endpoint, sessionId, {
    projectId: project.id, firstDraftId: firstDraft.id, draftTitle, draftSession: draftTurn.session, draftTurnId,
    model: model.id, reasoningEffort: selection.reasoningEffort,
  });

  const result = {
    observedAt: new Date().toISOString(),
    boundary: "isolated native Wry IPC, real Codex ACP Turn and ToolGateway, managed process stop/restart",
    identifier, appData: app.appData, temporaryProject: projectPath,
    projectId: project.id, sessionId: turn.session.id, turnId,
    provider: "codex", providerVersion: entry.version, model: model.id,
    changeId: created.id, stageBefore: created.stage, stageAfter: createdAfter.stage,
    revisionBefore: created.revision, revisionAfter: createdAfter.revision,
    eventId: event.eventId, historyVersion: history.historyVersion,
    testInput: "Host-created isolated Draft; preparation only, no Human Definition confirmation or Accept",
    projectedAction: action, preparation, chatDraftEventId: draftHistory.raw.items[0]!.eventId,
    versionFailure, nativeVisual, continuation,
    eventSequenceBefore: history.items.map(item => [item.eventId, item.sequence]),
    eventSequenceAfter: historyAfter.items.map(item => [item.eventId, item.sequence]),
    turnIdentityBefore: turnsBefore.map(item => [item.id, item.status]),
    turnIdentityAfter: turnsAfter.map(item => [item.id, item.status]),
    detailEqualAfterRestart: true, projectPreparationAfterRestart: preparationAfter.status, startupDiagnostics: diagnostics,
  };
  writeFileSync(join(temporary, "result.json"), JSON.stringify(result, null, 2));
  process.stdout.write(`${JSON.stringify({ ...result, evidencePath: join(temporary, "result.json") }, null, 2)}\n`);
  process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "result.json")}\n`);
  }
  }
} catch (error) {
  const log = join(temporary, "attempts", instanceKey, "runtime.log");
  writeFileSync(join(temporary, "failure.json"), JSON.stringify({ error: safeText(error), stack: safeText(error instanceof Error ? error.stack : error), phase: readFileSync(join(temporary, "current-phase.txt"), "utf8").trim(), runtimeLog: log, temporary }, null, 2));
  process.stderr.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "failure.json")}\nSDABLE_NATIVE_REASON=${safeText(error)}\n`);
  throw error;
} finally {
  try {
    if (started) {
      assert.ok(resourceContext, 'Native Preview Host resource ticket is missing');
      assert.equal(stopResource(resourceContext), true);
    }
  } finally { isolatedAuth?.cleanup(); }
}
