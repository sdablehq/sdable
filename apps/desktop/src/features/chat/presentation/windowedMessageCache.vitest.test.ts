import assert from "node:assert/strict";
import { test } from "vitest";
import type { SessionEvent } from "../../../types/session";
import { WindowedMessageCache } from "./windowedMessageCache";
import { projectionMetrics, resetProjectionMetrics } from "./projectEvent";
import { interactionTimeline } from "../interactionTimeline";

test("timeline identities remain complete while only demanded owners are projected", () => {
  const calls: string[] = [];
  const cache = new WindowedMessageCache((event, groups) => { calls.push(event.eventId); return groups; });
  const events: SessionEvent[] = Array.from({ length: 500 }, (_, index) => ({
    eventId: `m${index}`, sequence: index, kind: "assistantMessage", content: `message ${index}`,
    parts: [{ id: `p${index}`, kind: "text", text: `message ${index}`, status: "complete", toolName: null,
      arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }],
  }));
  resetProjectionMetrics();
  const result = cache.reconcile(events, new Map(), "codex", null);
  assert.equal(result.length, 500);
  assert.equal(calls.length, 0);
  for (const event of result.slice(-12)) cache.message(event);
  assert.equal(calls.length, 12);
  const after = projectionMetrics.full;
  cache.message(result[499]!);
  assert.equal(calls.length, 12);
  assert.equal(projectionMetrics.full, after);
});

test("窗口外替换和截短按需投影，未变化消息保持身份", () => {
  const calls: string[] = [];
  const cache = new WindowedMessageCache((event, groups) => { calls.push(event.eventId); return groups; });
  const part = (id: string, text: string) => ({ id, kind: "text" as const, text, status: "complete" as const,
    toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
  const first: SessionEvent = { eventId: "a", sequence: 1, kind: "assistantMessage", content: "", parts: [part("p1", "one"), part("p2", "two")] };
  const second: SessionEvent = { eventId: "b", sequence: 2, kind: "assistantMessage", content: "", parts: [part("p3", "three")] };
  const turns = new Map();
  cache.reconcile([first, second], turns, "codex", null);
  const unchanged = cache.message(second);
  const replacement = { ...first, parts: [part("p1", "replaced")] };
  cache.reconcileOwner("a", replacement, [replacement], turns, "codex", null);
  assert.equal(cache.message(second), unchanged);
  assert.deepEqual(calls, ["b"]);
  assert.equal(cache.message(replacement)[0]?.kind, "part");
  assert.deepEqual(calls, ["b", "a"]);
  const split = interactionTimeline([first], [{ assistantEventId: "a", afterPartId: "p1" }]);
  cache.reconcile(split, turns, "codex", null, [first]);
  assert.equal(split.length, 2);
  for (const segment of split) assert.ok(cache.projection(segment.eventId));
  cache.reconcile([], turns, "codex", null, []);
  assert.equal(cache.projection("a"), undefined);
});

test("窗口外 Steering 分段在读取时保留文本和工具的真实边界", () => {
  const converted: string[] = [];
  const cache = new WindowedMessageCache((event, groups) => { converted.push(event.eventId); return groups; });
  const text = (id: string, body: string) => ({ id, kind: "text" as const, text: body, status: "complete" as const,
    toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
  const before = { ...text("body", "中文😀 **A"), messagePhase: "commentary" as const };
  const tool = { ...text("old", ""), kind: "toolCall" as const, toolName: "mcp.example.read", status: "running" as const };
  const steering: SessionEvent = { eventId: "S", sequence: 2, kind: "userMessage", content: "调整", parts: [], steeringBoundary: {
    userEventId: "S", assistantEventId: "m99", parts: [before, tool].map(part => ({ partId: part.id, textOffsetUtf16: part.text.length })),
  } };
  const updatedTool = { ...tool, status: "complete" as const, result: "完成" };
  const original: SessionEvent = { eventId: "m99", sequence: 1, kind: "assistantMessage", content: "", parts: [
    { ...before, text: before.text + "B**" }, updatedTool,
    { ...tool, id: "new", status: "complete", result: "新工具结果" },
    { ...text("final", "最后回答"), messagePhase: "finalAnswer" },
  ] };
  const facts = [original, steering];
  const timeline = interactionTimeline(facts);
  resetProjectionMetrics();
  cache.reconcile(timeline, new Map(), "codex", null, facts);
  assert.equal(projectionMetrics.full, 0);
  const first = cache.projection(timeline[0]!.eventId)!;
  assert.deepEqual(converted, [timeline[0]!.eventId]);
  const last = cache.projection(timeline[2]!.eventId)!;
  assert.deepEqual(converted, [timeline[0]!.eventId, timeline[2]!.eventId]);
  assert.equal(first.groups[0]!.kind === "part" && first.groups[0]!.part.text, before.text);
  assert.equal(last.groups[0]!.kind === "part" && last.groups[0]!.part.text, "B**");
  const tools = (projection: typeof first) => projection.groups.flatMap(group => group.kind === "agentActivity" ? group.items : []);
  assert.deepEqual(tools(first).map(part => [part.id, part.status, part.result]), [["old", "complete", "完成"]]);
  assert.deepEqual(tools(last).map(part => part.id), ["new"]);
});
