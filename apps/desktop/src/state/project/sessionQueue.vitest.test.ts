import assert from "node:assert/strict";
import { afterEach, beforeEach, onTestFinished, test, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import type { QueuedSessionMessage, SessionMessageInput, SessionMessageQueue } from "../../lib/desktop";
import type { AgentTurn, SessionEvent } from "../../types/session";
import { agentTurnFixture } from "../../../../../quality/fixtures/data/domain-data";
import { mockSessionRealtimeHost } from "../../../../../quality/fixtures/tauri/session-realtime-host";
import { createProjectStore, type ProjectStore } from "./projectStore";
import { publishHistory, publishSessionTurn } from "./sessionState";
import { projectQueueTranscript } from "../../features/chat/useQueueTranscript";
import {
  completeQueueDraftRecovery, emptyQueueFeedback, observeReplayedInputPreviews, observeSessionQueueBodies,
  projectSessionQueue, publishSessionQueue, publishSessionSteering, queueBodies, retainSessionQueue, retainSubmissionFeedback, submitSessionQueue,
} from "./sessionQueue";

const snapshots = new Map<string, SessionMessageQueue>();
let ipc: ReturnType<typeof mockSessionRealtimeHost>;
let observed: ProjectStore;
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const input = (content = "**原文**\n第二行", images: string[] = ["attachment:one"]): SessionMessageInput => ({
  content, images, model: "model", reasoningEffort: null, serviceTier: null,
  outputLocale: "zh-CN", permissionMode: "requestApproval",
});
const queue = (...messages: QueuedSessionMessage[]): SessionMessageQueue => ({ paused: false, error: null, messages });
const message = (turnId: string, submitted: SessionMessageInput, updates: Partial<QueuedSessionMessage> = {}): QueuedSessionMessage => ({
  turnId, input: submitted, revision: 1, state: "pending", ...updates,
});
const body = (turnId: string, content: string): SessionEvent => ({
  eventId: `user:${turnId}`, kind: "userMessage", sequence: 1, content, parts: [],
});
const feedback = (project: ProjectStore, sessionId = "session") => project.store.getState().sessions.queueFeedback[sessionId] ?? emptyQueueFeedback;
const rows = (project: ProjectStore, sessionId = "session") => projectSessionQueue(
  project.store.getState().sessions.queues[sessionId]?.value ?? queue(), feedback(project, sessionId),
);
const submit = (project: ProjectStore, submitted = input(), sessionId = "session") => submitSessionQueue(project, sessionId, submitted, "zh-CN", null);
const notAdmitted = { kind: "notAdmitted", reason: "applicationClosing" } as const;

async function emitQueue(value: SessionMessageQueue, sessionId = "session") {
  snapshots.set(sessionId, value);
  await ipc.publish(observed, { sessionId }, "queue", value);
}
async function retain(project: ProjectStore, sessionId = "session") {
  observed = project;
  const release = retainSessionQueue(project, sessionId);
  onTestFinished(release);
  await vi.waitUntil(() => project.store.getState().sessions.queues[sessionId]?.loading === false);
  return release;
}

beforeEach(() => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), {
    crypto: globalThis.crypto,
    localStorage: { getItem: () => "zh-CN" },
  }));
  ipc = mockSessionRealtimeHost(({ sessionId }) => ({ queue: snapshots.get(sessionId ?? "") ?? queue() }));
  onTestFinished(() => { clearMocks(); vi.unstubAllGlobals(); });
});
afterEach(() => { snapshots.clear(); });

test("空闲发送立即进入时间线，Steering 不可用的运行中追加只停留在队列表面", async () => {
  const runningProject = createProjectStore("running");
  ipc.respondWith(() => undefined);
  runningProject.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: ["session"] } }));
  await submit(runningProject, input("运行中"));
  const runningId = Object.keys(feedback(runningProject).submissions)[0]!;
  assert.deepEqual(projectQueueTranscript(feedback(runningProject), queue(), [], "zh-CN", []).events, [],
    "Steering 不可用的运行中追加在 Core 写入正文前不建立时间线条目");
  assert.deepEqual(rows(runningProject).map(row => row.turnId), [runningId], "运行中追加保留在队列事实中");

  const idleProject = createProjectStore("idle");
  await submit(idleProject, input("空闲"));
  assert.equal(projectQueueTranscript(feedback(idleProject), queue(), [], "zh-CN", []).events.length, 1, "空闲发送立即进入时间线");

  const pausedProject = createProjectStore("paused");
  snapshots.set("session", { ...queue(message("held", input("旧消息"), { state: "suspended" })), paused: true, pauseReason: "interrupted" });
  await retain(pausedProject);
  await submit(pausedProject, input("新消息"));
  const newId = Object.keys(feedback(pausedProject).submissions).find(id => id !== "held")!;
  assert.deepEqual(projectQueueTranscript(feedback(pausedProject), queue(), [], "zh-CN", []).events.map(event => event.eventId), [`user:${newId}`],
    "已持久化的旧暂停输入不复制到时间线，新的显式空闲发送立即进入");
});

