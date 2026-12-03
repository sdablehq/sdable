import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { homedir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { Change, DefinitionDocuments } from "../../apps/desktop/src/types/change.ts";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { AgentEventPage, AgentSession } from "../../apps/desktop/src/types/session.ts";
import type { ApproveAndRunResult } from "../../apps/desktop/src/types/runtime.ts";
import type { SessionProjection } from "../../apps/desktop/src/types/projection.ts";
import type { AgentInteractionRequest } from "../../apps/desktop/src/types/agentInteraction.ts";
import { inspectSdableGovernanceAsset, sdableSchemaName } from "../../tooling/build/src/openspec-governance.ts";
import { sdableToolResult } from "../../apps/desktop/src/lib/agentToolResult.ts";
import { sdableMcpToolName } from "../../apps/desktop/src/lib/sdableMcpTool.ts";
import { waitDefinitionTurn } from "./definition-agent-preparation.ts";
import { invoke, safeText, waitPreparation } from "./native-webdriver.ts";

interface Context {
  native: { endpoint: string; id: string; appData: string };
  project: Project; openSpecRuntime: string; identifier: string; temporary: string;
  phase: (phase: string) => void; save: (name: string, value: unknown) => void;
}
interface Preparation { turnId: string; materialCommit: string; sourceRef: string; revisionBasis: { changeId: string } }
type RevisionChange = Omit<Change, "definitionRevision"> & {
  definitionRevision?: { revision: number; approved: boolean; proposal: {
    description: string; documents: DefinitionDocuments; preparation: Preparation; projectionMetadata: string;
  } } | null;
};
const gitBinary = "/Library/Developer/CommandLineTools/usr/bin/git";
function git(path: string, args: string[], success = true) {
  const result = spawnSync(gitBinary, ["--no-optional-locks", ...args], { cwd: path, encoding: "utf8", timeout: 30_000 });
  if (success) assert.equal(result.status, 0, safeText(result.error?.message ?? result.stderr));
  return { status: result.status, stdout: result.stdout.trim(), stderr: result.stderr.trim() };
}
function commit(path: string, message: string, files: string[]) {
  git(path, ["add", "--", ...files]);
  git(path, ["-c", "user.name=Definition Materials Test", "-c", "user.email=definition-test@example.invalid", "commit", "-m", message]);
  return git(path, ["rev-parse", "HEAD"]).stdout;
}
function spec(requirement: string, marker: string) {
  return `# Material\n\n## Purpose\nAn isolated marker for native Definition material verification.\n\n## Requirements\n\n### Requirement: ${requirement}\nThe system SHALL display ${marker}.\n\n#### Scenario: Observe marker\n- **WHEN** the user observes the marker\n- **THEN** ${marker} is displayed\n`;
}
function digest(bytes: Buffer | string) { return createHash("sha256").update(bytes).digest("hex"); }
function rebaseFacts(path: string) {
  const gitDirectory = realpathSync(git(path, ["rev-parse", "--absolute-git-dir"]).stdout);
  const files: Record<string, string> = { index: digest(readFileSync(join(gitDirectory, "index"))), code: digest(readFileSync(join(path, "code.rs"))) };
  function visit(directory: string) {
    if (!existsSync(directory)) return;
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const file = join(directory, entry.name);
      if (entry.isDirectory()) visit(file);
      else if (entry.isFile()) files[relative(gitDirectory, file)] = digest(readFileSync(file));
      else throw new Error("Unexpected rebase metadata entry");
    }
  }
  visit(join(gitDirectory, "rebase-merge")); visit(join(gitDirectory, "rebase-apply"));
  assert.ok(Object.keys(files).some(path => path.startsWith("rebase-")), "A real Git operation must remain active");
  return files;
}
async function waitFor<T>(label: string, probe: () => Promise<T | undefined>, timeout = 120_000): Promise<T> {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await probe();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [200], message: label }).toBe(true);
  return result;
}
function preparedFromDatabase(path: string, turnId: string) {
  const database = new DatabaseSync(path, { readOnly: true });
  try {
    const row = database.prepare("SELECT preparation_json FROM definition_preparations WHERE turn_id=?").get(turnId);
    return typeof row?.preparation_json === "string" ? JSON.parse(row.preparation_json) as Preparation : undefined;
  } finally { database.close(); }
}

