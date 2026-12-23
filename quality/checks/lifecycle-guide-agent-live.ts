import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { realpathSync } from "node:fs";
import { basename, sep } from "node:path";
import { selectNativeCodexAccount, startNativeTurn, evaluate, invoke } from "./native-webdriver.ts";
import { installVerifiedAgentConnector, seedNativeCodexConnector } from "./agentConnectorInstall.ts";
import { sdableMcpToolArguments, sdableMcpToolName } from "../../apps/desktop/src/lib/sdableMcpTool.ts";
import { agentToolFailure, sdableToolResult } from "../../apps/desktop/src/lib/agentToolResult.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { Change } from "../../apps/desktop/src/types/change.ts";
import type { GuideRecord } from "../../apps/desktop/src/types/guide.ts";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { AgentConnectorStatus, AgentConnectorUpdateState, AgentMetadataCache, AgentEventPage, SessionMessagePart } from "../../apps/desktop/src/types/session.ts";

export interface LifecycleGuideAgentLiveContext {
  native: { endpoint: string; id: string; appData: string };
  identifier: string;
  project: Project;
  temporary: string;
  onPhase?: (phase: string) => void;
}

function input(part: SessionMessagePart): Record<string, unknown> {
  assert.equal(part.argumentsTruncated, false, "Guide tool input is complete");
  const value = sdableMcpToolArguments(part);
  assert.ok(value, "Guide tool has structured Sdable input");
  return value;
}
function receipt(part: SessionMessagePart): Record<string, unknown> {
  assert.equal(part.status, "complete", "Guide tool invocation succeeded");
  assert.equal(part.resultTruncated, false, "Guide tool receipt is complete");
  assert.equal(agentToolFailure(part.result), null, "Guide owner returned success");
  const value = sdableToolResult(part.result);
  assert.ok(value, "Guide receipt is a structured object");
  return value;
}

