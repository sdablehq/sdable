import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { userEvent } from "vitest/browser";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import { publishDraftSubmission } from "../../state/project/sessionState";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentTurn, SessionEvent, SessionProviderTurn } from "../../types/session";
import "../../styles/app.scss";

let host: HTMLDivElement | undefined;
const scope = vi.hoisted(() => ({ project: null as ProjectStore | null }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => scope.project }));
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });
const stamp = new Date(2026, 10, 4, 10, 20).getTime();
const native = (providerTurnId: string, durationMs: number | null, completedAtMs: number | null = stamp): SessionProviderTurn => ({
  providerTurnId, startedAtMs: completedAtMs === null ? Date.now() - 5_000 : completedAtMs - 20_000, completedAtMs, durationMs,
});
const answer = (eventId: string, sequence: number, natives: SessionProviderTurn[]): SessionEvent => ({ eventId, sequence,
  kind: "assistantMessage", content: "", providerTurns: natives,
  parts: natives.map((value, index) => messagePartFixture({ id: `${eventId}:${index}`, kind: "text", providerTurnId: value.providerTurnId,
    providerItemId: `item:${eventId}:${index}`, text: `正文 ${value.providerTurnId}`, status: "complete" })) });
function setup() {
  scope.project = createProjectStore("native-test");
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
}
async function draw(events: SessionEvent[], turns: AgentTurn[], active: AgentTurn | null = null, sessionId = "native-time") {
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId, events, turns,
    turn: active, isRunning: active !== null, hideEmptyHistory: true, readOnly: true })} />, { container: host! });
}
const terminal = (eventId: string) => agentTurnFixture({ id: `core:${eventId}`, sessionId: "native-time", eventId,
  phase: "terminal", status: "completed", outcome: "completed", startedAtMs: 1, finishedAtMs: 900_001 });

test("重载多个原生轮时各自在首个输出上方有唯一耗时，完成时刻不用Core时钟", async () => {
  setup();
  const events = [answer("old", 1, [native("old:n", 2_000)]), answer("multi", 2, [native("n1", 5_000), native("n2", 9_000)])];
  await draw(events, events.map(event => terminal(event.eventId)));
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-turn-time__value").length).toBe(3));
  expect([...host!.querySelectorAll(".assistant-turn-time__value")].map(node => node.textContent)).toEqual([
    expect.stringContaining("2s"), expect.stringContaining("5s"), expect.stringContaining("9s"),
  ]);
  expect(host!.querySelectorAll(".assistant-message__completion").length).toBe(3);
  for (const time of host!.querySelectorAll(".assistant-message__completion")) expect(time.getAttribute("datetime")).toBe(new Date(stamp).toISOString());
  for (const row of host!.querySelectorAll<HTMLElement>(".assistant-message--assistant[data-reading-message]")) {
    const block = row.querySelector<HTMLElement>(".assistant-turn-time");
    if (block) expect(getComputedStyle(block).borderBottomWidth).toBe("1px");
  }
  await cleanupReact();
  document.body.append(host!);
  await draw(events, events.map(event => terminal(event.eventId)));
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-turn-time__value").length).toBe(3));
  expect(host!.querySelector(".assistant-message-window__item--live")).toBeNull();
});

test("原生时间和关联 Core Turn 均缺失时不猜测，原生开始时间可估算且耗时优先", async () => {
  setup();
  const noTime = answer("none", 1, [native("unknown", null, null)]);
  noTime.providerTurns = [{ providerTurnId: "unknown", startedAtMs: null, completedAtMs: null, durationMs: null }];
  await draw([noTime], []);
  await vi.waitFor(() => expect(host!.textContent).toContain("正文 unknown"));
  expect(host!.querySelector(".assistant-turn-time__value")).toBeNull();
  expect(host!.querySelector(".assistant-message__completion")).toBeNull();
  const running = agentTurnFixture({ id: "core:run", sessionId: "native-time", eventId: "run", phase: "streaming", status: "running" });
  const live = answer("run", 2, [native("live", null, null)]);
  await draw([noTime, live], [], running);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-turn-time__value")?.textContent).toMatch(/5s|6s/));
  const settled = { ...live, providerTurns: [native("live", 3_000)] };
  await draw([noTime, settled], [], running);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-turn-time__value")?.textContent).toContain("3s"));
  expect(host!.querySelector(".assistant-message__copy")).toBeNull();
});

