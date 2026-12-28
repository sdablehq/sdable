import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { flushSync } from "react-dom";
import { useStore } from "zustand";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { ChatWorkspace } from "./ChatWorkspace";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import { projectScopes, type SessionMessageQueue } from "../../lib/desktop";
import { mergeSnapshotMessages, pageMessages } from "../projects/history/historyReader";
import { publishHistory } from "../../state/project/sessionState";
import { publishSessionQueue, retainSubmissionFeedback, submitSessionQueue } from "../../state/project/sessionQueue";
import { agentModelFixture, agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";


let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   container = undefined; clearMocks(); });

test("Assistant Markdown 外链通过 Host 打开", async () => {
  const open = vi.fn();
  mockIPC(async (command, args) => {
    if (command === "open_external_url") open(args);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot();
    return null;
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ events: [
    { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "[Reference](https://example.com/reference)", parts: [] },
  ] })} />, { container: container! }));
  await userEvent.click(page.getByRole("link", { name: /Reference/ }));
  expect(open).toHaveBeenCalledWith({ url: "https://example.com/reference" });
});

for (const [accepted, present] of [[true, true], [false, false]] as const) test(`Composer 图片入口只消费 Host 有效资格：${accepted ? "支持" : "拒绝"}`, async () => {
  mockIPC(async command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot() : null, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ initializationState: "ready", agent: "test", model: "model", modelSelectionEnabled: true,
    models: [agentModelFixture({ id: "model", name: "Model", inputModalities: accepted ? [] : ["text", "image"],
      imageInput: { accepted, reason: accepted ? null : "Host denied image input" } })],
    onSend: async () => ({ kind: "accepted" }) })} />, { container: container! });
  expect(page.getByRole("button", { name: "attachmentLabel", exact: true }).elements()).toHaveLength(present ? 1 : 0);
});

test("Composer 图片入口随选中模型资格重新计算", async () => {
  mockIPC(async command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot() : null, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const models = [
    agentModelFixture({ id: "vision", name: "Vision", inputModalities: [], imageInput: { accepted: true, reason: null } }),
    agentModelFixture({ id: "text", name: "Text", inputModalities: ["text"], imageInput: { accepted: false, reason: "Host denied image input" } }),
  ];
  const props = (model: string) => assistantThreadFixtureProps({ initializationState: "ready", agent: "test", model, modelSelectionEnabled: true, models,
    onSend: async () => ({ kind: "accepted" }) });
  const view = await renderReact(<AssistantThread {...props("vision")} />, { container: container! });
  const attach = page.getByRole("button", { name: "attachmentLabel", exact: true });
  await expect.element(attach).toBeVisible();
  await view.rerender(<AssistantThread {...props("text")} />);
  await expect.element(attach).not.toBeInTheDocument();
});

test("编辑预设消息载入完整正文，取消保留原文，提交使用编辑后的正文", async () => {
  const edit = vi.fn(async (_eventId: string, _content: string) => {});
  mockIPC(async command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot() : null, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ onEdit: edit, events: [
    { eventId: "editable", sequence: 1, kind: "userMessage", source: "sdable", content: "Refine plan",
      parts: [messagePartFixture({ id: "body", kind: "text", text: "Full task to edit", status: "complete" })] },
    { eventId: "interrupted", sequence: 2, kind: "assistantMessage", content: "Interrupted", parts: [], interrupted: true, providerTurnId: "provider-turn" },
  ] })} />, { container: container! }));
  await userEvent.click(page.getByRole("button", { name: "editLabel", exact: true }));
  const editor = page.getByRole("textbox");
  await expect.element(editor).toHaveValue("Full task to edit");
  await userEvent.fill(editor, "Discard this edit");
  await userEvent.click(page.getByRole("button", { name: "editCancelLabel", exact: true }));
  await userEvent.click(page.getByRole("button", { name: "editLabel", exact: true }));
  await expect.element(editor).toHaveValue("Full task to edit");
  await userEvent.fill(editor, "Edited task body");
  await userEvent.click(page.getByRole("button", { name: "sendLabel", exact: true }));
  expect(edit.mock.calls[0]?.slice(0, 2)).toEqual(["editable", "Edited task body"]);
});

