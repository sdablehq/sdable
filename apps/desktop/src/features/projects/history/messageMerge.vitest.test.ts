import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentMessageUpdate, SessionEvent, SessionMessagePart } from "../../../types/session";
import { mergeAgentMessageUpdates } from "./messageMerge.ts";
import { presentationEventsChange, projectChatMessageUpdate } from "../chatEventProjection.ts";

function textPart(id: string, text: string, status: SessionMessagePart["status"] = "running"): SessionMessagePart {
  return { id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}

function base(): SessionEvent {
  return { eventId: "m", sequence: 0, kind: "assistantMessage", content: "body", parts: [textPart("p", "body")] };
}

function update(index: number, revision: number, part: SessionMessagePart,
  appendText: boolean, extra: Partial<AgentMessageUpdate> = {}): AgentMessageUpdate {
  return { streamSessionId: "session", sessionId: "session", eventId: "m", sequence: 0, revision,
    partCount: index + 1, historySnapshotGeneration: 1, parts: [{ index, part, appendText }], ...extra };
}

function apply(events: SessionEvent[], updates: AgentMessageUpdate[]): SessionEvent[] {
  let result = events;
  for (const item of updates) {
    const projection = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, result, item);
    assert.equal(projection.status, "applied");
    result = projection.events;
  }
  return result;
}

function finalText(events: SessionEvent[]): string {
  const part = events[0]?.parts[0];
  return part?.kind === "text" ? part.text : "";
}

test("native facts arriving without body survive batching and later text updates", () => {
  const providerTurns = [{ providerTurnId: "native", startedAtMs: 1000, completedAtMs: 4000, durationMs: 2500 }];
  const facts: AgentMessageUpdate = { ...update(0, 1, textPart("p", ""), false), parts: [], providerTurns };
  const body = update(0, 2, { ...textPart("p", " more"), providerTurnId: "native", providerItemId: "item" }, true);
  const updates = [facts, body];
  const sequential = apply([base()], updates);
  const folded = apply([base()], mergeAgentMessageUpdates(updates));
  assert.deepEqual(folded, sequential);
  assert.deepEqual(folded[0]!.providerTurns, providerTurns);
  assert.equal(folded[0]!.parts[0]!.providerTurnId, "native");
  assert.equal(folded[0]!.eventId, "m");
  assert.equal(presentationEventsChange(folded)?.partIdsChanged, true);
  assert.equal(presentationEventsChange(folded)?.textOnly, false);
  const invalid = projectChatMessageUpdate({ kind: "established", sessionId: "other" }, null, folded,
    { ...facts, revision: 3, providerTurns: [] });
  assert.equal(invalid.status, "ignored");
  assert.deepEqual(invalid.events[0]!.providerTurns, providerTurns);
});

test("folding append, replace and append is identical to applying each update", () => {
  const updates = [
    update(0, 1, textPart("p", " A"), true),
    update(0, 2, textPart("p", " B"), true),
    update(0, 3, textPart("p", "replaced"), false),
    update(0, 4, textPart("p", " C"), true),
  ];
  const sequential = apply([base()], updates);
  const folded = mergeAgentMessageUpdates(updates);
  assert.equal(folded.length, 1);
  assert.equal(folded[0]!.revision, 4);
  assert.equal(finalText(apply([base()], folded)), finalText(sequential));
  assert.equal(finalText(sequential), "replaced C");
});

test("append-only updates fold into one delta against the same base", () => {
  const updates = Array.from({ length: 100 }, (_, position) => update(0, position + 1, textPart("p", `${position},`), true));
  const folded = mergeAgentMessageUpdates(updates);
  assert.equal(folded.length, 1);
  assert.equal(folded[0]!.parts[0]!.appendText, true);
  assert.equal(finalText(apply([base()], folded)), finalText(apply([base()], updates)));
});

