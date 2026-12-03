import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { workRoundBlockerInsertions } from "./workRoundBlockerInsertions";
import { AssistantThread } from "./AssistantThread";
import { formatTurnCompletion } from "./messageTurnPresentation";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./presentation/workMetrics";
import type { SessionEvent, SessionMessagePart, AgentTurn } from "../../types/session";
import { projectScopes, type SessionMessageQueue } from "../../lib/desktop";
import { publishSessionQueue, retainSubmissionFeedback, submitSessionQueue } from "../../state/project/sessionQueue";
import { locales } from "../../i18n/locales";
import { refreshSessionRealtime } from "../../state/project/sessionRealtime";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import { publishHistory } from "../../state/project/sessionState";
import "../../styles/app.scss";
import "../../styles/appearance.scss";
import "../../styles/button-surfaces.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });
function configureThreadViewport(container: HTMLElement, height: number) {
  const style = document.createElement("style");
  container.classList.add("thread-window-test");
  style.textContent = `.thread-window-test .assistant-thread { height: ${height}px; }`;
  document.head.append(style);
  onTestFinished(() => style.remove());
}

function textPart(id: string, text: string): SessionMessagePart {
  return { id, kind: "text", text, status: "complete", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null };
}

test("a blocker pill follows the report part and disappears when its source is unavailable", async () => {
  const open = vi.fn();
  host = document.body.appendChild(document.createElement("div"));

  const report: SessionMessagePart = {
    ...textPart("tool", ""), kind: "toolCall", toolName: "mcp.sdable.sdable_report_blocker",
    arguments: JSON.stringify({ server: "sdable", tool: "sdable_report_blocker", arguments: {} }),
    result: JSON.stringify({ error: null, result: { structuredContent: { message: "success",
      data: { status: "submitted", interactionIds: ["work-round-blocker:one"] } } } }),
  };
  const projectId = "blocker-order", sessionId = "blocker-session";
  mockIPC(async command => {
    if (command === "enqueue_session_message") return { outcome: "queued" };
    if (command === "read_session_realtime_snapshot") return { epoch: "test", sequence: 0, sessionId, queues: [], interactions: [], permissionAttention: [], connectionStates: {} };
    return null;
  }, { shouldMockEvents: true });
  const project = projectScopes.scope(projectId);
  expect((await submitSessionQueue(project, sessionId, { content: "Initial input", images: [], model: "model",
    reasoningEffort: null, serviceTier: null, outputLocale: "en-US", permissionMode: "requestApproval" }, "en-US", null)).kind).toBe("accepted");
  const [turnId] = Object.keys(project.store.getState().sessions.queueFeedback[sessionId]!.submissions);
  const event: SessionEvent = { eventId: `assistant:${turnId}`, sequence: 1, kind: "assistantMessage", content: "",
    parts: [textPart("before", "Before the report"), report, textPart("after", "After the report")] };
  const render = async (events: SessionEvent[]) => (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, events, readOnly: true })}
      insertions={workRoundBlockerInsertions(events, "en-US", open)} />, { container: host! }));
  await render([event]);
  const pill = () => host!.querySelector<HTMLButtonElement>(".assistant-work-round-blocker-pill");
  await vi.waitFor(() => expect(pill()).not.toBeNull());
  await vi.waitFor(() => expect(pill()?.closest(".assistant-message-window")?.textContent)
    .toMatch(/Initial input.*Before the report.*Blocker reported.*After the report/s));
  pill()!.click();
  expect(open).toHaveBeenCalledExactlyOnceWith("work-round-blocker:one");
  expect(host!.querySelector(".work-round-blockers")).toBeNull();
  await render([{ ...event, parts: [{ ...report, resultTruncated: true }, textPart("after", "After the report")] }]);
  await vi.waitFor(() => expect(pill()).toBeNull());
});

