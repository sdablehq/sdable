import assert from "node:assert/strict";
import { test } from "vitest";
import type { SessionEvent } from "../../types/session.ts";
import { classifyGovernanceEvent, delegatedCoordinationFact, necessaryGovernanceEvents } from "./governancePresentation.ts";
import { projectGovernanceTimeline } from "./interactionTimeline.ts";

function coordination(kind: unknown): SessionEvent {
  const fact = { id: "fact:one", sourceSessionId: "child", sourceTurnId: "child-turn", targetSessionId: "parent", sequence: 4, kind };
  return { eventId: fact.id, sequence: fact.sequence, kind: "systemNotice", source: "delegated", parts: [], content: JSON.stringify(fact) };
}

test("only complete typed coordination envelopes disappear; their exact result remains available to child projection", () => {
  const message = coordination({ message: { delivery_digest: "digest" } });
  const result = coordination({ result: { parent_turn_id: "parent-turn", child_turn_id: "child-turn", status: null, error: "Dispatch failed", delivery_digest: null } });
  for (const event of [message, result]) {
    assert.equal(classifyGovernanceEvent(event).kind, "coordination");
    assert.deepEqual(projectGovernanceTimeline([], [event]).unplaced, []);
  }
  const fact = delegatedCoordinationFact(result);
  assert.ok(fact && "result" in fact.kind);
  assert.equal(fact.kind.result.error, "Dispatch failed");
  assert.equal(fact.kind.result.status, null);
  assert.equal(fact.kind.result.child_turn_id, "child-turn");
  assert.equal(fact.sourceSessionId, "child");
  const realMessage = { ...message, kind: "userMessage" as const, content: "Actual parent instruction" };
  assert.deepEqual(projectGovernanceTimeline([realMessage], [message]).events, [realMessage]);
});

test("unknown, conflicting, truncated, and future coordination content stays readable", () => {
  const known = coordination({ message: { delivery_digest: "digest" } });
  const records = [
    { ...known, content: '{"partial":' },
    { ...known, eventId: "different" },
    { ...known, sequence: 8 },
    coordination({ unknown: {} }),
    coordination({ message: { delivery_digest: "digest", newBusinessBody: "keep" } }),
    coordination({ result: { parent_turn_id: "parent-turn", child_turn_id: "child-turn" } }),
  ];
  assert.deepEqual(projectGovernanceTimeline([], records).unplaced, records);
  assert.ok(records.every(event => classifyGovernanceEvent(event).kind === "unknown"));
});

test("counting removes exact duplicates and coordination while retaining conflicting facts and original historical text", () => {
  const old: SessionEvent = { eventId: "user-input:old", kind: "systemNotice", source: "sdable", sequence: 1, content: "old-type", parts: [] };
  const conflict = { ...old, content: "Different original text" };
  const records = necessaryGovernanceEvents([old, old, coordination({ message: { delivery_digest: "digest" } }), conflict]);
  assert.deepEqual(records, [old, conflict]);
  assert.deepEqual(projectGovernanceTimeline([], records).unplaced, records);
});

test("same Human identity with different confirmation or answer content does not swallow necessary history", () => {
  const confirmation: SessionEvent = { eventId: "human:one", sequence: 1, kind: "humanCommand", source: "sdable", content: "Confirmed old proposal", parts: [] };
  const response: SessionEvent = { ...confirmation, eventId: "user-input:one", kind: "systemNotice" };
  const recordedBody = { ...confirmation, parts: [{ id: "body", kind: "text" as const, text: "Actual admitted instruction", status: "complete" as const, toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
  assert.deepEqual(projectGovernanceTimeline([recordedBody], [confirmation]).unplaced, []);
  assert.deepEqual(projectGovernanceTimeline([{ ...confirmation, content: "Confirmed new proposal" }], [confirmation]).unplaced, [confirmation]);
  assert.deepEqual(projectGovernanceTimeline([{ ...response, content: "Different answer" }], [response]).unplaced, [response]);
});


test("Host-routed child stop intent remains readable without any parent governance or tool receipt", () => {
  const stop = coordination({ stopRequested: { target_turn_id: "child-running-turn" } });
  const fact = JSON.parse(stop.content);
  fact.sourceSessionId = "parent";
  fact.sourceTurnId = "parent-turn";
  fact.targetSessionId = "child";
  const childStop = { ...stop, content: JSON.stringify(fact) };
  const parentGovernance: SessionEvent[] = [];
  assert.deepEqual(projectGovernanceTimeline([], parentGovernance).unplaced, []);
  assert.deepEqual(projectGovernanceTimeline([], [childStop, childStop]).unplaced, [childStop]);
  assert.deepEqual(classifyGovernanceEvent(childStop), { kind: "stopRequested", targetKnown: true });
  const untargeted = { ...childStop, content: JSON.stringify({ ...fact, kind: { stopRequested: { target_turn_id: null } } }) };
  assert.deepEqual(classifyGovernanceEvent(untargeted), { kind: "stopRequested", targetKnown: false });
  assert.deepEqual(necessaryGovernanceEvents([untargeted]), [untargeted]);
});
