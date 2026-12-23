import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { chatViewState } from "./presentation/viewState";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";


let container: HTMLDivElement | undefined;
let resizeLoopErrors: string[] = [];

// Rendering a long history is deliberately split across animation frames.
// Measure the scroll anchor only after the pending Markdown batches settle.
async function waitForPreparedMarkdown() {
  await vi.waitFor(
    () => expect(container!.querySelector("[data-markdown-waiting]")).toBeNull(),
    { timeout: 5000 },
  );
}

const captureResizeError = (event: ErrorEvent) => {
  if (event.message === "ResizeObserver loop completed with undelivered notifications.") resizeLoopErrors.push(event.message);
};

test("首批正文进入长会话后保持底部跟随，不在顶部与底部反复跳动", async () => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? "session", interactions: [] });
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  container.style.cssText = "height:600px;width:760px";

  const scope = {};
  const part = (id: string, text: string, status: "complete" | "running" = "complete"): SessionMessagePart => ({
    id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null,
  });
  const history: SessionEvent[] = Array.from({ length: 24 }, (_, i) => ({
    eventId: `old:${i}`, sequence: i, kind: i % 2 ? "assistantMessage" : "userMessage",
    content: i % 2 ? "" : `历史问题 ${i}`,
    parts: i % 2 ? [part(`old-part:${i}`, ("历史长段落 ".repeat(120) + "\n\n").repeat(30))] : [],
  }));
  const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "message", model: null, reasoningEffort: null,
    serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
    phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1000, finishedAtMs: null, error: null, revision: 1 };
  const update = async (text: string) => {
    const next: SessionEvent = { eventId: "message", sequence: 24, kind: "assistantMessage", content: "", parts: [part("body", text, "running")] };
    await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [...history, next], isRunning: true, turn, presentationStateScope: scope })} />, { container: container! });
    container!.querySelector<HTMLElement>(".assistant-thread")!.style.height = "600px";
  };
  await update("");
  const viewport = container.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  await vi.waitFor(() => expect(viewport.scrollTop).toBeGreaterThan(0));
  await update("开始输出正文。\n\n第二段内容。");
  await update(("开始输出正文。".repeat(20) + "\n\n").repeat(20));
  const gaps: number[] = [];
  for (let i = 0; i < 180; i++) {
    await new Promise(requestAnimationFrame);
    gaps.push(viewport.scrollHeight - viewport.clientHeight - viewport.scrollTop);
  }
  expect(gaps.slice(-20).every(gap => Math.abs(gap) < 2)).toBe(true);
  expect(container.textContent).toContain("开始输出正文。");
});
beforeEach(() => {
  resizeLoopErrors = [];
  window.addEventListener("error", captureResizeError);
});
afterEach(async () => {
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  await cleanupReact();


  container = undefined;
  clearMocks();
  window.removeEventListener("error", captureResizeError);
  expect(resizeLoopErrors).toEqual([]);
});

