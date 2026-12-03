import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/appearance.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  host = undefined;
  clearMocks(); vi.restoreAllMocks();
});

const reasoning = (id: string, text: string, status: SessionMessagePart["status"] = "complete"): SessionMessagePart => ({
  id, kind: "reasoning", status, text, toolName: null, arguments: null, argumentsTruncated: false,
  result: null, resultTruncated: false, actionExecutionId: null,
});
const tool = (id: string, name: string): SessionMessagePart => ({
  id, kind: "toolCall", status: "complete", text: "", toolName: name, arguments: "{}", argumentsTruncated: false,
  result: "ok", resultTruncated: false, actionExecutionId: null,
});

async function render(parts: SessionMessagePart[], active = false) {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const event: SessionEvent = { eventId: "history", sequence: 1, kind: "assistantMessage", content: "", parts };
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "structured-reasoning",
    events: [event], readOnly: true, isRunning: active })} />, { container: host! });
  return host;
}

test("可读推理与相邻工具归入同一过程行，展开后按原序阅读原文", async () => {
  const thought = "We need to inspect the caller path first.";
  const element = await render([reasoning("reason:0", thought), tool("tool:1", "Read")]);
  const group = await vi.waitFor(() => {
    const node = element.querySelector<HTMLElement>(".assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(group.querySelector(".assistant-activity__summary")?.textContent).toContain("Read");
  expect(element.querySelector(".assistant-reasoning")).toBeNull();
  await userEvent.click(group.querySelector("summary")!);
  const prose = await vi.waitFor(() => {
    const node = element.querySelector<HTMLElement>(".assistant-reasoning");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(prose.textContent).toContain(thought);
  expect(prose.querySelector("details, summary")).toBeNull();
  const activity = element.querySelector<HTMLElement>('[data-kind="toolCall"]')!;
  expect(activity.textContent).toContain("Read");
  expect(element.textContent).not.toContain("思考");
  expect(element.textContent).not.toContain("思考记录");
  await userEvent.click(activity.querySelector("summary")!);
  await vi.waitFor(() => expect(activity.textContent).toContain("ok"));
});

test("独立可读推理默认折叠为一行，展开后直接阅读原文", async () => {
  const thought = "公开推理摘要";
  const element = await render([reasoning("reason:0", thought)]);
  const group = await vi.waitFor(() => {
    const node = element.querySelector<HTMLElement>(".assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(group.querySelector(".assistant-activity__summary")?.textContent).toContain(thought);
  expect(element.querySelector(".assistant-reasoning")).toBeNull();
  await userEvent.click(group.querySelector("summary")!);
  const prose = await vi.waitFor(() => {
    const node = element.querySelector<HTMLElement>(".assistant-reasoning");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(prose.textContent).toContain(thought);
  expect(element.textContent).not.toContain("思考记录");
});

test("可见正文把前后活动分成不同过程行且正文保持可见", async () => {
  const before = tool("before", "Read");
  const prosePart: SessionMessagePart = {
    id: "prose", kind: "text", status: "complete", text: "Middle body", toolName: null, arguments: null,
    argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, messagePhase: "commentary",
  };
  const after = tool("after", "Edit");
  const element = await render([before, prosePart, after]);
  const rows = () => [...element.querySelectorAll<HTMLElement>(
    ".assistant-message--assistant :is(.assistant-activity__item--standalone, .assistant-activity)",
  )];
  await vi.waitFor(() => expect(rows()).toHaveLength(2));
  await vi.waitFor(() => expect(element.querySelector<HTMLElement>(".assistant-markdown")?.textContent).toContain("Middle body"));
  const body = element.querySelector<HTMLElement>(".assistant-markdown")!;
  expect(rows()[0]!.textContent).toContain("Read");
  expect(rows()[1]!.textContent).toContain("Edit");
  expect(rows()[0]!.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(body.compareDocumentPosition(rows()[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("空推理不显示临时提示或空壳", async () => {
  const running = await render([reasoning("reason:0", "", "running")], true);
  expect(running.textContent).not.toContain("正在思考");
  expect(running.querySelector(".assistant-activity")).toBeNull();
  expect(running.querySelector(".assistant-reasoning")).toBeNull();
  await cleanupReact();
  host!.remove();
  const settled = await render([reasoning("reason:0", "", "complete")]);
  expect(settled.querySelector(".assistant-reasoning")).toBeNull();
  expect(settled.querySelector(".assistant-activity, .assistant-activity__item")).toBeNull();
  expect(settled.textContent).not.toContain("正在思考");
  expect(settled.textContent).not.toContain("思考记录");
});

test("相邻聊天活动保持紧凑间距，推理作为独立过程行", async () => {
  const events: SessionEvent[] = [{
    eventId: "activity-spacing", sequence: 1, kind: "assistantMessage", content: "",
    parts: [
      tool("mcp", "mcp.cua_repl.js"),
      { ...tool("review", "Guardian Review"), activityKind: "approvalReview", result: '{"review":{"status":"approved"}}' },
      tool("read", "Read"),
      { ...tool("denied", "Guardian Review"), activityKind: "approvalReview", result: '{"review":{"status":"denied"}}' },
      tool("write", "Write"),
      { ...tool("compact", "Context compaction"), activityKind: "contextCompaction" },
      reasoning("reason", "公开思考摘要"),
    ],
  }];
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ events, readOnly: true })} />, { container: host! });

  const rows = () => [...host!.querySelectorAll<HTMLElement>(
    ".assistant-message--assistant :is(.assistant-activity__item--standalone, .assistant-activity)",
  )];
  await vi.waitFor(() => expect(rows()).toHaveLength(5));
  const [group, review, write, compaction, thought] = rows();
  expect(group!.textContent).toContain("Read");
  expect(review!.textContent).toContain("自动审批");
  expect(review!.textContent).toContain("原生审核已拒绝");
  expect(review!.textContent).not.toContain("Guardian Review");
  expect(review!.querySelector('summary svg[data-activity-icon="shield"]')).not.toBeNull();
  expect(review!.getBoundingClientRect().height).toBeLessThan(write!.getBoundingClientRect().height);
  expect(write!.textContent).toContain("Write");
  expect(compaction!.dataset.activityKind).toBe("contextCompaction");
  expect(thought!.querySelector(".assistant-activity__summary")?.textContent).toContain("公开思考摘要");
  expect(host.querySelector<HTMLElement>(".assistant-reasoning")).toBeNull();

  const bounds = rows().map(row => row.getBoundingClientRect());
  for (let index = 1; index < bounds.length; index++) {
    const gap = bounds[index]!.top - bounds[index - 1]!.bottom;
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(4);
  }
  await userEvent.click(group!.querySelector("summary")!);
  await vi.waitFor(() => expect(group!.querySelector('[data-activity-kind="approvalReview"]')?.textContent).toContain("原生审核已批准"));
  expect([...group!.querySelectorAll(".assistant-activity__item-label")].map(node => node.textContent))
    .toEqual(["mcp.cua_repl.js", "自动审批", "Read"]);
  await userEvent.click(thought!.querySelector("summary")!);
  await vi.waitFor(() => expect(thought!.querySelector(".assistant-reasoning")?.textContent).toContain("公开思考摘要"));
});
