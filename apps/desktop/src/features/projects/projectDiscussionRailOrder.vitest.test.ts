import assert from "node:assert/strict";
import { beforeEach, onTestFinished, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore, publishEstablishedSession, publishProjectProjection } from "../../state/project/projectStore";
import { updateSessionData } from "../../state/project/sessionState";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import type { AgentSession } from "../../types/session";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { projectProjectionFixture } from "../../../../../quality/fixtures/data/project-projection";
import { subscribeProjectDiscussionRailOrder } from "./projectDiscussionRailOrder";
import { restoreChatRailLayout } from "./sessionRailPresentation";

beforeEach(() => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), { crypto: globalThis.crypto }));
  mockIPC(command => { throw new Error(`Unexpected IPC: ${command}`); }, { shouldMockEvents: true });
  onTestFinished(() => { clearMocks(); vi.unstubAllGlobals(); });
});
const session = (id: string, overrides: Partial<AgentSession> = {}) => agentSessionFixture({
  id, projectId: "project", adapter: "codex", sessionSpace: "changes", subject: null, status: "connected", ...overrides,
});
function start(value: string | AgentSession, startedAtMs: number) {
  const item = typeof value === "string" ? session(value) : value;
  return emit("sdable-agent-turn-started", { sessionId: item.id, streamSessionId: item.id, startedAtMs, session: item });
}
function harness(sessions = [session("A"), session("B"), session("C")]) {
  const storage = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => { storage.set(key, value); } });
  const project = createProjectStore("project");
  const workspace = createWorkspaceStore();
  storage.set("sdable:chat-rail:project", JSON.stringify({ changes: ["change"], sessions: { project: ["C", "B", "A"], change: ["attached"] } }));
  restoreChatRailLayout(workspace, "project");
  workspace.selectProject("project");
  workspace.selectChat("project", { kind: "established", sessionId: "C" });
  workspace.collapseRailChanges("project", { change: true });
  workspace.expandRailChanges("project", { change: true });
  for (const item of sessions) publishEstablishedSession(project, item, 1);
  const errors: unknown[] = [];
  const subscribe = () => {
    const release = subscribeProjectDiscussionRailOrder(workspace, error => errors.push(error));
    let active = true;
    const stop = () => { if (active) { active = false; release(); } };
    onTestFinished(stop);
    return stop;
  };
  const stop = subscribe();
  return { project, workspace, storage, errors, subscribe, stop,
    order: () => workspace.read("project").chatRailSessionOrder,
    saved: () => JSON.parse(storage.get("sdable:chat-rail:project")!) as { sessions: Record<string, string[]> } };
}

test("真实新轮次立即前移，同轮与旧通知不越过后启动会话", async () => {
  const h = harness();
  const before = h.workspace.read("project");
  await start("A", 100);
  assert.deepEqual(h.order().project, ["A", "C", "B"]);
  await start("B", 100);
  await start("A", 100);
  await start("A", 99);
  assert.deepEqual(h.order().project, ["B", "A", "C"]);
  await start("A", 101);
  assert.deepEqual(h.order(), { project: ["A", "B", "C"], change: ["attached"] });
  assert.deepEqual(h.saved().sessions, h.order());
  const after = h.workspace.read("project");
  assert.equal(after.chatSurface, before.chatSurface);
  assert.equal(after.route, before.route);
  assert.equal(after.collapsedChatRailChanges, before.collapsedChatRailChanges);
  assert.equal(after.expandedChatRailChanges, before.expandedChatRailChanges);
});

test("启动通知自带归属，早于项目资料也立即保存，迟到建立与结果不抢回首位", async () => {
  const h = harness();
  await start("fresh", 100);
  assert.deepEqual(h.order().project, ["fresh", "C", "B", "A"]);
  assert.deepEqual(h.saved().sessions.project, ["fresh", "C", "B", "A"]);
  await start("B", 101);
  publishEstablishedSession(h.project, session("fresh"), 1);
  assert.deepEqual(h.order().project, ["B", "fresh", "C", "A"]);
  publishEstablishedSession(h.project, session("fresh", { revision: 2 }), 20);
  await start("fresh", 100);
  assert.deepEqual(h.order().project, ["B", "fresh", "C", "A"]);
});

test("较早启动的首份通知迟到时仍按实际开始信息排列", async () => {
  const h = harness();
  await start("B", 101);
  await start("A", 100);
  assert.deepEqual(h.order().project, ["B", "A", "C"]);
});

test("新启动只移动自身，不重放旧轮次覆盖其余会话的手动相对顺序", async () => {
  const h = harness();
  await start("A", 100);
  h.workspace.orderRailSessions("project", { ...h.order(), project: ["D", "C", "B", "A"] });
  await start("B", 101);
  assert.deepEqual(h.order().project, ["B", "D", "C", "A"]);
  await start("A", 100);
  assert.deepEqual(h.order().project, ["B", "D", "C", "A"]);
  await start("A", 102);
  assert.deepEqual(h.order().project, ["A", "B", "D", "C"]);
});