test("Steering 在请求发出前记录已见 UTF-16 切点，Host 回退后仅保留队列", async () => {
  const project = createProjectStore("steer");
  const turn = agentTurnFixture({ id: "current", sessionId: "session", eventId: "assistant:current",
    status: "running", phase: "streaming" });
  const observed: SessionEvent = { eventId: turn.eventId, kind: "assistantMessage", sequence: 2, content: "先🌱",
    parts: [{ id: "text", kind: "text", text: "先🌱", status: "running", toolName: null,
      arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
  project.store.setState(state => ({ ...state, sessions: { ...state.sessions,
    steering: { session: { supported: true, available: true } },
    turns: { session: { turns: [turn], latest: turn, error: null } },
  } }));
  const receipt = deferred<{ outcome: "queued" }>();
  ipc.respondWith((command, args) => {
    assert.equal(command, "enqueue_session_message");
    assert.equal(Object.hasOwn(args as object, "steering"), false);
    return receipt.promise;
  });
  const sent = submitSessionQueue(project, "session", input("调整"), "zh-CN", null, [observed]);
  const [request] = Object.values(feedback(project).submissions);
  assert.ok(request);
  assert.deepEqual(request.steeringPosition, { userEventId: `user:${request.turnId}`, assistantEventId: turn.eventId,
    parts: [{ partId: "text", textOffsetUtf16: 3 }] });
  assert.equal(projectQueueTranscript(feedback(project), queue(), [observed], "zh-CN", [turn]).events.length, 2);
  const fallback = { ...queue(), messages: [{ turnId: request.turnId, input: request.input, revision: 1, state: "pending" as const }] };
  publishSessionQueue(project, "session", fallback);
  assert.deepEqual(projectQueueTranscript(feedback(project), fallback, [observed], "zh-CN", [turn]).events, [observed]);
  receipt.resolve({ outcome: "queued" });
  assert.equal((await sent).kind, "accepted");
  assert.deepEqual(projectQueueTranscript(feedback(project), fallback, [observed], "zh-CN", [turn]).events, [observed]);
  assert.equal(rows(project)[0]?.turnId, request.turnId);
});

test("Host Steering upgrades the original entry when the cache was unavailable", async () => {
  const project = createProjectStore("late-steering-observation");
  const turn = agentTurnFixture({ sessionId: "session", id: "active", eventId: "assistant:active", status: "running", phase: "streaming" });
  project.store.setState(state => ({ ...state, sessions: { ...state.sessions,
    turns: { session: { turns: [turn], latest: turn, error: null } },
    steering: { session: { supported: true, available: false } },
  } }));
  const receipt = deferred<{ outcome: "queued" }>();
  ipc.respondWith((command, args) => {
    assert.equal(command, "enqueue_session_message");
    assert.equal(Object.hasOwn(args as object, "steering"), false);
    return receipt.promise;
  });
  const sent = submitSessionQueue(project, "session", input("same request"), "zh-CN", null);
  const request = Object.values(feedback(project).submissions)[0]!;
  assert.equal(request.timeline, false);
  const snapshot = { ...queue(), messages: [{ turnId: request.turnId, input: request.input, revision: 1, state: "steering" as const }] };
  publishSessionQueue(project, "session", snapshot);
  const waiting = projectQueueTranscript(feedback(project), snapshot, [], "zh-CN", [turn]);
  assert.deepEqual(waiting.events.map(event => event.eventId), [`user:${request.turnId}`]);
  assert.deepEqual(waiting.composerRows, []);

  const fallback = { ...snapshot, messages: [{ ...snapshot.messages[0]!, revision: 2, state: "pending" as const }] };
  publishSessionQueue(project, "session", fallback);
  receipt.resolve({ outcome: "queued" });
  assert.equal((await sent).kind, "accepted");
  const queued = projectQueueTranscript(feedback(project), fallback, [], "zh-CN", [turn]);
  assert.deepEqual(queued.events, []);
  assert.deepEqual(queued.composerRows.map(row => row.turnId), [request.turnId]);
});

test("a delayed queue snapshot cannot retract a newer Steering observation", () => {
  const project = createProjectStore("steering-observations");
  const ready = { supported: true, available: true, observation: 2 };
  publishSessionSteering(project, "session", ready);
  publishSessionQueue(project, "session", { ...queue(), steering: { ...ready, available: false, observation: 1 } });
  assert.deepEqual(project.store.getState().sessions.steering.session, ready);
  const stopped = { ...ready, available: false, observation: 3 };
  publishSessionQueue(project, "session", { ...queue(), steering: stopped });
  assert.deepEqual(project.store.getState().sessions.steering.session, stopped);
});

test("提交在首个异步等待前发布精确输入，本地条目没有可用于队列操作的 revision", async () => {
  const project = createProjectStore("project"), receipt = deferred<void>(), submitted = input();
  const calls: unknown[] = [];
  ipc.respondWith((command, args) => { calls.push([command, args]); return receipt.promise; });
  const observed: string[] = [];
  const unsubscribe = project.store.subscribe(() => { observed.push(...rows(project).map(row => row.state)); });
  onTestFinished(unsubscribe);
  const pending = submit(project, submitted);
  const [row] = rows(project);
  assert.ok(row);
  assert.equal(row.state, "submitting");
  assert.deepEqual(row.input, submitted);
  assert.equal(row.message, undefined, "未获得持久条目时不能提供依赖 revision 的操作");
  assert.ok(observed.includes("submitting"));
  await vi.waitUntil(() => calls.length === 1);
  assert.deepEqual(calls, [["enqueue_session_message", { sessionId: "session", turnId: row.turnId, input: submitted }]]);
  receipt.resolve(); await pending;
});

test("本地准入拒绝不生成提交反馈或调用 Host", async () => {
  const project = createProjectStore("project");
  const calls: string[] = [];
  ipc.respondWith(command => { calls.push(command); });
  assert.deepEqual(await submitSessionQueue(project, "session", input(), "zh-CN", { kind: "admission-failed", reason: "模型未选择" }),
    { kind: "admission-failed", reason: "模型未选择" });
  assert.deepEqual(rows(project), []);
  assert.deepEqual(calls, []);
});

test("成功回执、派发锚点与准备状态均保留内容，真实正文出现后才交接", async () => {
  const project = createProjectStore("project"), submitted = input();
  ipc.respondWith(command => { assert.equal(command, "enqueue_session_message"); });
  await retain(project);
  assert.equal((await submit(project, submitted)).kind, "accepted");
  const [accepted] = rows(project);
  assert.ok(accepted);
  assert.equal(accepted.state, "accepted");
  assert.deepEqual(accepted.input, submitted);
  await emitQueue(queue(message(accepted.turnId, submitted, { state: "dispatching", transcriptSequence: 7 })));
  observeSessionQueueBodies(project, "session", []);
  assert.deepEqual(rows(project)[0]?.input, submitted);
  const starting = agentTurnFixture({ id: accepted.turnId, sessionId: "session", eventId: "event", status: "starting", phase: "accepted" });
  assert.equal(projectSessionQueue(queue(), feedback(project), [], [starting])[0]?.state, "preparing");
  observeSessionQueueBodies(project, "session", [body(accepted.turnId, submitted.content)]);
  assert.equal(rows(project)[0]?.input, null, "正文接管后气泡只保留状态操作");
});

test("未收到正式用户正文时，回复追加和终态清理不移动或清空本地输入", async () => {
  const project = createProjectStore("project"), submitted = input();
  ipc.respondWith(() => {});
  await retain(project);
  await submit(project, submitted);
  const turnId = rows(project)[0]!.turnId;
  const turn = agentTurnFixture({ id: turnId, sessionId: "session", eventId: "reply", status: "completed", phase: "terminal" });
  const reply: SessionEvent = { eventId: "reply", sequence: 2, kind: "assistantMessage", content: "回复", parts: [] };
  await emitQueue(queue(message(turnId, submitted, { state: "dispatching", transcriptSequence: 2 })));
  const before = projectQueueTranscript(feedback(project), queue(), [reply], "zh-CN", [turn]);
  assert.deepEqual(before.events.map(event => event.eventId), [`user:${turnId}`, "reply"]);
  await emitQueue(queue(message(turnId, input("", []), { state: "dispatched", transcriptSequence: 2, revision: 2 })));
  const after = projectQueueTranscript(feedback(project), queue(), [{ ...reply, content: "完整回复" }], "zh-CN", [turn]);
  assert.deepEqual(after.events[0]?.content, submitted.content);
  assert.deepEqual(after.events[0]?.images, submitted.images);
  assert.deepEqual(after.events.map(event => event.eventId), before.events.map(event => event.eventId));
  const actual = body(turnId, submitted.content);
  observeSessionQueueBodies(project, "session", [actual]);
  assert.deepEqual(rows(project), []);
  const restored = projectQueueTranscript(feedback(project), queue(), [actual, reply], "zh-CN", [turn]);
  assert.deepEqual(restored.events, [actual, reply]);
  assert.equal(restored.statuses.get(`user:${turnId}`), undefined, "常规完成状态不作为气泡状态文字");
  assert.equal(restored.errors.size, 0);
});

for (const first of ["receipt", "reply", "body"]) test(`队列发布交接逐步保留同文两轮的正文、附件与顺序：${first}`, async () => {
  const project = createProjectStore("queued"), submitted = input();
  project.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: ["session"] } }));
  const admission = deferred<void>();
  ipc.respondWith(() => admission.promise);
  const sending = submit(project, submitted);
  const [queued] = rows(project);
  assert.ok(queued);
  const { turnId } = queued;
  const pending = message(turnId, submitted);
  const receipt = queue(message(turnId, input("", []), { revision: 3, state: "dispatched", transcriptSequence: 9 }));
  const previous = body("previous", submitted.content);
  const actual = { ...body(turnId, submitted.content), images: submitted.images };
  const reply: SessionEvent = { eventId: "reply", kind: "assistantMessage", sequence: 3, content: "下一轮输出", parts: [] };
  const turn = agentTurnFixture({ id: turnId, sessionId: "session", eventId: reply.eventId, status: "running", phase: "streaming" });
  let stored = [previous];
  const check = (published: boolean) => {
    const current = project.store.getState().sessions.queues.session?.value ?? queue();
    const view = projectQueueTranscript(feedback(project), current, stored, "zh-CN", [turn]);
    assert.deepEqual(view.composerRows.map(row => row.input), published ? [] : [submitted]);
    assert.deepEqual(view.events.map(event => event.eventId), [previous.eventId,
      ...(published ? [actual.eventId] : []), ...(stored.includes(reply) ? [reply.eventId] : [])]);
    if (published) {
      assert.equal(view.events[1]?.content, submitted.content);
      assert.deepEqual(view.events[1]?.images, submitted.images);
    }
  };
  publishSessionQueue(project, "session", queue(pending));
  check(false);
  publishSessionQueue(project, "session", queue({ ...pending, input: input("", []), revision: 2, state: "dispatched" }));
  check(false);
  if (first === "reply") { stored = [previous, reply]; check(false); }
  if (first === "body") { stored = [previous, actual]; observeSessionQueueBodies(project, "session", stored); check(true); }
  publishSessionQueue(project, "session", receipt);
  check(true);
  if (!stored.includes(reply)) { stored = [...stored, reply]; check(true); }
  publishSessionQueue(project, "session", queue(pending));
  check(true);
  stored = [previous, actual, reply];
  observeSessionQueueBodies(project, "session", stored);
  publishSessionQueue(project, "session", receipt);
  admission.resolve();
  await sending;
  check(true);
  assert.deepEqual(projectQueueTranscript(emptyQueueFeedback, queue(), stored, "zh-CN", [turn]).events, stored);
});

