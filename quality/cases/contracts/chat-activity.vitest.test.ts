import assert from "node:assert/strict";
import { test } from "vitest";
import { serializeActivityItem } from "../../../apps/desktop/src/features/chat/activityParts.ts";
import type { SessionMessagePart, SessionMessagePartKind, SessionMessagePartStatus } from "../../../apps/desktop/src/types/session.ts";
import { chatEventSurfaceIdentityChanged, chatSurfaceOwnsDraft, chatSurfaceOwnsSessionResult, projectChatRecordedEvent, projectChatMessageUpdate, visibleChatEventSessionId } from "../../../apps/desktop/src/features/projects/chatEventProjection.ts";
import { interactionTimeline } from "../../../apps/desktop/src/features/chat/interactionTimeline.ts";
import type { AgentMessageUpdate, SessionEvent } from "../../../apps/desktop/src/types/session.ts";

function part(id: string, kind: SessionMessagePartKind, status: SessionMessagePartStatus = "complete"): SessionMessagePart {
  return { id, kind, status, text: kind === "reasoning" ? "Public summary" : "", toolName: kind === "toolCall" ? "Terminal" : null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null };
}

function required<T>(value: T | undefined): T {
  assert.ok(value !== undefined);
  return value;
}

test("first-Turn deltas survive Session establishment and retain one message", () => {
  const delta: AgentMessageUpdate = { sessionId: "session:owner", streamSessionId: "turn:first", eventId: "assistant:turn:first", historySnapshotGeneration: 1, revision: 1, sequence: 0, partCount: 1, parts: [{ index: 0, part: { ...part("text", "text", "running"), text: "正在" }, appendText: false }] };
  const pending = projectChatMessageUpdate({ kind: "draft" }, "turn:first", [], delta).events;
  const pendingEvent = required(pending[0]);
  assert.equal(pendingEvent.content, "正在");
  const established = projectChatMessageUpdate({ kind: "established", sessionId: delta.sessionId }, null, pending, { ...delta, revision: 2, parts: [{ index: 0, part: { ...delta.parts[0]!.part, text: "推进" }, appendText: true }] }).events;
  assert.equal(established.length, 1);
  const establishedEvent = required(established[0]);
  assert.equal(establishedEvent.content, "正在推进");
  assert.equal(establishedEvent.eventId, pendingEvent.eventId);
  assert.equal(establishedEvent.sequence, pendingEvent.sequence);
});

test("ordinary, edited, reviewer and controlled continuation Turns stay in their Session", () => {
  const surface = { kind: "established", sessionId: "session:owner" } as const;
  let events: SessionEvent[] = [];
  for (const turn of ["human", "edit", "review", "run:session-turn", "run:continuation:1"]) {
    const delta: AgentMessageUpdate = { sessionId: surface.sessionId, streamSessionId: surface.sessionId, eventId: `assistant:turn:${turn}`, historySnapshotGeneration: 1, revision: 1, sequence: events.length, partCount: 1, parts: [{ index: 0, part: { ...part("text", "text"), text: turn }, appendText: false }] };
    events = projectChatMessageUpdate(surface, null, events, delta).events;
    assert.equal(events.at(-1)?.content, turn);
    assert.strictEqual(projectChatMessageUpdate({kind:"established",sessionId:"session:other"}, delta.streamSessionId, events, delta).events, events);
    assert.strictEqual(projectChatMessageUpdate({kind:"draft"}, "turn:new", events, delta).events, events);
    assert.strictEqual(projectChatMessageUpdate({kind:"closed"}, delta.streamSessionId, events, delta).events, events);
  }
  assert.equal(new Set(events.map(event => event.eventId)).size, 5);
  assert.deepEqual(events.map(event => event.sequence), [0, 1, 2, 3, 4]);
});