test("未接纳发送、聚合活动、输出与结束快照不触发排序", async () => {
  const h = harness();
  updateSessionData(h.project, state => ({ ...state, activeTurns: {
    A: { sessionId: "A", streamSessionId: "A", startedAtMs: 10, requestedTurnId: "local-only" },
  } }));
  assert.deepEqual(h.order().project, ["C", "B", "A"]);
  await start("A", 100);
  await start("B", 101);
  for (const lastError of [null, "failed", "stopped"]) {
    publishEstablishedSession(h.project, session("A", { lastError, revision: 2 }), 30);
    publishProjectProjection(h.project, projectProjectionFixture({ projectId: "project", revision: 10,
      sessions: [session("A"), session("B"), session("C")].map(item => ({ session: item, sessionViews: [], eventCount: 30, unreadCount: 2, activeTurn: false })) }));
    assert.deepEqual(h.order().project, ["B", "A", "C"]);
  }
});

test("范围外的启动不修改本项目布局", async () => {
  const h = harness();
  const outside = [session("archived", { status: "archived" }),
    session("child", { parentSessionId: "A" }), session("subject", { subject: { kind: "change", changeId: "change" } }),
    session("specs", { sessionSpace: "specs" }), session("legacy", { sessionSpace: null }),
  ];
  const before = h.order();
  const savedBefore = h.storage.get("sdable:chat-rail:project");
  for (const item of outside) await start(item, 100);
  await start(session("foreign", { projectId: "other" }), 100);
  assert.equal(h.order(), before);
  assert.equal(h.storage.get("sdable:chat-rail:project"), savedBefore);
  assert.deepEqual(h.workspace.read("other").chatRailSessionOrder.project, ["foreign"]);
});

test("离开项目后已有及新会话启动仍保存，返回与刷新不丢失且另一项目不变", async () => {
  const h = harness();
  h.storage.set("sdable:chat-rail:other", JSON.stringify({ changes: ["other-change"], sessions: { project: ["Q2", "Q1"] } }));
  h.workspace.selectProject("other");
  restoreChatRailLayout(h.workspace, "other");
  const other = h.workspace.read("other");
  await start("A", 100);
  await start("fresh", 101);
  await start("B", 102);
  await start("A", 100);
  publishEstablishedSession(h.project, session("fresh"), 1);
  publishEstablishedSession(h.project, session("A", { lastError: "stopped" }), 2);
  assert.deepEqual(h.saved().sessions.project, ["B", "fresh", "A", "C"]);
  assert.equal(h.workspace.read("other"), other);
  assert.equal(h.workspace.store.getState().selectedProjectId, "other");
  h.workspace.selectProject("project");
  restoreChatRailLayout(h.workspace, "project");
  assert.deepEqual(h.order().project, ["B", "fresh", "A", "C"]);
  assert.deepEqual(h.workspace.read("project").chatRailChangeOrder, ["change"]);
  const restored = createWorkspaceStore();
  restoreChatRailLayout(restored, "project");
  assert.deepEqual(restored.read("project").chatRailSessionOrder, h.order());

  h.storage.set("sdable:chat-rail:unopened", JSON.stringify({ changes: ["retained"], sessions: { project: ["U2", "U1"] } }));
  await start(session("U1", { projectId: "unopened" }), 103);
  assert.deepEqual(h.workspace.read("unopened").chatRailSessionOrder.project, ["U1", "U2"]);
  assert.deepEqual(h.workspace.read("unopened").chatRailChangeOrder, ["retained"]);
});

test("重订阅保留去重，刷新只恢复布局而不从旧活动快照推断新启动", async () => {
  const h = harness();
  await start("A", 100); await start("B", 101);
   h.stop(); h.subscribe();
  await start("A", 100);
  assert.deepEqual(h.order().project, ["B", "A", "C"]);
  const restored = createWorkspaceStore();
  restoreChatRailLayout(restored, "project");
  onTestFinished(subscribeProjectDiscussionRailOrder(restored, error => h.errors.push(error)));
  publishProjectProjection(h.project, projectProjectionFixture({ projectId: "project", revision: 12,
    sessions: [session("A"), session("B"), session("C")].map(item => ({ session: item, sessionViews: [], eventCount: 1, unreadCount: 1, activeTurn: true })) }));
  assert.deepEqual(restored.read("project").chatRailSessionOrder.project, ["B", "A", "C"]);
  assert.deepEqual(h.errors, []);
});

test("布局存储失败保留本次排序，下次有效启动仍可保存", async () => {
  const h = harness();
  const setItem = localStorage.setItem;
  localStorage.setItem = () => { throw new Error("Storage unavailable"); };
  await start("A", 100);
  assert.deepEqual(h.order().project, ["A", "C", "B"]);
  h.workspace.selectProject("other");
  h.workspace.selectProject("project");
  restoreChatRailLayout(h.workspace, "project");
  assert.deepEqual(h.order().project, ["A", "C", "B"]);
  localStorage.setItem = setItem;
  await start("B", 101);
  assert.deepEqual(h.saved().sessions.project, ["B", "A", "C"]);
});