test("已有对话再次发送时稳定等待，并显示真实回复或停止后的重试", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  const props = assistantThreadFixtureProps({ sessionId: "session", readOnly: true });
  const events: SessionEvent[] = [
    { eventId: "u1", sequence: 1, kind: "userMessage", content: "第一问", parts: [] },
    { eventId: "a1", sequence: 2, kind: "assistantMessage", content: "", parts: [textPart("p1", "第一答")] },
  ];
  const render = async (isRunning: boolean) => (await renderReact(<AssistantThread {...props} events={[...events]} isRunning={isRunning} />, { container: host! }));
  await render(false);
  await vi.waitFor(() => expect(host!.textContent).toContain("第一答"));
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  events.push({ eventId: "u2", sequence: 3, kind: "userMessage", content: "第二问", parts: [] });
  await render(true);
  await vi.waitFor(() => expect(host!.textContent).toContain("第二问"));
  for (let frame = 0; frame < 6; frame++) {
    await render(true);
    await new Promise(resolve => requestAnimationFrame(resolve));
  }
  events.push({ eventId: "a2", sequence: 4, kind: "assistantMessage", content: "", parts: [textPart("p2", "第二答")] });
  await render(true);
  await vi.waitFor(() => expect(host!.textContent).toContain("第二答"));
  await render(false);
  events.push({ eventId: "u3", sequence: 5, kind: "userMessage", content: "第三问", parts: [] });
  await render(true);
  await new Promise(resolve => requestAnimationFrame(resolve));
  await render(false);
  expect(host.textContent).toContain("第三问");
  await render(true);
  events.push({ eventId: "a3", sequence: 6, kind: "assistantMessage", content: "", parts: [textPart("p3", "重试回复")] });
  await render(false);
  await vi.waitFor(() => expect(host!.textContent).toContain("重试回复"));
  expect(host.textContent).toContain("第一答");
});

test("空会话收到首条消息后使用同一窗口显示内容", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  const props = assistantThreadFixtureProps({ sessionId: "session", events: [], readOnly: true });
  (await renderReact(<AssistantThread {...props} />, { container: host! }));
  expect(host.querySelector(".assistant-message-window")).not.toBeNull();
  const event: SessionEvent = { eventId: "first", sequence: 1, kind: "assistantMessage", content: "", parts: [textPart("p", "首条消息")] };
  (await renderReact(<AssistantThread {...props} events={[event]} />, { container: host! }));
  await vi.waitFor(() => expect(host!.textContent).toContain("首条消息"));
});

test("500 条已加载消息首屏只转换有界窗口，滚动时按需补齐", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  const events: SessionEvent[] = Array.from({ length: 500 }, (_, index) => ({
    eventId: `m${index}`, sequence: index, kind: "assistantMessage", content: "",
    parts: [textPart(`p${index}`, `message ${index}`)],
  }));
  resetPresentationWorkMetrics();
  const observedVisible = new Set<number>();
  const observeVisible = () => {
    const view = host!.querySelector<HTMLElement>(".assistant-thread__viewport");
    if (!view) return;
    const rect = view.getBoundingClientRect();
    for (const node of view.querySelectorAll<HTMLElement>("[data-reading-message]")) {
      const bounds = node.getBoundingClientRect();
      if (bounds.bottom > rect.top && bounds.top < rect.bottom) observedVisible.add(Number(node.dataset.readingMessage!.slice(1)));
    }
  };
  const observer = new MutationObserver(observeVisible);
  observer.observe(host, { childList: true, subtree: true, attributes: true });
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events, readOnly: true })} />, { container: host! }));
  const firstSync = [...presentationWorkMetrics.projectedOwners];
  try {
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("message 499");
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    observeVisible();
  } finally {
    observer.disconnect();
  }
  const selected = new Set(presentationWorkMetrics.selectedMessages);
  const projected = new Set(presentationWorkMetrics.projectedOwners);
  const measured = new Set(presentationWorkMetrics.measuredMessages);
  const viewport = host.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  const bounds = viewport.getBoundingClientRect();
  const visible = Array.from(viewport.querySelectorAll<HTMLElement>("[data-reading-message]"))
    .filter(element => { const rect = element.getBoundingClientRect(); return rect.bottom > bounds.top && rect.top < bounds.bottom; })
    .map(element => Number(element.dataset.readingMessage!.slice(1)));
  expect(visible.length).toBeGreaterThan(0);
  expect(observedVisible.size).toBeGreaterThan(0);
  const minimum = Math.max(0, Math.min(...observedVisible) - 12);
  const maximum = Math.min(499, Math.max(...observedVisible) + 12);
  expect(firstSync.length).toBeGreaterThan(0);
  expect(firstSync.length).toBeLessThanOrEqual(observedVisible.size + 12);
  expect(firstSync.every(id => Number(id.slice(1)) >= minimum && Number(id.slice(1)) <= maximum)).toBe(true);
  expect(selected.size).toBeGreaterThan(0);
  expect([...projected].every(id => selected.has(id))).toBe(true);
  expect([...measured].every(id => selected.has(id))).toBe(true);
  expect([...projected].filter(id => Number(id.slice(1)) < minimum || Number(id.slice(1)) > maximum)).toEqual([]);
  expect(selected.size).toBeLessThanOrEqual(observedVisible.size + 24);
  expect(projected.size).toBeLessThanOrEqual(selected.size);
  expect(measured.size).toBeLessThanOrEqual(selected.size);
  const before = presentationWorkMetrics.conversions;
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  viewport.scrollTop = 0;
  viewport.dispatchEvent(new Event("scroll"));
  await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("message 0");
  expect(presentationWorkMetrics.conversions).toBeGreaterThan(before);
  expect(presentationWorkMetrics.conversions).toBeLessThan(140);
});