for (const theme of ["light", "dark"]) test(`队列输入从提交时位于聊天，派发及正式历史接管后原位显示一次：${theme}`, async () => {
  const projectId = `handoff-browser-${theme}`, sessionId = "handoff-session", turnId = "handoff-turn";
  const project = projectScopes.scope(projectId);
  const input = { content: "选择什么？\n聊天中的用户消息气泡", images: [], model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN" as const, permissionMode: "requestApproval" as const };
  let queue: SessionMessageQueue = { paused: false, error: null, messages: [] };
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, queue });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return queue;
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  retainSubmissionFeedback(project, sessionId, { turnId, input, phase: "accepted", error: null, timeline: true });
  const turn = agentTurnFixture({ id: turnId, sessionId, eventId: "handoff-reply", status: "completed", phase: "terminal", startedAtMs: 1_000, finishedAtMs: 3_000 });
  const reply: SessionEvent = { eventId: turn.eventId, sequence: 5, kind: "assistantMessage", content: "已收到答案", parts: [] };
  container = document.body.appendChild(document.createElement("div"));
  container.dataset.theme = theme;
  const historyKey = JSON.stringify([sessionId, "codex", "", ""]);
  function Thread() {
    const events = useStore(project.store, state => state.sessions.histories[historyKey]?.events);
    return <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, composerIdentity: projectId, events: events ?? [], turns: [turn] })}/>;
  }
  const record = (events: SessionEvent[]) => flushSync(() => publishHistory(project, historyKey, current => ({ ...current, events })));
  await renderReact(<Thread />, { container });
  await vi.waitFor(() => expect(container!.querySelector(".assistant-message__user-content")?.textContent).toBe(input.content));
  const optimistic = container!.querySelector<HTMLElement>(".assistant-message--user")!;
  const bubble = optimistic.querySelector<HTMLElement>(".assistant-message__user-bubble")!;
  const pendingColor = getComputedStyle(bubble).getPropertyValue("--color-surface-muted").trim();
  const recordedColor = getComputedStyle(bubble).getPropertyValue("--button-accent-surface-hover").trim();
  await expect.element(bubble).toHaveStyle({ backgroundColor: pendingColor });
  expect(getComputedStyle(optimistic).alignItems).toBe("flex-end");
  if (theme === "dark") record([reply]);
  queue = { ...queue, messages: [{ turnId, input, revision: 1, state: "pending", transcriptSequence: theme === "dark" ? 5 : 8 }] };
  flushSync(() => publishSessionQueue(project, sessionId, queue));
  expect(container!.querySelector(".assistant-message--user")).toBe(optimistic);
  expect(optimistic.querySelector(".session-message-queue")).toBeNull();
  await expect.element(bubble).toHaveStyle({ backgroundColor: recordedColor });
  queue = { ...queue, messages: [{ ...queue.messages[0]!, state: "dispatched", revision: 2, input: { ...input, content: "" } }] };
  flushSync(() => publishSessionQueue(project, sessionId, queue));
  if (theme === "light") record([reply]);
  await vi.waitFor(() => {
    expect(container!.querySelectorAll(".assistant-thread__input-area .session-message-queue__row")).toHaveLength(0);
    expect(container!.querySelector(".assistant-message__user-content")?.textContent).toBe(input.content);
    const user = container!.querySelector('[data-reading-message="user:handoff-turn"]')!;
    const assistant = container!.querySelector('[data-reading-message="handoff-reply"]')!;
    expect(user.getBoundingClientRect().bottom).toBeLessThanOrEqual(assistant.getBoundingClientRect().top);
  });
  expect(container!.querySelector(".assistant-message__user-bubble")).toBe(bubble);
  await expect.element(bubble).toHaveStyle({ backgroundColor: recordedColor });
  const actual: SessionEvent = { eventId: `user:${turnId}`, sequence: 4, kind: "userMessage", source: "sdable", content: input.content, parts: [] };
  record([actual, reply]);
  await vi.waitFor(() => {
    expect(container!.querySelectorAll(".assistant-message__user-bubble")).toHaveLength(1);
    const published = container!.querySelector<HTMLElement>('[data-reading-message="user:handoff-turn"]')!;
    expect(published.querySelector(".assistant-message__user-bubble")).toBe(bubble);
    expect(bubble.hasAttribute("data-awaiting-transcript")).toBe(false);
    expect(published.querySelector(".session-message-queue")).toBeNull();
    expect(getComputedStyle(published).alignItems).toBe("flex-end");
    expect(container!.querySelectorAll(".assistant-thread__input-area .session-message-queue__row")).toHaveLength(0);
  });
});

for (const consecutive of [false, true]) test(`排队输入在 Composer 显示正文和附件，发布后只在聊天时间线出现：前一条仍待接管=${consecutive}`, async () => {
  const projectId = `queue-surface-${consecutive}`, sessionId = "queue-surface-session", turnId = "queue-surface-turn";
  const project = projectScopes.scope(projectId);
  const input = { content: "第一行 **正文**\n第二行内容", images: ["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII="], model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN" as const, permissionMode: "requestApproval" as const };
  let queue: SessionMessageQueue = { paused: false, error: null, messages: [{ turnId, input, revision: 1, state: "pending" }] };
  const earlier = { turnId: "earlier", input: { ...input, images: input.images.slice(0, 1) },
    revision: 2, state: "dispatching" as const, transcriptSequence: 3 };
  if (consecutive) queue.messages.unshift(earlier);
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, queue });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return queue;
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const thread = (events: SessionEvent[]) => <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, composerIdentity: projectId, events })}/>;
  const reply: SessionEvent = { eventId: `assistant:${turnId}`, sequence: 2, kind: "assistantMessage", content: "同轮输出", parts: [] };
  const view = await renderReact(thread([reply]), { container });
  await vi.waitFor(() => expect(container!.querySelector(".session-message-queue__body")?.textContent).toBe(input.content));
  const ids = () => Array.from(container!.querySelectorAll("[data-reading-message]"), node => node.getAttribute("data-reading-message"));
  const prefix = consecutive ? ["user:earlier"] : [];
  await vi.waitFor(() => expect(ids()).toEqual([...prefix, reply.eventId]));
  expect(container!.querySelector(".session-message-queue__images")).not.toBeNull();
  queue = { ...queue, messages: [
    ...(consecutive ? [{ ...earlier, state: "dispatched" as const, revision: 3, input: { ...input, content: "", images: [] } }] : []),
    { ...queue.messages.at(-1)!, transcriptSequence: 4, state: "dispatched", revision: 2, input: { ...input, content: "", images: [] } }] };
  flushSync(() => publishSessionQueue(project, sessionId, queue));
  await new Promise(requestAnimationFrame);
  expect(container!.querySelector(".session-message-queue__body")).toBeNull();
  const currentBubble = () => container!.querySelector(`[data-reading-message="user:${turnId}"] .assistant-message__user-bubble`);
  const bubble = currentBubble();
  expect(bubble?.querySelectorAll("img")).toHaveLength(2);
  expect(ids()).toEqual([...prefix, `user:${turnId}`, reply.eventId]);
  await view.rerender(thread([{ eventId: `user:${turnId}`, sequence: 1, kind: "userMessage", content: input.content, images: input.images, parts: [] }, reply]));
  expect(currentBubble()).toBe(bubble);
  expect(ids()).toEqual([...prefix, `user:${turnId}`, reply.eventId]);
  await vi.waitFor(() => expect(container!.querySelectorAll(".assistant-message__user-bubble")).toHaveLength(prefix.length + 1));
  expect(container!.querySelector(".session-message-queue__body")).toBeNull();
  expect(container!.querySelector(".assistant-message__user-content")?.textContent).toBe(input.content);
  expect(bubble?.querySelectorAll("img")).toHaveLength(2);
  if (consecutive) expect(container!.querySelectorAll('[data-reading-message="user:earlier"] img')).toHaveLength(1);
});