for (const order of ["turn-receipt-snapshot", "receipt-snapshot-turn", "snapshot-turn-receipt"]) {
  test(`误判空闲后按未发布的队列事实纠正两个表面：${order}`, async () => {
    const project = createProjectStore("stale-idle"), submitted = input();
    const receipt = deferred<{ outcome: "queued" }>();
    ipc.respondWith(() => receipt.promise);
    const sending = submit(project, submitted);
    const { turnId } = rows(project)[0]!;
    const previous = agentTurnFixture({ id: "previous", sessionId: "session", eventId: "reply:previous", status: "running", phase: "streaming" });
    const view = () => projectQueueTranscript(feedback(project), project.store.getState().sessions.queues.session?.value ?? queue(),
      [], "zh-CN", project.store.getState().sessions.turns.session?.turns ?? []);
    assert.deepEqual(view().events.map(event => event.eventId), [`user:${turnId}`]);
    const pending = message(turnId, submitted);
    let waiting = false;
    for (const update of order.split("-")) {
      if (update === "turn") publishSessionTurn(project, previous);
      if (update === "receipt") { receipt.resolve({ outcome: "queued" }); await sending; }
      if (update === "snapshot") { publishSessionQueue(project, "session", queue(pending)); waiting = true; }
      assert.deepEqual(view().composerRows.map(row => row.input), waiting ? [submitted] : []);
      assert.deepEqual(view().events.map(event => event.eventId), waiting ? [] : [`user:${turnId}`]);
    }
    publishSessionQueue(project, "session", queue({ ...pending, state: "dispatched", revision: 2,
      transcriptSequence: 7, input: input("", []) }));
    assert.deepEqual(view().composerRows, []);
    assert.deepEqual(view().events.map(event => [event.eventId, event.content, event.images]),
      [[`user:${turnId}`, submitted.content, submitted.images]]);
  });
}