test("补页、开始下一轮和切换会话时，用时及复制操作仍属于原轮", async () => {
  setup();
  const old = answer("old", 1, [native("earlier", 2_000)]);
  const recent = answer("recent", 2, [native("endpoints", null)]);
  const finished = terminal(recent.eventId);
  const turns = [terminal(old.eventId), finished];
  const row = (id: string) => host!.querySelector(`[data-reading-message="${id}"]`);
  const clock = (id: string) => row(id)?.querySelector(".assistant-turn-time__value")?.textContent;
  const copies = (id: string) => row(id)?.querySelectorAll(".assistant-message__copy").length;
  await draw([recent], [finished]);
  await vi.waitFor(() => expect(clock("recent")).toBe("用时 20s"));
  expect(copies("recent")).toBe(1);

  await draw([old, recent], turns);
  await vi.waitFor(() => expect(clock("old")).toBe("用时 2s"));
  expect(clock("recent")).toBe("用时 20s");
  const running = agentTurnFixture({ id: "next", eventId: "next-output", sessionId: finished.sessionId,
    phase: "streaming", status: "running", outcome: null });
  const next = answer(running.eventId, 3, [native("next-native", null, null)]);
  await draw([old, recent, next], turns, running);
  await vi.waitFor(() => expect(clock(next.eventId)).toMatch(/^已处理 /));
  expect(clock("recent")).toBe("用时 20s");
  expect(copies("old")).toBe(1);
  expect(copies("recent")).toBe(1);
  expect(copies(next.eventId)).toBe(0);

  const other = answer("recent", 1, [native("other-native", 59_000)]);
  await draw([other], [{ ...finished, sessionId: "other-session" }], null, "other-session");
  await vi.waitFor(() => expect(clock("recent")).toBe("用时 59s"));
  expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
  expect(row("old")).toBeNull();
  expect(row(next.eventId)).toBeNull();
});

test("缺少同会话的有效结算时间对时不显示 Sdable 用时", async () => {
  setup();
  const event = answer("original", 1, [native("legacy", null, null)]);
  event.providerTurns = [];
  const settled = terminal(event.eventId);
  for (const invalid of [
    { ...settled, sessionId: "another-session" },
    { ...settled, eventId: "another-output" },
    { ...settled, finishedAtMs: null },
    { ...settled, finishedAtMs: settled.startedAtMs - 1 },
  ]) {
    await draw([event], [invalid]);
    await vi.waitFor(() => expect(host!.textContent).toContain("正文 legacy"));
    expect(host!.querySelector("time.assistant-turn-time__value")).toBeNull();
  }
});

test("终态原生时间不能单独生成无输出的时间栏", async () => {
  setup();
  const event: SessionEvent = { eventId: "empty", sequence: 2, kind: "assistantMessage",
    content: "", parts: [], providerTurns: [native("empty-native", 5_000)] };
  const settled = terminal(event.eventId);
  const input: SessionEvent = { eventId: `user:${settled.id}`, sequence: 1, kind: "userMessage", content: "输入", parts: [] };
  for (const events of [[input, event], [event]]) {
    await draw(events, [settled]);
    expect(host!.querySelector("time.assistant-turn-time__value")).toBeNull();
    expect(host!.querySelector(".assistant-message__completion")).toBeNull();
  }
});

const inputVariants = [
  { kind: "userMessage", source: "composer", content: "普通消息" },
  { kind: "humanCommand", source: "sdable", content: "手动运行命令" },
  { kind: "systemNotice", source: "sdable", content: "工作轮次自动推进" },
  { kind: "systemNotice", source: "delegated", content: "父 Agent 委派任务" },
] as const;
test.each(inputVariants)("$content 按 Turn 归属展示时间、状态与间距", async inputVariant => {
  setup();
  const input: SessionEvent = { eventId: "user:auto", sequence: 1, parts: [], ...inputVariant };
  const running = agentTurnFixture({ id: "auto", sessionId: "native-time", eventId: "assistant:auto",
    phase: "streaming", status: "running", startedAtMs: Date.now() - 8_000 });
  const header = () => host!.querySelector('[data-turn-header="auto"]');
  const assertClock = () => {
    const clocks = host!.querySelectorAll(".assistant-turn-time__value");
    expect(clocks).toHaveLength(1);
    expect(header()?.contains(clocks[0]!)).toBe(true);
    return clocks[0]!;
  };
  await draw([input], [], running);
  await vi.waitFor(() => {
    expect(host!.textContent).toContain(input.content);
    expect(header()?.querySelector(".assistant-turn-time__value")?.textContent).toMatch(/^已处理 [89]s$/);
    expect(header()?.querySelector(".assistant-turn-time__status")).not.toBeNull();
    const timeHeader = header()!;
    const inputRow = host!.querySelector('[data-reading-message="user:auto"]')!;
    expect(inputRow.contains(timeHeader)).toBe(false);
    expect(timeHeader.previousElementSibling).toBe(inputRow);
    expect(Number.parseFloat(getComputedStyle(timeHeader).paddingTop)).toBeGreaterThanOrEqual(12);
    expect(getComputedStyle(timeHeader.parentElement!).paddingBottom).toBe("0px");
  });
  const initial = header();
  const summary: SessionEvent = { eventId: running.eventId, sequence: 2, kind: "assistantMessage", content: "",
    parts: [messagePartFixture({ id: "summary", kind: "reasoning", activityKind: "reasoningSummary",
      text: "**正在核对材料**", status: "running" })] };
  await draw([input, summary], [], running);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity__item-label")?.textContent).toBe("正在思考"));
  expect(host!.textContent).not.toContain("正在核对材料");
  expect(header()).toBe(initial);
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();

  const today = new Date();
  const completedAt = today.setHours(14, 32, 0, 0);
  const finished = { ...terminal(running.eventId), id: running.id, startedAtMs: completedAt - 12_000,
    finishedAtMs: completedAt };
  const output = { ...summary, parts: [...summary.parts.map(part => ({ ...part, status: "complete" as const })),
    messagePartFixture({ id: "answer", kind: "text", text: "已核对", status: "complete" })] };
  await draw([input, output], [finished], finished);
  const assertSettled = () => {
    expect(assertClock().textContent).toBe("用时 12s");
    expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();
    const completions = host!.querySelectorAll(".assistant-message__completion");
    expect(completions).toHaveLength(1);
    expect(completions[0]!.textContent).toBe("14:32");
    expect(completions[0]!.getAttribute("datetime")).toBe(new Date(completedAt).toISOString());
  };
  await vi.waitFor(assertSettled);
  expect(header()).toBe(initial);
  await cleanupReact();
  document.body.append(host!);
  await draw([input, output], [finished]);
  await vi.waitFor(assertSettled);
  await draw([output], [finished]);
  await vi.waitFor(() => {
    expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
    const outputRow = host!.querySelector('[data-reading-message="assistant:auto"]');
    expect(outputRow?.querySelector(".assistant-turn-time__value")?.textContent).toBe("用时 12s");
    expect(outputRow?.querySelector(".assistant-turn-time__value")?.getAttribute("datetime")).toBe("PT12S");
    expect(outputRow?.querySelector(".assistant-message__completion")?.getAttribute("datetime"))
      .toBe(new Date(finished.finishedAtMs).toISOString());
  });
  expect(header()).toBeNull();
  await draw([input, answer(running.eventId, 2, [native("native:auto", 12_000, completedAt)])], [{ ...finished, finishedAtMs: completedAt + 60_000 }]);
  await vi.waitFor(assertSettled);
});

