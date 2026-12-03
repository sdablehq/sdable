import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../../types/session.ts";
import { MessagePresentationCache } from "./messageCache.ts";
import { processRegion } from "./processRegion.ts";
import { interactionTimeline } from "../interactionTimeline.ts";
import { projectChatMessageUpdate } from "../../projects/chatEventProjection.ts";
import { projectEvent, projectionMetrics, resetProjectionMetrics } from "./projectEvent.ts";
import { messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";

function textPart(id: string, text: string): SessionMessagePart {
  return { id, kind: "text", text, status: "complete", toolName: null, arguments: null,
    argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null };
}

function event(id: string, parts: SessionMessagePart[]): SessionEvent {
  return { eventId: id, sequence: Number(id.slice(1)), kind: "assistantMessage", content: "", parts };
}

function turn(revision: number, phase: AgentTurn["phase"]): AgentTurn {
  return { id: "turn", sessionId: "session", eventId: "m99", model: null, reasoningEffort: null,
    serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null,
    status: phase === "terminal" ? "completed" : "running", phase,
    outcome: phase === "terminal" ? "completed" : null, providerTurnId: null,
    startedAtMs: 1_000, finishedAtMs: phase === "terminal" ? 2_000 : null,
    error: null, revision };
}

test("long unchanged history retains every message conversion across a streaming update and unrelated status", () => {
  const conversions: string[] = [];
  const cache = new MessagePresentationCache((source, groups) => {
    conversions.push(source.eventId);
    return { parts: groups };
  });
  const history = Array.from({ length: 100 }, (_, index) => event(`m${index}`, [textPart(`p${index}`, `text ${index}`)]));
  const first = cache.reconcile(history, new Map(), "codex", null);
  const converted = first.map(item => cache.message(item));
  assert.equal(conversions.length, 100);

  const changedPart = textPart("p99", "text 99 continued");
  const streamed = [...history.slice(0, -1), { ...history[99]!, parts: [changedPart] }];
  const second = cache.reconcile(streamed, new Map(), "codex", "m99");
  assert.equal(conversions.length, 101);
  for (let index = 0; index < 99; index++) {
    assert.equal(second[index], first[index]);
    assert.equal(cache.message(second[index]!), converted[index]);
  }
  assert.notEqual(second[99], first[99]);
  assert.deepEqual(conversions.slice(-1), ["m99"]);
  const secondConverted = cache.message(second[99]!);

  const third = cache.reconcile(streamed, new Map([["m99", turn(2, "terminal")]]), "codex", null);
  assert.deepEqual(conversions.slice(-1), ["m99"]);
  assert.equal(conversions.length, 101);
  assert.notEqual(third[99], second[99]);
  assert.equal(cache.message(third[99]!), secondConverted);
  assert.equal(third[0], first[0]);
});

test("one changed Part preserves other groups while phase and interruption recompute only its owner", () => {
  const calls: string[] = [];
  const cache = new MessagePresentationCache((source, groups) => { calls.push(source.eventId); return groups; });
  const parts = Array.from({ length: 80 }, (_, index) => textPart(`part-${index}`, `body ${index}`));
  const original = event("m99", parts);
  cache.reconcile([original], new Map([["m99", turn(1, "streaming")]]), "codex", "m99");
  const initialGroups = cache.projection("m99")!.groups;
  const changed = { ...original, parts: parts.map((part, index) => index === 79 ? textPart(part.id, "updated") : part) };
  cache.reconcile([changed], new Map([["m99", turn(1, "streaming")]]), "codex", "m99");
  const updatedGroups = cache.projection("m99")!.groups;
  assert.equal(calls.length, 2);
  for (let index = 0; index < 79; index++) assert.equal(updatedGroups[index], initialGroups[index]);
  assert.notEqual(updatedGroups[79], initialGroups[79]);

  cache.reconcile([{ ...changed, interrupted: true }], new Map([["m99", turn(2, "terminal")]]), "codex", null);
  assert.equal(calls.length, 3);
  assert.equal(cache.projection("m99")!.groups[0], updatedGroups[0]);
  assert.equal(cache.projection("m99")!.processIds.size, 0);
  cache.reconcile([], new Map(), "codex", null);
  assert.equal(cache.projection("m99"), undefined);
});

test("an inserted Human response keeps one process control without reordering Parts", () => {
  const cache = new MessagePresentationCache((_source, groups) => groups);
  const original = event("m99", [
    { ...textPart("before", "Before request"), messagePhase: "commentary" },
    { ...textPart("request", ""), kind: "toolCall", toolName: "mcp.sdable.sdable_request_user_input", result: "Answered" },
    textPart("unknown", "Unknown remains outside"),
    { ...textPart("after", "After request"), messagePhase: "commentary" },
    { ...textPart("final", "Answer"), messagePhase: "finalAnswer" },
  ]);
  const response: SessionEvent = { eventId: "user-input:answer", sequence: 100, kind: "systemNotice", source: "sdable", content: "问题回答",
    parts: [{ ...textPart("response", "Accepted answer"), arguments: JSON.stringify({ assistantEventId: "m99", afterPartId: "request" }) }] };
  const facts = [original, response];
  const timeline = interactionTimeline(facts);
  cache.reconcile(timeline, new Map([["m99", turn(2, "terminal")]]), "codex", null, facts);
  const projections = timeline.map(item => cache.projection(item.eventId)!);
  const regions = timeline.filter(item => item.kind === "assistantMessage")
    .map(item => processRegion(item, original.eventId, timeline, id => cache.projection(id)));
  const controls = regions.filter(region => region.first && region.ids.size > 0);
  assert.equal(controls.length, 1);
  assert.deepEqual([...controls[0]!.ids], ["activity:request"]);
  const partIds = projections.flatMap(item => item.groups.flatMap(group => group.kind === "agentActivity" ? group.items.map(part => part.id) : [group.part.id]));
  assert.deepEqual(partIds, ["before", "request", "response", "unknown", "after", "final"]);

  cache.reconcile(timeline, new Map([["m99", { ...turn(3, "terminal"), outcome: "failed", status: "failed" }]]), "codex", null, facts);
  assert.ok(timeline.every(item => cache.projection(item.eventId)!.processIds.size === 0));
  assert.deepEqual(timeline.flatMap(item => cache.projection(item.eventId)!.groups.flatMap(group => group.kind === "agentActivity" ? group.items.map(part => part.id) : [group.part.id])),
    ["before", "request", "response", "unknown", "after", "final"]);
});

test("a final answer in a later segment updates an unchanged first segment without replacing its identity", () => {
  const cache = new MessagePresentationCache((_source, groups) => groups);
  const before = event("m99", [{ ...textPart("first", "Process"), messagePhase: "commentary" },
    { ...textPart("request", ""), kind: "toolCall", status: "running", toolName: "Read" }]);
  const boundary = [{ assistantEventId: "m99", afterPartId: "request" }];
  const first = cache.reconcile(interactionTimeline([before], boundary), new Map([["m99", turn(1, "streaming")]]), "codex", "m99", [before]);
  assert.equal(cache.projection("m99")!.processIds.size, 0);
  const after = { ...before, parts: [...before.parts, { ...textPart("final", "Answer"), messagePhase: "finalAnswer" as const }] };
  const second = cache.reconcile(interactionTimeline([after], boundary), new Map([["m99", turn(1, "streaming")]]), "codex", "m99", [after]);
  assert.equal(second[0]!.eventId, first[0]!.eventId);
  assert.deepEqual([...cache.projection("m99")!.processIds], ["activity:request"]);
  assert.equal(second.filter(item => item.presentationLastSegment).length, 1);
});

test("Steering regions retain sliced text and independently group process and updated tools", () => {
  const cache = new MessagePresentationCache((_source, groups) => groups);
  const before = { ...textPart("body", "中文😀 **A"), messagePhase: "commentary" as const };
  const tool = { ...textPart("old", ""), kind: "toolCall" as const, toolName: "mcp.example.read", status: "running" as const };
  const original = event("m99", [before, tool]);
  const steering: SessionEvent = { eventId: "S", sequence: 100, kind: "userMessage", content: "调整", parts: [], steeringBoundary: {
    userEventId: "S", assistantEventId: "m99", parts: original.parts.map(part => ({ partId: part.id, textOffsetUtf16: part.text.length })),
  } };
  const updatedTool = { ...tool, status: "complete" as const, result: "完成" };
  const after = { ...original, parts: [
    { ...before, text: before.text + "B**" }, updatedTool,
    { ...tool, id: "new", result: "新工具结果", status: "complete" as const },
    { ...textPart("final", "最后回答"), messagePhase: "finalAnswer" as const },
  ] };
  const facts = [after, steering];
  const timeline = cache.reconcile(interactionTimeline(facts), new Map([["m99", turn(2, "terminal")]]), "codex", null, facts);
  const first = cache.projection(timeline[0]!.eventId)!;
  const last = cache.projection(timeline[2]!.eventId)!;
  assert.equal(first.groups[0]!.kind === "part" && first.groups[0]!.part.text, before.text);
  assert.equal(last.groups[0]!.kind === "part" && last.groups[0]!.part.text, "B**");
  const tools = (projection: typeof first) => projection.groups.flatMap(group => group.kind === "agentActivity" ? group.items : []);
  assert.deepEqual(tools(first).map(part => [part.id, part.status, part.result]), [["old", "complete", "完成"]]);
  assert.deepEqual(tools(last).map(part => part.id), ["new"]);
  assert.deepEqual([...last.processIds], ["activity:new"]);
  assert.equal(cache.copyText("m99"), before.text + "B**\n\n最后回答");
  for (const outcome of ["failed", "interrupted"] as const) {
    cache.reconcile(interactionTimeline(facts), new Map([["m99", { ...turn(3, "terminal"), outcome, status: outcome }]]), "codex", null, facts);
    assert.ok(timeline.every(item => cache.projection(item.eventId)!.processIds.size === 0));
    assert.equal(cache.projection(timeline[0]!.eventId)!.groups[0]!.kind === "part"
      && (cache.projection(timeline[0]!.eventId)!.groups[0] as { part: SessionMessagePart }).part.text, before.text);
  }
});

test("a plan before Steering cannot consume a later tool even when its live window names that tool", () => {
  const cache = new MessagePresentationCache((_source, groups) => groups);
  const plan = { ...textPart("plan", ""), kind: "plan" as const, arguments: JSON.stringify({
    entries: [{ content: "步骤", status: "in_progress", priority: "high" }], toolCallIds: ["old", "new"], closed: false,
  }) };
  const old = { ...textPart("old", ""), kind: "toolCall" as const, toolData: { name: "mcp.example.read" } };
  const next = { ...old, id: "new", result: "结果" };
  const original = event("m99", [plan, old, next]);
  const steering: SessionEvent = { eventId: "S", sequence: 100, kind: "userMessage", content: "调整", parts: [], steeringBoundary: {
    userEventId: "S", assistantEventId: "m99", parts: [plan, old].map(part => ({ partId: part.id, textOffsetUtf16: part.text.length })),
  } };
  const facts = [original, steering];
  const timeline = cache.reconcile(interactionTimeline(facts), new Map(), "codex", "m99", facts);
  const first = cache.projection(timeline[0]!.eventId)!;
  const last = cache.projection(timeline[2]!.eventId)!;
  assert.equal(first.groups[0]!.kind, "planActivity");
  assert.deepEqual(first.groups[0]!.kind === "planActivity" && first.groups[0]!.items.map(part => part.id), ["old"]);
  assert.deepEqual(last.groups.flatMap(group => group.kind === "agentActivity" ? group.items.map(part => part.id) : []), ["new"]);
});

test("a live append reaches the incremental projection through the update path", () => {
  const parts = Array.from({ length: 16_000 }, (_, index) =>
    messagePartFixture({ id: `tool:${index}`, kind: "toolCall", status: "complete", text: "", toolName: "Read" }));
  const original = event("m99", parts);
  const cache = new MessagePresentationCache((_source, groups) => groups);
  cache.reconcile([original], new Map([["m99", turn(1, "streaming")]]), "standard", "m99");
  const before = cache.projection("m99")!;
  assert.equal(before.groups.length, 1);

  const appended = messagePartFixture({ id: "tool:16000", kind: "toolCall", status: "running", text: "", toolName: "Read" });
  const projection = projectChatMessageUpdate(
    { kind: "established", sessionId: "session" }, null, [original],
    { streamSessionId: "session", sessionId: "session", eventId: "m99", sequence: 0, revision: 1,
 partCount: 16_001, historySnapshotGeneration: 1, parts: [{ index: 16_000, part: appended, appendText: false }] },
  );
  assert.equal(projection.status, "applied");
  resetProjectionMetrics();
  cache.reconcile(projection.events, new Map([["m99", turn(1, "streaming")]]), "standard", "m99");
  assert.equal(projectionMetrics.incremental, 1);
  assert.equal(projectionMetrics.visits, 1);
  const updated = cache.projection("m99")!;
  const group = updated.groups[0]!;
  const oldGroup = before.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  assert.equal(oldGroup.kind, "agentActivity");
  if (group.kind !== "agentActivity" || oldGroup.kind !== "agentActivity") return;
  assert.equal(group.items.length, 16_001);
  assert.equal(group.items[0], oldGroup.items[0]);
  assert.equal(group.items.at(-1)?.id, "tool:16000");
});

function projectionShape(projection: ReturnType<typeof projectEvent>) {
  return projection.groups.map(group => group.kind === "agentActivity"
    ? { kind: group.kind, id: group.id, status: group.status, items: group.items.map(item => [item.id, item.status, item.current ?? false]) }
    : group.kind === "part" ? { kind: group.kind, id: group.part.id }
      : { kind: group.kind, id: group.part.id, items: group.items.map(item => item.id) });
}

test("same-frame updates keep the earliest change so lower indexes are not skipped", () => {
  const parts = Array.from({ length: 16 }, (_, index) =>
    messagePartFixture({ id: `tool:${index}`, kind: "toolCall", status: "complete", text: "", toolName: "Read" }));
  const original = event("m99", parts);
  const cache = new MessagePresentationCache((_source, groups) => groups);
  const turns = new Map([["m99", turn(1, "streaming")]]);
  cache.reconcile([original], turns, "standard", "m99");

  const changedPart = messagePartFixture({ id: "tool:2", kind: "toolCall", status: "complete", text: "", toolName: "Read", result: "完成" });
  const appended = messagePartFixture({ id: "tool:16", kind: "toolCall", status: "running", text: "", toolName: "Read" });
  const first = projectChatMessageUpdate(
    { kind: "established", sessionId: "session" }, null, [original],
    { streamSessionId: "session", sessionId: "session", eventId: "m99", sequence: 0, revision: 1,
 partCount: 16, historySnapshotGeneration: 1,
      parts: [{ index: 2, part: changedPart, appendText: false }] },
  );
  assert.equal(first.status, "applied");
  const second = projectChatMessageUpdate(
    { kind: "established", sessionId: "session" }, null, first.events,
    { streamSessionId: "session", sessionId: "session", eventId: "m99", sequence: 0, revision: 2,
 partCount: 17, historySnapshotGeneration: 1,
      parts: [{ index: 16, part: appended, appendText: false }] },
  );
  assert.equal(second.status, "applied");

  resetProjectionMetrics();
  cache.reconcile(second.events, turns, "standard", "m99");
  const projection = cache.projection("m99")!;
  const items = projection.groups.flatMap(group => group.kind === "agentActivity" ? group.items : []);
  assert.equal(items.find(item => item.id === "tool:2")?.result, "完成");
  const fresh = projectEvent(second.events[0]!, turns.get("m99"), "standard", true);
  assert.deepEqual(projectionShape(projection), projectionShape(fresh));
});