for (const replyFirst of [false, true]) test(`两条同文输入同时等待正式正文时按发布次序展示：回复先到=${replyFirst}`, () => {
  const project = createProjectStore("consecutive"), a = message("A", input("同文", ["image:A"]));
  const b = message("B", input("同文", ["image:B"]));
  const claimedA = { ...a, state: "dispatching" as const, revision: 2, transcriptSequence: 7 };
  const doneA = { ...claimedA, state: "dispatched" as const, revision: 3, input: input("", []) };
  const claimedB = { ...b, state: "dispatching" as const, revision: 2, transcriptSequence: 8 };
  const turns = [a, b].map(({ turnId }) => agentTurnFixture({ id: turnId, sessionId: "session", eventId: `reply:${turnId}`, status: "completed", phase: "terminal" }));
  const reply: SessionEvent = { eventId: "reply:B", sequence: 3, kind: "assistantMessage", content: "B 的回复", parts: [] };
  const actualA = { ...body("A", "同文"), images: a.input.images };
  const actualB = { ...body("B", "同文"), images: b.input.images };
  const historyKey = JSON.stringify(["session", "codex", "", ""]);
  const record = (events: SessionEvent[]) => publishHistory(project, historyKey, current => ({ ...current, events }));
  const check = (queued: string[], ids: string[]) => {
    const sessions = project.store.getState().sessions;
    const view = projectQueueTranscript(feedback(project), sessions.queues.session!.value, sessions.histories[historyKey]?.events ?? [], "zh-CN", turns);
    assert.deepEqual(view.composerRows.map(row => row.turnId), queued);
    assert.deepEqual(view.events.map(event => event.eventId), ids);
    for (const actual of [actualA, actualB]) {
      const visible = view.events.find(event => event.eventId === actual.eventId);
      if (visible) assert.deepEqual([visible.content, visible.images], [actual.content, actual.images]);
    }
  };
  publishSessionQueue(project, "session", queue(a, b));
  check(["A", "B"], []);
  publishSessionQueue(project, "session", queue(claimedA, b));
  check(["B"], ["user:A"]);
  publishSessionQueue(project, "session", queue(doneA, b));
  if (replyFirst) {
    record([reply]);
    check(["B"], ["user:A", reply.eventId]);
  }
  publishSessionQueue(project, "session", queue(doneA, claimedB));
  if (!replyFirst) {
    check([], ["user:A", "user:B"]);
    record([reply]);
  }
  check([], ["user:A", "user:B", reply.eventId]);
  record([actualB, reply]);
  check([], ["user:A", "user:B", reply.eventId]);
  record([actualA, actualB, reply]);
  check([], ["user:A", "user:B", reply.eventId]);
});