test.each(["completed", "failed", "interrupted", "unknown"] as const)("回读 %s 终态时复制旁显示本地月日与时刻，缺少时刻时只显示复制", async outcome => {
  setup();
  const yesterday = new Date();
  yesterday.setDate(yesterday.getDate() - 1);
  const finishedAtMs = yesterday.setHours(14, 32, 0, 0);
  const event = answer("history", 1, [native("history-native", null, null)]);
  event.providerTurns = [];
  const turn = { ...terminal(event.eventId), outcome, status: outcome === "unknown" ? "failed" as const : outcome,
    startedAtMs: finishedAtMs - 12_000, finishedAtMs };
  await draw([event], [turn]);
  const month = String(yesterday.getMonth() + 1).padStart(2, "0");
  const day = String(yesterday.getDate()).padStart(2, "0");
  const actions = () => host!.querySelector(".assistant-message__copy")?.parentElement;
  await vi.waitFor(() => expect(actions()?.querySelector("time")?.textContent).toBe(`${month}/${day} 14:32`));
  await draw([event], [{ ...turn, finishedAtMs: null }]);
  await vi.waitFor(() => {
    expect(actions()).toBeTruthy();
    expect(actions()?.querySelector("time")).toBeNull();
  });
});

test("Draft失败复用气泡旁诊断入口，原始错误可通过键盘读取", async () => {
  setup();
  publishDraftSubmission(scope.project!, { draft: { instanceId: "d", sessionSpace: "principles", subject: null, trigger: "principlesNewSession" },
    turnId: "draft-turn", content: "尚未接纳的输入", images: [], selection: { model: "", reasoningEffort: null, serviceTier: null },
    permissionMode: "requestApproval", adapter: "codex", explicitSelection: false, locale: "zh-CN", messageSource: "composer", messageTitle: undefined,
    phase: "settled", result: { kind: "admission-failed", error: "Draft真实失败诊断" }, error: null, session: null });
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ composerKey: "draft:d", events: [
    { eventId: "user:draft-turn", sequence: 1, kind: "userMessage", content: "尚未接纳的输入", parts: [] },
  ] })} />, { container: host! });
  await vi.waitFor(() => expect(host!.querySelector(".session-message-queue__failure > summary")).not.toBeNull());
  const summary = host!.querySelector<HTMLElement>(".session-message-queue__failure > summary")!;
  expect(host!.querySelector("[role=status]")?.textContent).not.toBe("提交失败");
  expect(summary.getAttribute("aria-label")).toBe("消息失败，查看详情");
  summary.focus(); await userEvent.keyboard("{Enter}");
  expect(host!.querySelector(".session-message-queue__failure")?.hasAttribute("open")).toBe(true);
  expect(host!.querySelector(".session-message-queue__failure-detail")?.textContent).toContain("Draft真实失败诊断");
});
