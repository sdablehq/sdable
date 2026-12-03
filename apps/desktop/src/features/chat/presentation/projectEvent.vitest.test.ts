import assert from "node:assert/strict";
import { test } from "vitest";
import { messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";
import type { SessionEvent } from "../../../types/session";
import { projectEvent, projectionMetrics, resetProjectionMetrics } from "./projectEvent";
import { projectSegment } from "./projectSegment";
import { toThreadMessage } from "./threadMessage";

test("a long contiguous activity group keeps exact order and worst status", () => {
  const parts = Array.from({ length: 16_000 }, (_, index) =>
    messagePartFixture({
      id: `tool:${index}`,
      kind: "toolCall",
      status: index === 0 ? "incomplete" : index === 15_999 ? "running" : "complete",
      text: "",
      toolName: "Read",
    }));
  const event: SessionEvent = {
    eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts,
  };
  const projection = projectEvent(event, undefined, "standard", true);
  assert.equal(projection.groups.length, 1);
  const [group] = projection.groups;
  assert.equal(group?.kind, "agentActivity");
  if (group?.kind !== "agentActivity") return;
  assert.equal(group.items.length, 16_000);
  assert.deepEqual(group.items.map(item => item.id), parts.map(part => part.id));
  assert.equal(group.status, "incomplete");
});

function shape(projection: ReturnType<typeof projectEvent>) {
  return projection.groups.map(group => group.kind === "agentActivity"
    ? { kind: group.kind, id: group.id, status: group.status, items: group.items.map(item => [item.id, item.status, item.current ?? false]) }
    : group.kind === "part"
      ? { kind: group.kind, id: group.part.id }
      : { kind: group.kind, id: group.part.id, items: group.items.map(item => item.id) });
}

function activity(count: number): SessionEvent {
  return {
    eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "",
    parts: Array.from({ length: count }, (_, index) => messagePartFixture({
      id: `tool:${index}`, kind: "toolCall", status: "complete", text: "", toolName: "Read",
    })),
  };
}

test("only an explicit native denial splits a live review from adjacent tools, as on replay", () => {
  const initial = activity(1);
  const review = messagePartFixture({
    id: "review", kind: "toolCall", activityKind: "approvalReview", status: "running",
    arguments: JSON.stringify({ review: { status: "inProgress" } }),
  });
  const pending = { ...initial, parts: [...initial.parts, review] };
  const live = projectEvent(pending, undefined, "codex", true);
  assert.equal(live.groups.length, 1);

  for (const status of ["approved", "denied", "timedOut", "aborted", null]) {
    const settled = { ...review, status: "complete" as const, result: JSON.stringify({ review: { status } }) };
    const next = messagePartFixture({ id: "next", kind: "toolCall", status: "complete" });
    const event = { ...initial, parts: [...initial.parts, settled, next] };
    const update = projectEvent(event, undefined, "codex", true, live, 1);
    const members = update.groups.map(group => group.kind === "agentActivity" && group.items.map(item => item.id));
    assert.deepEqual(members, status === "denied" ? [["tool:0"], ["review"], ["next"]] : [["tool:0", "review", "next"]]);
    assert.deepEqual(shape(update), shape(projectEvent(event, undefined, "codex", true)));
  }
});

test("a tail update reuses every stable member and visits only the changed suffix", () => {
  const initial = activity(16_000);
  resetProjectionMetrics();
  const first = projectEvent(initial, undefined, "standard", true);
  assert.equal(projectionMetrics.full, 1);
  assert.equal(projectionMetrics.visits, 16_000);

  const changed = [...initial.parts];
  changed[15_999] = messagePartFixture({ id: "tool:15999", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" });
  const updated = { ...initial, parts: changed };
  resetProjectionMetrics();
  const incremental = projectEvent(updated, undefined, "standard", true, first, 15_999);
  assert.equal(projectionMetrics.incremental, 1);
  assert.equal(projectionMetrics.visits, 1);

  assert.deepEqual(shape(incremental), shape(projectEvent(updated, undefined, "standard", true)));
  const initialGroup = first.groups[0]!;
  const updatedGroup = incremental.groups[0]!;
  assert.equal(initialGroup.kind, "agentActivity");
  assert.equal(updatedGroup.kind, "agentActivity");
  if (initialGroup.kind !== "agentActivity" || updatedGroup.kind !== "agentActivity") return;
  assert.equal(updatedGroup.items[0], initialGroup.items[0]);
  assert.equal(updatedGroup.items.at(-2), initialGroup.items.at(-2));
  assert.notEqual(updatedGroup.items.at(-1), initialGroup.items.at(-1));
  assert.equal(updatedGroup.status, "incomplete");
});

test("an append projects only the new members and keeps the group order", () => {
  const initial = activity(16_000);
  const first = projectEvent(initial, undefined, "standard", true);
  const appended = { ...initial, parts: [...initial.parts,
    messagePartFixture({ id: "tool:16000", kind: "toolCall", status: "running", text: "", toolName: "Read" })] };
  resetProjectionMetrics();
  const incremental = projectEvent(appended, undefined, "standard", true, first, 16_000);
  assert.equal(projectionMetrics.incremental, 1);
  assert.equal(projectionMetrics.visits, 1);
  assert.deepEqual(shape(incremental), shape(projectEvent(appended, undefined, "standard", true)));
  const group = incremental.groups[0]!;
  const firstGroup = first.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  assert.equal(firstGroup.kind, "agentActivity");
  if (group.kind !== "agentActivity" || firstGroup.kind !== "agentActivity") return;
  assert.equal(group.items.length, 16_001);
  assert.equal(group.items[0], firstGroup.items[0]);
  assert.equal(group.items.at(-2), firstGroup.items.at(-1));
});

test("a head replacement keeps members before it stable and removes the truncated tail", () => {
  const initial = activity(16_000);
  const first = projectEvent(initial, undefined, "standard", true);
  const changed = [...initial.parts];
  changed[8_000] = messagePartFixture({ id: "tool:8000", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" });
  const replaced = { ...initial, parts: changed };
  const incremental = projectEvent(replaced, undefined, "standard", true, first, 8_000);
  assert.deepEqual(shape(incremental), shape(projectEvent(replaced, undefined, "standard", true)));
  const group = incremental.groups[0]!;
  const oldGroup = first.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  assert.equal(oldGroup.kind, "agentActivity");
  if (group.kind !== "agentActivity" || oldGroup.kind !== "agentActivity") return;
  assert.equal(group.items[0], oldGroup.items[0]);
  assert.equal(group.items[7_999], oldGroup.items[7_999]);
  assert.equal(group.status, "incomplete");

  const truncated = { ...initial, parts: initial.parts.slice(0, 8_000) };
  resetProjectionMetrics();
  const shortened = projectEvent(truncated, undefined, "standard", true, first, 8_000);
  assert.deepEqual(shape(shortened), shape(projectEvent(truncated, undefined, "standard", true)));
  const truncatedGroup = shortened.groups[0]!;
  assert.equal(truncatedGroup.kind, "agentActivity");
  if (truncatedGroup.kind !== "agentActivity") return;
  assert.equal(truncatedGroup.items.length, 8_000);
  assert.equal(truncatedGroup.status, "complete");
});

test("a mixed text and activity message only regroups the changed tail", () => {
  const text = (id: string) => messagePartFixture({ id, kind: "text", status: "complete", text: id, toolName: null });
  const tool = (id: string) => messagePartFixture({ id, kind: "toolCall", status: "complete", text: "", toolName: "Read" });
  const parts = [text("t0"), tool("a0"), tool("a1"), text("t1"), tool("b0"), text("t2")];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "standard", false);
  const appended: SessionEvent = { ...initial, parts: [...parts, tool("c0"), tool("c1")] };
  resetProjectionMetrics();
  const incremental = projectEvent(appended, undefined, "standard", false, first, parts.length);
  assert.equal(projectionMetrics.visits, 2);
  assert.deepEqual(shape(incremental), shape(projectEvent(appended, undefined, "standard", false)));
  assert.equal(incremental.groups.at(-1)?.kind, "agentActivity");

  const replacedParts = [...parts];
  replacedParts[4] = messagePartFixture({ id: "b0", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" });
  const replaced: SessionEvent = { ...initial, parts: replacedParts };
  const changed = projectEvent(replaced, undefined, "standard", false, first, 4);
  assert.deepEqual(shape(changed), shape(projectEvent(replaced, undefined, "standard", false)));
});

test("a Plan in the change forces one full projection instead of an incremental guess", () => {
  const parts = [messagePartFixture({ id: "tool:0", kind: "toolCall", status: "complete", text: "", toolName: "Read" })];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "standard", false);
  const plan = messagePartFixture({
    id: "plan", kind: "plan", status: "complete",
    arguments: JSON.stringify({ entries: [{ content: "step", status: "pending" }], toolCallIds: ["tool:0"], closed: false }),
  });
  const withPlan: SessionEvent = { ...initial, parts: [...parts, plan] };
  resetProjectionMetrics();
  const projection = projectEvent(withPlan, undefined, "standard", false, first, parts.length);
  assert.equal(projectionMetrics.full, 1);
  assert.equal(projectionMetrics.incremental, 0);
  assert.deepEqual(shape(projection), shape(projectEvent(withPlan, undefined, "standard", false)));
});

test("a suffix window does not present a group that continues from unloaded members as complete", () => {
  const parts = [
    messagePartFixture({ id: "tool:100", kind: "toolCall", status: "complete", text: "", toolName: "Read" }),
    messagePartFixture({ id: "tool:101", kind: "toolCall", status: "complete", text: "", toolName: "Read" }),
  ];
  const event: SessionEvent = {
    eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts,
    partWindow: { eventId: "assistant", start: 100, total: 150 },
  };
  const projection = projectEvent(event, undefined, "standard", false);
  const [group] = projection.groups;
  assert.equal(group?.kind, "agentActivity");
  if (group?.kind !== "agentActivity") return;
  assert.equal(group.status, "unknown");
});

test("an append clears the previous current member and its visibility", () => {
  const parts = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "complete", text: "", toolName: "Read" }),
    messagePartFixture({ id: "tool:1", kind: "toolCall", status: "running", text: "", toolName: "Read" }),
  ];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "codex", true);
  const firstGroup = first.groups[0]!;
  assert.equal(firstGroup.kind, "agentActivity");
  if (firstGroup.kind !== "agentActivity") return;
  assert.equal(firstGroup.items.at(-1)?.current, true);
  const appended: SessionEvent = { ...initial, parts: [...parts,
    messagePartFixture({ id: "tool:2", kind: "toolCall", status: "running", text: "", toolName: "Read" })] };
  const incremental = projectEvent(appended, undefined, "codex", true, first, 2);
  assert.deepEqual(shape(incremental), shape(projectEvent(appended, undefined, "codex", true)));
  const group = incremental.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.deepEqual(group.items.map(item => [item.id, item.current ?? false]),
    [["tool:0", false], ["tool:1", false], ["tool:2", true]]);
});

test("a replacement that joins the retained group keeps its worst status", () => {
  const parts = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" }),
    messagePartFixture({ id: "text:1", kind: "text", status: "complete", text: "分隔", toolName: null }),
    messagePartFixture({ id: "tool:2", kind: "toolCall", status: "complete", text: "", toolName: "Read" }),
  ];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "codex", false);
  const replacedParts = [...parts];
  replacedParts[1] = messagePartFixture({ id: "reason:1", kind: "toolCall", status: "complete", text: "", toolName: "Read" });
  const replaced: SessionEvent = { ...initial, parts: replacedParts };
  const incremental = projectEvent(replaced, undefined, "codex", false, first, 1);
  assert.deepEqual(shape(incremental), shape(projectEvent(replaced, undefined, "codex", false)));
  const groups = incremental.groups;
  assert.equal(groups.length, 1);
  assert.equal(groups[0]?.kind, "agentActivity");
  if (groups[0]?.kind !== "agentActivity") return;
  assert.equal(groups[0].status, "incomplete");
});