test("Part updates append Unicode exactly, retain untouched identity and reject inapplicable updates", () => {
  const surface = { kind: "established", sessionId: "session:owner" } as const;
  const initial: AgentMessageUpdate = {
    sessionId: surface.sessionId, streamSessionId: surface.sessionId, eventId: "assistant:one",
    historySnapshotGeneration: 4, revision: 1, sequence: 7, partCount: 2,
    parts: [
      { index: 0, part: { ...part("reason", "reasoning"), text: "Thinking" }, appendText: false },
      { index: 1, part: { ...part("text", "text"), text: "你" }, appendText: false },
    ],
  };
  const first = projectChatMessageUpdate(surface, null, [], initial);
  assert.equal(first.status, "applied");
  const reason = required(first.events[0]?.parts[0]);
  const next = projectChatMessageUpdate(surface, null, first.events, {
    ...initial, revision: 2,
    parts: [{ index: 1, part: { ...initial.parts[1]!.part, text: "好 🌍" }, appendText: true }],
  });
  assert.equal(next.events[0]?.content, "你好 🌍");
  assert.strictEqual(next.events[0]?.parts[0], reason);
  assert.strictEqual(next.events, projectChatMessageUpdate(surface, null, next.events, initial).events);
  const rejected = projectChatMessageUpdate(surface, null, next.events, { ...initial, revision: 4,
    parts: [{ index: 5, part: { ...initial.parts[1]!.part, text: "越界" }, appendText: false }] });
  assert.equal(rejected.status, "ignored");
  assert.strictEqual(rejected.events, next.events);
});

test("context preparation is versioned with its message and clears only on an explicit null delta", () => {
  const surface = { kind: "established", sessionId: "session:owner" } as const;
  const initial: AgentMessageUpdate = {
    sessionId: surface.sessionId, streamSessionId: surface.sessionId, eventId: "assistant:current",
    historySnapshotGeneration: 8, revision: 1, sequence: 11, partCount: 1,
    contextPreparation: "contextCompaction",
    parts: [{ index: 0, part: { ...part("text", "text", "running"), text: "Working" }, appendText: false }],
  };
  const prepared = projectChatMessageUpdate(surface, null, [], initial);
  assert.deepEqual(prepared.contextPreparation, { eventId: "assistant:current", kind: "contextCompaction" });

  const ordinaryUpdate = projectChatMessageUpdate(surface, null, prepared.events, {
    ...initial, revision: 2,
    parts: [{ index: 0, part: { ...initial.parts[0]!.part, text: "Working still" }, appendText: false }],
  }, prepared.contextPreparation);
  assert.deepEqual(ordinaryUpdate.contextPreparation, prepared.contextPreparation);

  const cleared = projectChatMessageUpdate(surface, null, ordinaryUpdate.events, {
    ...initial, revision: 3, contextPreparation: null,
    partCount: 2,
    parts: [
      { index: 0, part: { ...initial.parts[0]!.part, text: "Finished" }, appendText: false },
      { index: 1, part: { ...part("compaction", "toolCall"), toolName: "Compact context" }, appendText: false },
    ],
  }, ordinaryUpdate.contextPreparation);
  assert.equal(cleared.status, "applied");
  assert.equal(cleared.contextPreparation, null);
  assert.equal(cleared.events[0]?.parts.at(-1)?.toolName, "Compact context");

  const ignored = projectChatMessageUpdate({ kind: "established", sessionId: "session:other" }, null,
    cleared.events, { ...initial, revision: 4, contextPreparation: "contextCompaction" }, null);
  assert.equal(ignored.status, "ignored");
  assert.equal(ignored.contextPreparation, null);
});

test("durable interaction answer enters only its Session once and retains transcript order", () => {
  const surface = { kind: "established", sessionId: "session:owner" } as const;
  const assistant: SessionEvent = { eventId: "assistant:turn", sequence: 1, kind: "assistantMessage", content: "Working", parts: [] };
  const answer: SessionEvent = { eventId: "user-input:one", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [part("answer", "text")] };
  const later: SessionEvent = { eventId: "assistant:later", sequence: 3, kind: "assistantMessage", content: "Continuing", parts: [] };
  const projected = projectChatRecordedEvent(surface, [assistant, later], surface.sessionId, answer);
  assert.deepEqual(projected.map((event) => event.eventId), [assistant.eventId, answer.eventId, later.eventId]);
  assert.strictEqual(projectChatRecordedEvent(surface, projected, surface.sessionId, answer), projected);
  assert.strictEqual(projectChatRecordedEvent({ kind: "established", sessionId: "session:other" }, projected, surface.sessionId, answer), projected);
  assert.strictEqual(projectChatRecordedEvent({ kind: "draft" }, projected, surface.sessionId, answer), projected);
});

