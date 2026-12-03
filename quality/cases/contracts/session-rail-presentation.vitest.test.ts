import assert from "node:assert/strict";
import { test } from "vitest";
import { changeBelongsInSessionRail, preferredDiscussionSession, promoteRailSessionOrder, sessionIsActive, sessionRailIndicator } from "../../../apps/desktop/src/features/projects/sessionRailPresentation.ts";
import type { AgentSession } from "../../../apps/desktop/src/types/session.ts";

test("established Session moves to the front without disturbing its peers", () => {
  const order = { project: ["older", "newer", "other"], change: ["attached"] };
  const promoted = promoteRailSessionOrder(order, "project", "fresh");
  assert.deepEqual(promoted, { project: ["fresh", "older", "newer", "other"], change: ["attached"] });
  assert.deepEqual(promoteRailSessionOrder(promoted, "project", "fresh"), promoted);
  assert.deepEqual(order.project, ["older", "newer", "other"]);
});
function session(id: string, changeId: string, status: AgentSession["status"] = "connected"): AgentSession {
  return { id, projectId: "project-1", sessionSpace: "changes", subject: { kind: "change", changeId }, contextChangeIds: [], createdStage: "Draft", attemptId: null, adapter: "codex", title: id, model: null, reasoningEffort: null, serviceTier: null, status, revision: 1, lastError: null, providerSessionId: null, providerWorkspace: null, lastReadSequence: null };
}

test("session rail excludes terminal Changes without deleting history", () => {
  assert.equal(changeBelongsInSessionRail({ stage: "Draft" }), true);
  assert.equal(changeBelongsInSessionRail({ stage: "Running" }), true);
  assert.equal(changeBelongsInSessionRail({ stage: "Ready" }), true);
  assert.equal(changeBelongsInSessionRail({ stage: "Done" }), false);
  assert.equal(changeBelongsInSessionRail({ stage: "Cancelled" }), false);
});

test("running takes precedence over the completion reminder", () => {
  assert.equal(sessionRailIndicator(true, true), "running");
  assert.equal(sessionRailIndicator(false, true), "completion-pending");
  assert.equal(sessionRailIndicator(false, false), null);
});

test("one active Session does not block a different Session", () => {
  const projected = ["session-a"];
  const local: string[] = [];
  assert.equal(sessionIsActive(projected, local, "session-a"), true);
  assert.equal(sessionIsActive(projected, local, "session-b"), false);
});

test("Discussion restores the exact selection, then persisted order, otherwise remains a zero-Session Draft", () => {
  const sessions = [session("older", "change-1"), session("newer", "change-1"), session("other", "change-2")];
  assert.equal(preferredDiscussionSession(sessions, "older", ["newer", "older"], "change-1")?.id, "older");
  assert.equal(preferredDiscussionSession(sessions, "missing", ["newer", "older"], "change-1")?.id, "newer");
  assert.equal(preferredDiscussionSession([], null, [], "change-1"), null);
});

test("Evidence reviewers never become the default writable discussion", () => {
  const review = { ...session("review", "change-1"), trigger: "evidenceReview" as const };
  const worker = session("worker", "change-1");
  const projected = { review: { requesterSessionId: "worker", readyRequestId: null, order: 1, status: "approved" as const } };
  assert.equal(preferredDiscussionSession([review, worker], "review", ["review", "worker"], "change-1", projected)?.id, "worker");
  assert.equal(preferredDiscussionSession([review], "review", ["review"], "change-1", projected), null);
  const missingTrigger = { ...review, trigger: null };
  assert.equal(preferredDiscussionSession([missingTrigger, worker], "review", ["review", "worker"], "change-1", projected)?.id, "worker");
});