test("正式正文先于首张队列快照时，首帧在所属回复前显示原文和附件", async () => {
  const projectId = "queue-first-body", sessionId = "body-first";
  const project = projectScopes.scope(projectId);
  project.store.setState(state => ({ ...state, facts: { ...state.facts, activeSessionIds: [sessionId] } }));
  const input = { content: "首帧中的正文", images: ["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII="],
    model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN" as const, permissionMode: "requestApproval" as const };
  const first = { turnId: "earlier", input: { ...input, images: [] }, revision: 1, state: "pending" as const };
  let queue: SessionMessageQueue = { paused: false, error: null, messages: [first] };
  publishSessionQueue(project, sessionId, queue);
  mockIPC(async command => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId, queue });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "enqueue_session_message") return { outcome: "queued" };
    return null;
  }, { shouldMockEvents: true });
  expect((await submitSessionQueue(project, sessionId, input, "zh-CN", null)).kind).toBe("accepted");
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback[sessionId]!.submissions).find(id => id !== first.turnId)!;
  queue = { ...queue, messages: [{ ...first, state: "dispatched", revision: 2, transcriptSequence: 7,
    input: { ...first.input, content: "" } }] };
  publishSessionQueue(project, sessionId, queue);
  const turn = agentTurnFixture({ id: turnId, sessionId, status: "running", phase: "streaming", eventId: "reply-to-local-input" });
  const reply: SessionEvent = { eventId: turn.eventId, sequence: 2, kind: "assistantMessage", content: "回复", parts: [] };
  const actual: SessionEvent = { eventId: `user:${turnId}`, sequence: 1, kind: "userMessage", content: input.content, images: input.images, parts: [] };
  const history = JSON.stringify([sessionId]);
  const record = (events: SessionEvent[]) => flushSync(() => publishHistory(project, history, current => ({ ...current, events })));
  record([reply]);
  function Thread() {
    const events = useStore(project.store, state => state.sessions.histories[history]!.events);
    return <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, composerIdentity: projectId, events, turns: [turn] })}/>;
  }
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<Thread />, { container });
  await expect.element(page.getByText("回复", { exact: true })).toBeVisible();
  expect(container.querySelector(".session-message-queue__body")?.textContent).toBe(input.content);
  const visibleIds = () => Array.from(container!.querySelectorAll("[data-reading-message]"), node => node.getAttribute("data-reading-message"));
  expect(visibleIds()).toEqual(["user:earlier", reply.eventId]);
  await new Promise(requestAnimationFrame);
  record([actual, reply]);
  const messages = Array.from(container.querySelectorAll("[data-reading-message]"));
  expect(visibleIds()).toEqual(["user:earlier", actual.eventId, reply.eventId]);
  expect(messages[0]?.querySelector("img")).toBeNull();
  expect(messages[1]?.querySelector(".assistant-message__user-content")?.textContent).toBe(input.content);
  expect(messages[1]?.querySelector("img")?.getAttribute("src")).toBe(input.images[0]);
  expect(container.querySelector(".session-message-queue__row")).toBeNull();
});

for (const queued of [false, true]) test(`有界历史接管保持同一气泡的正文与图片直到范围读取完成：排队=${queued}`, async () => {
  const projectId = `bounded-input-${queued}`, sessionId = "session", historyKey = JSON.stringify([sessionId]);
  const project = projectScopes.scope(projectId);
  if (queued) project.store.setState(state => ({ ...state, facts: { ...state.facts, activeSessionIds: [sessionId] } }));
  const image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
  const input = { content: "提交时的正文", images: [image], model: "model", reasoningEffort: null, serviceTier: null,
    outputLocale: "zh-CN" as const, permissionMode: "requestApproval" as const };
  const officialText = "正式读取的正文", officialImage = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  let finishText = () => {}, finishImage = () => {};
  const textGate = new Promise<void>(resolve => { finishText = resolve; });
  const imageGate = new Promise<void>(resolve => { finishImage = resolve; });
  let queue: SessionMessageQueue = { paused: false, error: null, messages: [] };
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId, queue });
    if (command === "enqueue_session_message") return { outcome: "queued" };
    if (command === "read_agent_content") {
      const request = args as { field: string };
      const isImage = request.field === "image";
      await (isImage ? imageGate : textGate);
      const value = isImage ? officialImage : officialText;
      return { ...request, value, totalBytes: new TextEncoder().encode(value).length, nextOffset: null,
        upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 };
    }
    return [];
  }, { shouldMockEvents: true });
  await submitSessionQueue(project, sessionId, input, "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback[sessionId]!.submissions)[0]!;
  const eventId = `user:${turnId}`;
  const reply: SessionEvent = { eventId: `assistant:${turnId}`, kind: "assistantMessage", sequence: 2, content: "同轮回复", parts: [] };
  function record(events: SessionEvent[]) {
    flushSync(() => publishHistory(project, historyKey, current => ({ ...current, events })));
  }
  record([reply]);
  function Thread() {
    const events = useStore(project.store, state => state.sessions.histories[historyKey]!.events);
    return <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, composerIdentity: projectId, events })}/>;
  }
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<Thread />, { container });
  if (queued) expect(container.querySelector(".session-message-queue__body")?.textContent).toBe(input.content);
  queue = { ...queue, messages: [{ turnId, input: { ...input, content: "", images: [] }, revision: 2, state: "dispatched", transcriptSequence: 7 }] };
  flushSync(() => publishSessionQueue(project, sessionId, queue));
  const bubble = await vi.waitUntil(() => container!.querySelector(".assistant-message__user-bubble"));
  function checkFrame(stage: string, text: string, src: string) {
    const row = container!.querySelector(`[data-reading-message="${eventId}"]`);
    const actual = { ids: Array.from(container!.querySelectorAll("[data-reading-message]"), item => item.getAttribute("data-reading-message")),
      text: row?.textContent, images: Array.from(row?.querySelectorAll("img") ?? [], img => img.getAttribute("src")),
      queue: container!.querySelectorAll(".session-message-queue__row").length };
    console.log(stage, JSON.stringify(actual));
    expect(actual.ids).toEqual([eventId, reply.eventId]);
    expect(actual.queue).toBe(0);
    expect(actual.text).toContain(text);
    expect(actual.images).toEqual([src]);
    expect(row?.querySelector(".assistant-message__user-bubble")).toBe(bubble);
  }
  checkFrame("published", input.content, image);
  const ref = { eventId, inlineBytes: 0, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 };
  const bounded = pageMessages({ messages: [{ eventId, kind: "userMessage", sequence: 1, content: "", parts: [], images: [] }, reply],
    messageRevisions: {}, historySnapshotGeneration: 1, hasMore: false, beforeCursor: null, history: { kind: "loaded" },
    governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
    contentRanges: [{ ...ref, field: "content", totalBytes: new TextEncoder().encode(officialText).length },
      { ...ref, field: "image", index: 0, totalBytes: officialImage.length }] });
  record(bounded);
  checkFrame("range-only", input.content, image);
  finishText();
  await vi.waitFor(() => expect(bubble?.textContent).toContain(officialText));
  checkFrame("text-read", officialText, image);
  finishImage();
  await vi.waitFor(() => expect(bubble?.querySelector("img")?.getAttribute("src")).toBe(officialImage));
  checkFrame("image-read", officialText, officialImage);
  await vi.waitFor(() => expect(project.store.getState().sessions.queueFeedback[sessionId]?.handoff.has(turnId)).toBe(false));
  const resolved = project.store.getState().sessions.histories[historyKey]!.events;
  record(mergeSnapshotMessages(bounded, resolved, true, new Set()));
  checkFrame("same-page-again", officialText, officialImage);
});