test.each([
  { adapter: "codex", name: "Codex with native observations", native: true },
  { adapter: "codex", name: "Codex upstream ACP", native: false },
  { adapter: "claude", name: "Claude Code", native: false },
  { adapter: "cursor", name: "Cursor", native: false },
  { adapter: "opencode", name: "OpenCode", native: false },
  { adapter: "custom:minimal", name: "Minimal ACP", native: false },
])("$name 先建立输入与时间区，乱序正文和原生时间原位更新", async ({ adapter, name, native }) => {
  const { agentTurnFixture } = await import("../../../../../quality/fixtures/data/domain-data");
  const sessionId = `order-${adapter}`;
  const projectId = `order-project-${adapter}`;
  mockIPC(async command => {
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_session_realtime_snapshot") return { epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [], interactions: [], permissionAttention: [], connectionStates: {} };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  const turnId = "turn:submitted";
  const assistantId = `assistant:${turnId}`;
  const now = Date.now();
  const providerTurns = [{ providerTurnId: "native", startedAtMs: now - 1_000, completedAtMs: null, durationMs: null }];
  const assistant: SessionEvent = { eventId: assistantId, sequence: 9, kind: "assistantMessage", content: "",
    parts: [...(native ? [textPart("notice", "Preceding provider notice")] : []),
      { ...textPart("p", "First visible reply"), ...(native ? { providerTurnId: "native" } : {}) }],
    ...(native ? { providerTurns } : {}) };
  const turn = agentTurnFixture({ id: turnId, sessionId, eventId: assistantId, status: "running", phase: "streaming", startedAtMs: now - 2_000 });
  retainSubmissionFeedback(projectScopes.scope(projectId), sessionId, { turnId, input: {
    content: "Optimistic input", images: [], model: "model", reasoningEffort: null, serviceTier: null,
    outputLocale: "en-US", permissionMode: "requestApproval",
  }, phase: "submitting", error: null, timeline: true });
  const props = assistantThreadFixtureProps({ projectId, sessionId, readOnly: true, agent: adapter, agentDisplayName: name, locale: "en-US" });
  const render = async (events: SessionEvent[], current: AgentTurn | null = null) =>
    (await renderReact(<AssistantThread {...props} events={events} turn={current} turns={current ? [current] : []} />, { container: host! }));
  await render([]);
  const header = () => host!.querySelector(`[data-turn-header="${turnId}"]`);
  const input = () => host!.querySelector(`[data-reading-message="user:${turnId}"]`);
  await vi.waitFor(() => expect(header()).not.toBeNull());
  const original = header()!;
  const user = input()!;
  await vi.waitFor(() => expect(original.textContent).toContain(locales["en-US"].agentPreparingTurn));
  await render([], turn);
  await vi.waitFor(() => expect(original.textContent).toContain(locales["en-US"].agentAwaitingResponse(name)));
  await render([assistant]);
  await vi.waitFor(() => expect([...host!.querySelectorAll(".assistant-markdown p")].some(node => node.textContent === "First visible reply")).toBe(true));
  const reply = host!.querySelector(`[data-reading-message="${assistantId}"]`)!;
  expect(user.compareDocumentPosition(original) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(original.compareDocumentPosition(reply) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  await vi.waitFor(() => expect(original.querySelector(".assistant-turn-time__status")).toBeNull());
  const publishedInput: SessionEvent = { eventId: `user:${turnId}`, sequence: 8, kind: "userMessage", content: "Optimistic input", parts: [] };
  const terminal = { ...turn, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: now } as const;
  const completed = native
    ? { ...assistant, providerTurns: [{ ...providerTurns[0]!, completedAtMs: now, durationMs: 1_000 }] }
    : adapter === "claude" ? { ...assistant, providerDurationMs: 1_000 } : assistant;
  await render([publishedInput, completed], terminal);
  expect(header()).toBe(original);
  expect(input()).toBe(user);
  expect(host!.querySelectorAll(`[data-reading-message="user:${turnId}"]`)).toHaveLength(1);
  expect(original.querySelector("time")?.getAttribute("datetime")).toBe(native || adapter === "claude" ? "PT1S" : "PT2S");
  expect(host!.querySelectorAll(".assistant-turn-time time")).toHaveLength(1);
  expect(host!.querySelectorAll(".assistant-message__completion")).toHaveLength(1);
  expect(original.querySelector("time")?.textContent).toBe(locales["en-US"].agentTurnDuration(native || adapter === "claude" ? "1s" : "2s"));
  expect(host!.querySelector(".assistant-message__completion")?.textContent).toBe(formatTurnCompletion(now, "en-US"));
  await vi.waitFor(() => {
    const timeBlock = original.querySelector(".assistant-turn-time")!;
    const output = host!.querySelector(`[data-reading-message="${assistantId}"]`)!;
    expect(timeBlock.getBoundingClientRect().top - user.getBoundingClientRect().bottom).toBeGreaterThanOrEqual(12);
    const prose = output.querySelector(".assistant-markdown")!;
    const gap = prose.getBoundingClientRect().top - timeBlock.getBoundingClientRect().bottom;
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(5);
  });
});

test("待确认和已确认的 Steering 留在同一轮，两次插入不增加时间区", async () => {
  const { agentTurnFixture } = await import("../../../../../quality/fixtures/data/domain-data");
  const sessionId = "steering-entry";
  const projectId = "steering-entry-project";
  mockIPC(async command => {
    if (command === "read_session_realtime_snapshot") return { epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [], interactions: [], permissionAttention: [], connectionStates: {} };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));

  const user: SessionEvent = { eventId: "user:owner", sequence: 1, kind: "userMessage", content: "原输入", parts: [] };
  const answer: SessionEvent = { eventId: "assistant:owner", sequence: 2, kind: "assistantMessage", content: "", parts: [textPart("part", "先前正文")] };
  const turn = agentTurnFixture({ id: "owner", sessionId, eventId: answer.eventId, status: "running", phase: "streaming" });
  const project = projectScopes.scope(projectId);
  const steer = (id: string, content: string, offset: number) => {
    const steeringPosition = { userEventId: `user:${id}`, assistantEventId: answer.eventId,
      parts: [{ partId: "part", textOffsetUtf16: offset }] };
    retainSubmissionFeedback(project, sessionId, { turnId: id, input: { content, images: [], model: "model",
      reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" },
      phase: "submitting", error: null, timeline: true, steering: true, steeringPosition });
    return steeringPosition;
  };
  const onCopyMessage = vi.fn(async () => "先前正文中间输出随后结果");
  const props = assistantThreadFixtureProps({ projectId, sessionId, readOnly: true, turn });
  const render = async (events: SessionEvent[], currentTurn = turn, turns: AgentTurn[] = []) =>
    (await renderReact(<AssistantThread {...props} events={events} turn={currentTurn} turns={turns} onCopyMessage={onCopyMessage} />, { container: host! }));
  await render([user, answer]);
  await vi.waitFor(() => expect(host!.textContent).toContain("先前正文"));
  const header = host.querySelector("[data-turn-header]");
  const first = steer("first", "第一次调整", 4);
  const continued = { ...answer, parts: [textPart("part", "先前正文中间输出")] };
  await render([user, continued]);
  await vi.waitFor(() => {
    expect(host!.textContent).toContain("先前正文中间输出");
    expect(host!.textContent).toContain("第一次调整");
    expect(host!.textContent).not.toContain("正在追加");
  });
  const bubble = (id: string) => host!.querySelector(`[data-reading-message="${id}"] .assistant-message__user-bubble`)!;
  const firstBubble = bubble(first.userEventId);
  expect(firstBubble.hasAttribute("data-awaiting-transcript")).toBe(true);
  const second = steer("second", "第二次调整", 8);
  const continuedAgain = { ...answer, parts: [textPart("part", "先前正文中间输出随后结果")] };
  await render([user, continuedAgain,
    { eventId: first.userEventId, sequence: 3, kind: "userMessage", content: "第一次调整", parts: [], steeringBoundary: first }]);
  await vi.waitFor(() => {
    const body = host!.textContent!;
    const ordered = ["原输入", "先前正文", "第一次调整", "中间输出随后结果", "第二次调整"].map(fragment => body.indexOf(fragment));
    expect(ordered[0]).toBeGreaterThanOrEqual(0);
    expect(ordered.every((index, i) => i === 0 || index > ordered[i - 1]!)).toBe(true);
  });
  const secondBubble = bubble(second.userEventId);
  expect(bubble(first.userEventId)).toBe(firstBubble);
  expect(firstBubble.hasAttribute("data-awaiting-transcript")).toBe(false);
  expect(secondBubble.hasAttribute("data-awaiting-transcript")).toBe(true);
  const splitEvents: SessionEvent[] = [user, continuedAgain,
    { eventId: first.userEventId, sequence: 3, kind: "userMessage", content: "第一次调整", parts: [], steeringBoundary: first },
    { eventId: second.userEventId, sequence: 4, kind: "userMessage", content: "第二次调整", parts: [], steeringBoundary: second }];
  await render(splitEvents);
  await vi.waitFor(() => expect(host!.textContent).toContain("第二次调整"));
  expect(bubble(second.userEventId)).toBe(secondBubble);
  expect(secondBubble.hasAttribute("data-awaiting-transcript")).toBe(false);
  expect(host.querySelectorAll("[data-turn-header]")).toHaveLength(1);
  expect(host.querySelector("[data-turn-header]")).toBe(header);
  const copyButtons = () => host!.querySelectorAll<HTMLButtonElement>('[data-turn-output="assistant:owner"] .assistant-message__copy');
  expect(copyButtons()).toHaveLength(0);
  const settled = { ...turn, startedAtMs: 1_000, finishedAtMs: 3_000, phase: "terminal" as const, status: "completed" as const, outcome: "completed" as const };
  await render(splitEvents, settled);
  const segments = () => [...host!.querySelectorAll('[data-turn-output="assistant:owner"]')];
  await vi.waitFor(() => {
    expect(segments()).toHaveLength(3);
    expect(segments().map(segment => Boolean(segment.querySelector(".assistant-message__actions")))).toEqual([false, false, true]);
    expect(copyButtons()).toHaveLength(1);
  });
  const readback = structuredClone(splitEvents).map(event => event.steeringBoundary ? {
    ...event,
    eventId: `provider-native:${event.eventId}`,
    steeringBoundary: { ...event.steeringBoundary, userEventId: `provider-native:${event.eventId}` },
  } : event);
  const visibleTurn = () => ({
    text: segments().map(segment => segment.querySelector(".assistant-markdown")?.textContent),
    duration: host!.querySelector("[data-turn-header] time")?.getAttribute("datetime"),
    completion: host!.querySelector(".assistant-message__completion")?.getAttribute("datetime"),
    actions: segments().map(segment => Boolean(segment.querySelector(".assistant-message__actions"))),
  });
  const beforeReload = visibleTurn();
  expect(beforeReload).toEqual({ text: ["先前正文", "中间输出", "随后结果"],
    duration: "PT2S", completion: new Date(3_000).toISOString(), actions: [false, false, true] });
  await cleanupReact();
  document.body.append(host!);
  (await renderReact(<AssistantThread {...props} events={readback}
    projectId={`${projectId}-reloaded`} turn={null} turns={[settled]} onCopyMessage={onCopyMessage} />, { container: host! }));
  await vi.waitFor(() => expect(visibleTurn()).toEqual(beforeReload));
  expect(host!.textContent).toMatch(/先前正文.*第一次调整.*中间输出.*第二次调整.*随后结果/s);
  const next = agentTurnFixture({ id: "next", sessionId, eventId: "assistant:next", status: "running", phase: "streaming" });
  await render([...splitEvents, { ...user, eventId: "user:next", sequence: 5 },
    { ...answer, eventId: next.eventId, sequence: 6 }], next, [settled, next]);
  await vi.waitFor(() => expect(host!.querySelector('[data-turn-output="assistant:next"]')).not.toBeNull());
  expect(copyButtons()).toHaveLength(1);
  expect(host!.querySelector('[data-turn-output="assistant:next"] .assistant-message__copy')).toBeNull();
  copyButtons()[0]!.click();
  await vi.waitFor(() => expect(onCopyMessage).toHaveBeenCalledExactlyOnceWith(answer.eventId));
});

test("交互只在可验证来源显示 pill，Composer 保留唯一处理入口", async () => {
  const { agentTurnFixture } = await import("../../../../../quality/fixtures/data/domain-data");
  const sessionId = "pill-source";
  const projectId = "pill-source-project";
  const project = projectScopes.scope(projectId);
  const turn = agentTurnFixture({ id: "owner", sessionId, eventId: "assistant:owner", status: "running", phase: "streaming" });
  const user: SessionEvent = { eventId: "user:owner", sequence: 1, kind: "userMessage", content: "输入", parts: [] };
  const reply: SessionEvent = { eventId: turn.eventId, sequence: 2, kind: "assistantMessage", content: "",
    parts: [textPart("before", "来源正文"), textPart("after", "后续正文")] };
  let request: AgentInteractionRequest = { requestId: "exact", projectId, sessionId, turnId: turn.id,
    sourceAnchor: { assistantEventId: reply.eventId, afterPartId: "before" }, revision: 1, processed: false, presentation: "modal",
    payload: { kind: "url", arguments: {message: "确认输入\n\n说明\n\n确认", url: "https://example.com/verify"} } };
  const missing = { ...request, requestId: "missing", presentation: "blocker" as const,
    sourceAnchor: { assistantEventId: reply.eventId, afterPartId: "unloaded" } };
  mockIPC(async command => {
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_session_realtime_snapshot") return { epoch: "test", sequence: request.revision, sessionId, changeId: null,
      queues: [], interactions: [request, missing], permissionAttention: [], connectionStates: {} };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));

  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, turn, events: [user, reply] })} />, { container: host! }));
  const pill = () => host!.querySelector('[data-interaction-pill="exact"]');
  const composer = (id: string) => host!.querySelectorAll(`.assistant-input-stack__extension [data-interaction-id="${id}"]`);
  await vi.waitFor(() => expect(pill()).not.toBeNull());
  const original = pill()!;
  await vi.waitFor(() => {
    const transcript = host!.querySelector(".assistant-thread__viewport")!.textContent!;
    expect(transcript.indexOf("来源正文")).toBeGreaterThanOrEqual(0);
    expect(transcript.indexOf("来源正文")).toBeLessThan(transcript.indexOf("确认输入"));
    expect(transcript.indexOf("确认输入")).toBeLessThan(transcript.indexOf("后续正文"));
  });
  expect(composer("exact")).toHaveLength(1);
  expect(composer("missing")).toHaveLength(1);
  expect(host.querySelector('[data-interaction-pill="missing"]')).toBeNull();
  request = { ...request, revision: 2, processed: true, presentation: "blocker", historyText: "已经确认" };
  await refreshSessionRealtime(project, { sessionId });
  await vi.waitFor(() => expect(pill()?.textContent).toContain(locales["zh-CN"].agentInteractionHandled));
  expect(pill()).toBe(original);
  expect(composer("exact")).toHaveLength(0);
  expect(composer("missing")).toHaveLength(1);
});