for (const firstPublication of ["before-submit", "after-submit", "both-local"]) for (const active of [false, true]) for (const replyFirst of [false, true]) {
  test(`后发输入首张队列快照迟到：${firstPublication}，运行中=${active}，回复先到=${replyFirst}`, async () => {
    const project = createProjectStore("delayed-snapshot");
    ipc.respondWith(() => ({ outcome: "queued" }));
    const firstInput = input("同文", ["image:A"]);
    let firstId = "A";
    if (firstPublication === "both-local") {
      assert.equal((await submit(project, firstInput)).kind, "accepted");
      firstId = rows(project)[0]!.turnId;
    }
    const a = message(firstId, firstInput);
    const doneA = { ...a, state: "dispatched" as const, revision: 2, transcriptSequence: 7, input: input("", []) };
    if (firstPublication !== "both-local") publishSessionQueue(project, "session", queue(a));
    if (firstPublication === "before-submit") publishSessionQueue(project, "session", queue(doneA));
    project.store.setState(state => ({ ...state, facts: { ...state.facts, activeSessionIds: active ? ["session"] : [] } }));
    const b = input("同文", ["image:B"]);
    assert.equal((await submit(project, b)).kind, "accepted");
    const turnId = Object.keys(feedback(project).submissions).find(id => id !== firstId)!;
    const turns = [a.turnId, turnId].map(id => agentTurnFixture({ id, sessionId: "session", status: "running", phase: "streaming", eventId: `reply:${id}` }));
    const reply: SessionEvent = { eventId: turns[1]!.eventId, sequence: 3, kind: "assistantMessage", content: "回复", parts: [] };
    const actual = { ...body(turnId, b.content), images: b.images };
    const history = JSON.stringify(["session"]);
    const record = (events: SessionEvent[]) => publishHistory(project, history, current => ({ ...current, events }));
    const check = (published: boolean, hasReply: boolean) => {
      const sessions = project.store.getState().sessions;
      const view = projectQueueTranscript(feedback(project), sessions.queues.session?.value ?? queue(), sessions.histories[history]?.events ?? [], "zh-CN", turns);
      assert.deepEqual(view.composerRows.map(row => row.input), active && !published ? [b] : []);
      assert.deepEqual(view.events.map(event => [event.eventId, event.content, event.images]), [
        [`user:${firstId}`, a.input.content, a.input.images], ...(!active || published ? [[actual.eventId, b.content, b.images]] : []),
        ...(hasReply ? [[reply.eventId, reply.content, reply.images]] : []),
      ]);
    };
    if (firstPublication === "after-submit") publishSessionQueue(project, "session", queue(doneA));
    check(false, false);
    if (replyFirst) { record([reply]); check(false, true); }
    else { record([actual]); check(true, false); }
    record([actual, reply]);
    check(true, true);
    if (firstPublication === "both-local") {
      publishSessionQueue(project, "session", queue(doneA));
      check(true, true);
    }
    publishSessionQueue(project, "session", queue(doneA, message(turnId, b, { transcriptSequence: 8 })));
    check(true, true);
    record([{ ...body(firstId, a.input.content), images: a.input.images }, actual, reply]);
    check(true, true);
  });
}