for (const scenario of ["origin", "late-origin", "process-only"] as const) test(`原交互结果与接续详情各自读取所属正文：${scenario}`, async () => {
  const processOnly = scenario === "process-only";
  const part = (id: string, text: string): SessionMessagePart => ({id, kind: "text", text, toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete"});
  const response: SessionEvent = {eventId: "user-input:qa", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [{...part("answer", "选择什么？\n多行答案\n第二行"), arguments: JSON.stringify({assistantEventId: "assistant:first", afterPartId: "request", questionAnswers: [{question: "选择什么？", answer: "多行答案\n第二行"}]})}]};
  const original: SessionEvent = {eventId: "assistant:first", sequence: 1, kind: "assistantMessage", content: "", parts: [part("before", "前文"), part("request", "提问"), part("after", "后文")]};
  const continuationBody = "接续消息的独立正文\n只在接续详情阅读";
  const continuation: SessionEvent = {eventId: "user:next", sequence: 3, kind: "userMessage", source: "sdable", content: continuationBody, parts: [part("continuation", continuationBody)]};
  const interaction: AgentInteractionRequest = {requestId: "qa", sessionId: "parent", turnId: "first", revision: 1, processed: true, presentation: "blocker", historyText: response.parts[0]!.text, continuation: processOnly ? null : {commandId: "cmd", turnId: "next", error: null}, payload: {kind: "questions", arguments: {questions: [{id: "q", header: "问题", question: "选择什么？", options: []}]}}};
  const turn = (id: string, eventId: string): AgentTurn => ({id, sessionId: "parent", eventId, model: null, reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "completed", phase: "terminal", outcome: "completed", providerTurnId: null, startedAtMs: 0, finishedAtMs: 1, error: null, revision: 1});
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, interactions: [interaction] });
    if (command === "get_agent_interaction") return [interaction];
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return {messages: [], paused: false, error: null};
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, {shouldMockEvents: true});
  container = document.body.appendChild(document.createElement("div"));
  const render = async (originTurn: boolean, originPage: boolean) => {
    const events = originPage ? [original] : [];
    const turns = originTurn ? [turn("first", "assistant:first")] : [];
    if (!processOnly) {
      events.push(continuation);
      turns.push(turn("next", "assistant:next"));
    }
    return renderReact(<AssistantThread {...assistantThreadFixtureProps({projectId: `qa-${scenario}`, sessionId: "parent", composerIdentity: `qa-${scenario}`, events, governanceEvents: [response], turns})}/>, { container: container! });
  };
  const originalDetail = page.getByRole("group", { name: "原交互结果详情" });
  const continuationDetail = page.getByRole("group", { name: "接续输入详情" });
  const popup = page.getByRole("tooltip");
  const originalPopup = page.getByRole("tooltip", { name: "原交互结果正文" });
  const continuationPopup = page.getByRole("tooltip", { name: "登记的接续正文" });
  const jump = page.getByRole("button", { name: "查看原交互回答" });
  if (!processOnly) {
    await render(false, scenario === "origin");
    await expect.element(continuationDetail).toBeVisible();
    await expect.element(originalDetail).not.toBeInTheDocument();
    expect(container!.querySelectorAll(".user-message-questions__pair")).toHaveLength(0);
    expect(container!.querySelectorAll(".assistant-message__user-bubble")).toHaveLength(0);
    expect(container!.querySelector(".interaction-blocker-card")).toBeNull();
    expect(container!.querySelector(".user-message-disclosure__mark")).toBeNull();
  }
  const thread = await render(true, true);
  await vi.waitFor(() => expect(container!.querySelectorAll(".user-message-questions__pair")).toHaveLength(1));
  await vi.waitFor(() => expect(container!.textContent!.indexOf("选择什么？")).toBeLessThan(container!.textContent!.indexOf("后文")));
  expect(container!.querySelectorAll(".assistant-message__user-bubble:not(.interaction-result-surface)")).toHaveLength(0);
  await userEvent.hover(originalDetail);
  await expect.element(originalPopup).toBeVisible();
  expect(originalPopup.element().querySelector("pre")?.textContent).toBe(interaction.historyText);
  expect([...originalPopup.element().querySelectorAll("dd")].map(item => item.textContent)).toEqual(["assistant:first", "request"]);
  expect(originalPopup.element().textContent).not.toContain(continuationBody);
  await userEvent.keyboard("{Escape}");
  await expect.element(popup).not.toBeInTheDocument();
  if (processOnly) {
    await expect.element(continuationDetail).not.toBeInTheDocument();
    await expect.element(jump).not.toBeInTheDocument();
    expect(container!.querySelector('[data-reading-message="user:next"]')).toBeNull();
    await userEvent.unhover(originalDetail);
    await userEvent.hover(originalDetail);
    await expect.element(originalPopup).toBeVisible();
    await thread.rerender(<AssistantThread {...assistantThreadFixtureProps({projectId: `qa-${scenario}`, sessionId: "another-session", composerIdentity: `qa-${scenario}`})}/>);
    await expect.element(popup).not.toBeInTheDocument();
    return;
  }
  const continuationRow = container!.querySelector('[data-reading-message="user:next"]')!;
  expect(continuationRow.textContent).not.toContain("多行答案");
  expect(continuationRow.textContent).not.toContain(continuationBody);
  const navigate = vi.fn();
  container!.querySelector(".assistant-thread__viewport")!.addEventListener("sdable-navigate-message", navigate);
  await userEvent.click(jump);
  expect(navigate.mock.calls[0]?.[0].detail).toBe(response.eventId);
  await userEvent.keyboard("{Tab}");
  await expect.element(continuationDetail).toHaveFocus();
  await expect.element(continuationPopup).toBeVisible();
  expect(continuationPopup.element().querySelector("pre")?.textContent).toBe(continuationBody);
  expect(continuationPopup.element().textContent).toContain("实际投递上下文不可用");
  expect(continuationPopup.element().textContent).not.toContain("多行答案");
  await userEvent.keyboard("{Escape}");
  await expect.element(popup).not.toBeInTheDocument();
});

