import assert from "node:assert/strict";
import { test } from "vitest";
import type { ActionExecution } from "../../../apps/desktop/src/types/action.ts";
import type { Change } from "../../../apps/desktop/src/types/change.ts";
import type { AgentTurn } from "../../../apps/desktop/src/types/session.ts";
import type { ChatReadyBasis } from "../../../apps/desktop/src/lib/changeOperationReads.ts";
import type { RegisteredPreviewCapture, PreviewCapture } from "../../../apps/desktop/src/types/runtime.ts";
import { showDefinitionExecution } from "../../../apps/desktop/src/features/chat/definitionExecutionPresentation.ts";
import { capturesForTurn, chatOutcome } from "../../../apps/desktop/src/features/chat/chatCapabilityPresentation.ts";

const change: Change = { id: "change", projectId: "project", title: "Example", stage: "Ready", createdAtMs: 1, stageEnteredAtMs: 1,
  executionState: "idle", revision: 1, attemptId: "attempt", description: "", specKeys: [], specImpacts: [], requirementKeys: [],
  requirements: [], principleKeys: [], contextChangeIds: [], destinationRef: "main", frozenDefinition: null, candidateBasis: "basis",
  openSpecChangeName: null, workspace: { id: "workspace", state: "active", baseRef: "main", baseHead: "head", revision: 1 },
  observation: null, definitionFingerprint: null, predecessorChangeId: null };
const turn: AgentTurn = { id: "turn", eventId: "event", sessionId: "session", model: null, reasoningEffort: null, serviceTier: null,
  actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "completed", outcome: "completed",
  providerTurnId: null, startedAtMs: 100, finishedAtMs: 101, error: null, revision: 1, phase: "terminal" };
const execution: ActionExecution = { id: "execution", sessionId: "creator", projectId: "project", changeId: "change", attemptId: "attempt",
  domain: "change", actor: { kind: "agent", sessionId: "session" }, kind: "implementChange", title: "Implement", presentation: "inline",
  status: "completed", startedAtMs: 100, updatedAtMs: 101, deadlineAtMs: 200, materialBasis: "basis", resultSourceTurnId: "turn", steps: [], outputs: [], recoverable: false, revision: 1 };
const ready: ChatReadyBasis = { projectId: change.projectId, changeId: change.id, sourceTurnId: turn.id,
  revision: change.revision, title: change.title };

test("Definition proposal is never duplicated after resume and failures remain visible", () => {
  const action: ActionExecution = { ...execution, id: "definition", kind: "defineChange", status: "active" };
  assert.equal(showDefinitionExecution("proposal", action), false);
  assert.equal(showDefinitionExecution("failure", { ...action, status: "failed" }), true);
  const confirmed = { ...action, confirmationBasis: "proposal" };
  for (const status of ["active", "completed", "failed"] as const) {
    assert.equal(showDefinitionExecution("proposal", { ...confirmed, status }), false);
    assert.equal(showDefinitionExecution("execution", { ...confirmed, status }), true);
  }
});

test("Capture requires Host source Turn and matching Change ownership, never guesses legacy captures", () => {
  const capture = (id: string, sourceTurnId?: string): PreviewCapture =>
    ({ id, ...(sourceTurnId === undefined ? {} : { sourceTurnId }), route: "/", filePath: `/${id}.png`, createdAtMs: 1, requirementKeys: [] });
  const captures: RegisteredPreviewCapture[] = [capture("legacy"), capture("ours", "turn"), capture("other", "other")]
    .map(capture => ({projectId:"project", changeId:"change", attemptId:"attempt", sourceServiceId:"web", capture}));
  assert.deepEqual(capturesForTurn(turn, change, captures).map(item => item.capture.id), ["ours"]);
  assert.deepEqual(capturesForTurn(turn, change, captures.map(item => ({...item,projectId:"foreign"}))), []);
  assert.deepEqual(capturesForTurn(turn, change, captures.map(item => ({...item,changeId:"foreign"}))), []);

});

test("Ready requires the actual terminal source Turn and the current Change's sealed result", () => {
  const outcome = (t = turn, basis: ChatReadyBasis | null = ready) => chatOutcome(t, change, basis);
  assert.equal(outcome()?.kind, "ready");
  assert.equal(outcome({ ...turn, phase: "streaming" }), null);
  assert.equal(outcome({ ...turn, id: "old" }), null);
  assert.equal(outcome(turn, { ...ready, sourceTurnId: "other" }), null);
  assert.equal(outcome(turn, { ...ready, changeId: "other" }), null);
  assert.equal(outcome(turn, { ...ready, projectId: "other" }), null);
  assert.equal(outcome(turn, null), null);
  assert.equal(chatOutcome(turn, { ...change, stage: "Done" }, ready), null);
});

test("Questions belong to Session interactions and never become a terminal Turn outcome", () => {
  const running = { ...change, stage: "Running" as const };
  for (const t of [turn, { ...turn, id: "other" }, { ...turn, sessionId: "other" }]) {
    assert.equal(chatOutcome(t, running, null), null);
  }
});