export async function verifyDefinitionMaterialsLive(ctx: Context, deliveryOnly = false) {
  assert.match(ctx.identifier, /^com\.sdable\.desktop\.definitionconfirmationtest\.[a-f0-9]{32}$/);
  const source = realpathSync(ctx.project.sourcePath);
  assert.ok(source.startsWith(`${realpathSync(ctx.temporary)}/`), "Only the test-owned repository may be changed");
  const call = <T>(command: string, args: Record<string, unknown> = {}, timeout = 30_000) => invoke<T>(ctx.native.endpoint, ctx.native.id, command, args, timeout);
  const intents = await call<IntentProjection>("get_agent_intents");
  const configured = intents.configuration.defaultSelections.find(item => item.agent === "codex");
  assert.ok(configured, "Existing native preparation selected a verified real Codex model");
  const selection = { agent: configured.agent, model: configured.model,
    reasoningEffort: configured.reasoningEffort, serviceTier: configured.serviceTier,
    managedExecutionPermission: configured.managedExecutionPermission };
  await call("save_agent_intents", { expectedRevision: intents.configuration.revision, configuration: {
    defaultSelections: [selection], subagentModelPreference: "balanced", intents: { execute: {
      selection: null, preferSubagents: false,
      prompt: "This is a synthetic temporary native verification. For the initial automatic Run message, respond briefly that the test fixture is ready and finish. Do not implement, write files, call Ready, or delegate. A later explicit message will ask for a Definition revision proposal only.",
    } },
  } });
  ctx.phase("materials-create-running-fixture");
  const currentPath = "openspec/specs/material/spec.md";
  mkdirSync(join(source, "openspec/specs/material"), { recursive: true });
  const schema = inspectSdableGovernanceAsset(join(ctx.openSpecRuntime, "package/schemas", sdableSchemaName));
  writeFileSync(join(source, "openspec/config.yaml"), `schema: ${schema.schemaName}\n`);
  writeFileSync(join(source, currentPath), spec("Target promise", "TARGET_MATERIAL"));
  writeFileSync(join(source, "code.rs"), "original\n");
  commit(source, "Prepare fixed planning material", ["openspec/config.yaml", currentPath, "code.rs"]);
  const draft = await call<Change>("create_change", { projectId: ctx.project.id, title: `Synthetic material revision ${randomUUID()}`,
    description: "Refine the target marker in the material capability. Preserve code changes and the current Git operation.", commandId: randomUUID(), outputLocale: "en-US" });
  assert.ok(draft.openSpecChangeName);
  const landing = `openspec/changes/${draft.openSpecChangeName}`;
  mkdirSync(join(source, landing), { recursive: true });
  writeFileSync(join(source, landing, ".openspec.yaml"), `schema: ${schema.schemaName}\ncreated: ${new Date().toISOString().slice(0, 10)}\n`);
  writeFileSync(join(source, landing, "README.md"), `# ${draft.openSpecChangeName}\n\n${draft.description}\n`);
  writeFileSync(join(source, landing, ".sdable-governance.yaml"),
    `schema:\n  source: package\n  version: ${schema.schemaVersion}\n  digest: ${schema.schemaDigest}\nmodel:\n  name: ${schema.modelName}\n  version: ${schema.modelVersion}\n  digest: ${schema.modelDigest}\n`);
  const base = commit(source, "Prepare the isolated Change landing", [landing]);
  const started = await call<ApproveAndRunResult>("approve_and_run_change", { projectId: ctx.project.id, changeId: draft.id,
    expectedRevision: draft.revision, expectedCommit: base, commandId: randomUUID(), outputLocale: "en-US" }, 120_000);
  ctx.save("materials-synthetic-run.json", started);
  assert.ok("sessionId" in started, "Synthetic Run must start through the real Core command");
  const sessionId = started.sessionId;
  const navigation = () => call<SessionProjection>("get_session_navigation_projection", { projectId: ctx.project.id, sessionId });
  await waitFor("initial synthetic Agent settled", async () => {
    const turns = await call<Array<{ status: string }>>("list_agent_turns", { sessionId });
    return turns.length > 0 && turns.every(turn => ["completed", "failed", "interrupted"].includes(turn.status)) ? turns : undefined;
  }, 10 * 60_000);
  assert.ok(!(await navigation()).sessionViews.includes("definition-plan"), "An established Session with no material has no proposal entry");
  const change = (await call<{ change: Change }>("get_change_projection", { projectId: ctx.project.id, changeId: draft.id })).change;
  assert.equal(change.stage, "Running"); assert.ok(change.workspace.id); assert.equal(change.description, draft.description);
  const workspace = realpathSync(join(source, ".sdable/worktree", change.workspace.id));
  assert.ok(workspace.startsWith(`${source}/.sdable/worktree/`));
  writeFileSync(join(workspace, "code.rs"), "execution change\n");
  writeFileSync(join(workspace, currentPath), spec("Execution promise", "EXECUTION_MATERIAL"));
  commit(workspace, "Create execution-only material", ["code.rs", currentPath]);
  writeFileSync(join(source, "code.rs"), "destination change\n");
  const materialCommit = commit(source, "Advance destination code", ["code.rs"]);
  const rebase = git(workspace, ["-c", "core.hooksPath=/dev/null", "rebase", "main"], false);
  assert.equal(rebase.status, 1, rebase.stderr);
  assert.match(git(workspace, ["status", "--porcelain"]).stdout, /UU code\.rs/);
  const before = rebaseFacts(workspace);
  writeFileSync(join(source, currentPath), spec("Dirty promise", "DIRTY_SOURCE_MATERIAL"));
  writeFileSync(join(source, "openspec/specs/untracked.md"), "untracked planning input\n");
  ctx.save("materials-scene-before.json", { materialCommit, base, workspace, before, rebase, sourceStatus: git(source, ["status", "--porcelain"]).stdout });
  ctx.phase("materials-real-agent-fixed-preparation");
  const turnId = randomUUID();
  const proposedDescription = "Revise the target marker through one complete proposal while preserving the current Git operation.";
  const prompt = `This is an authorized synthetic Definition revision test. Prepare a complete revision for the current Running Change with this new proposed Description: ${JSON.stringify(proposedDescription)}. It intentionally differs from the current Description; do not ask for a separate Description edit. Call sdable_get_openspec_definition_instructions once, then use sdable_read_context to read the Current Spec material actually bound to that preparation. Read its exact ref/version from the returned context index. The target Current has Requirement "Target promise" with marker TARGET_MATERIAL; the execution checkout and dirty source deliberately differ. Propose a MODIFIED Requirements delta for that same Target promise, retaining the Scenario and displaying REFINED_TARGET_MATERIAL. First deliberately call sdable_propose_definition_revision with valid input schema and complete documents but omit the required Scenario in specs; inspect its structured validation failure, then correct it and submit using a NEW tool invocation with the same preparation. Use version 1 and locale en-US with complete description/documents and deferred:true so the test driver can approve after the Turn. Do not send basisRevision or material parameters. Include full proposal/design/tasks and one material spec. Stop after successful registration. Do not call preparation again, write files, run shell, resolve/abort/continue rebase, confirm the proposal, invoke Ready, or delegate. The test driver will perform synthetic dedicated approval after your Turn settles.`;
  const enqueue = (id: string, content: string) => call("enqueue_session_message", {
    sessionId, turnId: id, input: { model: selection.model, reasoningEffort: selection.reasoningEffort,
      serviceTier: selection.serviceTier, content, images: [], outputLocale: "en-US", permissionMode: "requestApproval" },
  });
  await enqueue(turnId, prompt);
  const preparation = await waitFor("persisted real-Agent preparation", async () => {
    const saved = preparedFromDatabase(join(ctx.project.managementPath, "data/project.sqlite3"), turnId);
    if (saved) return saved;
    const turns = await call<Array<{ id: string; status: string }>>("list_agent_turns", { sessionId });
    if (turns.some(turn => turn.id === turnId && ["completed", "failed", "interrupted"].includes(turn.status))) {
      const events = await call<AgentEventPage>("list_agent_events", { sessionId, beforeCursor: null, limit: 100, retryHistory: false });
      ctx.save("materials-preparation-ended-events.json", events);
      throw new Error("The real Agent Turn settled without a persisted preparation");
    }
    return undefined;
  }, 5 * 60_000);
  assert.equal(preparation.materialCommit, materialCommit);
  writeFileSync(join(source, currentPath), spec("Later promise", "LATER_TARGET_MATERIAL"));
  const advanced = commit(source, "Advance target after preparation", [currentPath]);
  assert.notEqual(advanced, materialCommit);
  ctx.save("materials-target-advanced.json", { preparation, advanced, observedAt: new Date().toISOString() });
  const generated = await waitDefinitionTurn(ctx, sessionId, turnId, "materials-proposal");
  ctx.save("materials-agent-outcome.json", generated);
  assert.equal(generated.status, "completed");
  const events = await call<AgentEventPage>("list_agent_events", { sessionId, beforeCursor: null, limit: 100, retryHistory: false });
  ctx.save("materials-agent-events.json", events);
  const parts = events.messages.flatMap(event => event.parts);
  const calls = parts.filter(part => sdableMcpToolName(part) === "sdable_propose_definition_revision");
  assert.ok(calls.length >= 2, "Real Agent made rejected and corrected submissions");
  assert.ok(calls.some(part => part.status === "failed"), "Strict failure reached the real Agent");
  assert.ok(calls.some(part => sdableToolResult(part.result)?.status === "awaitingHumanConfirmation"), "Real proposal registration succeeded");
  const preparedReads = parts.filter(part => sdableMcpToolName(part) === "sdable_read_context");
  assert.ok(preparedReads.some(part => JSON.stringify(part.result).includes("TARGET_MATERIAL")), "Agent read the prepared Current Spec");
  const pending = (await call<{ change: RevisionChange }>("get_change_projection", { projectId: ctx.project.id, changeId: change.id })).change;
  const revision = pending.definitionRevision; assert.ok(revision?.proposal); assert.equal(revision.approved, false);
  assert.equal(revision.proposal.preparation.materialCommit, materialCommit);
  assert.equal(revision.proposal.description, proposedDescription);
  assert.equal(pending.description, change.description, "Registration keeps the effective Description");
  const chatInteractions = await call<AgentInteractionRequest[]>("get_agent_interaction", { sessionId });
  const exact = (items: AgentInteractionRequest[]) => items.find(item => item.payload.kind === "definitionRevision" && item.payload.arguments.proposalRevision === revision.revision);
  const sourceRevision = exact(chatInteractions);
  assert.equal(sourceRevision?.sessionId, sessionId);
  const registeredNavigation = await navigation();
  assert.ok(registeredNavigation.sessionViews.includes("definition-plan"), "Registered revision makes the source Session view available");
  ctx.save("materials-registered-navigation.json", registeredNavigation);
  const review = sourceRevision.definitionProposal;
  assert.ok(review?.actionable);
  assert.equal(review.description, proposedDescription);
  ctx.save("materials-exact-review.json", { chat: sourceRevision });
  assert.deepEqual(rebaseFacts(workspace), before, "Preparation and registration preserve rebase/index/code");
  ctx.phase("materials-synthetic-exact-revision-approval");
  const target = { projectId: ctx.project.id, changeId: change.id, revision: revision.revision };
  const { fingerprint } = await call<{ fingerprint: string }>("read_definition_revision", target);
  const approval = { ...target, fingerprint };
  if (deliveryOnly) {
    await verifyDefinitionDecisionDelivery(ctx, { sessionId, sourceRevision, target, fingerprint, enqueue });
    return { sessionId, proposalRevision: revision.revision, proposedDescription, sourceRequestId: sourceRevision.requestId };
  }

  await call("decide_definition_revision", { ...approval, action: "accept" }, 120_000);
  const targets = join(workspace, "openspec/changes");
  mkdirSync(targets, { recursive: true });
  const originalMode = statSync(targets).mode & 0o777;
  try {
    chmodSync(targets, 0o555);
    await assert.rejects(async () => {
      try { await call("decide_definition_revision", { ...approval, action: "resume" }, 120_000); }
      catch (error) { ctx.save("materials-projection-failure.json", { message: safeText(error) }); throw error; }
    });
  } finally { chmodSync(targets, originalMode); }
  const interrupted = (await call<{ change: RevisionChange }>("get_change_projection", { projectId: ctx.project.id, changeId: change.id })).change;
  assert.deepEqual(rebaseFacts(workspace), before);
  ctx.save("materials-approved-projection-pending.json", interrupted);
  ctx.phase("materials-original-projection-retry");
  const approved = await call<RevisionChange>("decide_definition_revision", { ...approval, action: "resume" }, 120_000);
  assert.deepEqual(approved.frozenDefinition, interrupted.frozenDefinition, "Retry finishes projection without repeating approval");
  assert.equal(approved.stage, "Running"); assert.equal(approved.description, proposedDescription);
  assert.equal(approved.definitionRevision, null); assert.ok(approved.openSpecChangeName);
  const root = join(workspace, "openspec/changes", approved.openSpecChangeName);
  for (const [name, content] of Object.entries({ "proposal.md": revision.proposal.documents.proposal, "design.md": revision.proposal.documents.design,
    "tasks.md": revision.proposal.documents.tasks, ".openspec.yaml": revision.proposal.projectionMetadata })) assert.equal(readFileSync(join(root, name), "utf8"), content);
  for (const spec of revision.proposal.documents.specs) assert.equal(readFileSync(join(root, "specs", spec.capability, "spec.md"), "utf8"), spec.content);
  assert.deepEqual(rebaseFacts(workspace), before, "Exact approval preserves rebase/index/code");
  const remaining = git(source, ["worktree", "list", "--porcelain"]).stdout;
  assert.ok(!remaining.includes("/definition-"), "Definition scratch worktrees were released");
  const result = { classification: "verified", sessionId, turnId, changeId: change.id, preparation,
    proposalRevision: revision.revision, approvedRevision: approved.revision, sourceHead: git(source, ["rev-parse", "HEAD"]).stdout,
    rebasePreserved: true, indexPreserved: true, codePreserved: true, proposedDescription, priorDescription: change.description, scratchReleased: true, approvedProjectionRecovered: true,
    boundary: "Real native Host and Codex; synthetic temporary Change approval. Does not prove Human confirmation or Accept of a user Change." };
  ctx.save("definition-materials-live.json", result);
  ctx.phase("materials-real-agent-direct-description-save");
  const savedDescription = "Human saved this effective description.";
  const savedEdit = await call<RevisionChange>("revise_running_definition", {
    projectId: ctx.project.id, changeId: change.id, operation: "edit", expectedRevision: approved.revision,
    description: savedDescription, commandId: randomUUID(), outputLocale: "en-US",
  });
  assert.equal(savedEdit.description, savedDescription, "Manual save applies the Description immediately");
  assert.equal(savedEdit.revision, approved.revision + 1, "Manual save advances the material revision once");
  const differentDescription = "Adopt the reviewed description together with the complete updated plan.";
  const secondTurn = randomUUID();
  await enqueue(secondTurn,
    `This is the second authorized synthetic revision test. The Human already saved the effective Description ${JSON.stringify(savedDescription)}. Prepare once using sdable_get_openspec_definition_instructions, read prepared Current through context, and submit a complete revision with exact Description ${JSON.stringify(differentDescription)}, version 1, locale en-US and deferred:true. Provide complete proposal/design/tasks explaining this description-only clarification, with documents.specs: [] because this test adds no product behavior. Do not overwrite the saved Description, write files, confirm, invoke Ready, or delegate. Stop after successful registration; synthetic confirmation belongs to the test driver.`);
  const secondResult = await waitDefinitionTurn(ctx, sessionId, secondTurn, "materials-second-proposal");
  assert.equal(secondResult.status, "completed");
  const secondPending = (await call<{ change: RevisionChange }>("get_change_projection", { projectId: ctx.project.id, changeId: change.id })).change;
  assert.equal(secondPending.description, savedDescription, "Registration keeps the saved effective Description");
  assert.deepEqual(secondPending.frozenDefinition, savedEdit.frozenDefinition);
  assert.equal(secondPending.definitionRevision?.proposal.description, differentDescription);
  ctx.save("materials-direct-description-review.json", { savedEdit, secondPending });
  const secondTarget = { ...target, revision: secondPending.definitionRevision?.revision };
  const secondReview = await call<{ fingerprint: string }>("read_definition_revision", secondTarget);
  await call("decide_definition_revision", { ...secondTarget, fingerprint: secondReview.fingerprint, action: "accept" }, 120_000);
  await call("decide_definition_revision", { ...secondTarget, fingerprint: secondReview.fingerprint, action: "resume" }, 120_000);
  const secondApproved = (await call<{ change: RevisionChange }>("get_change_projection", { projectId: ctx.project.id, changeId: change.id })).change;
  assert.equal(secondApproved.description, differentDescription);
  assert.equal(secondApproved.definitionRevision, null);
  assert.deepEqual(secondApproved.definitionDocuments, secondPending.definitionRevision?.proposal.documents);
  assert.deepEqual(rebaseFacts(workspace), before);
  ctx.save("materials-different-pending-result.json", { secondTurn, secondResult, secondApproved, boundary: "Real Provider and native IPC with synthetic dedicated confirmation; not Human approval of a user Change." });
  ctx.phase("materials-real-agent-project-head");
  git(source, ["switch", "-c", `project-head-${randomUUID()}`]);
  writeFileSync(join(source, currentPath), spec("Project HEAD promise", "PROJECT_HEAD_MATERIAL"));
  const projectHead = commit(source, "Select distinct Project HEAD material", [currentPath]);
  writeFileSync(join(source, currentPath), spec("Dirty project promise", "DIRTY_PROJECT_MATERIAL"));
  const projectTurnId = randomUUID();
  const projectGenerated = await call<{ session: AgentSession }>("start_and_send_agent_message", {
    projectId: ctx.project.id, sessionSpace: "changes", subject: null, trigger: "changesNewSession", adapter: "codex",
    model: selection.model, reasoningEffort: selection.reasoningEffort, serviceTier: selection.serviceTier,
    content: `This is an authorized synthetic Project planning test. Generate exactly one complete Definition Review for a new Change, with title 'Synthetic Project HEAD material', description 'Refine the Project HEAD marker', and explicitly selected destinationRef 'main'. The supplied Current Spec at ${currentPath} is:\n${git(source, ["show", `${projectHead}:${currentPath}`]).stdout}\nCall sdable_create_definition_plan with the complete review for capability material. Main and the dirty checkout deliberately differ. Submit a MODIFIED Requirements delta for that same requirement with a Scenario showing REFINED_PROJECT_HEAD_MATERIAL, complete proposal/design/tasks, version 1, locale en-US. Stop after a successful versionId. Do not call the old preparation entry, confirm, create a Change, execute, write files, use shell, or delegate.`,
    images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: projectTurnId, messageSource: "composer", messageTitle: null,
  }, 10 * 60_000);
  const projectTurn = await waitDefinitionTurn(ctx, projectGenerated.session.id, projectTurnId, "materials-project-head");
  assert.equal(projectTurn.status, "completed");
  const projectEvents = await call<AgentEventPage>("list_agent_events", { sessionId: projectGenerated.session.id, beforeCursor: null, limit: 100, retryHistory: false });
  ctx.save("materials-project-head-events.json", projectEvents);
  const projectVersion = projectEvents.messages.flatMap(event => event.parts)
    .filter(part => sdableMcpToolName(part) === "sdable_create_definition_plan")
    .filter(part => part.status === "complete" && part.result)
    .map(part => JSON.parse(part.result ?? "null")?.result?.structuredContent?.data?.versionId)
    .find((version): version is string => typeof version === "string");
  assert.ok(projectVersion, "Project plan submission returned its exact version");
  const database = new DatabaseSync(join(ctx.project.managementPath, "data/project.sqlite3"), { readOnly: true });
  try {
    const version = database.prepare("SELECT material_commit FROM definition_plan_project_versions WHERE version_id=?").get(projectVersion);
    assert.equal(version?.material_commit, projectHead);
    assert.notEqual(version?.material_commit, git(source, ["rev-parse", "main"]).stdout);
  } finally { database.close(); }
  assert.equal(readFileSync(join(source, currentPath), "utf8"), spec("Dirty project promise", "DIRTY_PROJECT_MATERIAL"));
  assert.deepEqual(rebaseFacts(workspace), before);
  const projectProof = { classification: "verified", sessionId: projectGenerated.session.id, turnId: projectTurnId,
    materialCommit: projectHead, destinationHead: git(source, ["rev-parse", "main"]).stdout, dirtySourcePreserved: true,
    boundary: "Real Agent registered an unbound Project Review using source HEAD; no new Change was confirmed or created." };
  ctx.save("definition-materials-project-head.json", projectProof);
  return { ...result, projectHead: projectProof, sourceRequestId: sourceRevision.requestId };
}