for (const responseState of ["missing", "conflicting"] as const) test(`已持久接续在原响应${responseState}时只显示来源并保留重试`, async () => {
  const sessionId = "response-gap-session", projectId = `response-gap-${responseState}`;
  const body = "已保存的完整答案不在接续位置复制";
  const continuation: SessionEvent = { eventId: "user:continued", sequence: 3, kind: "userMessage", source: "sdable", content: body, parts: [] };
  const response: SessionEvent = { eventId: "user-input:response-gap", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答",
    parts: [{ id: "response", kind: "text", text: body, status: "complete", toolName: null, result: null, resultTruncated: false,
      arguments: JSON.stringify({ assistantEventId: "assistant:origin", afterPartId: "question", questionAnswers: [{ question: "原问题", answer: body }] }), argumentsTruncated: false, actionExecutionId: null }] };
  const request: AgentInteractionRequest = { requestId: "response-gap", sessionId, turnId: "origin", revision: 1, processed: true, presentation: "blocker",
    historyText: body, result: { answers: { q: { answers: [body] } }, cancelled: false },
    continuation: { commandId: "continue", turnId: "continued", error: { code: 30003, message: "接续派发失败", data: null } },
    payload: { kind: "questions", arguments: { questions: [{ id: "q", header: "问题", question: "原问题", options: [] }] } } };
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null, interactions: [request] });
    if (command === "get_agent_interaction") return [request];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const turn = agentTurnFixture({ id: "continued", sessionId, eventId: "assistant:continued", phase: "terminal", status: "failed", error: "接续执行失败" });
  const records = responseState === "missing" ? [] : [response, { ...response, content: "冲突响应" }];
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, composerIdentity: projectId,
    events: [continuation], governanceEvents: records, turns: [turn] })}/>, { container: container! }));
  await vi.waitFor(() => expect(container!.querySelector('[data-reading-message="user:continued"] button')?.textContent).toBe("原交互位置暂不可用"));
  const reference = container!.querySelector<HTMLElement>('[data-reading-message="user:continued"]')!;
  expect(reference.textContent).not.toContain(body);
  expect(reference.querySelector(".assistant-message__user-content")).toBeNull();
  expect(reference.querySelector<HTMLButtonElement>("button")!.disabled).toBe(true);
  expect(container!.textContent).not.toContain(body);
  expect(container!.textContent).toContain("接续执行失败");
  expect([...container!.querySelectorAll("button")].some(button => button.textContent === "仅重试接续")).toBe(true);
  expect(continuation.content).toBe(body);
});

test("取消结果仅在原位置可读，旧接续正文与重试仍可用", async () => {
  const part = (id: string, text: string): SessionMessagePart => ({id, kind: "text", text, toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete"});
  const cancelled = "User cancelled the question; no answer or approval was given.";
  const response: SessionEvent = {eventId: "user-input:cancel", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [{...part("answer", cancelled), arguments: JSON.stringify({assistantEventId: "assistant:first", afterPartId: "request"})}]};
  const original: SessionEvent = {eventId: "assistant:first", sequence: 1, kind: "assistantMessage", content: "", parts: [part("request", "原问题"), part("after", "后文")]};
  const request = {kind: "questions" as const, arguments: {questions: [{id: "q", header: "Choice", question: "Choose?", options: [{label: "A"}, {label: "B"}]}]}};
  const continuation: SessionEvent = {eventId: "user:next", sequence: 3, kind: "userMessage", source: "sdable", content: "内部接续说明", parts: [part("continuation", JSON.stringify({interactionId: "cancel", kind: "questions", request, result: "ignored"}))]};
  const interaction: AgentInteractionRequest = {requestId: "cancel", sessionId: "parent", turnId: "first", revision: 1, processed: true, presentation: "blocker", result: "ignored", historyText: cancelled, continuation: {commandId: "cmd", turnId: "next", error: {code: "continuation_failed", message: "接续失败", data: null}}, payload: request};
  const turn = (id: string, eventId: string): AgentTurn => ({id, sessionId: "parent", eventId, model: null, reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "completed", phase: "terminal", outcome: "completed", providerTurnId: null, startedAtMs: 0, finishedAtMs: 1, error: null, revision: 1});
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, interactions: [interaction] });
    if (command === "get_agent_interaction") return [interaction];
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return {messages: [], paused: false, error: null};
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, {shouldMockEvents: true});
  container = document.body.appendChild(document.createElement("div"));
  const render = async (origin: boolean) => (await renderReact(<AssistantThread {...assistantThreadFixtureProps({projectId: "cancel-project", sessionId: "parent", composerIdentity: "cancel-test", events: origin ? [original, continuation] : [continuation], governanceEvents: [response], turns: origin ? [turn("first", "assistant:first"), turn("next", "assistant:next")] : [turn("next", "assistant:next")]})}/>, { container: container! }));
  const verify = (anchored: boolean) => {
    const bodies = [...container!.querySelectorAll(".assistant-message__user-bubble:not(.interaction-result-surface) .assistant-message__user-content")];
    expect(bodies).toHaveLength(1);
    expect(bodies[0]?.textContent).toBe(continuation.parts[0]!.text);
    const detail = container!.querySelector<HTMLDetailsElement>("details.runtime-interaction, .runtime-interaction details")!;
    if (anchored) expect(detail?.textContent).toContain(cancelled);
    else expect(container!.textContent).not.toContain(cancelled);
    expect(container!.querySelector(".user-message-questions__pair")).toBeNull();
    expect(container!.textContent).toContain("接续失败");
    expect([...container!.querySelectorAll("button")].some(button => button.textContent === "仅重试接续")).toBe(true);
  };
  await render(false);
  await vi.waitFor(() => expect(container!.textContent).toContain("仅重试接续"));
  await vi.waitFor(() => verify(false));
  await render(true);
  await vi.waitFor(() => verify(true));
});