test("窗口外消息替换、截短和 Steering 在滚动进入后按真实顺序展示", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  const events: SessionEvent[] = Array.from({ length: 100 }, (_, index) => ({
    eventId: `m${index}`, sequence: index, kind: "assistantMessage", content: "",
    parts: index === 0 ? [textPart("p0a", "旧前文"), textPart("p0b", "旧尾文"), textPart("p0c", "已截短")]
      : [textPart(`p${index}`, `message ${index}`)],
  }));
  const render = async (data: SessionEvent[]) => (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: data, readOnly: true })} />, { container: host! }));
  await render(events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 99"));
  const changed: SessionEvent = { ...events[0]!, parts: [textPart("p0a", "新前文"), textPart("p0b", "新尾文")] };
  const steering: SessionEvent = { eventId: "steer", sequence: 101, kind: "userMessage", content: "调整方向", parts: [],
    steeringBoundary: { userEventId: "steer", assistantEventId: "m0", parts: [{ partId: "p0a", textOffsetUtf16: 3 }] } };
  resetPresentationWorkMetrics();
  await render([changed, ...events.slice(1), steering]);
  expect(presentationWorkMetrics.projectedOwners).not.toContain("m0");
  const viewport = host.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  viewport.scrollTop = 0;
  viewport.dispatchEvent(new Event("scroll"));
  await vi.waitFor(() => {
    const body = host!.textContent!;
    expect(body).toContain("新前文");
    expect(body).toContain("新尾文");
    expect(body).toContain("调整方向");
    expect(body).not.toContain("旧前文");
    expect(body).not.toContain("旧尾文");
    expect(body).not.toContain("已截短");
    expect(body.indexOf("新前文")).toBeLessThan(body.indexOf("调整方向"));
    expect(body.indexOf("调整方向")).toBeLessThan(body.indexOf("新尾文"));
  });
});

