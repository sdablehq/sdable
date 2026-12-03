import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentSession, SessionEvent, SessionMessagePart } from "../../types/session.ts";
import { createdChangesForSession } from "./sessionFeedback.ts";

const session = { id: "parent", projectId: "project", sessionSpace: "changes", subject: null, status: "connected" } as AgentSession;
const receipt = { id: "created", projectId: "project", title: "A Change", description: "Actual introduction", stage: "Draft" as const };
const tool = { id: "create", kind: "toolCall", toolName: "sdable_create_change", toolData: { name: "sdable_create_change", kind: "other" }, status: "complete", text: "", arguments: null, argumentsTruncated: false, result: JSON.stringify(receipt), resultTruncated: false, actionExecutionId: null } as SessionMessagePart;
const event = { eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "", parts: [tool] } as SessionEvent;

test("a unique completed Assistant Part does not prove Host creation attribution", () => {
  const [result] = createdChangesForSession(session, [event], []);
  assert.equal(result?.anchor, null);
  assert.equal(result?.id, "created");
  assert.equal(result?.introduction, receipt.description);
});

test("duplicate creation receipts or ambiguous event and Part identities retain one unplaced result", () => {
  for (const events of [
    [event, { ...event, eventId: "retry" }],
    [event, { ...event, parts: [] }],
    [{ ...event, parts: [tool, { ...tool, kind: "text" as const, id: tool.id, result: null }] }],
    [{ ...event, kind: "toolResult" as const }],
  ]) {
    const results = createdChangesForSession(session, events, []);
    assert.equal(results.length, 1);
    assert.equal(results[0]?.anchor, null);
  }
  assert.equal(createdChangesForSession(session, [event], [])[0]?.anchor, null);
});

test("unproven, truncated and foreign creation output never becomes a positioned success", () => {
  for (const patch of [
    { resultTruncated: true }, { status: "running" }, { result: "invalid" },
    { result: JSON.stringify({ ...receipt, projectId: "other" }) },
    { result: JSON.stringify({ isError: true, structuredContent: receipt }) },
  ]) assert.deepEqual(createdChangesForSession(session, [{ ...event, parts: [{ ...tool, ...patch } as SessionMessagePart] }], []), []);
});
