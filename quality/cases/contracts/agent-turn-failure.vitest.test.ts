import assert from "node:assert/strict";
import { test } from "vitest";
import { latestAgentTurnError } from "../../../apps/desktop/src/features/projects/agentTurnPresentation.ts";
import { classifyDurableAgentSubmission, shouldRestoreComposerDraft } from "../../../apps/desktop/src/features/chat/composerSubmission.ts";
import type { AgentTurn } from "../../../apps/desktop/src/types/session.ts";

function turn(status: AgentTurn["status"], error: string | null): AgentTurn {
  return {
    id: `turn:${status}`,
    sessionId: "session:test",
    model: "gpt-example",
    reasoningEffort: null,
    serviceTier: null,
    actionExecutionId: null,
    permissionMode: null,
    inputFingerprint: null,
    eventId: "assistant:test",
    status,
    phase: "terminal",
    outcome: status === "completed" ? "completed" : status === "failed" ? "failed" : status === "interrupted" ? "interrupted" : null,
    providerTurnId: null,
    startedAtMs: 1,
    finishedAtMs: status === "running" ? null : 2,
    error,
    revision: 0,
  };
}

test("only the latest failed durable Turn projects a persistent diagnostic", () => {
  assert.equal(latestAgentTurnError([turn("failed", "provider rejected fast mode")]), "provider rejected fast mode");
  assert.equal(latestAgentTurnError([turn("failed", "old failure"), turn("completed", null)]), null);
  assert.equal(latestAgentTurnError([turn("interrupted", null)]), null);
  assert.equal(latestAgentTurnError([{ ...turn("interrupted", "Provider outcome is unknown"), outcome: "unknown" }]), "Provider outcome is unknown");
});

test("Composer restores the exact draft only for an unchanged pre-admission submission", () => {
  const snapshot = {
    composerIdentity: "draft:session-a:codex:model-a",
    draft: "  - first\n    - **nested**\n\n```md\nraw\n```  ",
    draftRevision: 8,
    composerRevision: 12,
  };
  const current = { ...snapshot, draft: "", hasAttachments: false };
  assert.equal(shouldRestoreComposerDraft({ kind: "admission-failed" }, snapshot, current), true);
  assert.equal(shouldRestoreComposerDraft({ kind: "accepted" }, snapshot, current), false);
  assert.equal(shouldRestoreComposerDraft({ kind: "execution-failed", sessionId: "session-a" }, snapshot, current), false);
  assert.equal(shouldRestoreComposerDraft({ kind: "admission-failed" }, snapshot, { ...current, draft: "new input", draftRevision: 9 }), false);
  assert.equal(shouldRestoreComposerDraft({ kind: "admission-failed" }, snapshot, { ...current, hasAttachments: true }), false);
  assert.equal(shouldRestoreComposerDraft({ kind: "admission-failed" }, snapshot, { ...current, composerIdentity: "session:session-b:codex:model-a" }), false);
});

test("submission classification follows the durable canonical Turn identity", () => {
  const admitted = classifyDurableAgentSubmission("turn:accepted", [{ id: "turn:accepted" }], "session:a");
  assert.partialDeepStrictEqual(admitted, { kind: "execution-failed", admitted: true, sessionId: "session:a" });
  assert.deepEqual(classifyDurableAgentSubmission("turn:rejected", [{ id: "turn:other" }], "session:a"), { kind: "admission-failed" });
});