test("窗口外的 2000 个工具 Part 不在首屏读取大型参数与结果", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";
  configureThreadViewport(host, 320);

  let valueReads = 0;
  const payload = JSON.stringify({ command: "x".repeat(16_000) });
  const tools: SessionMessagePart[] = Array.from({ length: 2_000 }, (_, index) => ({
    ...textPart(`tool-${index}`, ""), kind: "toolCall", toolName: "exec_command",
    get arguments() { valueReads += 1; return payload; },
    get result() { valueReads += 1; return payload; },
  }));
  const events: SessionEvent[] = [
    { eventId: "old-tools", sequence: 0, kind: "assistantMessage", content: "", parts: tools },
    ...Array.from({ length: 100 }, (_, index): SessionEvent => ({
      eventId: `recent-${index}`, sequence: index + 1, kind: "assistantMessage", content: "",
      parts: [textPart(`recent-part-${index}`, `recent message ${index}`)],
    })),
  ];
  resetPresentationWorkMetrics();
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "large-tools", events, readOnly: true })} />, { container: host! }));
  await vi.waitFor(() => expect(host!.textContent).toContain("recent message 99"));
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  expect(presentationWorkMetrics.projectedOwners).not.toContain("old-tools");
  expect(host.querySelector('[data-reading-message="old-tools"]')).toBeNull();
  expect(valueReads).toBe(0);
});