test("deleting a running tail promotes the new tail or falls back exactly", () => {
  const parts = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "running", text: "", toolName: "Read" }),
    messagePartFixture({ id: "tool:1", kind: "toolCall", status: "running", text: "", toolName: "Read" }),
  ];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "standard", true);
  const truncated: SessionEvent = { ...initial, parts: [parts[0]!] };
  const incremental = projectEvent(truncated, undefined, "standard", true, first, 1);
  assert.deepEqual(shape(incremental), shape(projectEvent(truncated, undefined, "standard", true)));
  const group = incremental.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.equal(group.items.at(-1)?.id, "tool:0");
  assert.equal(group.items.at(-1)?.current, true);

  const completed = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "complete", text: "", toolName: "Read" }),
    parts[1]!,
  ];
  const before: SessionEvent = { ...initial, parts: completed };
  const completedFirst = projectEvent(before, undefined, "standard", true);
  const completedTruncated: SessionEvent = { ...before, parts: [completed[0]!] };
  const completedIncremental = projectEvent(completedTruncated, undefined, "standard", true, completedFirst, 1);
  assert.deepEqual(shape(completedIncremental), shape(projectEvent(completedTruncated, undefined, "standard", true)));
  const completedGroup = completedIncremental.groups[0]!;
  const oldGroup = completedFirst.groups[0]!;
  assert.equal(completedGroup.kind, "agentActivity");
  assert.equal(oldGroup.kind, "agentActivity");
  if (completedGroup.kind !== "agentActivity" || oldGroup.kind !== "agentActivity") return;
  assert.equal(completedGroup.items[0], oldGroup.items[0]);
  assert.equal(completedGroup.items.at(-1)?.current, false);
});