test("交互答案由实际派发锚点移入聊天，清理后的迟到队列快照不留下空队列", async () => {
  const project = createProjectStore("project"), submitted = input("问题\n答案", []), turnId = "answer";
  await retain(project);
  retainSubmissionFeedback(project, "session", { turnId, input: submitted, phase: "accepted", error: null, timeline: true });
  await emitQueue(queue(message(turnId, submitted, { transcriptSequence: 4 })));
  assert.equal(projectQueueTranscript(feedback(project), queue(), [], "zh-CN", []).events.length, 1, "入队时即在聊天显示");
  await emitQueue(queue(message(turnId, submitted, { state: "dispatching", transcriptSequence: 4, revision: 2 })));
  await emitQueue(queue(message(turnId, input("", []), { state: "dispatched", transcriptSequence: 4, revision: 3 })));
  assert.equal(projectQueueTranscript(feedback(project), queue(), [], "zh-CN", []).events[0]?.content, submitted.content);
  observeSessionQueueBodies(project, "session", [body(turnId, submitted.content)]);
  await emitQueue(queue(message(turnId, input("", []), { state: "dispatched", transcriptSequence: 4, revision: 3 })));
  assert.deepEqual(rows(project), []);
});

test("正文先于回执完成交接，迟到回执、重复正文及旧事件不复活内容，暂停诊断仍可见", async () => {
  const project = createProjectStore("project"), receipt = deferred<void>(), submitted = input();
  const enqueue = vi.fn(command => { assert.equal(command, "enqueue_session_message"); return receipt.promise; });
  ipc.respondWith(enqueue);
  await retain(project);
  const pending = submit(project, submitted), turnId = rows(project)[0]!.turnId;
  const event = body(turnId, submitted.content);
  observeSessionQueueBodies(project, "session", [event]);
  assert.deepEqual(rows(project), [], "正文先到不必等待提交回执");
  await vi.waitUntil(() => enqueue.mock.calls.length === 1); receipt.resolve();
  assert.equal((await pending).kind, "accepted");
  const stale = queue(message(turnId, submitted, { state: "dispatching", transcriptSequence: 1 }));
  await emitQueue(stale);
  observeSessionQueueBodies(project, "session", [event, event]);
  await emitQueue(stale);
  assert.equal(rows(project)[0]?.input, null, "正文接管后不恢复内容副本");
  await emitQueue({ ...queue(message(turnId, submitted, { state: "suspended", revision: 2 })), paused: true, error: "准备失败" });
  assert.equal(rows(project)[0]?.state, "suspended");
  assert.equal(rows(project)[0]?.input, null, "诊断保留但正文不得再次复制");
});

test("两次明确发送相同文字保留各自 Turn 身份，正文只交接对应提交", async () => {
  const project = createProjectStore("project"), submitted = input("相同文字", []);
  const sent: string[] = [];
  ipc.respondWith((command, args) => { assert.equal(command, "enqueue_session_message"); sent.push((args as { turnId: string }).turnId); });
  await submit(project, submitted); await submit(project, submitted);
  assert.equal(sent.length, 2);
  assert.notEqual(sent[0], sent[1]);
  assert.deepEqual(rows(project).map(row => row.turnId), sent);
  observeSessionQueueBodies(project, "session", [body(sent[0]!, submitted.content)]);
  assert.deepEqual(rows(project).map(row => row.turnId), [sent[1]]);
  assert.deepEqual(rows(project)[0]?.input, submitted);
});

test("完整回放命中的普通输入撤下本地预览，未命中和迟到回执不改变结果", async () => {
  const project = createProjectStore("replayed");
  const submitted = input("重放命中", []);
  await submit(project, submitted);
  const turnId = rows(project)[0]!.turnId;
  observeReplayedInputPreviews(project, "session", ["turn:unmatched"]);
  assert.deepEqual(rows(project).map(row => row.turnId), [turnId], "未命中的提交保留本地预览");
  observeReplayedInputPreviews(project, "session", [turnId]);
  assert.deepEqual(rows(project), [], "命中的预览随快照撤下");
  assert.equal(feedback(project).positions.has(turnId), true, "保留 handed-off 位置");
  retainSubmissionFeedback(project, "session", { turnId, input: submitted, phase: "accepted", error: null, timeline: true });
  assert.deepEqual(rows(project), [], "迟到回执不得重建预览");
});

test("复用展示用户身份集合与完整正文投影保持同一交接和暂停诊断，不再读取正文数组", async () => {
  const submitted = input();
  const events: SessionEvent[] = [body("shown", submitted.content), body("paused", submitted.content),
    { ...body("not-shown", "assistant content"), kind: "assistantMessage" }];
  const ids = queueBodies(events);
  const value = queue(message("shown", submitted), message("paused", submitted, { state: "suspended" }),
    message("not-shown", submitted, { state: "uncertain" }));
  const expected = projectSessionQueue(value, emptyQueueFeedback, events);
  const guarded = new Proxy(events, { get(target, key, receiver) {
    if (typeof key === "string" && /^\d+$/.test(key)) throw new Error("重复读取完整正文");
    return Reflect.get(target, key, receiver);
  } });
  assert.deepEqual(projectSessionQueue(value, emptyQueueFeedback, guarded, [], ids), expected);

  const baseline = createProjectStore("baseline");
  const indexed = createProjectStore("indexed");
  snapshots.set("session", value);
  await retain(baseline); await retain(indexed);
  observeSessionQueueBodies(baseline, "session", events);
  observeSessionQueueBodies(indexed, "session", guarded, ids);
  assert.deepEqual(feedback(indexed), feedback(baseline));
  const result = projectSessionQueue(value, feedback(indexed), guarded, [], ids);
  assert.deepEqual(result, projectSessionQueue(value, feedback(baseline), events));
  assert.equal(result.find(row => row.turnId === "paused")?.state, "suspended");
  assert.equal(result.find(row => row.turnId === "paused")?.input, null);
  assert.deepEqual(result.find(row => row.turnId === "not-shown")?.input, submitted);
});