test("自动推进输入靠右，独立系统通知居中", async () => {
  const events: SessionEvent[] = [
    { eventId: "user:auto", sequence: 1, kind: "systemNotice", source: "sdable", content: "工作轮次自动推进", parts: [] },
    { eventId: "notice", sequence: 2, kind: "systemNotice", source: "sdable", content: "会话通知", parts: [] },
  ];
  mockIPC(async command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot() : null, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ readOnly: true, events })} />, { container });
  await expect.element(page.getByText("会话通知", { exact: true })).toBeVisible();
  const inputRow = container.querySelector('[data-reading-message="user:auto"]')!;
  const bubble = inputRow.querySelector(".assistant-message__user-bubble")!.getBoundingClientRect();
  const noticeRow = container.querySelector('[data-reading-message="notice"]')!;
  const notice = noticeRow.querySelector(".assistant-system-notice")!.getBoundingClientRect();
  const row = noticeRow.getBoundingClientRect();
  expect(Math.abs(notice.left - row.left - (row.right - notice.right))).toBeLessThan(1);
  expect(Math.abs(inputRow.getBoundingClientRect().right - bubble.right)).toBeLessThan(1);
});

test("仅来源为 sdable 的未知用户输入不冒充预设任务", async () => {
  const text = (id: string, text: string): SessionMessagePart => ({id, kind: "text", text, toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete"});
  const events: SessionEvent[] = [
    {eventId: "user:ordinary", sequence: 1, kind: "userMessage", source: "sdable", content: "真实内容", parts: [text("plain", "真实内容")]},
    {eventId: "user:preset", sequence: 2, kind: "userMessage", source: "sdable", content: "预设标题", parts: [text("user:preset:task", "真实任务"), text("user:preset:human", "只做第一项")]},
    {eventId: "user:default", sequence: 3, kind: "userMessage", source: "sdable", content: "默认任务", parts: [text("user:default:task", "默认内容")]},
  ];
  mockIPC(async command => { if (command === "get_projection_invalidation_revision") return 1; throw new Error(`Unexpected IPC: ${command}`); }, {shouldMockEvents: true});
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<AssistantThread {...assistantThreadFixtureProps({readOnly: true, events})}/>, { container: container! }));
  await vi.waitFor(() => expect(container!.textContent).toContain("真实内容"));
  const presets = [...container.querySelectorAll(".user-message-disclosure")];
  expect(presets).toHaveLength(2);
  expect(presets[0]?.querySelector(".user-message-disclosure__title")?.textContent).toBe("预设标题");
  for (const preset of presets) await userEvent.click(preset.querySelector("button")!);
  expect(presets[0]?.querySelector(".user-message-disclosure__default")?.textContent).toBe("真实任务");
  expect(presets[0]?.querySelector("hr + .user-message-disclosure__human")?.textContent).toBe("只做第一项");
  expect(presets[1]?.querySelector("hr")).toBeNull();
});

function request(id: string): AgentInteractionRequest {
  return { requestId: id, sessionId: "parent", turnId: "turn", revision: 1, processed: false, presentation: "modal", payload: { kind: "permission", arguments: { toolCall: { toolCallId: `tool-${id}`, title: `Request ${id}` }, options: [{ optionId: `allow-${id}`, name: `Allow ${id}`, kind: "allow_once" }] } } };
}

