import assert from "node:assert/strict";
import { beforeEach, onTestFinished, test, vi } from "vitest";
import { setImmediate as settle } from "node:timers/promises";
import { emit as emitEvent } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { invoke } from "@tauri-apps/api/core";
import type { SessionMessageQueue } from "../../lib/desktop";
import type { SessionActivityRow, SessionRealtimeEvent, SessionRealtimeSnapshot } from "../../types/sessionRealtime";
import { createProjectStore } from "./projectStore";
import { refreshProjectActivity, retainProjectActivity, retainSessionRealtime, updateProjectActivitySessions } from "./sessionRealtime";
import { retainSessionQueue, refreshSessionQueue } from "./sessionQueue";
import { applicationStore } from "../application/applicationStore";

const hooks = vi.hoisted(() => ({
  installDeferred: false,
  listenFail: false,
  installPending: [] as (() => void)[],
  unlisten: 0,
  order: [] as string[],
  reads: 0,
  paused: false,
  next: null as SessionRealtimeSnapshot | null,
  nextQueue: [] as SessionRealtimeSnapshot[],
  pending: [] as { resolve: (value: SessionRealtimeSnapshot) => void }[],
  deferred: false,
  fail: false,
  attention: [] as unknown[],
}));

vi.mock("../../actions/readAdmission", () => ({
  ordinaryProjectionReadsPaused: () => hooks.paused,
  subscribeReadAdmission: () => () => {},
}));
vi.mock("../../features/chat/permissionAttention", () => ({
  applyPermissionAttention: (items: unknown[]) => { hooks.attention = items; },
}));

const queue = (): SessionMessageQueue => ({ paused: false, error: null, messages: [] });
const snapshot = (sequence: number, overrides: Partial<SessionRealtimeSnapshot> = {}): SessionRealtimeSnapshot => ({
  epoch: "epoch-1",
  sequence,
  sessionId: "session",
  changeId: null,
  queues: [],
  interactions: [],
  permissionAttention: [],
  connectionStates: {},
  ...overrides,
});
const event = (sequence: number, overrides: Partial<SessionRealtimeEvent> = {}): SessionRealtimeEvent => ({
  epoch: "epoch-1",
  sequence,
  kind: "queue",
  projectId: "project",
  sessionId: "session",
  changeId: null,
  entityId: null,
  payload: queue(),
  ...overrides,
});
const emit = (value: SessionRealtimeEvent) => emitEvent("sdable-session-realtime", value);

beforeEach(() => {
  hooks.unlisten = 0; hooks.order = []; hooks.reads = 0; hooks.paused = false;
  hooks.next = snapshot(0); hooks.nextQueue = []; hooks.pending = []; hooks.deferred = false; hooks.fail = false; hooks.attention = [];
  hooks.installDeferred = false; hooks.listenFail = false; hooks.installPending = [];
  vi.stubGlobal("window", Object.assign(new EventTarget(), {
    crypto: globalThis.crypto,
    localStorage: { getItem: () => "zh-CN" },
  }));
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  mockIPC(command => {
    if (command !== "read_session_realtime_snapshot") throw new Error(`Unexpected command: ${command}`);
    hooks.order.push("snapshot");
    hooks.reads++;
    if (hooks.fail) throw new Error("snapshot read failed");
    if (hooks.deferred) return new Promise<SessionRealtimeSnapshot>(resolve => hooks.pending.push({ resolve }));
    return hooks.nextQueue.shift() ?? hooks.next;
  }, { shouldMockEvents: true });
  const { __TAURI_INTERNALS__: tauri } = window as unknown as {
    __TAURI_INTERNALS__: { invoke: typeof invoke };
  };
  const send = tauri.invoke;
  vi.spyOn(tauri, "invoke").mockImplementation(async (command, payload, options) => {
    if (command === "plugin:event|unlisten") hooks.unlisten++;
    if (command !== "plugin:event|listen") return send(command, payload, options);
    hooks.order.push("listen");
    if (hooks.listenFail) throw new Error("listen failed");
    const result = await send(command, payload, options);
    if (hooks.installDeferred) await new Promise<void>(resolve => hooks.installPending.push(resolve));
    return result;
  });
  onTestFinished(() => {
    vi.restoreAllMocks();
    clearMocks();
    vi.unstubAllGlobals();
  });
});

