import { assert } from "vitest";
import { createElement } from "react";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { useStore } from "zustand";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { mockSessionRealtimeHost } from "../../../../../quality/fixtures/tauri/session-realtime-host";
import { refreshSessionRealtime } from "../../state/project/sessionRealtime";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import type { SessionMessageQueue as Queue } from "../../lib/desktop";
import { AppResponseError } from "../../lib/errors";
import { notAdmittedMessage } from "../../lib/lifecycleResult";
import { locales } from "../../i18n/locales";
import { publishHistory } from "../../state/project/sessionState";
import { emptyQueueFeedback, retainSubmissionFeedback, submitSessionQueue } from "../../state/project/sessionQueue";
import { SessionMessageFailure, SessionMessageQueue } from "./SessionMessageQueue";
import { projectQueueTranscript } from "./useQueueTranscript";
import type { SessionEvent } from "../../types/session";

const hooks = vi.hoisted(() => ({
  project: null as ProjectStore | null,
}));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => hooks.project }));

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const input = (content = "完整 **正文**\n第二行", images: string[] = []): Queue["messages"][number]["input"] => ({
  content, images, model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval",
});
const queue = (...messages: Queue["messages"]): Queue => ({ paused: false, error: null, messages });
const message = (turnId: string, submitted: ReturnType<typeof input>, updates: Partial<Queue["messages"][number]> = {}): Queue["messages"][number] => ({
  turnId, input: submitted, revision: 1, state: "pending", ...updates,
});
async function doubleClick(view: HTMLElement | null, label: string) {
  const action = view?.querySelector<HTMLButtonElement>('button[aria-label="' + label + '"]');
  assert.ok(action, "Missing queue action: " + label);
  await userEvent.dblClick(action);
}
async function consumer(project: ProjectStore, sessionId = "session") {
  const props = { projectId: project.projectId, sessionId, locale: "zh-CN" as const, onEdit: async () => {}, editDisabled: false };
  function Consumer() {
    hooks.project = project;
    const data = useStore(project.store, state => state.sessions);
    const projection = projectQueueTranscript(
      data.queueFeedback[sessionId] ?? emptyQueueFeedback,
      data.queues[sessionId]?.value ?? { paused: false, error: null, messages: [] }, [], props.locale, []);
    return createElement(SessionMessageQueue, { ...props, projection });
  }
  const view = await render(createElement(Consumer));
  return { release: view.unmount, read: () => view.container.firstElementChild as HTMLElement | null };
}
let ipc: ReturnType<typeof mockSessionRealtimeHost>;
let currentQueue: Queue | undefined;
let readFailure: unknown;
async function snapshot(value: Queue, sessionId = "session") {
  currentQueue = value;
  await refreshSessionRealtime(hooks.project!, { sessionId });
}
async function queueEvent(value: Queue) {
  currentQueue = value;
  await ipc.publish(hooks.project!, { sessionId: "session" }, "queue", value);
}
async function errorEvent(error: unknown) {
  readFailure = error;
  try { await refreshSessionRealtime(hooks.project!, { sessionId: "session" }); }
  finally { readFailure = undefined; }
}
const elements = (view: HTMLElement | null, selector: string) => Array.from(view?.querySelectorAll<HTMLElement>(selector) ?? []);
const statuses = (view: HTMLElement | null) => elements(view, '[role="status"]').map(item => item.textContent);
const bodies = (view: HTMLElement | null) => elements(view, ".session-message-queue__body").map(item => item.textContent);
const timeline = (project: ProjectStore, stored: SessionEvent[] = []) => projectQueueTranscript(
  project.store.getState().sessions.queueFeedback.session!, project.store.getState().sessions.queues.session?.value ?? queue(), stored, "zh-CN", []);

