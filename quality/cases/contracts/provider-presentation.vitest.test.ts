import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../../apps/desktop/src/types/session.ts";
import { projectEvent } from "../../../apps/desktop/src/features/chat/presentation/projectEvent.ts";
import { serializeActivityItem } from "../../../apps/desktop/src/features/chat/activityParts.ts";
import { required } from "../../fixtures/assertions.ts";
import { activitySummaryPresentation } from "../../../apps/desktop/src/features/chat/activityPresentation.ts";
import { zhCN } from "../../../apps/desktop/src/i18n/locales/zh-CN.ts";

const adapters = ["codex", "claude", "cursor", "opencode", "custom:local", "standard"];

function part(id: string, kind: SessionMessagePart["kind"], extras: Partial<SessionMessagePart> = {}): SessionMessagePart {
  return { id, kind, text: "", toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null, status: "complete", ...extras };
}
function event(parts: SessionMessagePart[]): SessionEvent {
  return { eventId: "assistant:one", sequence: 1, kind: "assistantMessage", content: "", parts };
}
function turn(phase: AgentTurn["phase"], outcome: AgentTurn["outcome"] = null): AgentTurn {
  return { id: "turn:one", sessionId: "session:one", model: null, reasoningEffort: null, serviceTier: null,
    actionExecutionId: null, permissionMode: null, inputFingerprint: null, eventId: "assistant:one", status: "running",
    phase, outcome, providerTurnId: null, startedAtMs: 1, finishedAtMs: null, error: null, revision: 1 };
}
function group(projected: ReturnType<typeof projectEvent>) {
  const value = required(projected.groups.find(item => item.kind === "agentActivity"));
  assert.equal(value.kind, "agentActivity");
  if (value.kind !== "agentActivity") throw new Error("Expected an agent activity group");
  return value;
}
function shape(projected: ReturnType<typeof projectEvent>) {
  return projected.groups.map(value => value.kind === "agentActivity"
    ? { id: value.id, status: value.status, cover: value.cover?.id ?? null,
      items: value.items.map(item => [item.id, item.kind, item.status, item.current ?? false]) }
    : value.kind === "planActivity"
      ? { kind: value.kind, id: value.part.id, items: value.items.map(item => item.id) }
      : { kind: value.kind, id: value.part.id });
}

test("every ACP adapter projects the same canonical activity facts identically", () => {
  const parts = [
    part("reason", "reasoning", { text: "Observed detail" }),
    part("read", "toolCall", { toolName: "Read source", toolData: { name: "read_file", kind: "read" } }),
    part("task", "toolCall", { toolName: "Task", toolData: { name: "task", kind: "think" }, status: "incomplete", result: "Task failed" }),
    part("answer", "text", { text: "Answer" }),
    part("next", "toolCall", { toolName: "Run", toolData: { name: "exec", kind: "execute" } }),
  ];
  const expected = shape(projectEvent(event(parts), undefined, adapters[0]));
  for (const adapter of adapters.slice(1)) {
    assert.deepEqual(shape(projectEvent(event(parts), undefined, adapter)), expected);
  }
  assert.deepEqual(group(projectEvent(event(parts), undefined, "custom:local")).items.map(item => item.id),
    ["reason", "read", "task"]);
});

test("readable reasoning joins adjacent tools in one process row", () => {
  const parts = [
    part("reason", "reasoning", { text: "Inspect first" }),
    part("read", "toolCall", { toolName: "Read", toolData: { kind: "read", name: "read" } }),
    part("edit", "toolCall", { toolName: "Edit", toolData: { kind: "edit", name: "edit" } }),
  ];
  const projected = projectEvent(event(parts), undefined, "custom:local");
  assert.deepEqual(projected.groups.map(value => value.kind === "agentActivity" ? value.id : value.part.id),
    ["activity:reason"]);
  const activity = group(projected);
  assert.deepEqual(activity.items.map(item => item.id), ["reason", "read", "edit"]);
  assert.equal(required(activity.cover).id, "edit");
  const items = activity.items.map(serializeActivityItem);
  assert.equal(activitySummaryPresentation(items, zhCN)?.id, "edit");
  assert.equal(items.some(item => item.kind === "reasoning"), true);
});