function attach(project: ReturnType<typeof createProjectStore>, applied: SessionMessageQueue[] = []) {
  const snapshot = vi.fn((value: SessionRealtimeSnapshot) => { if (value.queues[0]) applied.push(value.queues[0].queue); });
  const error = vi.fn();
  const release = retainSessionRealtime(project, { sessionId: "session" }, "queue", {
    snapshot,
    queue: value => applied.push(value),
    interaction: () => {},
    error,
  });
  onTestFinished(release);
  return { release, snapshot, error };
}

test("附加先安装监听再读取快照，快照提供当前序列", async () => {
  const project = createProjectStore("project");
  const applied: SessionMessageQueue[] = [];
  attach(project, applied);
  await vi.waitUntil(() => hooks.reads >= 1);
  assert.deepEqual(hooks.order, ["listen", "snapshot"]);
  assert.equal(hooks.reads, 1);
  assert.deepEqual(applied, []);
});

test("监听安装失败时不读取快照并保留错误，可见性重试安装后才读取", async () => {
  const project = createProjectStore("project");
  const errors: unknown[] = [];
  hooks.listenFail = true;
  const onSnapshot = vi.fn();
  const release = retainSessionRealtime(project, { sessionId: "session" }, "queue", {
    snapshot: onSnapshot,
    queue: () => {},
    error: error => errors.push(error),
  });
  onTestFinished(release);
  await vi.waitUntil(() => errors.length >= 1);
  assert.equal(hooks.reads, 0, "没有监听时不读取快照");
  assert.equal(errors.length, 1, "安装失败保留诊断");
  hooks.listenFail = false;
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => onSnapshot.mock.calls.length >= 1);
  assert.deepEqual(hooks.order, ["listen", "listen", "snapshot"]);
  assert.equal(hooks.reads, 1);
});

test("监听安装完成前不读取快照，安装后仍只读取一次", async () => {
  const project = createProjectStore("project");
  hooks.installDeferred = true;
  const reader = attach(project);
  await vi.waitUntil(() => hooks.installPending.length >= 1);
  assert.deepEqual(hooks.order, ["listen"], "安装完成前没有快照读取");
  assert.equal(hooks.reads, 0);
  hooks.installPending[0]!();
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 1);
  assert.deepEqual(hooks.order, ["listen", "snapshot"]);
  assert.equal(hooks.reads, 1);
});

test("快照读取期间的事件保留，快照后按序列应用且重复事件幂等", async () => {
  const project = createProjectStore("project");
  const applied: SessionMessageQueue[] = [];
  hooks.deferred = true;
  const reader = attach(project, applied);
  await vi.waitUntil(() => hooks.pending.length >= 1);
  await emit(event(6));
  await emit(event(6));
  assert.deepEqual(applied, [], "快照完成前不得应用事件");
  hooks.deferred = false;
  hooks.next = snapshot(6);
  hooks.pending[0]!.resolve(snapshot(5));
  await vi.waitUntil(() => applied.length >= 1 && reader.snapshot.mock.calls.length >= 2);
  assert.equal(applied.length, 1, "重复序列只应用一次");
  assert.equal(hooks.reads, 2, "scopes behind the stream reconcile once");
  await emit(event(7));
  await vi.waitUntil(() => applied.length >= 2);
  assert.equal(applied.length, 2);
  await emit(event(7));
  await settle();
  assert.equal(applied.length, 2, "旧序列不回退");
});

test("换代前已在途的快照不能恢复旧世代，随后接纳新世代的小序号快照", async () => {
  const project = createProjectStore("project");
  hooks.next = snapshot(8);
  const reader = attach(project);
  await vi.waitUntil(() => reader.snapshot.mock.calls.length === 1);
  hooks.deferred = true;
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => hooks.pending.length === 1);
  await emit(event(1, { epoch: "epoch-2" }));
  hooks.next = snapshot(1, { epoch: "epoch-2" });
  hooks.deferred = false;
  hooks.pending[0]!.resolve(snapshot(9));
  await vi.waitUntil(() => reader.snapshot.mock.calls.length === 2);
  assert.deepEqual(reader.snapshot.mock.calls.map(([value]) => [value.epoch, value.sequence]),
    [["epoch-1", 8], ["epoch-2", 1]]);
});