test("a revision gap, another event or display ranges break the fold", () => {
  const gap = mergeAgentMessageUpdates([update(0, 1, textPart("p", " A"), true),
    update(0, 3, textPart("p", " B"), true)]);
  assert.equal(gap.length, 2);
  const other = mergeAgentMessageUpdates([update(0, 1, textPart("p", " A"), true),
    { ...update(0, 2, textPart("p", " B"), true), eventId: "other" }]);
  assert.equal(other.length, 2);
  const ranged = mergeAgentMessageUpdates([update(0, 1, textPart("p", " A"), true),
    update(0, 2, textPart("p", " B"), true, { contentRanges: [{ eventId: "m", partId: "p", field: "text",
      inlineBytes: 4, totalBytes: 10, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 2 }] })]);
  assert.equal(ranged.length, 2);
});

test("terminal facts and truncation survive the fold", () => {
  const updates: AgentMessageUpdate[] = [
    update(0, 1, textPart("p", " A"), true),
    update(0, 2, textPart("p", " B"), true),
    { ...update(0, 3, textPart("p", "done", "complete"), false), partCount: 1, contextPreparation: "contextCompaction" },
  ];
  const folded = mergeAgentMessageUpdates(updates);
  assert.equal(folded.length, 1);
  assert.equal(folded[0]!.contextPreparation, "contextCompaction");
  assert.equal(folded[0]!.internalRetry, null);
  assert.equal(folded[0]!.partCount, 1);
  const sequential = apply([base()], updates);
  const once = apply([base()], folded);
  assert.equal(finalText(once), finalText(sequential));
  assert.equal(once[0]?.parts.length, sequential[0]?.parts.length);

  const cleared = mergeAgentMessageUpdates([
    { ...update(0, 1, textPart("p", " A"), true), contextPreparation: "contextCompaction" },
    update(0, 2, textPart("p", " B"), true),
  ]);
  assert.equal(cleared[0]!.contextPreparation, null);
});

test("the last arrival owns the retry wait, including an explicit clear", () => {
  const retry = { reason: "rate limited", attempt: 2, maxAttempts: 4 };
  const observed = mergeAgentMessageUpdates([
    { ...update(0, 1, textPart("p", " A"), true), internalRetry: retry },
    { ...update(0, 2, textPart("p", " B"), true), internalRetry: retry },
  ]);
  assert.equal(observed.length, 1);
  assert.deepEqual(observed[0]!.internalRetry, retry);
  const cleared = mergeAgentMessageUpdates([
    { ...update(0, 1, textPart("p", " A"), true), internalRetry: retry },
    { ...update(0, 2, textPart("p", " B"), true), internalRetry: null },
  ]);
  assert.equal(cleared[0]!.internalRetry, null);
});

test("a same-frame append followed by truncation drops the removed Part", () => {
  const extra = textPart("extra", "extra");
  const updates = [
    { ...update(1, 1, extra, false), partCount: 2 },
    { ...update(0, 2, textPart("p", "body", "complete"), false), partCount: 1 },
  ];
  const folded = mergeAgentMessageUpdates(updates);
  assert.equal(folded.length, 1);
  assert.equal(folded[0]!.parts.length, 1);
  const sequential = apply([base()], updates);
  const once = apply([base()], folded);
  assert.deepEqual(once[0]?.parts.map(part => part.id), sequential[0]?.parts.map(part => part.id));
});

test("the projected event list carries one structural description for the frame", () => {
  const first = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [base()],
    update(0, 1, textPart("p", " A"), true));
  assert.equal(first.status, "applied");
  const change = presentationEventsChange(first.events);
  assert.equal(change?.eventId, "m");
  assert.equal(change?.textOnly, true);
  assert.equal(change?.partCountChanged, false);
  const second = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, first.events,
    update(0, 2, { ...textPart("p", "x", "complete") }, false));
  assert.equal(second.status, "applied");
  assert.equal(presentationEventsChange(second.events)?.textOnly, false);
});

test("an incomplete status inside the same frame survives the fold", () => {
  const updates = [
    update(0, 1, textPart("p", " body", "running"), true),
    update(0, 2, textPart("p", "body body", "incomplete"), false),
  ];
  const sequential = apply([base()], updates);
  const folded = mergeAgentMessageUpdates(updates);
  assert.equal(folded.length, 1);
  const merged = apply([base()], folded);
  assert.deepEqual(merged, sequential);
  assert.equal(merged[0]!.parts[0]!.status, "incomplete");
  assert.equal(finalText(merged), "body body");
});