test("长会话阅读视口可聚焦并用键盘滚动，滚轮上滚后仍能读到最后一条内容", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const text = Array.from({ length: 120 }, (_, index) => `第 ${index + 1} 行历史内容`).join("\n");
  const part: SessionMessagePart = {
    id: "p1", kind: "text", text, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null, status: "complete",
  };
  const event: SessionEvent = { eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: text, parts: [part] };
  container = document.body.appendChild(document.createElement("div"));
  container.style.height = "320px";

  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId: "scroll-project", sessionId: "parent", readOnly: true, events: [event] })} />, { container: container! });
  container.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  const viewport = await vi.waitFor(() => {
    const element = container!.querySelector<HTMLElement>(".assistant-thread__viewport");
    expect(element).not.toBeNull();
    return element!;
  });
  await vi.waitFor(() => expect(viewport.scrollHeight).toBeGreaterThan(viewport.clientHeight));
  expect(viewport.tabIndex).toBe(0);
  expect(viewport.getAttribute("role")).toBe("region");
  expect(viewport.getAttribute("aria-label")).toBe("会话内容");
  expect(getComputedStyle(viewport).scrollbarWidth).toBe("none");
  expect(getComputedStyle(viewport, "::-webkit-scrollbar").display).toBe("none");

  viewport.scrollTop = viewport.scrollHeight;
  const bottom = viewport.scrollTop;
  await userEvent.hover(viewport);
  await userEvent.wheel(viewport, { delta: { y: -400 } });
  await vi.waitFor(() => expect(viewport.scrollTop).toBeLessThan(bottom));

  viewport.scrollTop = 0;
  viewport.focus();
  expect(document.activeElement).toBe(viewport);
  await userEvent.keyboard("{PageDown}");
  await vi.waitFor(() => expect(viewport.scrollTop).toBeGreaterThan(0));
  await userEvent.keyboard("{End}");
  await vi.waitFor(() => expect(viewport.scrollTop + viewport.clientHeight).toBeGreaterThanOrEqual(viewport.scrollHeight - 1));
  expect(container.textContent).toContain("第 120 行历史内容");
});

test("重进同一展示 scope 后恢复非底部消息锚点", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const scope = {};
  const events: SessionEvent[] = Array.from({ length: 80 }, (_, index) => ({
    eventId: `message:${index}`, sequence: index, kind: "assistantMessage", content: `历史 ${index}`, parts: [],
  }));
  container = document.body.appendChild(document.createElement("div"));
  container.style.height = "320px";

  const props = assistantThreadFixtureProps({ projectId: "scroll-project", sessionId: "parent", readOnly: true, events });
  const render = async () => await renderReact(<AssistantThread {...props} presentationStateScope={scope} />, { container: container! });
  await render();
  container.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  const viewport = container.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  await vi.waitFor(() => expect(viewport.scrollHeight).toBeGreaterThan(viewport.clientHeight));
  await vi.waitFor(() => expect(viewport.scrollTop + viewport.clientHeight).toBeGreaterThanOrEqual(viewport.scrollHeight - 24));
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  viewport.scrollTop = viewport.scrollHeight / 2;
  viewport.dispatchEvent(new Event("scroll"));
  await waitForPreparedMarkdown();
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const saved = await vi.waitFor(() => {
    const anchor = chatViewState(scope).anchor;
    expect(anchor).not.toBeNull();
    return { ...anchor! };
  });
  await renderReact(null, { container: container! });
  await render();
  container.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  await vi.waitFor(() => {
    const restoredViewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
    const element = container!.querySelector<HTMLElement>(`[data-reading-message="${saved.messageId}"]`);
    expect(element).not.toBeNull();
    expect(Math.abs(element!.getBoundingClientRect().top - restoredViewport.getBoundingClientRect().top - saved.offset)).toBeLessThan(3);
  });
});