test("pending requests preserve and lock the actual composer until each request settles", async () => {
  let requests: AgentInteractionRequest[] = [];
  const responses: Array<Record<string, unknown>> = [];
  let fail = false;
  let hold: Promise<never> | null = null;
  const reconcile = () => window.dispatchEvent(new Event("focus"));
  const revise = vi.fn();
  const queued = { messages: [{ turnId: "queued", revision: 1, state: "pending" as const, input: { content: "queued draft", images: [], model: "test", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" as const } }], paused: false, error: null };
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, interactions: requests, queue: queued as import("../../lib/desktop").SessionMessageQueue });
    if (command === "get_agent_interaction") return requests;
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return queued;
    if (command === "revise_session_message") { revise(); throw new Error("Unexpected queue revision"); }
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "respond_agent_interaction") {
      responses.push(args as Record<string, unknown>);
      if (hold) return hold;
      if (fail) throw new Error("save failed");
      requests = requests.filter(item => item.requestId !== (args as Record<string, unknown>).requestId);
      return { eventId: "answer", sequence: 1, kind: "systemNotice", content: "recorded", parts: [] };
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const send = vi.fn(async () => ({ kind: "accepted" as const }));
  function Harness() {
    return <AssistantThread {...assistantThreadFixtureProps({ sessionId: "parent", composerIdentity: "parent", composerKey: "parent", initializationState: "ready", agent: "test", models: [{ id: "test", name: "Test", inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null }, description: null, isDefault: true, defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }], model: "test", modelSelectionEnabled: true, permissionModes: ["requestApproval"], onSend: send })} />;
  }
  workspaceStore.editComposerDrafts("", current => ({ ...current, parent: "preserved draft" }));
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<Harness />, { container: container! }));
  const form = container.querySelector<HTMLFormElement>(".assistant-composer")!;
  const input = form.querySelector<HTMLTextAreaElement>("textarea")!;
  expect(input.value).toBe("preserved draft");
  const openFilePicker = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(() => {});
  form.querySelector<HTMLButtonElement>('[aria-label="attachmentLabel"]')!.click();
  const fileInput = document.querySelector<HTMLInputElement>('input[type="file"]')!;
  const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII="), char => char.charCodeAt(0));
  try { await page.elementLocator(fileInput).upload(new File([png], "sample.png", { type: "image/png" })); }
  finally { openFilePicker.mockRestore(); }
  await vi.waitFor(() => expect(form.querySelector(".assistant-composer__attachment")).toBeTruthy());
  const attachment = form.querySelector(".assistant-composer__attachment")!;
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>('[aria-label="编辑待处理输入"]')).toBeTruthy());
  const editQueued = container.querySelector<HTMLButtonElement>('[aria-label="编辑待处理输入"]')!;
  expect(editQueued.disabled).toBe(false);
  requests = [request("one")];
  reconcile();
  await vi.waitFor(() => expect(form.inert).toBe(true), { timeout: 4000 });
  expect(editQueued.disabled).toBe(true);
  expect(container.querySelector(".assistant-composer")).toBe(form);
  expect(form.querySelector("textarea")).toBe(input);
  expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  input.focus(); await userEvent.keyboard("X{Enter}");
  expect(input.value).toBe("preserved draft"); expect(send).not.toHaveBeenCalled();
  expect(document.activeElement).not.toBe(input);
  form.querySelector<HTMLButtonElement>(".assistant-composer__attachment-remove")!.focus();
  expect(document.activeElement).not.toBe(form.querySelector(".assistant-composer__attachment-remove"));
  fail = true;
  const allow = () => [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")].find(node => node.textContent === "Allow one")!;
  await userEvent.click(allow());
  await vi.waitFor(() => expect(responses).toHaveLength(1));
  await vi.waitFor(() => expect(allow().disabled).toBe(false));
  expect(form.inert).toBe(true);
  fail = false;
  await userEvent.click(allow());
  await vi.waitFor(() => expect(form.inert).toBe(false));
  expect(editQueued.disabled).toBe(false);
  expect(revise).not.toHaveBeenCalled();
  expect(responses[1]?.response).toEqual({ outcome: "selected", optionId: "allow-one" });
  expect(input.value).toBe("preserved draft"); expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  requests = [request("two")];
  reconcile();
  await vi.waitFor(() => expect(form.inert).toBe(true), { timeout: 4000 });
  expect(container.querySelector(".permission-title")?.textContent).toBe("Request two");
  await userEvent.click(container.querySelector<HTMLButtonElement>(".permission-cancel-request")!);
  await vi.waitFor(() => expect(form.inert).toBe(false));
  expect(responses[2]).toMatchObject({ requestId: "two", response: { outcome: "cancelled" } });
  requests = [request("three")];
  reconcile();
  await vi.waitFor(() => expect(form.inert).toBe(true), { timeout: 4000 });
  requests = [];
  reconcile();
  await vi.waitFor(() => expect(form.inert).toBe(false), { timeout: 4000 });
  expect(container.querySelector(".assistant-composer")).toBe(form);
  expect(form.querySelector("textarea")).toBe(input);
  expect(input.value).toBe("preserved draft"); expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  expect(responses).toHaveLength(3);
  requests = [request("four")];
  reconcile();
  await vi.waitFor(() => expect(container!.querySelector(".permission-title")?.textContent).toBe("Request four"), { timeout: 4000 });
  let rejectOld!: (reason: Error) => void;
  hold = new Promise<never>((_, reject) => { rejectOld = reject; });
  await userEvent.click(container.querySelector<HTMLButtonElement>(".permission-options button")!);
  await vi.waitFor(() => expect(responses).toHaveLength(4));
  expect(form.inert).toBe(true);
  requests = [request("five")];
  reconcile();
  await vi.waitFor(() => expect(container!.querySelector(".permission-title")?.textContent).toBe("Request five"), { timeout: 4000 });
  hold = null;
  rejectOld(new Error("old save failed"));
  await vi.waitFor(() => expect(form.inert).toBe(true));
  expect(responses).toHaveLength(4);
  expect(responses[3]).toMatchObject({ requestId: "four", response: { outcome: "selected", optionId: "allow-four" } });
  await userEvent.click(container.querySelector<HTMLButtonElement>(".permission-cancel-request")!);
  await vi.waitFor(() => expect(form.inert).toBe(false));
  expect(responses[4]).toMatchObject({ requestId: "five", response: { outcome: "cancelled" } });
  expect(form.querySelector("textarea")).toBe(input);
  expect(input.value).toBe("preserved draft"); expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  input.focus();
  await userEvent.keyboard("{End}x");
  expect(input.value).toBe("preserved draftx");
  await userEvent.keyboard("{Backspace}");
  expect(input.value).toBe("preserved draft");
  expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  expect(editQueued.disabled).toBe(false);
  expect(revise).not.toHaveBeenCalled();
});