function running(project: ProjectStore, sessionId = "session") {
  project.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: [sessionId] } }));
}
test("已乐观插入的普通输入在接纳、pending 快照与正文交接时没有队列操作", async () => {
  const project = createProjectStore("A"), receipt = deferred<void>();
  ipc.respondWith(() => receipt.promise);
  const top = await consumer(project);
  const submitted = input("完整 **正文**\n第二行");
  const pending = submitSessionQueue(project, "session", submitted, "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  assert.deepEqual(timeline(project).events.map(event => event.content), [submitted.content]);
  assert.equal(top.read(), null);
  receipt.resolve(); await pending;
  await queueEvent(queue(message(turnId, submitted, { transcriptSequence: 1 })));
  assert.deepEqual(timeline(project).events.map(event => event.content), [submitted.content]);
  assert.equal(timeline(project).statuses.size, 0);
  assert.equal(top.read(), null, "真实 pending 快照不建立第二表面");
  publishHistory(project, JSON.stringify(["session", "codex", "", ""]), current => ({ ...current, events: [{ eventId: `user:${turnId}`, kind: "userMessage", content: submitted.content, parts: [], sequence: 1 }] }));
  assert.equal(project.store.getState().sessions.queueFeedback.session?.submissions[turnId], undefined, "Core 正文接管同一输入");
});

beforeEach(() => {
  localStorage.setItem("sdable.locale", "zh-CN");
  currentQueue = undefined;
  ipc = mockSessionRealtimeHost(() => {
    if (readFailure) throw readFailure;
    return currentQueue ? { queue: currentQueue } : {};
  });
});
afterEach(async () => { await cleanup(); clearMocks(); vi.unstubAllGlobals(); });

test("Steering 可用时运行中追加立即进入时间线，队列表面不保留副本", async () => {
  const project = createProjectStore("A");
  running(project);
  ipc.respondWith(command => command === "enqueue_session_message" ? { outcome: "steered" } : undefined);
  const view = await consumer(project);
  await queueEvent({ ...queue(), steering: { supported: true, available: true } });
  const submitted = input("第一行\n第二行 **Markdown**", ["attachment:one", "attachment:two"]);
  await submitSessionQueue(project, "session", submitted, "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  assert.deepEqual(timeline(project).events.map(event => event.content), [submitted.content]);
  assert.deepEqual(timeline(project).events[0]?.images, submitted.images);
  assert.deepEqual(bodies(view.read()), []);
  assert.deepEqual(statuses(view.read()), []);
  await queueEvent({ ...queue(message(turnId, submitted, { state: "steering" })), steering: { supported: true, available: false } });
  assert.deepEqual(statuses(view.read()), []);
  assert.equal(elements(view.read(), '[data-turn-id="' + turnId + '"]').length, 0,
    "聊天流条目不在 Composer 队列表面建立第二副本");
  await queueEvent({ ...queue(message(turnId, input("", []), { state: "dispatched", revision: 2, transcriptSequence: 4 })), steering: { supported: true, available: true } });
  assert.deepEqual(elements(view.read(), ".session-message-queue__body"), [], "发布后队列不保留正文副本");
  const published = timeline(project);
  assert.deepEqual(published.events.map(event => [event.eventId, event.content]), [[`user:${turnId}`, submitted.content]]);
});

test("空闲发送在提交时建立时间线，队列表面没有正文副本", async () => {
  const project = createProjectStore("idle");
  ipc.respondWith(() => undefined);
  const view = await consumer(project);
  const submitted = input("空闲发送");
  await submitSessionQueue(project, "session", submitted, "zh-CN", null);
  assert.deepEqual(elements(view.read(), ".session-message-queue__body"), []);
  assert.deepEqual(timeline(project).events.map(event => event.content), [submitted.content]);
});

test("待处理输入在持久 revision 出现后提供编辑与删除", async () => {
  const project = createProjectStore("A");
  running(project);
  const bubble = await consumer(project);
  retainSubmissionFeedback(project, "session", { turnId: "turn", input: input(), phase: "submitting", error: null, timeline: false });
  const submitting = bubble.read();
  assert.equal(elements(submitting, 'button[aria-label="' + locales["zh-CN"].editPendingInput + '"]').length, 0);
  assert.equal(elements(submitting, 'button[aria-label="' + locales["zh-CN"].deletePendingInput + '"]').length, 0);
  await queueEvent(queue(message("turn", input())));
  const pending = bubble.read();
  assert.equal(elements(pending, 'button[aria-label="' + locales["zh-CN"].editPendingInput + '"]')[0]?.hasAttribute("disabled"), false);
  assert.equal(elements(pending, 'button[aria-label="' + locales["zh-CN"].deletePendingInput + '"]')[0]?.hasAttribute("disabled"), false);
});

test("Host 队列中的待发送消息不进入时间线，Core 发布正文后才承接", async () => {
  const project = createProjectStore("queue");
  await consumer(project);
  const submitted = input("排队文本");
  await queueEvent({ ...queue(message("queued", submitted)), steering: { supported: false, available: false } });
  assert.deepEqual(timeline(project).events, [], "未成为 Turn 输入前只在队列表面呈现");
  await queueEvent({ ...queue(message("queued", submitted, { state: "dispatched", transcriptSequence: 6 })), steering: { supported: false, available: false } });
  assert.deepEqual(timeline(project).events.map(event => [event.eventId, event.content]), [["user:queued", submitted.content]]);
  const bodyEvent: SessionEvent = { eventId: "user:queued", kind: "userMessage", sequence: 6, content: submitted.content, parts: [] };
  publishHistory(project, JSON.stringify(["session", "codex", "", ""]), current => ({ ...current, events: [bodyEvent] }));
  assert.deepEqual(projectQueueTranscript(project.store.getState().sessions.queueFeedback.session!, queue(), [bodyEvent], "zh-CN", []).events.map(event => event.eventId),
    ["user:queued"], "Core 正文提供唯一时间线位置");
});

test("缓存过期时 Host 回退队列，同一身份离开时间线且不产生第二气泡", async () => {
  const project = createProjectStore("stale");
  running(project);
  ipc.respondWith(command => command === "enqueue_session_message" ? { outcome: "queued" } : undefined);
  const view = await consumer(project);
  await queueEvent({ ...queue(), steering: { supported: true, available: true } });
  const submitted = input("缓存已过期");
  await submitSessionQueue(project, "session", submitted, "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  assert.deepEqual(timeline(project).events, [], "Host 结果优先，时间线条目撤回");
  await queueEvent({ ...queue(message(turnId, submitted)), steering: { supported: true, available: false } });
  assert.equal(elements(view.read(), '[data-turn-id="' + turnId + '"]').length, 1, "同一身份只在队列表面出现一次");
  assert.deepEqual(timeline(project).events, []);
});

async function steeringHeld(outcome: "promptRequired" | "uncertain", state: "suspended" | "uncertain", status: string) {
  const diagnostic = outcome === "promptRequired" ? "Turn ended; resume explicitly" : "Delivery unknown";
  const project = createProjectStore(outcome);
  running(project);
  let admissions = 0;
  ipc.respondWith(command => {
    if (command !== "enqueue_session_message") return undefined;
    admissions++;
    return { outcome, diagnostic };
  });
  const view = await consumer(project);
  await queueEvent({ ...queue(), steering: { supported: true, available: true } });
  await submitSessionQueue(project, "session", input("引导文本"), "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  assert.deepEqual(timeline(project).events.map(event => event.eventId), [`user:${turnId}`], "原条目保持可读");
  await queueEvent({ ...queue(message(turnId, input("引导文本"), { state })), paused: true,
    pauseReason: outcome === "promptRequired" ? "turnEnded" : "uncertain", error: diagnostic,
    steering: { supported: true, available: false } });
  assert.equal(timeline(project).statuses.get(`user:${turnId}`), status);
  assert.equal(timeline(project).errors.get(`user:${turnId}`), diagnostic, "真实诊断留在原条目");
  assert.equal(admissions, 1, "不自动重发");
  assert.deepEqual(timeline(project).events.map(event => event.eventId), [`user:${turnId}`], "失败不建立副本");
  assert.deepEqual(timeline(project).composerRows, [], "引导原条目已在时间线，失败不重复显示队列正文");
  await view.release();
}

test("引导在途时后续发送回退队列，不并发注入或建立第二时间线条目", async () => {
  const project = createProjectStore("inflight");
  running(project);
  const acceptedIds: string[] = [];
  ipc.respondWith((command, args) => {
    assert.equal(command, "enqueue_session_message");
    assert.equal(Object.hasOwn(args as object, "steering"), false);
    acceptedIds.push((args as { turnId: string }).turnId);
    return { outcome: acceptedIds.length === 1 ? "steered" : "queued" };
  });
  const view = await consumer(project);
  await queueEvent({ ...queue(), steering: { supported: true, available: true } });
  await submitSessionQueue(project, "session", input("第一条"), "zh-CN", null);
  const firstId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  await queueEvent({ ...queue(message(firstId, input("第一条"), { state: "steering" })), steering: { supported: true, available: false } });
  await submitSessionQueue(project, "session", input("第二条"), "zh-CN", null);
  const secondId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions).find(id => id !== firstId)!;
  assert.deepEqual(acceptedIds, [firstId, secondId]);
  assert.deepEqual(projectQueueTranscript(project.store.getState().sessions.queueFeedback.session!, queue(), [], "zh-CN", []).events.map(event => event.eventId),
    [`user:${firstId}`], "只有已接纳的 Steering 条目在时间线，第二条回退队列");
  assert.notEqual(firstId, secondId);
  await view.release();
});

test("明确拒绝且仍需人工恢复时保留原条目和暂停诊断", () => steeringHeld("promptRequired", "suspended", "已暂停"));
test("投递结果未知时原条目保留未确认诊断且不自动重放", () => steeringHeld("uncertain", "uncertain", "投递结果待确认"));

test("已发布输入即使暂停或重试也不再出现在队列", async () => {
  const project = createProjectStore("A");
  const view = await consumer(project);
  const submitted = input("已发布");
  await queueEvent(queue(message("turn", submitted, { state: "suspended", transcriptSequence: 3 })));
  assert.deepEqual(elements(view.read(), ".session-message-queue__body"), []);
  await queueEvent({ ...queue(message("turn", submitted, { state: "pending", transcriptSequence: 3, revision: 2 })), retryTurnId: "turn" });
  assert.deepEqual(elements(view.read(), ".session-message-queue__body"), []);
  assert.deepEqual(timeline(project).events.map(event => [event.eventId, event.content]), [["user:turn", submitted.content]],
    "发布凭据使原输入在正式正文前进入时间线");
});

test("明确拒绝与未知结果在原气泡保留可读内容与诊断", async () => {
  const project = createProjectStore("A");
  await consumer(project);
  const submitted = input("失败原文");
  retainSubmissionFeedback(project, "session", { turnId: "rejected", input: submitted, phase: "rejected", error: "未接纳", timeline: true });
  retainSubmissionFeedback(project, "session", { turnId: "unknown", input: input("待确认原文"), phase: "unknown", error: null, timeline: true });
  assert.deepEqual(timeline(project).events.map(event => event.content), [submitted.content, "待确认原文"]);
  assert.equal(timeline(project).statuses.has("user:rejected"), false);
  assert.equal(timeline(project).errors.get("user:rejected"), "未接纳");
  assert.equal(timeline(project).statuses.get("user:unknown"), "提交结果待确认");
});

test("队列读取失败保留错误，下一次合法快照清除错误", async () => {
  const project = createProjectStore("A");
  const failure = new AppResponseError({ code: 50501, data: null, message: "queue read failed" });
  await consumer(project);
  await snapshot(queue(message("turn", input("kept"))));
  await errorEvent(failure);
  assert.equal(project.store.getState().sessions.queues.session?.error, failure);
  assert.equal(project.store.getState().sessions.queues.session?.value.messages[0]?.input.content, "kept");
  assert.deepEqual(timeline(project).events, [], "宿主队列投影不复制成时间线正文");
  await snapshot(queue(message("turn", input("fresh"))));
  assert.equal(project.store.getState().sessions.queues.session?.error, null);
  assert.equal(project.store.getState().sessions.queues.session?.value.messages[0]?.input.content, "fresh");
});

test("删除操作只提交一次，完成边界刷新并恢复可用状态", async () => {
  const project = createProjectStore("A");
  const mutation = deferred<void>();
  let mutations = 0;
  ipc.respondWith((command, args) => {
    assert.equal(command, "revise_session_message");
    assert.deepEqual(args, { sessionId: "session", turnId: "turn", revision: 1, content: null, imageOffsets: [] });
    mutations++; return mutation.promise;
  });
  const bubble = await consumer(project);
  await snapshot(queue(message("turn", input("queued"))));
  const rendered = bubble.read();
  await doubleClick(rendered, locales["zh-CN"].deletePendingInput);
  await vi.waitUntil(() => mutations === 1);
  assert.equal(mutations, 1);
  assert.equal(project.store.getState().sessions.queues.session?.busy, true);
  mutation.resolve(); await vi.waitUntil(() => project.store.getState().sessions.queues.session?.busy === false);
  assert.equal(project.store.getState().sessions.queues.session?.busy, false);
});

test("同一 Session 的两个队列消费者共享状态，先离开者不清除另一消费者", async () => {
  const project = createProjectStore("A");
  const first = await consumer(project), second = await consumer(project);
  await snapshot(queue(message("turn", input("shared"))));
  await first.release();
  assert.equal(project.store.getState().sessions.queues.session?.value.messages[0]?.input.content, "shared");
  await second.release();
  assert.deepEqual(project.store.getState().sessions.queues, {});
});

test("最后一个消费者离开后释放队列状态", async () => {
  const project = createProjectStore("A");
  const view = await consumer(project);
  await snapshot(queue(message("turn", input("delivered"), { state: "dispatched", transcriptSequence: 1 })));
  await view.release();
  assert.deepEqual(project.store.getState().sessions.queues, {});
  assert.equal(project.canRelease(), true);
});


test("明确拒绝提供具名失败图标和原诊断，未知结果不冒充失败", async () => {
  const project = createProjectStore("A"), receipt = deferred<void>();
  ipc.respondWith(() => receipt.promise);
  await consumer(project);
  const submitted = input("保留输入");
  const pending = submitSessionQueue(project, "session", submitted, "zh-CN", null);
  const turnId = Object.keys(project.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
  receipt.reject({ kind: "notAdmitted", reason: "applicationClosing" });
  assert.equal((await pending).kind, "admission-failed");
  const error = timeline(project).errors.get(`user:${turnId}`);
  assert.equal((error as { reason?: string }).reason, "applicationClosing");
  const { container: failureView } = await render(createElement(SessionMessageFailure, { error, locale: "zh-CN" }));
  assert.equal(elements(failureView, '[aria-label="消息失败，查看详情"]').length, 1);
  const details = elements(failureView, ".session-message-queue__failure-detail");
  assert.equal(details.length, 1);
  assert.include(details[0]!.textContent, notAdmittedMessage("zh-CN"));
  const local = project.store.getState().sessions.queueFeedback.session!.submissions[turnId]!;
  project.store.setState(data => ({ ...data, sessions: { ...data.sessions, queueFeedback: { ...data.sessions.queueFeedback, session: {
    ...data.sessions.queueFeedback.session!, submissions: { [turnId]: { ...local, phase: "unknown" } },
  } } } }));
  assert.equal(timeline(project).statuses.get(`user:${turnId}`), "提交结果待确认");
});

test("已完成输入不保留空状态行，暂停仍保留诊断及恢复入口", async () => {
  const project = createProjectStore("A"), top = await consumer(project);
  await queueEvent({ ...queue(), messages: [{ ...message("turn", input("消息")), state: "dispatched" }] });
  assert.equal(top.read(), null);
  await queueEvent({ ...queue(), paused: true, pauseReason: "recovered", messages: [{ ...message("turn", input("消息")), state: "suspended" }] });
  assert.deepEqual(statuses(top.read()), ["已暂停"]);
  assert.equal(elements(top.read(), "button").filter(button => button.textContent?.includes("恢复旧消息")).length, 1);
  assert.equal(elements(top.read(), '[aria-label="消息失败，查看详情"]').length, 0);
});