test("明确拒绝保留精确 Markdown 与附件，仅恢复确认后清理", async () => {
  const project = createProjectStore("project"), submitted = input();
  ipc.respondWith(command => { assert.equal(command, "enqueue_session_message"); throw notAdmitted; });
  const result = await submit(project, submitted);
  assert.equal(result.kind, "admission-failed");
  assert.ok(result.queueSubmission);
  const [failed] = rows(project);
  assert.equal(failed?.state, "rejected");
  assert.deepEqual(failed?.input, submitted);
  completeQueueDraftRecovery(project, result.queueSubmission.sessionId, result.queueSubmission.turnId);
  assert.deepEqual(rows(project).map(row => row.input), []);
});

test("结果未知时只读核对保留输入，事件与 Turn 事实确认后不重发", async () => {
  const project = createProjectStore("project"), submitted = input(), receipt = deferred<void>();
  const calls: string[] = [];
  ipc.respondWith(command => {
    calls.push(command);
    if (command === "enqueue_session_message") return receipt.promise;
    if (command === "list_agent_turns") return [];
    assert.equal(command, "list_session_messages");
    return queue();
  });
  await retain(project);
  const pending = submit(project, submitted), turnId = rows(project)[0]!.turnId;
  await vi.waitUntil(() => calls.includes("enqueue_session_message")); receipt.reject(new Error("接纳回执丢失"));
  assert.equal((await pending).kind, "execution-failed");
  assert.equal(rows(project)[0]?.state, "unknown");
  assert.deepEqual(rows(project)[0]?.input, submitted);
  assert.equal((await submit(project, submitted)).kind, "execution-failed", "原身份的再次核对仍只能读取，不得重发");
  assert.equal(calls.filter(command => command === "enqueue_session_message").length, 1);
  await emitQueue(queue(message(turnId, submitted)));
  assert.equal(rows(project)[0]?.state, "pending");
  assert.deepEqual(rows(project)[0]?.input, submitted);
});

test("重开 Session 从快照恢复持久未完成队列，终态旧队列不能伪造已清理的历史", async () => {
  const project = createProjectStore("project"), submitted = input("持久消息");
  snapshots.set("session", queue(
    message("pending", submitted),
    message("old-dispatched", input("已清理正文", []), { state: "dispatched", transcriptSequence: 2 }),
    message("removed", input("已删除", []), { state: "removed" }),
  ));
  const leave = await retain(project);
  assert.deepEqual(rows(project).map(row => row.turnId), ["pending"]);
  leave(); await retain(project);
  assert.deepEqual(rows(project).map(row => row.turnId), ["pending"]);
  assert.deepEqual(rows(project)[0]?.input, submitted);
});

test("重开队列推进到已投递时保持输入直到正文交接，迟到旧事件不恢复", async () => {
  const project = createProjectStore("project"), submitted = input("恢复的 **Markdown**\n及附件");
  const turnId = "reopened", event = body(turnId, submitted.content);
  const pending = queue(message(turnId, submitted, { state: "suspended" }));
  snapshots.set("session", pending);
  await retain(project);
  assert.deepEqual(rows(project)[0]?.input, submitted);
  await emitQueue(queue(message(turnId, submitted, { state: "pending", revision: 2 })));
  observeSessionQueueBodies(project, "session", [event]);
  assert.equal(rows(project)[0]?.input, null, "正文接管后排队事实不复制正文");
  await emitQueue(queue(message(turnId, submitted, { state: "pending", revision: 2 })));
  assert.equal(rows(project)[0]?.input, null, "迟到旧事件不能恢复正文副本");
});

test("已接纳队列以最新输入投影，明确移除释放反馈且迟到快照不恢复", async () => {
  const project = createProjectStore("project");
  await retain(project);
  await emitQueue(queue(message("edited", input("旧内容", []))));
  const revised = input("新内容\n第二行", ["attachment:updated"]);
  await emitQueue(queue(message("edited", revised, { revision: 2 })));
  assert.deepEqual(rows(project)[0]?.input, revised);
  await emitQueue(queue(message("edited", revised, { revision: 3, state: "removed" })));
  assert.deepEqual(rows(project), []);
  await emitQueue(queue(message("edited", revised, { revision: 2 })));
  assert.deepEqual(rows(project), []);
});


