import { test, expect } from "vitest";
import { projectEvent } from "./projectEvent";
import type { SessionEvent, SessionMessagePart } from "../../../types/session";

const tool = (id: string, name: string, status: SessionMessagePart["status"]): SessionMessagePart => ({
  id, kind: "toolCall", toolName: name, toolData: name.startsWith("mcp.") ? { name } : null,
  text: "", arguments: "{}", argumentsTruncated: false,
  result: id, resultTruncated: false, actionExecutionId: null, status,
});
test("不同来源的工具按原序合组，Plan 关联只出现一次", () => {
  const calls = [tool("a", "mcp.sdable.read", "incomplete"), tool("b", "shell", "complete"), tool("c", "mcp.browser.page", "running")];
  const event: SessionEvent = { eventId: "e", sequence: 1, kind: "assistantMessage", content: "", parts: calls };
  for (const adapter of ["standard", "codex", "claude", "cursor", "opencode"]) {
    const groups = projectEvent(event, undefined, adapter).groups;
    expect(groups).toHaveLength(1);
    expect(groups[0]?.kind).toBe("agentActivity");
    if (groups[0]?.kind === "agentActivity") expect(groups[0].items.map(item => [item.id, item.status, item.result])).toEqual(calls.map(item => [item.id, item.status, item.result]));
  }
  const plan: SessionMessagePart = { ...tool("plan", "", "complete"), kind: "plan", arguments: JSON.stringify({ entries: [], toolCallIds: ["a"], closed: true }) };
  const groups = projectEvent({ ...event, parts: [plan, ...calls] }, undefined, "standard").groups;
  expect(groups[0]?.kind).toBe("planActivity");
  if (groups[0]?.kind === "planActivity") expect(groups[0].items.map(item => item.id)).toEqual(["a"]);
  expect(groups.flatMap(group => group.kind === "agentActivity" ? group.items.map(item => item.id) : [])).toEqual(["b", "c"]);
});