test("窗口重新可见时读取当前快照", async () => {
  const project = createProjectStore("project");
  hooks.next = snapshot(3);
  const reader = attach(project);
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 1);
  assert.equal(hooks.reads, 1);
  const interval = vi.spyOn(globalThis, "setInterval");
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 2);
  assert.equal(hooks.reads, 2);
  assert.equal(interval.mock.calls.length, 0, "恢复不依赖固定间隔定时器");
  interval.mockRestore();
});

test("最后一个消费者离开后取消监听且不再维护该范围", async () => {
  const project = createProjectStore("project");
  const reader = attach(project);
  const { release } = reader;
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 1);
  assert.equal(hooks.order.filter(step => step === "listen").length, 1);
  release();
  assert.equal(hooks.unlisten, 1);
  assert.equal(project.canRelease(), true);
  await emit(event(2));
  assert.equal(hooks.reads, 1, "没有消费者时事件不触发读取");
});

test("权限与连接事实进入应用级投影", async () => {
  const project = createProjectStore("project");
  const reader = attach(project);
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 1);
  await emit(event(1, { kind: "permission", payload: [{ requestId: "r", projectId: "project" }] }));
  assert.deepEqual(hooks.attention, [{ requestId: "r", projectId: "project" }]);
  await emit(event(2, { kind: "connection", payload: { adapter: "codex", state: "connected" } }));
  assert.equal(applicationStore.getState().agentCatalog.connectionStates?.codex, "connected");
});

test("快照读取失败保留诊断且不会立即无界重试", async () => {
  const project = createProjectStore("project");
  hooks.next = snapshot(0);
  const reader = attach(project);
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 1);
  await emit(event(1));
  await settle();
  assert.equal(hooks.reads, 1);
  hooks.fail = true;
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => reader.error.mock.calls.length >= 1);
  assert.equal(hooks.reads, 2, "一次可见性只发起一次恢复读取");
  await settle(); await settle();
  assert.equal(hooks.reads, 2, "失败后不立即继续读取");
  hooks.fail = false;
  hooks.next = snapshot(1);
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => reader.snapshot.mock.calls.length >= 2);
  assert.equal(hooks.reads, 3, "下一次有意义恢复仍可读取");
});

test("较旧范围快照不回退已应用的新权限与连接事实", async () => {
  const project = createProjectStore("project");
  hooks.deferred = true;
  const session = retainSessionRealtime(project, { sessionId: "session" }, "session", {
    snapshot: () => {}, queue: () => {}, interaction: () => {},
  });
  const change = retainSessionRealtime(project, { changeId: "change" }, "change", {
    snapshot: () => {}, interaction: () => {},
  });
  onTestFinished(session);
  onTestFinished(change);
  await vi.waitUntil(() => hooks.pending.length >= 2);
  assert.equal(hooks.pending.length, 2);
  hooks.pending[1]!.resolve(snapshot(5, {
    changeId: "change",
    permissionAttention: [{ requestId: "new", projectId: "project" } as never],
    connectionStates: { codex: "connected" },
  }));
  await vi.waitUntil(() => hooks.attention.some(value => (value as { requestId?: string }).requestId === "new"));
  assert.deepEqual(hooks.attention, [{ requestId: "new", projectId: "project" }]);
  assert.equal(applicationStore.getState().agentCatalog.connectionStates?.codex, "connected");
  hooks.pending[0]!.resolve(snapshot(3, {
    sessionId: "session",
    permissionAttention: [],
    connectionStates: { codex: "disconnected" },
  }));
  await settle();
  assert.deepEqual(hooks.attention, [{ requestId: "new", projectId: "project" }], "旧权限快照不回退");
  assert.equal(applicationStore.getState().agentCatalog.connectionStates?.codex, "connected", "旧连接快照不回退");
});

test("读取失败保留消费者并由后续可见性恢复", async () => {
  const project = createProjectStore("project");
  const sequences: number[] = [];
  const errors: unknown[] = [];
  hooks.fail = true;
  const release = retainSessionRealtime(project, { sessionId: "session" }, "queue", {
    snapshot: value => sequences.push(value.sequence),
    queue: () => {},
    error: error => errors.push(error),
  });
  onTestFinished(release);
  await vi.waitUntil(() => errors.length >= 1);
  assert.equal(errors.length, 1, "失败被保留为读取错误");
  assert.equal(sequences.length, 0);
  hooks.fail = false;
  hooks.next = snapshot(1);
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitUntil(() => sequences.includes(1));
  assert.equal(hooks.reads, 2);
  assert.deepEqual(sequences, [1]);
});


