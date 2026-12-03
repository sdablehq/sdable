import assert from "node:assert/strict";
import { test } from "vitest";
import { messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";
import type { SessionEvent, SessionMessagePart, SessionMessagePartStatus } from "../../../types/session";
import { activitySummaryPresentation } from "../activityPresentation";
import { serializeActivityItem } from "../activityParts";
import { zhCN } from "../../../i18n/locales/zh-CN";
import { MessagePresentationCache } from "./messageCache";
import { projectEvent } from "./projectEvent";

const reasoningPart = (id: string, text: string, status: SessionMessagePartStatus = "complete"): SessionMessagePart =>
  messagePartFixture({ id, kind: "reasoning", status, text, toolName: null });

const toolPart = (id: string, name: string, status: SessionMessagePartStatus = "complete"): SessionMessagePart =>
  messagePartFixture({ id, kind: "toolCall", status, text: "", toolName: name });

const textPart = (id: string, text: string): SessionMessagePart =>
  messagePartFixture({ id, kind: "text", status: "complete", text });

function event(parts: SessionMessagePart[]): SessionEvent {
  return { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
}

function itemsOf(parts: SessionMessagePart[], active = false) {
  return projectEvent(event(parts), undefined, "custom:local", active).groups
    .flatMap(group => group.kind === "agentActivity" ? group.items.map(serializeActivityItem) : []);
}

function shape(projection: ReturnType<typeof projectEvent>) {
  return projection.groups.map(group => group.kind === "agentActivity"
    ? { kind: group.kind, id: group.id, status: group.status, items: group.items.map(item => [item.id, item.status, item.current ?? false]) }
    : { kind: group.kind, id: group.part.id, text: group.part.text });
}

test("可读推理与相邻工具归入同一过程行", () => {
  const parts = [reasoningPart("reason:0", "Inspect the callers."), toolPart("tool:1", "Read"),
    reasoningPart("reason:2", "Then repair."), toolPart("tool:3", "Edit")];
  const groups = projectEvent(event(parts), undefined, "custom:local").groups;
  assert.deepEqual(groups.map(group => group.kind === "agentActivity" ? group.id : group.part.id),
    ["activity:reason:0"]);
  assert.deepEqual(itemsOf(parts).map(item => item.id), ["reason:0", "tool:1", "reason:2", "tool:3"]);
});

test("可见正文划分过程间隙，正文前后的活动分属不同过程行", () => {
  const parts = [textPart("text:0", "Before."), reasoningPart("reason:1", "Middle."), toolPart("tool:2", "Read"),
    textPart("text:3", "After."), reasoningPart("reason:4", "Tail.")];
  const groups = projectEvent(event(parts), undefined, "custom:local").groups;
  assert.deepEqual(groups.map(group => group.kind === "agentActivity" ? `activity:${group.items.map(item => item.id).join(",")}` : `part:${group.part.id}`),
    ["part:text:0", "activity:reason:1,tool:2", "part:text:3", "activity:reason:4"]);
});

test("活动组封面取最新已观察活动，推理标签来自摘要标题或首句", () => {
  const mixed = itemsOf([reasoningPart("reason:0", "Plan step"), toolPart("tool:1", "Read")]);
  const mixedSummary = activitySummaryPresentation(mixed, zhCN);
  assert.equal(mixedSummary?.id, "tool:1");
  assert.equal(mixedSummary?.label, "Read");

  const tailReasoning = itemsOf([toolPart("tool:0", "Read"), reasoningPart("reason:1", "Plan step")]);
  assert.equal(activitySummaryPresentation(tailReasoning, zhCN)?.id, "tool:0");

  const reasoningOnly = itemsOf([reasoningPart("reason:0", "Plan step")]);
  assert.deepEqual(reasoningOnly.map(item => item.id), ["reason:0"]);
  assert.equal(activitySummaryPresentation(reasoningOnly, zhCN)?.label, "Plan step");
});

test("可读推理原文保留在过程层，不因语言或状态改写", () => {
  for (const text of ["English thought with paths/a.ts", "中文思考，含 English 标识符"]) {
    const groups = projectEvent(event([reasoningPart("reason:0", text)]), undefined, "custom:local").groups;
    assert.equal(groups.length, 1);
    assert.equal(groups[0]?.kind, "agentActivity");
    if (groups[0]?.kind === "agentActivity") {
      assert.equal(groups[0].items[0]?.id, "reason:0");
      assert.equal(serializeActivityItem(groups[0].items[0]!).text, text);
    }
  }
});

test("空推理不产生可见条目", () => {
  const emptyOnly = projectEvent(event([reasoningPart("reason:0", "")]), undefined, "custom:local").groups;
  assert.equal(emptyOnly.length, 0);
  const withTool = projectEvent(event([reasoningPart("reason:0", ""), toolPart("tool:1", "Read")]), undefined, "custom:local").groups;
  assert.deepEqual(withTool.map(group => group.kind === "agentActivity" ? group.id : group.part.id), ["activity:tool:1"]);
});

test("兼容网关把推理写成普通正文时保持普通正文", () => {
  const plainText = event([textPart("text:0", "I should inspect the file first.")]);
  const plainGroups = projectEvent(plainText, undefined, "custom:local").groups;
  assert.equal(plainGroups.length, 1);
  assert.equal(plainGroups[0]?.kind, "part");
  if (plainGroups[0]?.kind === "part") assert.equal(plainGroups[0].part.kind, "text");

  const cache = new MessagePresentationCache<string>((_event, projected) =>
    projected.map(group => group.kind === "agentActivity" ? group.items.map(item => item.id).join(",") : group.part.id).join("|"));
  cache.reconcile([plainText], new Map(), "custom:local", null);
  assert.equal(cache.copyText("assistant"), "I should inspect the file first.");
});

test("推理留在过程层，不进入复制答复", () => {
  const parts = [textPart("text:0", "Answer"), reasoningPart("reason:1", "Private thought")];
  const groups = projectEvent(event(parts), undefined, "custom:local").groups;
  assert.deepEqual(groups.map(group => group.kind === "agentActivity" ? "activity" : group.part.kind), ["text", "activity"]);

  const cache = new MessagePresentationCache<string>((_event, projected) =>
    projected.map(group => group.kind === "agentActivity" ? group.items.map(item => item.id).join(",") : group.part.id).join("|"));
  cache.reconcile([event(parts)], new Map(), "custom:local", null);
  assert.equal(cache.copyText("assistant"), "Answer");
});

test("实时增量与历史全量投影得到同一阅读顺序", () => {
  const parts = [reasoningPart("reason:0", "First."), toolPart("tool:1", "Read")];
  const first = projectEvent(event(parts), undefined, "custom:local", true);
  const appended = [...parts, reasoningPart("reason:2", "Second.", "running")];
  const incremental = projectEvent(event(appended), undefined, "custom:local", true, first, 2);
  const full = projectEvent(event(appended), undefined, "custom:local", true);
  assert.deepEqual(shape(incremental), shape(full));
  assert.deepEqual(full.groups.map(group => group.kind === "agentActivity" ? group.id : group.part.id),
    ["activity:reason:0"]);
});

test("分页后缀不把延续的活动组声明为完成", () => {
  const parts = [toolPart("tool:100", "Read"), toolPart("tool:101", "Read")];
  const windowed: SessionEvent = {
    eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts,
    partWindow: { eventId: "assistant", start: 100, total: 150 },
  };
  const [group] = projectEvent(windowed, undefined, "custom:local").groups;
  assert.equal(group?.kind, "agentActivity");
  if (group?.kind !== "agentActivity") return;
  assert.equal(group.status, "unknown");
  assert.deepEqual(group.items.map(item => item.id), ["tool:100", "tool:101"]);
});