test("键盘关闭原轮次错误保留草稿和附件，不提交业务操作", async () => {
  const commands: string[] = [];
  mockIPC(async command => {
    commands.push(command);
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const send = vi.fn(async () => ({ kind: "accepted" as const }));
  function Harness() {
    return <AssistantThread {...assistantThreadFixtureProps({ projectId: "turn-error-project", sessionId: "turn-error-session", composerIdentity: "turn-error-session", composerKey: "turn-error-session", turnError: { projectId: "turn-error-project", sessionId: "turn-error-session", turnId: "unknown-turn", error: "原始结果未知" }, initializationState: "ready", agent: "test", models: [{ id: "test", name: "Test", inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null }, description: null, isDefault: true, defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }], model: "test", modelSelectionEnabled: true, permissionModes: ["requestApproval"], onSend: send })} />;
  }
  workspaceStore.editComposerDrafts("turn-error-project", current => ({ ...current, "turn-error-session": "保留草稿" }));
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<Harness />, { container: container! }));
  const form = container.querySelector<HTMLFormElement>(".assistant-composer")!;
  const input = form.querySelector<HTMLTextAreaElement>("textarea")!;
  const openFilePicker = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(() => {});
  form.querySelector<HTMLButtonElement>('[aria-label="attachmentLabel"]')!.click();
  const fileInput = document.querySelector<HTMLInputElement>('input[type="file"]')!;
  expect(fileInput).toBeTruthy();
  const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII="), char => char.charCodeAt(0));
  try { await page.elementLocator(fileInput).upload(new File([png], "sample.png", { type: "image/png" })); }
  finally { openFilePicker.mockRestore(); }
  await vi.waitFor(() => expect(form.querySelector(".assistant-composer__attachment")).toBeTruthy());
  const attachment = form.querySelector(".assistant-composer__attachment");
  const close = container.querySelector<HTMLButtonElement>('[aria-label="关闭错误提示"]')!;
  close.focus(); await userEvent.keyboard("{Enter}");
  await vi.waitFor(() => expect(container!.querySelector(".assistant-turn-error")).toBeNull());
  expect(document.activeElement).toBe(input); expect(input.value).toBe("保留草稿");
  expect(form.querySelector(".assistant-composer__attachment")).toBe(attachment);
  expect(send).not.toHaveBeenCalled();
  expect(commands.filter(value => /send|respond|revise|cancel/.test(value))).toEqual([]);
  localStorage.removeItem("sdable:turn-error-dismissed:turn-error-project:turn-error-session:unknown-turn");
});

test("输入不可用时关闭当前错误将焦点交给对话内容", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const view = await renderReact(<ChatWorkspace sessionViews={[]} embedded scope="global" changeContext={null} title="test" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive">
    <AssistantThread {...assistantThreadFixtureProps({ projectId: "focus-project", sessionId: "focus-session", modelSelectionEnabled: false, turnError: { projectId: "focus-project", sessionId: "focus-session", turnId: "focus-turn", error: "原诊断" } })} />
  </ChatWorkspace>, { container: container! });
  const close = container.querySelector<HTMLButtonElement>('[aria-label="关闭错误提示"]')!;
  const card = container.querySelector(".assistant-turn-error")!;
  expect(card.textContent).toContain("原诊断");
  expect(card.querySelector(".error-copy button")).not.toBeNull();
  expect(container.querySelector(".chat-workspace__domain-actions button")).toBeNull();
  close.focus(); await userEvent.keyboard("{Enter}");
  expect(document.activeElement).toBe(container.querySelector(".assistant-thread__viewport"));
  expect(container.querySelector(".assistant-turn-error")).toBeNull();
  expect(container.querySelector(".chat-workspace__domain-actions button")).toBeNull();
  const sessionId = "focus-session";
  const original = agentTurnFixture({ id: "focus-turn", sessionId, eventId: "assistant:focus-turn", status: "interrupted", phase: "terminal", outcome: "unknown", error: "原诊断" });
  const later = agentTurnFixture({ id: "later", sessionId, eventId: "assistant:later", status: "completed", phase: "terminal" });
  await view.rerender(<AssistantThread {...assistantThreadFixtureProps({
    projectId: "focus-project", sessionId, turn: later, turns: [original, later],
    events: [{ eventId: "user:focus-turn", kind: "userMessage", source: "composer", sequence: 1, content: "原输入", parts: [] }],
  })} />);
  await vi.waitFor(() => expect(container?.querySelector('[data-reading-message="user:focus-turn"]')?.textContent).toContain("原诊断"));
  localStorage.removeItem("sdable:turn-error-dismissed:focus-project:focus-session:focus-turn");
});

test("待处理许可锁住输入时关闭错误，焦点回到对话且许可和草稿保留", async () => {
  const commands: string[] = [];
  const pending = request("locked");
  mockIPC(async (command, args) => {
    commands.push(command);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, interactions: [pending] });
    if (command === "get_agent_interaction") return [pending];
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const send = vi.fn(async () => ({ kind: "accepted" as const }));
  function Harness() {
    return <ChatWorkspace sessionViews={[]} embedded scope="global" changeContext={null} title="test" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive">
      <AssistantThread {...assistantThreadFixtureProps({ projectId: "inert-project", sessionId: "parent", composerIdentity: "inert-session", composerKey: "inert-session", turnError: { projectId: "inert-project", sessionId: "parent", turnId: "inert-turn", error: "原诊断" }, initializationState: "ready", agent: "test", models: [{ id: "test", name: "Test", inputModalities: ["text"], imageInput: { accepted: false, reason: null }, description: null, isDefault: true, defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }], model: "test", modelSelectionEnabled: true, permissionModes: ["requestApproval"], onSend: send })} />
    </ChatWorkspace>;
  }
  workspaceStore.editComposerDrafts("inert-project", current => ({ ...current, "inert-session": "保留待许可草稿" }));
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<Harness />, { container: container! }));
  const form = container.querySelector<HTMLFormElement>(".assistant-composer")!;
  const input = form.querySelector<HTMLTextAreaElement>("textarea")!;
  await vi.waitFor(() => expect(form.inert).toBe(true));
  expect(input.disabled).toBe(false);
  expect(container.textContent).toContain("Request locked");
  const close = container.querySelector<HTMLButtonElement>('[aria-label="关闭错误提示"]')!;
  close.focus(); await userEvent.keyboard("{Enter}");
  expect(container.querySelector(".assistant-turn-error")).toBeNull();
  expect(document.activeElement).toBe(container.querySelector(".assistant-thread__viewport"));
  expect(form.inert).toBe(true); expect(input.value).toBe("保留待许可草稿");
  expect(container.textContent).toContain("Request locked");
  expect(send).not.toHaveBeenCalled();
  expect(commands.filter(value => /respond|send/.test(value))).toEqual([]);
  localStorage.removeItem("sdable:turn-error-dismissed:inert-project:parent:inert-turn");
});