async function verifyDefinitionDecisionDelivery(ctx: Context, scene: {
  sessionId: string;
  sourceRevision: AgentInteractionRequest;
  target: { projectId: string; changeId: string; revision: number };
  fingerprint: string;
  enqueue: (id: string, content: string) => Promise<unknown>;
}) {
  const { sessionId, sourceRevision, target, fingerprint, enqueue } = scene;
  const call = <T>(command: string, args: Record<string, unknown> = {}) =>
    invoke<T>(ctx.native.endpoint, ctx.native.id, command, args);
  const questionMarker = `ordinary-question-${randomUUID()}`;
  const answer = `ordinary-answer-${randomUUID()}`;
  const turnId = randomUUID();
  const interactions = () => call<AgentInteractionRequest[]>("get_agent_interaction", { sessionId });
  const turns = () => call<Array<{ id: string; status: string }>>("list_agent_turns", { sessionId });
  const queue = () => call<{ messages: unknown[]; paused: boolean; pauseReason?: string; error: string | null }>(
    "list_session_messages", { sessionId },
  );

  ctx.phase("definition-delivery-running-turn");
  await enqueue(turnId, `Call sdable_request_user_input exactly once with deferred:true, id "delivery_check", header "Delivery check", and one question whose question text is "${questionMarker}", with two options Yes and No. After it returns, call sdable_read_context_batch with operation index up to eight times. Invoke each read in a separate tool execution and inspect its result before making another call. Do not batch reads into a single exec or use a loop. Stop when a result contains the saved answer to your question, or after the eighth call. Do not decide any proposal, write files, or delegate.`);
  const question = await waitFor("source ordinary question", async () =>
    (await interactions()).find(item => item.turnId === turnId && item.payload.kind === "questions"
      && item.payload.arguments.questions.some(value => value.question === questionMarker)));
  assert.equal(question.payload.kind, "questions");
  const active = await turns();
  const queueBefore = await queue();
  ctx.save("definition-delivery-before.json", { sourceRevision, question, active, queueBefore });
  assert.ok(active.some(turn => turn.id === turnId && turn.status === "running"));
  const review = () => call<{ fingerprint: string; decision: string | null }>("read_definition_revision", target);
  const decision = { ...target, fingerprint, action: "decline" };
  const receipt = await call("decide_definition_revision", decision);
  const reread = await review();
  const replay = await call("decide_definition_revision", decision);
  let conflict: string | undefined;
  await assert.rejects(call("decide_definition_revision", { ...decision, action: "cancel" }), error => {
    conflict = safeText(error);
    return conflict.includes("different decision");
  });
  const after = { queue: await queue(), turns: await turns(), review: await review(), interactions: await interactions() };
  ctx.save("definition-delivery-exact-decision.json", { sourceRevision, active, queueBefore, receipt, reread, replay, conflict, after });
  assert.equal(reread.fingerprint, fingerprint);
  assert.equal(reread.decision, "decline");
  assert.deepEqual(after.review, reread);
  const exactSource = after.interactions.find(item => item.requestId === sourceRevision.requestId);
  assert.equal(exactSource?.sessionId, sessionId);
  assert.equal(exactSource.definitionProposal?.decision, "decline");
  assert.deepEqual(after.queue.messages, queueBefore.messages);
  assert.equal(after.queue.paused, queueBefore.paused);
  assert.equal(after.queue.pauseReason, queueBefore.pauseReason);
  assert.equal(after.queue.error, queueBefore.error);
  assert.deepEqual(after.turns.map(turn => turn.id), active.map(turn => turn.id));

  const matchedQuestion = question.payload.arguments.questions.find(value => value.question === questionMarker);
  assert.ok(matchedQuestion);
  const response = { answers: { [matchedQuestion.id]: { answers: [answer] } }, cancelled: false };
  const responseReceipt = await call("process_session_interaction", { projectId: target.projectId, requestId: question.requestId, response, continueSession: false, outputLocale: "en-US" });
  ctx.save("definition-delivery-ordinary-response.json", { question, response, responseReceipt });
  const settled = await waitDefinitionTurn(ctx, sessionId, turnId, "definition-delivery-active");
  const events = await call<AgentEventPage>("list_agent_events", { sessionId, beforeCursor: null, limit: 100, retryHistory: false });
  ctx.save("definition-delivery-active-events.json", events);
  assert.equal(settled.status, "completed");
  const tools = events.messages.flatMap(event => event.parts).filter(part => part.result);
  const ordinaryResult = tools.find(part => sdableMcpToolName(part) === "sdable_read_context_batch"
    && part.status === "complete" && part.result?.includes(answer));
  assert.ok(ordinaryResult?.result, "The running Turn received its saved ordinary response in a real tool result");
  assert.ok(ordinaryResult.result.includes(question.requestId));
  assert.ok(ordinaryResult.result.includes(questionMarker));
  assert.ok(!ordinaryResult.result?.includes(sourceRevision.requestId));
  assert.ok(!ordinaryResult.result?.includes(fingerprint));

  ctx.phase("definition-delivery-later-turn");
  const inputMarker = `ordinary-input-${randomUUID()}`;
  const nextTurn = randomUUID();
  await enqueue(nextTurn, `Reply exactly ${inputMarker} without calling tools.`);
  assert.equal((await waitDefinitionTurn(ctx, sessionId, nextTurn, "definition-delivery-later")).status, "completed");
  const sourceSession = (await call<AgentSession[]>("list_agent_sessions", { projectId: target.projectId }))
    .find(item => item.id === sessionId);
  const providerSessionId = sourceSession?.providerSessionId;
  assert.ok(providerSessionId && /^[a-f0-9-]{36}$/i.test(providerSessionId), "The source Session has a Codex rollout identity");
  const prompt = await waitFor("original Codex input record", async () => {
    const sessions = join(process.env.CODEX_HOME ?? join(homedir(), ".codex"), "sessions");
    if (!existsSync(sessions)) return undefined;
    for (const file of readdirSync(sessions, { recursive: true, encoding: "utf8" })) {
      if (!basename(file).startsWith("rollout-") || !basename(file).endsWith(`-${providerSessionId}.jsonl`)) continue;
      for (const line of readFileSync(join(sessions, file), "utf8").split("\n")) {
        if (!line.includes(inputMarker)) continue;
        const entry = JSON.parse(line);
        if (entry.type === "response_item" && entry.payload?.role === "user") return { file, line };
      }
    }
    return undefined;
  }, 10_000);
  ctx.save("definition-delivery-codex-input.json", { sessionId, providerSessionId, nextTurn, ...prompt });
  assert.ok(prompt.line.includes(answer), "The original Codex input contains the saved same-source ordinary answer");
  assert.ok(!prompt.line.includes(sourceRevision.requestId));
  assert.ok(!prompt.line.includes(fingerprint));
}


