import { afterEach, expect, test, vi } from "vitest";
import { act } from "react";
import { cleanup, render as renderComponent, type RenderResult } from "vitest-browser-react/pure";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { AssistantThread } from "./AssistantThread";
import { AgentHistoryStatus } from "./AgentHistoryStatus";
import { projectExecutionFeedback } from "./executionFeedback";
import { RUN_INDICATOR_DELAY_MS } from "./turnTimePresentation";
import { locales } from "../../i18n/locales";
import type { AgentHistoryState, AgentTurn, SessionEvent } from "../../types/session";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";

let view: RenderResult | undefined;
let host: HTMLElement;
afterEach(async () => {
  await cleanup();
  vi.useRealTimers();
  clearMocks();
  view = undefined;
});
const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "answer", model: null,
  reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null,
  inputFingerprint: null, status: "running", phase: "streaming", outcome: null,
  providerTurnId: null, startedAtMs: Date.now(), finishedAtMs: null, error: null, revision: 1 };
const t = locales["zh-CN"];
const pendingEvent: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts: [],
  providerTurns: [{ providerTurnId: "native", startedAtMs: Date.now() - 1_000, completedAtMs: null, durationMs: null }] };
const retry = vi.fn();
function setup() {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
}
async function render(history: AgentHistoryState | null, events: SessionEvent[] = [pendingEvent], current = turn, preparing = true, isRunning = true, preparationTurnId: string | null = turn.id) {
  const feedback = projectExecutionFeedback({ sessionId: "session", turn: current,
    isRunning, submissionPending: false, history,
    preparingSessionId: preparing ? "session" : null, preparationTurnId });
  const content = <>
    {!feedback.hidePreparation && preparing && <div data-preparation>本轮准备</div>}
    <AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events, turn: current,
      isRunning, executionFeedback: feedback, connecting: preparing, agentDisplayName: "Test Agent", hideEmptyHistory: true,
      historyContent: () => <AgentHistoryStatus history={history} hideEstablishing={feedback.hideEstablishing}
        governanceEvents={[]} locale="zh-CN" onRetry={retry} /> })} />
  </>;
  if (view) await view.rerender(content);
  else view = await renderComponent(content);
  host = view.container;
}

test("首次建立与准备复用同一状态和用时节点，正文与终态后不回流", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  setup();
  await render({ kind: "establishing" });
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
  expect(host!.querySelector(".agent-history__loading")).toBeNull();
  expect(host!.querySelector("[data-preparation]")).toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(RUN_INDICATOR_DELAY_MS));
  vi.useRealTimers();
  expect(host!.querySelector(".assistant-turn-time__status")?.textContent).toContain(t.agentConnectingTurn("Test Agent"));
  const status = host!.querySelector(".assistant-turn-time__status");
  const time = host!.querySelector(".assistant-turn-time__value");
  const left = time!.getBoundingClientRect().left;
  await render({ kind: "loaded" });
  expect(host!.querySelector(".assistant-turn-time__status")).toBe(status);
  expect(status!.textContent).toContain(t.agentConnectingTurn("Test Agent"));
  await render({ kind: "loaded" }, [pendingEvent], turn, false);
  expect(host!.querySelector(".assistant-turn-time__status")).toBe(status);
  expect(status!.textContent).toContain(t.agentAwaitingResponse("Test Agent"));
  expect(time!.getBoundingClientRect().left).toBe(left);
  const body: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "实际正文", parts: [] };
  await render({ kind: "establishing" }, [body]);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-turn-time__status")).toBeNull());
  expect(host!.querySelector(".agent-history__loading")).toBeNull();
  expect(host!.querySelector("[data-preparation]")).toBeNull();
  await vi.waitFor(() => expect(host!.textContent).toContain("实际正文"));
  await render({ kind: "establishing" }, [body], { ...turn, phase: "terminal", outcome: "completed", status: "completed", finishedAtMs: Date.now() });
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
  expect(host!.querySelector(".agent-history__loading")).toBeNull();
});