test("a hidden current reasoning keeps the retained group worst status", () => {
  const parts = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" }),
    messagePartFixture({ id: "reason:1", kind: "reasoning", status: "running", text: "", toolName: null }),
  ];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "standard", true);
  const changed = [
    parts[0]!,
    messagePartFixture({ id: "reason:1", kind: "reasoning", status: "complete", text: "", toolName: null }),
    messagePartFixture({ id: "tool:2", kind: "toolCall", status: "running", text: "", toolName: "Read" }),
  ];
  const updated: SessionEvent = { ...initial, parts: changed };
  const incremental = projectEvent(updated, undefined, "standard", true, first, 1);
  assert.deepEqual(shape(incremental), shape(projectEvent(updated, undefined, "standard", true)));
  const group = incremental.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.deepEqual(group.items.map(item => item.id), ["tool:0", "tool:2"]);
  assert.equal(group.status, "incomplete");
});

test("appending after a hidden current reasoning keeps the retained counters", () => {
  const parts = [
    messagePartFixture({ id: "tool:0", kind: "toolCall", status: "incomplete", text: "", toolName: "Read" }),
    messagePartFixture({ id: "reason:1", kind: "reasoning", status: "running", text: "", toolName: null }),
  ];
  const initial: SessionEvent = { eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts };
  const first = projectEvent(initial, undefined, "standard", true);
  const appended: SessionEvent = { ...initial, parts: [...parts,
    messagePartFixture({ id: "tool:2", kind: "toolCall", status: "running", text: "", toolName: "Read" })] };
  const incremental = projectEvent(appended, undefined, "standard", true, first, 2);
  assert.deepEqual(shape(incremental), shape(projectEvent(appended, undefined, "standard", true)));
  const group = incremental.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.equal(group.status, "incomplete");
});