export async function verifyDefinitionMaterialsRecovery(
  ctx: Context,
  material: Awaited<ReturnType<typeof verifyDefinitionMaterialsLive>>,
) {
  const { endpoint, id } = ctx.native;
  const project = { projectId: ctx.project.id };
  await invoke(endpoint, id, "prepare_project", project);
  await waitPreparation(endpoint, id, "get_project_preparation", project);
  const navigation = await invoke<SessionProjection>(endpoint, id, "get_session_navigation_projection", {
    projectId: ctx.project.id, sessionId: material.sessionId,
  });
  assert.ok(navigation.sessionViews.includes("definition-plan"));
  const snapshot = await invoke<{ interactions: AgentInteractionRequest[] }>(endpoint, id, "read_session_realtime_snapshot", {
    projectId: ctx.project.id, sessionId: material.sessionId,
  });
  const item = snapshot.interactions.find(item => item.requestId === material.sourceRequestId && item.sessionId === material.sessionId);
  assert.equal(item?.payload.kind, "definitionRevision");
  assert.equal(item.payload.arguments.proposalRevision, material.proposalRevision);
  assert.equal(item.definitionProposal?.description, material.proposedDescription);
  assert.equal(item.definitionProposal?.actionable, false);
  ctx.save("materials-source-revision-after-restart.json", { navigation, item });
  return { sessionId: material.sessionId, requestId: item.requestId, proposalRevision: material.proposalRevision };
}