test("a persisted response anchor places Human input within its Assistant Part stream", () => {
  const assistant: SessionEvent = { eventId: "assistant:turn", sequence: 3, kind: "assistantMessage", content: "", parts: [
    part("before", "text"), part("request", "toolCall"), part("after", "text"),
  ] };
  const answer: SessionEvent = { eventId: "user-input:one", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [
    { ...part("answer", "text"), text: "Dark", arguments: JSON.stringify({ assistantEventId: assistant.eventId, afterPartId: "request" }) },
  ] };
  const projected = interactionTimeline([answer, assistant]);
  assert.equal(projected.length, 3);
  assert.equal(projected[1]?.eventId, answer.eventId);
  assert.equal(new Set(projected.map(event => event.eventId)).size, 3);
  const first = required(projected[0]);
  const last = required(projected[2]);
  assert.equal(first.presentationOwnerEventId, assistant.eventId);
  assert.equal(last.presentationOwnerEventId, assistant.eventId);
  assert.deepEqual(first.parts.map(item => item.id), ["before", "request"]);
  assert.deepEqual(last.parts.map(item => item.id), ["after"]);
  assert.deepEqual(interactionTimeline([answer]), []);
  assert.deepEqual(interactionTimeline([{ ...answer, parts: [{ ...required(answer.parts[0]), arguments: "{}" }] }, assistant]).map(event => event.eventId), [assistant.eventId]);
  assert.equal(required(answer.parts[0]).text, "Dark");
});

test("an established Session projection wins over a background Draft stream", () => {
  const selected = { kind: "established", sessionId: "session-b" } as const;

  assert.equal(visibleChatEventSessionId(selected, "draft-a"), "session-b");
  assert.equal(chatSurfaceOwnsDraft(selected, "draft-a", "draft-a"), false);
  assert.equal(chatSurfaceOwnsSessionResult(selected, "draft-a", "draft-a", "session-a"), false);
  assert.equal(chatSurfaceOwnsSessionResult(selected, "draft-a", "draft-b", "session-b"), true);
  assert.equal(chatEventSurfaceIdentityChanged(
    { kind: "established", sessionId: "session-a" },
    selected,
  ), true);
  assert.equal(chatEventSurfaceIdentityChanged(selected, selected), false);
});

test("a Draft surface accepts only its own stream until the Session is established", () => {
  const draft = { kind: "draft" } as const;

  assert.equal(visibleChatEventSessionId(draft, "draft-b"), "draft-b");
  assert.equal(chatSurfaceOwnsDraft(draft, "draft-b", "draft-a"), false);
  assert.equal(chatSurfaceOwnsDraft(draft, "draft-b", "draft-b"), true);
  assert.equal(chatSurfaceOwnsSessionResult(draft, "draft-b", "draft-b", "session-b"), true);
});

test("message actions require Core settlement and Core clocks do not supply native completion", async () => {
  const { projectMessageTurnFooter } = await import("../../../apps/desktop/src/features/chat/messageTurnPresentation.ts");
  const turn = { phase: "terminal", startedAtMs: 1000, finishedAtMs: 6500 } as import("../../../apps/desktop/src/types/session.ts").AgentTurn;
  assert.deepEqual(projectMessageTurnFooter(undefined), { canCopy: false, finishedAtMs: null });
  for (const phase of ["accepted", "dispatching", "dispatched", "streaming", "settling"] as const) {
    assert.deepEqual(projectMessageTurnFooter({ ...turn, phase }), { canCopy: false, finishedAtMs: null });
  }
  for (const outcome of ["completed", "failed", "interrupted", "unknown"] as const) {
    assert.deepEqual(projectMessageTurnFooter({ ...turn, outcome }), { canCopy: true, finishedAtMs: null });
  }
});

test("non-string historical display fields normalize without changing Part facts", () => {
  const legacyText = { heading: "Inspecting" };
  const malformed: unknown = {
    ...part("reasoning", "reasoning", "running"),
    text: legacyText,
    toolName: 42,
    arguments: { server: "sdable", tool: "sdable_read" },
    result: ["complete"],
  };
  const item: ReturnType<typeof serializeActivityItem> = Reflect.apply(serializeActivityItem, null, [malformed]);
  assert.equal(item.text, '{"heading":"Inspecting"}');
  assert.equal(item.toolName, "42");
  assert.equal(item.arguments, '{"server":"sdable","tool":"sdable_read"}');
  assert.equal(item.result, '["complete"]');
  assert.equal(legacyText instanceof Object, true);
});