test("明确失败与缺终态分别保留，增量替换和截短不抹去其它失败或后续运行", () => {
  const tool = (id: string, status: SessionEvent["parts"][number]["status"]) =>
    messagePartFixture({ id, kind: "toolCall", status, toolName: "Read", result: `原诊断:${id}` });
  let source: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "",
    parts: [tool("failed", "failed"), tool("missing", "incomplete"), tool("tail", "running")] };
  let projected = projectEvent(source, undefined, "standard", true);
  const group = projected.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.equal(group.status, "failed");
  assert.equal(group.activeCount, 1);
  assert.deepEqual(group.items.map(item => item.status), ["failed", "incomplete", "running"]);
  const sdk = toThreadMessage(source, projected.groups).content[0]!;
  assert.equal(sdk.type, "tool-call");
  if (sdk.type === "tool-call") assert.equal("result" in sdk, false, "旧失败不提前完成合成过程，后续仍运行");
  const sliced = projectSegment({ ...source, presentationOwnerEventId: source.eventId, parts: [source.parts[1]!] }, projected);
  assert.equal(sliced.groups[0]?.kind === "agentActivity" && sliced.groups[0].status, "incomplete");
  for (const [parts, changedFrom] of [
    [[source.parts[0]!, source.parts[1]!, tool("tail", "failed")], 2],
    [[source.parts[0]!, source.parts[1]!, tool("tail", "incomplete")], 2],
    [[source.parts[0]!, source.parts[1]!], 2],
    [[tool("failed", "complete"), source.parts[1]!], 0],
  ] as const) {
    source = { ...source, parts: [...parts] };
    projected = projectEvent(source, undefined, "standard", true, projected, changedFrom);
    assert.deepEqual(shape(projected), shape(projectEvent(source, undefined, "standard", true)));
  }
  const finalGroup = projected.groups[0]!;
  assert.equal(finalGroup.kind === "agentActivity" && finalGroup.status, "incomplete");
});