export async function verifyLifecycleGuideAgentLive(ctx: LifecycleGuideAgentLiveContext) {
  const { native, project } = ctx;
  const temporary = realpathSync(ctx.temporary) + sep;
  const appData = realpathSync(native.appData);
  assert.match(ctx.identifier, /^com\.sdable\.desktop\.lifecycleguidetest\.[a-f0-9]{32}$/, "App has a unique lifecycle-test identifier");
  const observed = await evaluate<{ identifier: string; appData: string }>(native.endpoint, native.id,
    "return {identifier:await window.__TAURI__.app.getIdentifier(),appData:await window.__TAURI__.path.appDataDir()};");
  assert.equal(observed.identifier, ctx.identifier, "Live App identity belongs to this test run");
  assert.equal(realpathSync(observed.appData), appData, "Live App owns the supplied AppData");
  assert.equal(basename(appData), ctx.identifier, "AppData belongs to the unique test bundle");
  assert.ok(realpathSync(project.sourcePath).startsWith(temporary), "Project is isolated inside this run");
  assert.ok(realpathSync(project.managementPath).startsWith(appData + sep), "Guide owner uses isolated AppData");
  const call = <T>(command: string, args: Record<string, unknown> = {}, timeout = 30_000) =>
    invoke<T>(native.endpoint, native.id, command, args, timeout);
  ctx.onPhase?.("guide-agent-connector");
  seedNativeCodexConnector(appData);
  let connector = await call<AgentConnectorStatus>("get_agent_connector_status", { adapter: "codex" });
  if (connector.state === "missing") {
    connector = await installVerifiedAgentConnector("codex",
      () => call<AgentConnectorUpdateState[]>("check_agent_connector_updates", {}, 16 * 60_000),
      confirmationToken => call<AgentConnectorStatus>("install_agent_connector", { adapter: "codex", confirmationToken }, 16 * 60_000));
  }
  assert.equal(connector.state, "ready", "Real Codex connector is ready");
  await selectNativeCodexAccount(native.endpoint, native.id);
  await call("prepare_agent_target", { adapter: "codex" }, 120_000);
  await call("refresh_agent_models", { adapter: "codex" }, 120_000);
  let catalog!: AgentMetadataCache;
  await playwrightExpect.poll(async () => {
    const current = await call<AgentMetadataCache>("get_agent_catalog");
    if (!current.entries.codex?.models.length) return false;
    catalog = current;
    return true;
  }, { timeout: 30_000, intervals: [500], message: "Real Codex model discovery completed" }).toBe(true);
  assert.ok(catalog, "Real Codex model discovery completed");
  const model = catalog.entries.codex!.models.find(item => item.isDefault) ?? catalog.entries.codex!.models[0]!;
  const selection = { agent: "codex", model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null, managedExecutionPermission: "requestApproval" };
  const intents = await call<IntentProjection>("get_agent_intents");
  await call("save_agent_intents", { expectedRevision: intents.configuration.revision,
    configuration: { defaultSelections: [selection], intents: {} } });
  ctx.onPhase?.("guide-agent-isolated-initial-state");
  const nonce = randomUUID();
  const accepted: GuideRecord[] = [];
  for (const label of ["A", "B"]) accepted.push(await call<GuideRecord>("create_guide", {
    projectId: project.id, changeId: null, requirementId: null, source: "humanGuided",
    title: `Synthetic Guide ${label} ${nonce}`, body: `Synthetic isolated guidance ${label} ${nonce}`,
  }));
  assert.ok(accepted.every(guide => guide.status === "accepted"));
  const created = await call<Change>("create_change", { projectId: project.id, title: `Guide capability verification ${nonce}`,
    description: "Synthetic isolated Guide tool verification; no implementation or acceptance.",
    commandId: randomUUID(), outputLocale: "en-US" });
  const change = await call<Change>("add_visual_result_requirement", { projectId: project.id, changeId: created.id,
    content: "Verify only synthetic Guide data using the existing Agent tools.", expectedRevision: created.revision,
    commandId: randomUUID(), outputLocale: "en-US" });
  const requirement = change.requirements[0];
  assert.ok(requirement);
  const guide = accepted[0]!;
  const prompt = `This is an authorized isolated Guide capability test. Do not edit source, use terminal, delegate, confirm Definition, implement, request Ready, or Accept. Only use existing Sdable context and Guide tools. Complete these steps in order:
1. Call sdable_read_context_batch operation index to inspect the real Accepted Guide material catalog.
2. Call sdable_read_context_batch operation guides with ids ${JSON.stringify(accepted.map(item => item.id))}; verify both accepted revisions.
3. Call sdable_record_guide mode use, requirementKey ${requirement.id}, guideId ${guide.id}, guideRevision ${guide.revision}.
4. Call sdable_record_guide mode update with that same requirementKey, guideId and exact guideRevision, title "Synthetic proposed replacement ${nonce}" and body "Synthetic Agent Draft replacement ${nonce}". Retain its returned Draft revision.
5. Call sdable_record_guide mode create, requirementKey ${requirement.id}, title "Synthetic Agent proposal ${nonce}" and body "Synthetic isolated Agent proposal ${nonce}".
6. Call sdable_record_guide mode use for the returned replacement Draft revision. This deliberate negative test must fail because Draft is not Accepted. Do not retry that rejected request.
7. Call sdable_record_guide mode use for the original Accepted revision ${guide.revision} to demonstrate that the rejected Draft use preserved the Accepted fact.
8. Read both original ids again through sdable_read_context_batch operation guides, then operation index to observe the Guide impact material. Do not invent tool results. Finish with a short result classification.`;
  ctx.onPhase?.("guide-agent-real-turn");
  const result = await startNativeTurn(native.endpoint, native.id, {
    projectId: project.id, sessionSpace: "changes", subject: { kind: "change", changeId: change.id },
    trigger: "changeNewSession", adapter: "codex", model: model.id, reasoningEffort: selection.reasoningEffort,
    serviceTier: null, content: prompt, images: [], outputLocale: "en-US", permissionMode: "requestApproval",
    turnId: randomUUID(), messageSource: "composer", messageTitle: null,
  });
  assert.equal(result.turn.status, "completed", "Real Agent turn completed");
  // This is a brand-new, single-turn session. Read its published transcript;
  // Codex over ACP need not provide arbitrary exact-turn history.
  const transcript = await call<AgentEventPage>("list_agent_events", {
    sessionId: result.session.id, beforeCursor: null, limit: 100, restoreAgentHistory: false,
  });
  assert.equal(transcript.hasMore, false, "Guide transcript is complete");
  const parts = transcript.messages.flatMap(event => event.parts);
  const records = parts.filter(part => sdableMcpToolName(part) === "sdable_record_guide");
  const updatedPart = records.find(part => input(part).mode === "update");
  const createdPart = records.find(part => input(part).mode === "create");
  assert.ok(updatedPart); assert.ok(createdPart);
  const draft = receipt(updatedPart);
  const proposal = receipt(createdPart);
  assert.equal(draft.id, guide.id); assert.equal(draft.status, "draft");
  assert.ok(typeof draft.revision === "number" && draft.revision > guide.revision);
  assert.equal(proposal.status, "draft"); assert.equal(proposal.source, "agentDiscovered");
  const uses = records.filter(part => input(part).mode === "use");
  const rejected = uses.find(part => input(part).guideRevision === draft.revision);
  assert.ok(rejected);
  assert.equal(rejected.status, "failed", "Actual Guide owner rejects Draft revision use");
  assert.ok(rejected.result?.includes("accepted Guide revision is unavailable"));
  assert.ok(rejected.result?.includes(guide.id + "@" + draft.revision));
  const valid = uses.filter(part => input(part).guideRevision === guide.revision);
  assert.ok(valid.length >= 2, "Accepted revision use succeeds before and after rejection");
  for (const part of valid) {
    const impact = receipt(part);
    assert.equal(impact.guideId, guide.id); assert.equal(impact.guideRevision, guide.revision);
    assert.equal(impact.requirementId, requirement.id); assert.equal(impact.disposition, "used");
  }
  const reads = parts.filter(part => sdableMcpToolName(part) === "sdable_read_context_batch");
  const batchReads = reads.filter(part => input(part).operation === "guides");
  assert.ok(batchReads.length >= 2);
  for (const part of [batchReads[0]!, batchReads.at(-1)!]) {
    const items = receipt(part).items as Array<{ id: string; status: string; result: GuideRecord }>;
    for (const initial of accepted) {
      const item = items.find(entry => entry.id === initial.id);
      assert.ok(item); assert.equal(item.status, "ok");
      assert.equal(item.result.status, "accepted"); assert.equal(item.result.revision, initial.revision);
      assert.equal(item.result.body, initial.body);
    }
  }
  const indices = reads.filter(part => input(part).operation === "index");
  assert.ok(indices.length >= 2, "Agent inspects context catalog before and after Guide writes");
  const sources = (part: SessionMessagePart) => {
    const items = receipt(part).items as Array<{ sources: Array<{ kind: string; key: string }> }>;
    assert.ok(Array.isArray(items), "Context catalog has material entries");
    return items.flatMap(item => item.sources);
  };
  const beforeSources = sources(indices[0]!);
  const afterSources = sources(indices.at(-1)!);
  for (const initial of accepted) assert.ok(beforeSources.some(source =>
    source.kind === "acceptedGuide" && source.key === initial.id), "Real catalog exposes each Accepted Guide");
  assert.ok(afterSources.some(source => source.kind === "guideImpact"), "Real context exposes persisted Guide usage material");
  const finalGuides = await call<GuideRecord[]>("list_project_scenario_guides", { projectId: project.id });
  assert.ok(finalGuides.some(item => item.id === proposal.id && item.status === "draft"));
  assert.ok(finalGuides.some(item => item.id === guide.id && item.revision === draft.revision && item.status === "draft"));
  return { classification: "verified", sessionId: result.session.id, turnId: result.turn.id, changeId: change.id,
    requirementId: requirement.id, acceptedGuideIds: accepted.map(item => item.id), acceptedRevision: guide.revision,
    proposedRevision: draft.revision, proposalGuideId: proposal.id, rejectedToolPartId: rejected.id,
    successfulUseToolPartIds: valid.map(part => part.id) };
}
