import assert from "node:assert/strict";
import { test } from "vitest";
import type { SessionEvent, SessionMessagePart } from "../../types/session.ts";
import { interactionTimeline } from "./interactionTimeline.ts";

function part(id: string, text: string, kind: SessionMessagePart["kind"] = "text"): SessionMessagePart {
  return { id, text, kind, status: "running", toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}
function assistant(parts: SessionMessagePart[]): SessionEvent {
  return { eventId: "assistant", sequence: 1, kind: "assistantMessage", providerTurnId: "turn", content: "", parts };
}
function steering(id: string, sequence: number, parts: SessionMessagePart[]): SessionEvent {
  return { eventId: id, sequence, kind: "userMessage", content: id, parts: [], steeringBoundary: {
    userEventId: id, assistantEventId: "assistant", parts: parts.map(part => ({ partId: part.id, textOffsetUtf16: part.text.length })),
  } };
}
const reading = (events: SessionEvent[]) => events.map(event => event.kind === "assistantMessage"
  ? event.parts.map(part => part.text || part.id).join("|") : event.content);

test("同一正文和 reasoning 追加中文、emoji、Markdown 时保留 Host 前缀和原身份", () => {
  for (const kind of ["text", "reasoning"] as const) {
    const prefix = part("p", "中文😀 **前半", kind);
    const s = steering("S", 2, [prefix]);
    const grown = assistant([{ ...prefix, text: prefix.text + "后半**\n[链接](https://example.com)" }]);
    const original = structuredClone(grown);
    const projected = interactionTimeline([grown, s]);
    assert.deepEqual(reading(projected), [prefix.text, "S", "后半**\n[链接](https://example.com)"]);
    const segments = projected.filter(event => event.kind === "assistantMessage");
    assert.equal(segments.map(event => event.parts[0]!.text).join(""), grown.parts[0]!.text);
    assert.ok(segments.every(event => event.presentationOwnerEventId === grown.eventId && event.providerTurnId === "turn"));
    assert.equal(segments.filter(event => event.presentationLastSegment).length, 1);
    assert.notEqual(segments[0]!.presentationRegionId, segments[1]!.presentationRegionId);
    assert.deepEqual(grown, original);
    const grownAgain = { ...grown, parts: [{ ...grown.parts[0]!, text: grown.parts[0]!.text + "追加" }] };
    assert.equal(interactionTimeline([grownAgain, s])[0]!.parts[0]!.text, prefix.text);
  }
});

test("多次 Steering、同位置不同身份和重复快照保持 Host 顺序与唯一性", () => {
  const a = part("p", "A");
  const ab = part("p", "AB");
  const s1 = steering("S1", 2, [a]);
  const s2 = steering("S2", 3, [ab]);
  const s3 = steering("S3", 4, [ab]);
  const facts = [assistant([part("p", "ABC")]), s3, s2, s1, s1];
  const projected = interactionTimeline(facts);
  assert.deepEqual(reading(projected), ["A", "S1", "B", "S2", "S3", "C"]);
  assert.equal(new Set(projected.map(event => event.eventId)).size, projected.length);
  assert.deepEqual(interactionTimeline(structuredClone(facts)), projected);
});

test("Turn 起点的 Steering 不生成空助手，后续输出仍归属原 Turn", () => {
  const s = steering("S", 2, []);
  assert.deepEqual(interactionTimeline([assistant([]), s]), [s]);
  const projected = interactionTimeline([assistant([part("p", "随后输出")]), s]);
  assert.deepEqual(reading(projected), ["S", "随后输出"]);
  assert.equal(projected[1]!.presentationOwnerEventId, "assistant");
  assert.equal(projected[1]!.presentationFirstSegment, true);
  assert.equal(projected[1]!.presentationLastSegment, true);
});

test("已有工具状态更新保持首次位置，新工具与正文位于 Steering 后", () => {
  const old = part("old", "运行中的工具标签", "toolCall");
  const s = steering("S", 2, [old]);
  const updated = { ...old, text: "", status: "complete" as const, result: "原工具结果" };
  const next = part("new", "", "toolCall");
  const facts = [assistant([updated, next, part("body", "新正文")]), s];
  const projected = interactionTimeline(facts);
  assert.deepEqual(reading(projected), ["old", "S", "new|新正文"]);
  assert.equal(projected[0]!.parts[0], updated);
  assert.equal(projected.flatMap(event => event.parts).filter(part => part.id === "old").length, 1);
});

test("既有交互锚点不扩张 Steering 前缀，只读插入物只属于完整 Part 结尾", () => {
  const a = part("p", "A");
  const request = { ...part("request", "", "toolCall"), toolName: "mcp.sdable.sdable_request_user_input" };
  const s = steering("S", 4, [a, request]);
  const response: SessionEvent = { eventId: "user-input:answer", sequence: 3, kind: "systemNotice", source: "sdable", content: "回答", parts: [{
    ...part("response", "答案"), arguments: JSON.stringify({ assistantEventId: "assistant", afterPartId: "request" }),
  }] };
  const projected = interactionTimeline([assistant([part("p", "AB"), request]), response, s]);
  assert.deepEqual(reading(projected), ["A|request", "回答", "S", "B"]);
  const textOnly = interactionTimeline([assistant([part("p", "AB")]), steering("S", 2, [a])], [{ assistantEventId: "assistant", afterPartId: "p" }]);
  assert.deepEqual(reading(textOnly), ["A", "S", "B"]);
  assert.equal(textOnly.filter(event => event.presentationEndsAfterPartId === "p").length, 1);
  assert.equal(textOnly.at(-1)!.presentationEndsAfterPartId, "p");
});

test("Provider 已分片历史按实际条目顺序保留，同 Turn 不重新合并", () => {
  const first = assistant([part("a", "A")]);
  const s: SessionEvent = { eventId: "S", sequence: 2, kind: "userMessage", content: "S", parts: [] };
  const last = { ...assistant([part("b", "B")]), eventId: "provider-history:assistant:2", sequence: 3 };
  assert.deepEqual(interactionTimeline([first, s, last]), [first, s, last]);
  assert.deepEqual(reading(interactionTimeline([first, s, last])), ["A", "S", "B"]);
});

test("无边界、未知 Part、越界、断裂代理对和不单调边界均不猜造位置", () => {
  const original = assistant([part("p", "A😀B")]);
  for (const snapshot of [[part("missing", "A")], [part("p", "A😀B多余")], [part("p", "A\ud83d")]]) {
    const s = steering("S", 2, snapshot);
    assert.deepEqual(interactionTimeline([original, s]), [original, s]);
  }
  const unconfirmed: SessionEvent = { eventId: "queued", sequence: 2, kind: "userMessage", content: "输入", parts: [] };
  assert.deepEqual(interactionTimeline([original, unconfirmed]), [original, unconfirmed]);
  const later = steering("later", 2, [part("p", "A😀")]);
  const backwards = steering("backwards", 3, [part("p", "A")]);
  const projected = interactionTimeline([original, later, backwards]);
  assert.deepEqual(reading(projected), ["A😀", "later", "B", "backwards"]);
  assert.equal(projected.at(-1), backwards);
});


test("补读同一 Core 输出的更早原生 Turn 后仍在已确认位置分段", () => {
  const earlier = { ...part("old", "Earlier Turn"), providerTurnId: "old-turn" };
  const before = { ...part("before", "Before"), providerTurnId: "turn" };
  const after = { ...part("after", "After"), providerTurnId: "turn" };
  const s = steering("S", 2, [before]);
  assert.deepEqual(reading(interactionTimeline([assistant([before, after]), s])), ["Before", "S", "After"]);
  assert.deepEqual(reading(interactionTimeline([assistant([earlier, before, after]), s])), ["Earlier Turn", "Before", "S", "After"]);
});