test("快速正文跳过过渡，独立历史失败和显式重试保留", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame"] });
  setup();
  await render({ kind: "establishing" });
  const body: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "快速正文", parts: [] };
  await render({ kind: "unavailable", reason: "真实历史失败", retryable: true }, [body]);
  await act(async () => { vi.advanceTimersToNextFrame(); });
  await act(async () => { vi.advanceTimersToNextFrame(); });
  await act(() => vi.advanceTimersByTimeAsync(148));
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
  expect(host!.textContent).toContain("真实历史失败");
  const button = [...host!.querySelectorAll("button")].find(item => item.textContent === t.retry)!;
  button.click();
  expect(retry).toHaveBeenCalled();
});


test("当前执行的空正文不生成 Markdown 占位，真实工具仍可阅读，结算后空占位不回流", async () => {
  setup();
  const part = { id: "empty", kind: "text" as const, text: "", status: "running" as const,
    toolName: null, arguments: null, argumentsTruncated: false, result: null,
    resultTruncated: false, actionExecutionId: null };
  const event: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "",
    parts: [part, { ...part, id: "tool", kind: "toolCall", toolName: "Read", arguments: '{"path":"example.ts"}', result: "实际工具结果", status: "complete" }] };
  await render({ kind: "establishing" }, [event]);
  await vi.waitFor(() => expect(host!.textContent).toContain("Read"));
  expect(host!.querySelector("[data-markdown-placeholder]")).toBeNull();
  for (const details of host!.querySelectorAll<HTMLDetailsElement>("details")) {
    if (!details.open) (details.querySelector("summary") as HTMLElement | null)?.click();
  }
  await vi.waitFor(() => expect(host!.textContent).toContain("实际工具结果"));
  await render({ kind: "loaded" }, [event], { ...turn, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: Date.now() });
  expect(host!.querySelector("[data-markdown-placeholder]")).toBeNull();
  for (const details of host!.querySelectorAll<HTMLDetailsElement>("details")) {
    if (!details.open) (details.querySelector("summary") as HTMLElement | null)?.click();
  }
  await vi.waitFor(() => expect(host!.textContent).toContain("实际工具结果"));
});


test("终态active已清除时不回流本轮准备，无归属恢复准备保留独立位置", async () => {
  setup();
  const terminal = { ...turn, phase: "terminal" as const, status: "completed" as const,
    outcome: "completed" as const, finishedAtMs: Date.now() };
  await render({ kind: "loaded" }, [], terminal, true, false);
  expect(host!.querySelector("[data-preparation]")).toBeNull();
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
  await render({ kind: "loaded" }, [], terminal, true, false, null);
  expect(host!.querySelector("[data-preparation]")?.textContent).toBe("本轮准备");
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
});

test("活动列表滞后与追平不卸载durable运行指示，正文立即撤下", async () => {
  setup();
  await render({ kind: "loaded" }, [pendingEvent], { ...turn, phase: "accepted" }, false, false);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-turn-time__status")).not.toBeNull());
  const status = host!.querySelector(".assistant-turn-time__status");
  const time = host!.querySelector(".assistant-turn-time__value");
  const left = time!.getBoundingClientRect().left;
  for (const phase of ["dispatching", "dispatched", "streaming", "settling"] as const) {
    for (const active of [false, true]) {
      await render({ kind: "loaded" }, [pendingEvent], { ...turn, phase }, false, active);
      expect(host!.querySelector(".assistant-turn-time__status")).toBe(status);
      expect(time!.getBoundingClientRect().left).toBe(left);
      expect(host!.querySelectorAll(".assistant-turn-time__status").length).toBe(1);
    }
  }
  await render({ kind: "loaded" }, [{ eventId: "answer", sequence: 1, kind: "assistantMessage",
    content: "正文已到", parts: [] }], turn, false, false);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-turn-time__status")).toBeNull());
});