test("无详情的原生failed仍可读，SDK保留错误标识而incomplete不伪装失败", () => {
  for (const status of ["failed", "incomplete"] as const) {
    const part = messagePartFixture({ id: status, kind: "toolCall", status, text: "", toolName: "Read" });
    const source: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts: [part] };
    const projection = projectEvent(source, undefined, "standard");
    if (status === "failed") assert.equal(projection.groups[0]?.kind === "agentActivity" && projection.groups[0].detailCount, 1);
    const sdk = toThreadMessage(source, [{ kind: "part", part }]).content[0]!;
    assert.equal(sdk.type === "tool-call" && sdk.isError, status === "failed");
    assert.equal(sdk.type === "tool-call" && sdk.providerMetadata?.sdable?.partStatus, status);
  }
});

test("并行工具交错结束时封面回到仍活跃的较早工具，历史与收尾静态", () => {
  const tool = (id: string, status: SessionEvent["parts"][number]["status"]) =>
    messagePartFixture({ id, kind: "toolCall", status, text: "", toolName: id });
  const event: SessionEvent = { eventId: "parallel", sequence: 0, kind: "assistantMessage", content: "",
    parts: [tool("A", "running"), tool("B", "running")] };

  const first = projectEvent(event, undefined, "standard", true);
  const firstGroup = first.groups[0]!;
  assert.equal(firstGroup.kind, "agentActivity");
  if (firstGroup.kind !== "agentActivity") return;
  assert.equal(firstGroup.cover?.id, "B");
  assert.equal(firstGroup.activeTool?.id, "B");
  assert.equal(firstGroup.staticCover?.id, "B");
  assert.equal(firstGroup.coverActive, true);

  const bFinished: SessionEvent = { ...event, parts: [event.parts[0]!, tool("B", "complete")] };
  const incremental = projectEvent(bFinished, undefined, "standard", true, first, 1);
  assert.deepEqual(shape(incremental), shape(projectEvent(bFinished, undefined, "standard", true)));
  const secondGroup = incremental.groups[0]!;
  assert.equal(secondGroup.kind, "agentActivity");
  if (secondGroup.kind !== "agentActivity") return;
  assert.equal(secondGroup.cover?.id, "A");
  assert.equal(secondGroup.activeTool?.id, "A");
  assert.equal(secondGroup.staticCover?.id, "B");
  assert.equal(secondGroup.coverActive, true);

  const finished: SessionEvent = { ...event, parts: [tool("A", "complete"), tool("B", "complete")] };
  const settled = projectEvent(finished, undefined, "standard", true, incremental, 0);
  assert.deepEqual(shape(settled), shape(projectEvent(finished, undefined, "standard", true)));
  const settledGroup = settled.groups[0]!;
  assert.equal(settledGroup.kind, "agentActivity");
  if (settledGroup.kind !== "agentActivity") return;
  assert.equal(settledGroup.activeTool, null);
  assert.equal(settledGroup.cover?.id, "B");
  assert.equal(settledGroup.coverActive, false);
});

test("非当前轮的历史运行状态保持静态封面", () => {
  const event: SessionEvent = { eventId: "history", sequence: 0, kind: "assistantMessage", content: "",
    parts: [messagePartFixture({ id: "A", kind: "toolCall", status: "running", text: "", toolName: "A" })] };
  const group = projectEvent(event, undefined, "standard", false).groups[0]!;
  assert.equal(group.kind, "agentActivity");
  if (group.kind !== "agentActivity") return;
  assert.equal(group.cover?.id, "A");
  assert.equal(group.coverActive, false);
});