test("阅读位置上方的 Markdown 异步增高时保持消息相对视口位置", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const events: SessionEvent[] = Array.from({ length: 80 }, (_, index) => ({
    eventId: `message:${index}`, sequence: index, kind: "assistantMessage", content: "",
    parts: [{ id: `p${index}`, kind: "text", text: `Markdown 内容 ${index}`, status: "complete", toolName: null,
      arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }],
  }));
  container = document.body.appendChild(document.createElement("div"));
  container.style.height = "320px";

  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId: "scroll-project", sessionId: "parent", readOnly: true, events })} />, { container: container! });
  container.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  const viewport = container.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  await vi.waitFor(() => expect(viewport.scrollTop + viewport.clientHeight).toBeGreaterThanOrEqual(viewport.scrollHeight - 24));
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  viewport.scrollTop = viewport.scrollHeight / 2;
  viewport.dispatchEvent(new Event("scroll"));
  await waitForPreparedMarkdown();
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const anchor = await vi.waitFor(() => {
    const bounds = viewport.getBoundingClientRect();
    const visible = Array.from(viewport.querySelectorAll<HTMLElement>("[data-reading-message]"))
      .find(node => node.getBoundingClientRect().bottom > bounds.top && node.getBoundingClientRect().top < bounds.bottom);
    expect(visible).toBeDefined();
    const index = Number(visible!.dataset.readingMessage!.split(":")[1]);
    const previous = viewport.querySelector<HTMLElement>(`[data-reading-message="message:${index - 1}"] .assistant-markdown`);
    expect(previous).not.toBeNull();
    return { id: visible!.dataset.readingMessage!, offset: visible!.getBoundingClientRect().top - bounds.top, previous: previous! };
  });
  const oldHeight = anchor.previous.getBoundingClientRect().height;
  anchor.previous.style.minHeight = `${oldHeight + 240}px`;
  await vi.waitFor(() => {
    expect(anchor.previous.getBoundingClientRect().height).toBeGreaterThan(oldHeight + 200);
    const current = viewport.querySelector<HTMLElement>(`[data-reading-message="${anchor.id}"]`);
    expect(current).not.toBeNull();
    expect(Math.abs(current!.getBoundingClientRect().top - viewport.getBoundingClientRect().top - anchor.offset)).toBeLessThan(3);
  });
});

test("同一长消息内阅读点之前的 Markdown 增高时保持 Part 锚点", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const text = (id: string, value: string): SessionMessagePart => ({ id, kind: "text", text: value, status: "complete", toolName: null,
    arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
  const events: SessionEvent[] = [{ eventId: "long", sequence: 1, kind: "assistantMessage", content: "",
    parts: [text("first", Array.from({ length: 25 }, (_, i) => `前文 ${i}`).join("\n\n")), text("second", Array.from({ length: 25 }, (_, i) => `后文 ${i}`).join("\n\n"))] }];
  container = document.body.appendChild(document.createElement("div"));
  container.style.height = "320px";

  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId: "scroll-project", sessionId: "parent", readOnly: true, events })} />, { container: container! });
  container.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  const viewport = container.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  const parts = await vi.waitFor(() => {
    const nodes = [...container!.querySelectorAll<HTMLElement>(".assistant-markdown")];
    expect(nodes).toHaveLength(2);
    expect(container!.querySelector("[data-markdown-waiting]")).toBeNull();
    expect(nodes[1]!.querySelector("p")).not.toBeNull();
    return nodes;
  });
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  viewport.scrollTop += parts[1]!.getBoundingClientRect().top - viewport.getBoundingClientRect().top + 5;
  viewport.dispatchEvent(new Event("scroll"));
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  await vi.waitFor(() => {
    expect(parts[1]!.textContent).toContain("后文 0");
    expect(container!.querySelector("[data-markdown-waiting]")).toBeNull();
    expect(viewport.hasAttribute("data-restoring-reading")).toBe(false);
  });
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  expect(viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight).toBeGreaterThan(24);
  const offset = parts[1]!.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
  expect(Math.abs(offset)).toBeLessThan(10);
  const oldScrollTop = viewport.scrollTop;
  const oldHeight = parts[0]!.getBoundingClientRect().height;
  let reflowedDuringScroll = false;
  viewport.addEventListener("scroll", () => {
    reflowedDuringScroll = true;
    parts[0]!.style.minHeight = `${oldHeight + 273}px`;
  }, { once: true });
  parts[0]!.style.minHeight = `${oldHeight + 240}px`;
  await vi.waitFor(() => {
    expect(reflowedDuringScroll).toBe(true);
    expect(viewport.scrollTop).toBeGreaterThan(oldScrollTop + 200);
    expect(parts[1]!.textContent).toContain("后文 0");
    expect(Math.abs(parts[1]!.getBoundingClientRect().top - viewport.getBoundingClientRect().top - offset)).toBeLessThan(3);
  });
});