test("parent tool labels come from normalized Part facts for every adapter", () => {
  const parts = [
    part("late-child", "toolCall", { toolName: "Child", toolData: { parentToolCallId: "parent" } }),
    part("parent", "toolCall", { toolName: "Parent" }),
    part("missing", "toolCall", { toolData: { parentToolCallId: "absent" } }),
    part("self", "toolCall", { toolData: { parentToolCallId: "self" } }),
    part("cycle-a", "toolCall", { toolData: { parentToolCallId: "cycle-b" } }),
    part("cycle-b", "toolCall", { toolData: { parentToolCallId: "cycle-a" } }),
  ];
  for (const adapter of adapters) {
    const activity = group(projectEvent(event(parts), undefined, adapter));
    assert.deepEqual(activity.items.map(item => item.parentToolName ?? null), ["Parent", null, null, null, null, null]);
  }
});

test("normalized message phases fold activity while commentary stays content for every adapter", () => {
  const parts = [
    part("comment", "text", { text: "Working", messagePhase: "commentary" }),
    part("read", "toolCall", { toolName: "Read", toolData: { kind: "read" } }),
    part("plan", "plan", { text: "Plan" }),
    part("action", "actionExecution", { actionExecutionId: "execution:one" }),
    part("final", "text", { text: "Answer", messagePhase: "finalAnswer" }),
  ];
  const activeTurn = turn("streaming");
  const expected = ["activity:read"];
  for (const adapter of adapters) {
    const projected = projectEvent(event(parts), activeTurn, adapter);
    assert.deepEqual([...projected.processIds], expected);
    assert.equal(projectEvent({ ...event(parts), interrupted: true }, activeTurn, adapter).processIds.size, 0);
    assert.equal(projectEvent(event(parts), turn("terminal", "failed"), adapter).processIds.size, 0);
  }
  assert.equal(projectEvent(event([part("text", "text", { text: "Answer" })]), activeTurn, "codex").processIds.size, 0);
});

test("failure, incomplete and suffix window facts remain visible under the shared projection", () => {
  const failed = part("failed", "toolCall", { status: "failed", result: "diagnostic" });
  const incomplete = part("incomplete", "toolCall", { status: "incomplete", result: "interrupted" });
  const running = part("running", "toolCall", { status: "running" });
  const projected = projectEvent(event([failed, incomplete, running]), turn("streaming"), "custom:local", true);
  const activity = group(projected);
  assert.deepEqual(activity.items.map(item => [item.id, item.status]), [["failed", "failed"], ["incomplete", "incomplete"], ["running", "running"]]);
  assert.equal(activity.status, "failed");
  assert.equal(required(activity.cover).id, "running");

  const windowed: SessionEvent = { ...event([failed, incomplete]), partWindow: { eventId: "assistant:one", start: 5, total: 10 } };
  assert.equal(group(projectEvent(windowed, undefined, "custom:local")).status, "failed");
});

test("compaction boundaries, Plan ownership and governance content remain independent", () => {
  const plan = part("plan", "plan", { arguments: JSON.stringify({
    entries: [{ content: "Check", status: "in_progress", priority: "high" }],
    toolCallIds: ["mcp", "title-only"], closed: false,
  }) });
  const mcp = part("mcp", "toolCall", { toolName: "Human title", toolData: { name: "mcp.sdable.read", kind: "read" } });
  const titleOnly = part("title-only", "toolCall", { toolName: "mcp.sdable.guessed" });
  const compact = part("compact", "toolCall", {
    activityKind: "contextCompaction", toolName: "Compact conversation", toolData: { name: "compact", kind: "think" },
  });
  const parts = [plan, mcp, titleOnly, compact];
  for (const adapter of adapters) {
    const groups = projectEvent(event(parts), undefined, adapter).groups;
    assert.equal(groups[0]?.kind, "planActivity");
    if (groups[0]?.kind === "planActivity") assert.deepEqual(groups[0].items.map(item => item.id), ["mcp"]);
    assert.deepEqual(groups.slice(1).map(value =>
      value.kind === "agentActivity" ? value.items.map(item => item.id) : [value.part.id]),
    [["title-only"], ["compact"]]);
  }
});