test("重试事实在初次订阅、返回与刷新快照中保留，准备和暂停可替换它", async () => {
  const project = createProjectStore("project");
  const pending: SessionMessageQueue = { paused: false, error: null, messages: [{
    turnId: "retry", revision: 1, state: "pending", input: { content: "retry input", images: [],
      model: "model", reasoningEffort: null, serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" },
  }] };
  const publishSnapshot = (sequence: number, value = pending, retryTurnId: string | null = "retry") => {
    hooks.next = snapshot(sequence, { queues: [{ sessionId: "session", queue: value,
      steering: { supported: false, available: false }, retryTurnId }] });
  };
  const current = () => project.store.getState().sessions.queues.session!.value;
  publishSnapshot(1);
  const release = retainSessionQueue(project, "session");
  await vi.waitUntil(() => project.store.getState().sessions.queues.session?.loading === false);
  assert.equal(current().retryTurnId, "retry");
  release();
  publishSnapshot(2);
  onTestFinished(retainSessionQueue(project, "session"));
  await vi.waitUntil(() => project.store.getState().sessions.queues.session?.loading === false);
  assert.equal(current().retryTurnId, "retry");
  publishSnapshot(3);
  await refreshSessionQueue(project, "session");
  assert.equal(current().retryTurnId, "retry");
  await emit(event(4, { payload: { ...pending, retryTurnId: null, messages: pending.messages.map(message => ({ ...message, revision: 2, state: "dispatching" })) } }));
  assert.equal(current().retryTurnId, null);
  assert.equal(current().messages[0]?.state, "dispatching");
  publishSnapshot(5, { ...pending, paused: true, pauseReason: "failed", error: "third admission failure",
    messages: pending.messages.map(message => ({ ...message, revision: 3, state: "suspended" })) }, null);
  await refreshSessionQueue(project, "session");
  assert.equal(current().retryTurnId, null);
  assert.equal(current().messages[0]?.state, "suspended");
  assert.equal(current().error, "third admission failure");
});

test("项目活动快照与增量按同一序号恢复，迟到和重复通知不覆盖较新值", async () => {
  const project = createProjectStore("project");
  const batches: SessionActivityRow[][] = [];
  hooks.next = snapshot(4, { activity: [{ sessionId: "a", active: true }, { sessionId: "b", active: false }] });
  const release = retainProjectActivity(project, "activity", {
    snapshot: () => {},
    activity: rows => batches.push(rows),
    error: () => {},
  });
  onTestFinished(release);
  await vi.waitUntil(() => batches.length >= 1);
  assert.deepEqual(batches.at(-1), [{ sessionId: "a", active: true }, { sessionId: "b", active: false }]);

  updateProjectActivitySessions(project, ["b", "a"]);
  await vi.waitUntil(() => hooks.reads >= 2);
  await emit(event(5, { kind: "activity", sessionId: null, payload: [{ sessionId: "b", active: true }] }));
  await vi.waitUntil(() => batches.length >= 2);
  assert.deepEqual(batches.at(-1), [{ sessionId: "b", active: true }]);

  await emit(event(5, { kind: "activity", sessionId: null, payload: [{ sessionId: "b", active: false }] }));
  await settle();
  assert.deepEqual(batches.at(-1), [{ sessionId: "b", active: true }], "重复通知不覆盖");

  hooks.next = snapshot(5, { activity: [{ sessionId: "a", active: true }, { sessionId: "b", active: true }] });
  hooks.nextQueue = [snapshot(2, { activity: [{ sessionId: "a", active: false }] })];
  await refreshProjectActivity(project);
  await vi.waitUntil(() => hooks.reads >= 4);
  await settle();
  assert.equal(batches.some(rows => rows.some(row => row.sessionId === "a" && !row.active)), false, "迟到快照不覆盖较新活动");
  assert.deepEqual(batches.at(-1), [{ sessionId: "a", active: true }, { sessionId: "b", active: true }]);
});
