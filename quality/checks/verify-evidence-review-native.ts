#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { ChangeQueryPage } from "../../apps/desktop/src/types/changeQuery.ts";
import type { EvidenceReviewDetail, EvidenceReviewPage } from "../../apps/desktop/src/types/evidenceReview.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { ProjectProjection } from "../../apps/desktop/src/types/projection.ts";
import type { AgentConnectorUpdateState, AgentConnectorStatus, AgentMetadataCache, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";
import { stopResource } from "@sdable/service-runtime/process-group";
import { buildNativeReviewFixture, seedNativeReviewFixture } from "../fixtures/native/evidence-review-native-fixture.ts";
import { prepareResourceFromHost } from "../fixtures/native/resource-owner.ts";
import { isRecord } from "../contracts/value.ts";
import { observeReviewUi, type ReviewNativeUi } from "./evidence-review-native-observations.ts";
import { prepareNativePackagedApp } from "./native-packaged-app.ts";
import { installVerifiedAgentConnector } from "./agentConnectorInstall.ts";
import { verifyNativeNode, registerNativePreview } from "./native-resource-receipt.ts";
import { evaluate, invoke, safeText, session, waitPreparation } from "./native-webdriver.ts";

assert.equal(process.env.SDABLE_EVIDENCE_REVIEW_NATIVE, "1", "Explicit native Review opt-in is required");
assert.equal(process.platform, "darwin");
delete process.env.SDABLE_NATIVE_ACCEPTANCE;
const nativeDriverSocket = process.env.SDABLE_NATIVE_CUA_SOCKET;
assert.ok(nativeDriverSocket, "Use the isolated Host-owned Cua entry");
const resourceDirectory = process.env.SDABLE_TEST_RESOURCE_DIR;
assert.ok(resourceDirectory && isAbsolute(resourceDirectory));
const controller = JSON.parse(readFileSync(join(resourceDirectory, "review-controller.json"), "utf8")) as {
  identifier: string; appData: string; pid: number; permissions: { accessibility: boolean; screenRecording: boolean };
};
assert.match(controller.identifier, /^com\.sdable\.desktop\.reviewcontrol\.[a-f0-9]{32}$/);
assert.equal(controller.pid, process.ppid, "Only the registered isolated Host may own this driver");
assert.deepEqual(controller.permissions, { accessibility: true, screenRecording: true });
const root = resolve(import.meta.dirname, "../..");
const targetSetting = process.env.SDABLE_EVIDENCE_REVIEW_NATIVE_TARGET;
assert.ok(targetSetting && isAbsolute(targetSetting) && existsSync(targetSetting), "Provide the reviewed existing Cargo cache; this driver does not start a cold target");
const cargoTarget = realpathSync(targetSetting);
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-review-native-")));
const source = join(temporary, "source");
const provider = join(root, productMaterialFromEnvironment("preview-tauri", process.env, root).paths.stage!, "preview-tauri/provider.mjs");
const projectPath = join(temporary, "project");
const identifier = `com.sdable.desktop.reviewtest.${randomUUID().replaceAll("-", "")}`;
const attemptId = `evidence-review-${randomUUID()}`;
const instanceKey = `${attemptId}::tauri`;
const requestBase = { runtimeRoot: temporary, instanceKey };
verifyNativeNode();
let resourceContext: ResourceContext | undefined;
process.stdout.write(`SDABLE_NATIVE_TEMPORARY=${temporary}\n`);
let phase = "prepare", started = false;
function setPhase(value: string) { phase = value; writeFileSync(join(temporary, "current-phase.txt"), `${value}\n`); }
function run(file: string, args: string[], cwd = projectPath) {
  const output = spawnSync(file, args, { cwd, encoding: "utf8", timeout: 60_000 });
  if (output.error || output.status !== 0) throw new Error(`${file}: ${output.error?.message ?? output.stderr}`);
  return output.stdout.trim();
}
function providerCall(action: string, request: Record<string, unknown>, timeout = 60_000): Record<string, unknown> {
  const output = spawnSync(process.execPath, [provider, action], {
    cwd: root, encoding: "utf8", input: JSON.stringify({ ...requestBase, ...request, resourceContext, nativeDriverSocket }), timeout, maxBuffer: 16 * 1024 * 1024,
  });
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
async function identity(endpoint: string, id: string) {
  const app = await evaluate<{ identifier: string; appData: string }>(endpoint, id, "return {identifier:await window.__TAURI__.app.getIdentifier(),appData:await window.__TAURI__.path.appDataDir()};");
  assert.equal(app.identifier, identifier);
  assert.notEqual(app.identifier, controller.identifier);
  assert.ok(app.appData.replace(/\/$/, "").endsWith(`/${identifier}`));
  assert.notEqual(realpathSync(app.appData), realpathSync(controller.appData));
  return app;
}

try {
  setPhase("fixture-build");
  const fixtureExecutable = buildNativeReviewFixture(root, join(temporary, "fixture-producer"), cargoTarget);
  const executable = await prepareNativePackagedApp({ root, temporary, source, cargoTarget,
    configPath: join(temporary, "tauri.conf.json"), identifier, productName: "Sdable Review Native Test", phase: setPhase });
  mkdirSync(projectPath);
  run("git", ["init", "-b", "main"]);
  writeFileSync(join(projectPath, "README.md"), "# Native proof review fixture\n");
  run("git", ["add", "README.md"]);
  run("git", ["-c", "user.name=Sdable Native Fixture", "-c", "user.email=native-fixture@invalid.example", "commit", "-m", "Initial fixture"]);
  const head = run("git", ["rev-parse", "HEAD"]);
  async function start(nextPhase: string) {
    setPhase(nextPhase);
    resourceContext = prepareResourceFromHost({ runtimeRoot: temporary, workspace: source,
      attemptId, serviceId: "tauri", resourceHostPath: executable }).context;
    registerNativePreview({ ...requestBase, resourceContext });
    started = true;
    const lifecycle = providerCall("start", { worktreePath: source, workingDirectory: ".", startCommand: shellQuote(executable),
      environment: { VITE_SDABLE_TEST_AUTOMATION: "1", SDABLE_EVIDENCE_REVIEW_NATIVE: "0" }, timeoutSeconds: 240,
      webdriverPort: await port(), frontendPort: await port(), windowTitle: "Sdable Review Native Test" }, 300_000);
    assert.equal(typeof lifecycle.endpoint, "string");
    const endpoint = lifecycle.endpoint as string;
    const id = await session(endpoint);
    const app = await identity(endpoint, id);
    await waitPreparation(endpoint, id);
    assert.deepEqual(await invoke<StartupDiagnostic[]>(endpoint, id, "get_startup_diagnostics"), []);
    await invoke(endpoint, id, "set_global_setup_guide_completed", { completed: true });
    await evaluate(endpoint, id, "localStorage.setItem('sdable.locale','en-US'); return true;");
    return { endpoint, id, app };
  }
  function stop() {
    assert.ok(resourceContext, "Native Preview Host resource ticket is missing");
    assert.equal(stopResource(resourceContext), true);
    started = false;
  }
  let native = await start("register-isolated-project");
  const project = await invoke<Project>(native.endpoint, native.id, "register_project", { sourcePath: projectPath, consentConfirmed: true });
  assert.equal(realpathSync(project.sourcePath), realpathSync(projectPath));
  assert.ok(realpathSync(project.managementPath).startsWith(`${realpathSync(native.app.appData)}/`));
  await invoke(native.endpoint, native.id, "prepare_project", { projectId: project.id });
  await waitPreparation(native.endpoint, native.id, "get_project_preparation", { projectId: project.id });
  setPhase("image-capable-model-prerequisite");
  let connector = await invoke<AgentConnectorStatus>(native.endpoint, native.id, "get_agent_connector_status", { adapter: "codex" });
  if (connector.state === "missing") {
    setPhase("isolated-connector-preparation");
    connector = await installVerifiedAgentConnector("codex",
      () => invoke<AgentConnectorUpdateState[]>(native.endpoint, native.id, "check_agent_connector_updates", {}, 16 * 60_000),
      confirmationToken => invoke<AgentConnectorStatus>(native.endpoint, native.id, "install_agent_connector", { adapter: "codex", confirmationToken }, 16 * 60_000));
    setPhase("image-capable-model-prerequisite");
  }
  assert.equal(connector.state, "ready", "The fresh isolated App must discover models through its own installed connector");
  await invoke(native.endpoint, native.id, "prepare_agent_target", { adapter: "codex" }, 120_000);
  await invoke(native.endpoint, native.id, "refresh_agent_models", { adapter: "codex" }, 120_000);
  let catalog: AgentMetadataCache | undefined;
  await playwrightExpect.poll(async () => {
    catalog = await invoke<AgentMetadataCache>(native.endpoint, native.id, "get_agent_catalog");
    if (catalog.entries.codex?.models?.length) return true;
    return false;
  }, { timeout: 30000, intervals: [1000] }).toBe(true);
  const models = catalog?.entries.codex?.models ?? [];
  const model = models.find(item => item.isDefault && item.inputModalities.includes("image")) ?? models.find(item => item.inputModalities.includes("image"));
  assert.ok(model, "An actually discovered image-capable model is required to exercise the production attachment UI");
  const selection = { agent: "codex", model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null, managedExecutionPermission: "requestApproval" };
  const intents = await invoke<IntentProjection>(native.endpoint, native.id, "get_agent_intents");
  await invoke(native.endpoint, native.id, "save_agent_intents", { expectedRevision: intents.configuration.revision, configuration: { defaultSelections: [selection], intents: {} } });
  const appData = native.app.appData;
  stop();
  setPhase("offline-current-owner-fixture");
  const fixture = seedNativeReviewFixture(fixtureExecutable, { project, temporary, appData, head, applicationStopped: true, selection });
  native = await start("fixture-native-readback");
  await invoke(native.endpoint, native.id, "prepare_project", { projectId: project.id });
  await waitPreparation(native.endpoint, native.id, "get_project_preparation", { projectId: project.id });
  const scope = { projectId: project.id, changeId: fixture.changeId };
  const projection = await invoke<unknown>(native.endpoint, native.id, "get_change_projection", scope);
  assert.ok(isRecord(projection) && isRecord(projection.change) && isRecord(projection.read), "A complete Change projection is required");
  assert.equal(projection.change.id, fixture.changeId);
  assert.equal(projection.change.projectId, project.id);
  assert.ok(isRecord(projection.read.attempt), "The fixture must expose its Bound Attempt");
  assert.equal(projection.read.attempt.id, projection.change.attemptId);
  assert.equal(projection.read.attempt.changeId, fixture.changeId);
  assert.equal(projection.read.attempt.projectId, project.id);
  assert.equal(projection.read.attempt.state, "Bound");
  const directory = await invoke<EvidenceReviewPage>(native.endpoint, native.id, "list_evidence_reviews", { ...scope, cursor: null });
  assert.equal(directory.reviews.length, 2);
  const reviewer = fixture.sessions.find(item => item.role === "reviewer")!;
  const failure = fixture.sessions.find(item => item.role === "failed")!;
  const expected = await invoke<EvidenceReviewDetail>(native.endpoint, native.id, "get_evidence_review", { ...scope, reviewSessionId: reviewer.id });
  const failed = await invoke<EvidenceReviewDetail>(native.endpoint, native.id, "get_evidence_review", { ...scope, reviewSessionId: failure.id });
  assert.equal(fixture.previewConfiguration, "unknown");
  assert.equal(expected.status, "changesRequested");
  assert.ok(expected.codebase);
  assert.equal(expected.codebase?.approved, false);
  assert.ok(expected.codebase.reason.includes("scoped code review requests an implementation change"));
  assert.deepEqual(expected.verdicts?.map(verdict => ({ key: verdict.requirementKey, approved: verdict.approved, feedback: verdict.evidenceFeedback })),
    [{ key: fixture.requirementKey, approved: false, feedback: [] }]);
  assert.ok(expected.verdicts);
  const firstVerdict = expected.verdicts[0];
  assert.ok(firstVerdict, "The frozen Requirement must have a recorded verdict");
  assert.ok(firstVerdict.reason.includes("independent native execution evidence"));
  assert.equal(expected.historicalBindingVerdicts, null);
  assert.equal(expected.applicability.state, "historical");
  assert.equal(failed.status, "failed");
  assert.equal(failed.codebase, null);
  assert.equal(failed.verdicts, null);
  assert.ok(failed.failureDiagnostic);
  assert.equal(expected.previewContext?.projectServices, null);
  assert.equal(expected.previewContext?.selection, null);
  const sessionProjection = await invoke<ProjectProjection>(native.endpoint, native.id, "get_project_projection", { projectId: project.id });
  const reviewerNavigation = sessionProjection.sessions.find(item => item.session.id === reviewer.id)?.evidenceReview;
  const failedNavigation = sessionProjection.sessions.find(item => item.session.id === failure.id)?.evidenceReview;
  assert.equal(reviewerNavigation?.requesterSessionId, fixture.sessions.find(item => item.role === "worker")?.id);
  assert.equal(reviewerNavigation?.status, "changesRequested");
  assert.equal(failedNavigation?.status, "failed");
  const turns = async () => Promise.all(fixture.sessions.map(async item => [item.id,
    (await invoke<AgentTurn[]>(native.endpoint, native.id, "list_agent_turns", { sessionId: item.id })).map(turn => [turn.id, turn.status])]));
  const turnsBefore = await turns();
  assert.deepEqual(turnsBefore, fixture.sessions.map(item => [item.id, [[item.turnId, "completed"]]]));
  const changeBefore = (await invoke<ChangeQueryPage>(native.endpoint, native.id, "query_changes", { projectId: project.id, query: { limit: 20 } })).items.find(item => item.change.id === fixture.changeId)!.change;
  const controlLease = `native-review-${randomUUID()}`;
  let inputCount = 0;
  const capture = (name: string) => {
    const result = providerCall("computer", { action: "screenshot", outputPath: join(temporary, name), includeWindowState: true, controlLease, inputMode: "background" });
    writeFileSync(join(temporary, `${name}.json`), JSON.stringify(result, null, 2));
    assert.ok(isRecord(result.targetObservation));
    assert.equal(typeof result.targetObservation.windowId, "number");
      return result;
  };
  const ui: ReviewNativeUi = { endpoint: native.endpoint, id: native.id, evidenceDirectory: temporary,
    screenshot: async name => { capture(name); },
    tool: async (name, args, guard) => {
      const captured = capture(`input-${++inputCount}-before.png`);
      assert.ok(isRecord(captured.targetObservation) && isRecord(captured.nativeState));
      guard?.(captured.nativeState);
      const nativeScope = providerCall("nativeScope", {});
      const result = providerCall("nativeTool", { nativeScope, controlLease, name,
        arguments: { ...args, pid: nativeScope.pid, window_id: captured.targetObservation.windowId } });
      writeFileSync(join(temporary, `input-${inputCount}-receipt.json`), JSON.stringify(result, null, 2));
      assert.notEqual(result.isError, true, `Cua ${name} was refused`);
    },
  };
  setPhase("native-ui-observation");
  const observations = await observeReviewUi(ui, fixture, projectPath, expected);
  assert.deepEqual(await turns(), turnsBefore, "Read-only UI must not dispatch a Provider Turn");
  const changeAfter = (await invoke<ChangeQueryPage>(native.endpoint, native.id, "query_changes", { projectId: project.id, query: { limit: 20 } })).items.find(item => item.change.id === fixture.changeId)!.change;
  assert.equal(changeAfter.stage, changeBefore.stage);
  assert.equal(changeAfter.revision, changeBefore.revision);
  stop();
  native = await start("review-restart-readback");
  await invoke(native.endpoint, native.id, "prepare_project", { projectId: project.id });
  await waitPreparation(native.endpoint, native.id, "get_project_preparation", { projectId: project.id });
  assert.deepEqual(await invoke(native.endpoint, native.id, "get_evidence_review", { ...scope, reviewSessionId: reviewer.id }), expected);
  assert.deepEqual(await turns(), turnsBefore);
  const report = { observedAt: new Date().toISOString(), boundary: "isolated real Tauri/Wry UI and production IPC using explicitly seeded current-owner records; no real Provider review", controller,
    identifier, appData, temporary, projectId: project.id, changeId: fixture.changeId, observations, sameResultAfterRestart: true, providerTurnsDispatched: 0,
    inputCount, model: model.id, fixture: fixture.boundary };
  writeFileSync(join(temporary, "result.json"), JSON.stringify(report, null, 2));
  process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "result.json")}\n`);
} catch (error) {
  writeFileSync(join(temporary, "failure.json"), JSON.stringify({ phase, message: safeText(error), controller, identifier, temporary }, null, 2));
  process.stderr.write(`SDABLE_NATIVE_EVIDENCE=${join(temporary, "failure.json")}\n`);
  throw error;
} finally {
  if (started) {
    assert.ok(resourceContext, "Native Preview Host resource ticket is missing");
    assert.equal(stopResource(resourceContext), true);
  }
}