test("空闲输入先于所属 Turn 的输出，运行中不可 Steering 的追加等待 Core 正文", async () => {
  const project = createProjectStore("position");
  const identity = JSON.stringify(["session", "codex", "", ""]);
  const old: SessionEvent = { eventId: "assistant:old", kind: "assistantMessage", sequence: 1, content: "原输出", parts: [] };
  publishHistory(project, identity, current => ({ ...current, events: [old] }));
  ipc.respondWith(() => undefined);
  await submit(project, input("same"));
  const firstId = Object.keys(feedback(project).submissions)[0]!;
  const later: SessionEvent = { ...old, eventId: "assistant:new", sequence: 3, content: "后到事件" };
  const projectEvents = (events: SessionEvent[], turns: readonly AgentTurn[] = []) =>
    projectQueueTranscript(feedback(project), queue(), events, "zh-CN", turns).events;
  assert.deepEqual(projectEvents([old, later]).map(item => item.eventId), [old.eventId, later.eventId, `user:${firstId}`],
    "所属 Turn 尚未出现时按当时时间线末尾显示");
  const firstTurn = agentTurnFixture({ id: firstId, sessionId: "session", eventId: "assistant:first", status: "running", phase: "streaming" });
  const firstAssistant: SessionEvent = { eventId: "assistant:first", kind: "assistantMessage", sequence: 4, content: "回复", parts: [] };
  assert.deepEqual(projectEvents([old, later, firstAssistant], [firstTurn]).map(item => item.eventId),
    [old.eventId, later.eventId, `user:${firstId}`, firstAssistant.eventId],
    "Turn 已存在时用户条目位于其 Assistant 输出之前");
  const firstBody = body(firstId, "same");
  publishHistory(project, identity, current => ({ ...current, events: [old, later, firstBody] }));
  assert.equal(feedback(project).submissions[firstId], undefined);
  assert.deepEqual(projectEvents([old, later, firstBody]).map(item => item.eventId), [old.eventId, later.eventId, firstBody.eventId]);

  project.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: ["session"] } }));
  await submit(project, input("same"));
  const secondId = Object.keys(feedback(project).submissions)[0]!;
  assert.notEqual(firstId, secondId);
  assert.deepEqual(projectEvents([old, later, firstBody]).map(item => item.eventId), [old.eventId, later.eventId, firstBody.eventId],
    "Steering 不可用的运行中追加不建立时间线条目");
  const secondBody: SessionEvent = { ...body(secondId, "same"), sequence: 5 };
  project.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: [] } }));
  publishHistory(project, identity, current => ({ ...current, events: [old, later, firstBody, secondBody] }));
  assert.equal(feedback(project).submissions[secondId], undefined);
  const earlier = { ...old, eventId: "assistant:earlier", sequence: 0 };
  const result = projectEvents([earlier, old, later, firstBody, secondBody]);
  assert.deepEqual(result.map(item => item.eventId), [earlier.eventId, old.eventId, later.eventId, firstBody.eventId, secondBody.eventId]);
  assert.equal(result.filter(item => item.content === "same").length, 2);
});

test("接续状态跨派发、正文交接与冷历史保留，Turn 失败优先于交接过滤", async () => {
  const turnId = "continued", submitted = input("完整答案"), actual = body(turnId, submitted.content);
  const pending = message(turnId, submitted);
  const dispatched = { ...pending, state: "dispatched" as const, revision: 2, input: input("", []), transcriptSequence: 4 };
  const project = createProjectStore("continuation-status");
  await retain(project);
  await emitQueue(queue(pending));
  assert.equal(projectSessionQueue(queue(pending), feedback(project))[0]?.state, "pending");
  await emitQueue(queue(dispatched));
  assert.equal(projectSessionQueue(queue(dispatched), feedback(project))[0]?.state, "dispatched");
  publishHistory(project, JSON.stringify(["session", "codex", "", ""]), current => ({ ...current, events: [actual] }));
  assert.equal(feedback(project).submissions[turnId], undefined, "真实 owner 已回收临时正文");
  assert.equal(projectSessionQueue(queue(dispatched), feedback(project), [actual])[0]?.state, "dispatched");
  const failed = agentTurnFixture({ id: turnId, sessionId: "session", eventId: "assistant:continued", status: "failed", phase: "terminal", outcome: "failed", error: "接续执行失败" });
  for (const savedFeedback of [feedback(project), emptyQueueFeedback]) {
    for (const savedQueue of [queue(dispatched), queue()]) {
      const [row] = projectSessionQueue(savedQueue, savedFeedback, [actual], [failed]);
      assert.equal(row?.state, "failed");
      assert.equal(row?.error, failed.error);
      assert.equal(row?.input, null, "状态不重建原答案副本");
    }
  }
  assert.deepEqual(projectSessionQueue(queue(dispatched), emptyQueueFeedback), [], "清理后的队列自身不伪造冷历史");
  assert.deepEqual(projectSessionQueue(queue(), emptyQueueFeedback, [], [failed]), [], "无正文时不制造状态条目");
});
