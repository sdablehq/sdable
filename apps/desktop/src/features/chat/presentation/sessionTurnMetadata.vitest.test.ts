import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import { SessionPresentationIndex } from "./sessionIndex";
import type { SessionPresentationInputs } from "./sessionIndexInputs";
import { turnMetadataOwners } from "./sessionTurnMetadata";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./workMetrics";
const makeTurn = (id: string, eventId: string): AgentTurn => ({ id, sessionId: "s", eventId, model: null,
  reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null,
  status: "running", phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1, finishedAtMs: null, error: null, revision: 1 });
function input(events: SessionEvent[], turns: readonly AgentTurn[], turn: AgentTurn | null, runningEventId: string | null): SessionPresentationInputs {
  return { scope: "s", sessionId: "s", events, turns, turn, runningEventId, adapter: "standard", governanceEvents: [], requests: [], boundaries: [], revisionAnchors: [], insertions: [], actionExecutions: [] };
}
function messages(length: number) {
  return Array.from({ length }, (_, i): SessionEvent => ({ eventId: `m${i}`, sequence: i, kind: "assistantMessage", content: `body ${i}`,
    parts: [{ id: `p${i}`, kind: "text", text: `body ${i}`, status: "complete", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] }));
}

test.each([100, 1000])("replaced Core Turn facts touch two owners without reading %i source messages", length => {
  let reads = 0;
  const events = new Proxy(messages(length), { get(array, key, receiver) {
    if (typeof key === "string" && /^(0|[1-9]\d*)$/.test(key)) reads++;
    return Reflect.get(array, key, receiver);
  } });
  const first = makeTurn("old", "m0"), next = makeTurn("next", `m${length - 1}`);
  const before = input(events, [first], first, "m0");
  const index = new SessionPresentationIndex(event => ({ id: event.eventId })); index.update(before);
  const stable = index.messageById.get("m1");
  const old = index.messageById.get("m0");
  const terminal: AgentTurn = { ...first, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2, revision: 2 };
  const after = { ...before, turns: [terminal, next], turn: next, runningEventId: next.eventId };
  reads = 0; resetPresentationWorkMetrics(); index.update(after);
  assert.equal(reads, 0);
  assert.equal(presentationWorkMetrics.governanceBuilds, 0);
  assert.equal(presentationWorkMetrics.placementBuilds, 0);
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.presentationOwnerVisits, 2);
  assert.equal(index.isMessageRunning("m0"), false);
  assert.equal(index.isMessageRunning(next.eventId), true);
  assert.equal(index.messageById.get("m1"), stable);
  assert.notEqual(index.messageById.get("m0"), old);
});

test("new Turn identity referenced by an existing interaction keeps structural validation", () => {
  const events = messages(1), next = makeTurn("continuation", "m0");
  const before = input(events, [], null, null);
  before.requests = [{ requestId: "q", sessionId: "s", turnId: "origin", revision: 1, processed: true,
    presentation: "blocker", continuation: { commandId: "command", turnId: "continuation", error: null },
    payload: { kind: "questions", arguments: { questions: [] } } }];
  const current = new Map<string, AgentTurn>();
  assert.equal(turnMetadataOwners(before, { ...before, turn: next, runningEventId: "m0" }, current), null);
  assert.equal(current.size, 0);
});


test("a replaced list of equivalent Turn facts preserves every owner", () => {
  const events = messages(1000), turns = events.map(event => makeTurn(event.eventId, event.eventId));
  const before = input(events, turns, turns.at(-1)!, turns.at(-1)!.eventId);
  const index = new SessionPresentationIndex(event => ({ id: event.eventId })); index.update(before);
  const snapshot = index.events;
  resetPresentationWorkMetrics();
  index.update({ ...before, turns: turns.map(turn => ({ ...turn })), turn: { ...turns.at(-1)! } });
  assert.equal(index.events, snapshot);
  assert.equal(presentationWorkMetrics.presentationOwnerVisits, 0);
  assert.equal(presentationWorkMetrics.governanceBuilds, 0);
});