test("接续引用从排队到派发、正文交接、执行失败及冷重开持续显示真实状态", async () => {
  const { agentTurnFixture } = await import("../../../../../quality/fixtures/data/domain-data");
  const sessionId = "answer-reference";
  const historyText = "选择哪一种？\n完整回答";
  const request = { requestId: "answer-reference:q", sessionId, turnId: "origin", revision: 1, processed: true, presentation: "blocker" as const,
    historyText, continuation: { commandId: "continue", turnId: "next", error: null },
    payload: { kind: "questions" as const, arguments: { questions: [{ id: "q", header: "Q", question: "选择哪一种？", options: [] }] } } };
  let queue: SessionMessageQueue = { paused: false, error: null, messages: [{ turnId: "next", revision: 1, state: "pending", input: { content: historyText, images: [], model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" } }] };
  mockIPC(async command => {
    if (command === "read_session_realtime_snapshot") return { epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [{ sessionId, queue, steering: { supported: false, available: false }, retryTurnId: null }], interactions: [request], permissionAttention: [], connectionStates: {} };
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    return null;
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "500px";

  const origin: SessionEvent = { eventId: "assistant:origin", sequence: 1, kind: "assistantMessage", content: "", parts: [textPart("question-tool", "问题之前")] };
  const response: SessionEvent = { eventId: `user-input:${request.requestId}`, sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答",
    parts: [{ ...textPart("answer", historyText), arguments: JSON.stringify({ assistantEventId: origin.eventId, afterPartId: "question-tool", questionAnswers: [{ question: "选择哪一种？", answer: "完整回答" }] }) }] };
  const continuation: SessionEvent = { eventId: "user:next", sequence: 3, kind: "userMessage", source: "sdable", content: historyText, parts: [] };
  const originTurn = agentTurnFixture({ id: "origin", sessionId, eventId: origin.eventId, status: "completed", phase: "terminal" });
  const failed = agentTurnFixture({ id: "next", sessionId, eventId: "assistant:next", status: "failed", phase: "terminal", outcome: "failed", error: "真实接续执行错误" });
  const props = assistantThreadFixtureProps({ projectId: "answer-reference-project", sessionId, events: [origin], governanceEvents: [response], turns: [originTurn], readOnly: false, interactionActive: true });
  const render = async (events: SessionEvent[], turns: AgentTurn[], projectId = props.projectId, readOnly = false) => (await renderReact(<AssistantThread {...props} projectId={projectId} events={events} turns={turns} readOnly={readOnly} />, { container: host! }));
  await render([origin], [originTurn]);
  await vi.waitFor(() => expect(host!.querySelectorAll(".user-message-questions__answer")).toHaveLength(1));
  const reference = () => [...host!.querySelectorAll("button")].some(button => button.textContent === "查看原交互回答");
  const status = () => host!.querySelector('[data-reading-message="user:next"] [role="status"]')?.textContent;
  await vi.waitFor(() => expect(host!.querySelector(".assistant-thread__input-area .session-message-queue__row")).not.toBeNull());
  expect(host!.querySelector('[data-reading-message="user:next"]')).toBeNull();
  expect(host!.querySelector(".assistant-thread__input-area .session-message-queue__body")?.textContent).toBe(historyText);
  expect(status()).toBeUndefined();
  const project = projectScopes.scope(props.projectId!);
  queue = { ...queue, messages: [{ ...queue.messages[0]!, revision: 2, state: "dispatched", transcriptSequence: 3, input: { ...queue.messages[0]!.input, content: "" } }] };
  flushSync(() => publishSessionQueue(project, sessionId, queue));
  expect(status()).toBeUndefined();
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-thread__input-area .session-message-queue__row")).toHaveLength(0));
  flushSync(() => publishHistory(project, JSON.stringify([sessionId, "codex", "", ""]), current => ({ ...current, events: [origin, continuation] })));
  expect(project.store.getState().sessions.queueFeedback[sessionId]?.submissions.next).toBeUndefined();
  const admitted = agentTurnFixture({ id: "next", sessionId, eventId: "assistant:next", status: "starting", phase: "dispatched" });
  await render([origin, continuation], [originTurn, admitted]);
  await vi.waitFor(() => expect(host!.querySelector('[data-reading-message="user:next"]')).not.toBeNull());
  await vi.waitFor(() => expect(reference()).toBe(true));
  expect(status()).toBeUndefined();
  await render([origin, continuation], [originTurn, failed]);
  await vi.waitFor(() => expect(host!.querySelector('[data-reading-message="user:next"]')?.textContent).toContain(failed.error));
  expect(host.querySelector('[data-reading-message="user:next"]')?.textContent).toContain(failed.error);
  const answer = host.querySelector(".user-message-questions__answer")!;
  expect(answer.textContent).toBe("完整回答");
  expect(answer.closest("details")).toBeNull();
  expect(host.querySelector('[data-reading-message="user:next"]')?.textContent).not.toContain("完整回答");
  const link = [...host.querySelectorAll("button")].find(button => button.textContent === "查看原交互回答")!;
  flushSync(() => link.click());
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  expect(host.querySelectorAll(".user-message-questions__answer")).toHaveLength(1);
  expect(continuation.content).toBe(historyText);
  queue = { paused: false, error: null, messages: [] };
  await render([origin, continuation], [originTurn, failed], "answer-reference-cold");
  await vi.waitFor(() => expect(host!.querySelector('[data-reading-message="user:next"]')?.textContent).not.toContain("完整回答"));
  expect(status()).toBeUndefined();
  await vi.waitFor(() => expect(reference()).toBe(true));
  expect(host!.querySelector('[data-reading-message="user:next"]')?.textContent).toContain(failed.error);
  expect(projectScopes.scope("answer-reference-cold").store.getState().sessions.queueFeedback[sessionId]?.submissions.next).toBeUndefined();
  expect(host.querySelector('[data-reading-message="user:next"]')?.textContent).toContain(failed.error);
  expect(host.querySelectorAll(".user-message-questions__answer")).toHaveLength(1);
});
