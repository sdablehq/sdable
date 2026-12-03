import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { createProjectStore, publishProjectProjection } from "../../state/project/projectStore";
import { projectProjectionFixture } from "../../../../../quality/fixtures/data/project-projection";
import { assert } from "vitest";
import { afterEach, onTestFinished, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data.ts";
import { errorReporter, type ErrorReport } from "../../lib/errorReporting.ts";
import { AppResponseError } from "../../lib/errors.ts";
import type { AgentTurn } from "../../types/session.ts";
import { useAgentSessionRuntime } from "./useAgentSessionRuntime.ts";

afterEach(async () => {
  await cleanup();
  clearMocks();
  vi.unstubAllGlobals();
});

const session = (id: string) => agentSessionFixture({ id, projectId: "project", adapter: "codex", status: "connected" });
function turn(id: string, startedAtMs: number, patch: Partial<AgentTurn> = {}): AgentTurn {
  return {
    id, sessionId: "one", eventId: `event:${id}`, model: null, reasoningEffort: null, serviceTier: null,
    actionExecutionId: null, permissionMode: null, inputFingerprint: null, providerTurnId: null,
    status: "completed", phase: "terminal", outcome: "completed", startedAtMs, finishedAtMs: startedAtMs + 10,
    error: null, revision: 1, ...patch,
  };
}

function runtime() {
  const requests: { sessionId: string; resolve: (turns: AgentTurn[]) => void; reject: (reason: unknown) => void }[] = [];
  let readCount = 0;
  const warmRequests: { sessionId: string; resolve: () => void; reject: (reason: unknown) => void }[] = [];
  localStorage.setItem("sdable.locale", "zh-CN");
  mockIPC((command, args) => {
    assert.ok(args && !Array.isArray(args) && "sessionId" in args);
    if (command === "warm_agent_session") return new Promise<void>((resolve, reject) => warmRequests.push({ sessionId: String(args.sessionId), resolve, reject }));
    assert.equal(command, "list_agent_turns");
    readCount++;
    return new Promise<AgentTurn[]>((resolve, reject) => requests.push({ sessionId: String(args.sessionId), resolve, reject }));
  }, { shouldMockEvents: true });
  const args: Parameters<typeof useAgentSessionRuntime>[0] = {
    projectScope: createProjectStore("project"), desktop: true, locale: "zh-CN", errorCopy: { current: "读取失败" },
    agentSessions: [session("one"), session("two")], evidenceReviewBySessionId: {}, selectedChange: null,
    behaviorPanel: null, selectedChatSessionId: "one", selectedChatSessionIdRef: { current: "one" },
    pendingSessionRequest: null, projectedActiveSessionIds: [],
    activeDraftSessionIdRef: { current: null }, agentConfiguration: null, intentProjection: null,
    agentMetadata: { configurationRevision: "configuration:1", entries: {}, definitions: [] },
    agentModels: {},
  };
  let view: RenderHookResult<ReturnType<typeof useAgentSessionRuntime>, unknown> | undefined;
  async function render() {
    if (view) await view.rerender();
    else view = await renderHook(() => useAgentSessionRuntime(args));
    return view.result.current;
  }
  const request = () => {
    const read = requests.shift();
    assert.ok(read, "Expected a production Turn read");
    return read;
  };
  const refresh = () => {
    args.agentSessions = args.agentSessions.map(session => session.id === args.selectedChatSessionId ? { ...session, revision: session.revision + 1 } : session);
    return render();
  };
  const select = (id: string | null) => {
    args.selectedChatSessionId = id;
    args.selectedChatSessionIdRef.current = id;
    return render();
  };
  return { args, render, request, refresh, select, act(callback: () => unknown) { return view!.act(callback); }, readCount: () => readCount, focus: () => window.dispatchEvent(new Event("focus")),
    warmRequests,
    emit: (payload: AgentTurn) => emit("sdable-agent-turn-updated", payload) };
}

test("下一轮接纳等待、刷新和连接变化保留历史，成功失败取消均采用精确新轮次", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {});
  const old = turn("old", 10);
  rt.request().resolve([old]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, old);
  for (const [index, status] of (["completed", "failed", "interrupted"] as const).entries()) {
    const id = `next:${status}`;
    rt.focus();
    const late = rt.request();
    (await rt.render()).beginAgentTurn({ sessionId: "one", streamSessionId: "one", requestedTurnId: id, startedAtMs: 100 + index });
    assert.equal((await rt.render()).latestAgentTurn, null);
    const before = (await rt.render()).sessionAgentTurns;
    late.resolve([turn("late", 999)]); await rt.act(() => {});
    assert.deepEqual((await rt.render()).sessionAgentTurns, before);
    rt.args.agentSessions = rt.args.agentSessions.map(item => item.id === "one" ? { ...item, status: "connecting" } : item);
    await rt.refresh(); await rt.act(() => {});
    assert.deepEqual((await rt.render()).sessionAgentTurns, before);
    const earlier = turn(`earlier:${index}`, index);
    rt.request().resolve([earlier, old]); await rt.act(() => {});
    assert.ok((await rt.render()).sessionAgentTurns.includes(old));
    assert.ok((await rt.render()).sessionAgentTurns.includes(earlier));
    assert.equal((await rt.render()).latestAgentTurn, null, "Old snapshots must not supply the submitted Turn");
    assert.equal((await rt.render()).sendingAgentMessage, true);
    rt.emit({ ...earlier, revision: 2 });
    assert.equal((await rt.render()).latestAgentTurn, null);
    const running = turn(id, 100 + index, { status: "running", phase: "streaming", outcome: null, finishedAtMs: null });
    rt.emit(running);
    assert.equal((await rt.render()).latestAgentTurn, running);
    const done = { ...running, revision: 2, status, phase: "terminal" as const, outcome: status,
      finishedAtMs: 200 + index, error: status === "failed" ? "Provider failed" : null };
    rt.emit(done);
    assert.equal((await rt.render()).latestAgentTurn, done);
    assert.equal((await rt.render()).sendingAgentMessage, false);
    assert.equal((await rt.render()).latestAgentTurnError, done.error);
    assert.ok((await rt.render()).sessionAgentTurns.includes(old));
  }
});

test("快照乱序及过旧 revision 不覆盖已观察事实，空读取也不撤下历史", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {});
  const current = turn("current", 20, { revision: 3, status: "failed", outcome: "failed", error: "真实失败" });
  rt.emit(current);
  rt.request().resolve([turn("current", 20), turn("history", 10)]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, current);
  assert.equal((await rt.render()).sessionAgentTurns.length, 2);
  rt.focus(); const obsolete = rt.request();
  rt.focus();
  obsolete.resolve([turn("obsolete", 40)]); await rt.act(() => {});
  const newest = turn("newest", 30);
  rt.request().resolve([newest]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, newest);
  assert.equal((await rt.render()).sessionAgentTurns.some(item => item.id === "obsolete"), false);
  rt.focus(); rt.request().resolve([]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, newest);
  assert.equal((await rt.render()).sessionAgentTurns.length, 3);
});

test("当前轮次只采用合并后的较新事实，同 revision 回读不丢失其资格", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {});
  const known = turn("known", 10, { revision: 3 });
  rt.request().resolve([known]); await rt.act(() => {});
  (await rt.render()).beginAgentTurn({ sessionId: "one", streamSessionId: "one", requestedTurnId: known.id, startedAtMs: 10 });
  await rt.render(); rt.focus(); rt.request().resolve([turn("known", 10)]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, known);
  assert.equal((await rt.render()).sendingAgentMessage, false);
});

test("读取失败保留历史并发布原结构化诊断，重新聚焦后可恢复", async () => {
  const rt = runtime();
  const reports: ErrorReport[] = [];
  const unsubscribe = errorReporter.subscribe(report => {
    if (!report.dismissed) reports.push(report);
  });
  reports.length = 0;
  onTestFinished(() => { unsubscribe(); reports.forEach(report => errorReporter.dismiss(report.id)); });
  await rt.render(); await rt.act(() => {});
  const known = turn("known", 10);
  rt.request().resolve([known]); await rt.act(() => {});
  const failure = new AppResponseError({ code: 30101, message: "Turn read failed", data: { errorId: "read:background" } });
  rt.focus(); rt.request().reject(failure); await rt.act(() => {});
  assert.deepEqual((await rt.render()).sessionAgentTurns, [known]);
  assert.equal((await rt.render()).latestAgentTurn, known);
  assert.equal((await rt.render()).sessionActivationError, null);
  assert.equal(reports.at(-1)?.error, failure);
  rt.focus();
  const updated = { ...known, revision: 2, finishedAtMs: 50 };
  rt.request().resolve([updated]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, updated);
});

test("列表失败不被单条事件或新 Turn 接纳结清，只有列表成功才能恢复", async () => {
  const rt = runtime(); await rt.render(); await rt.act(() => {});
  const known = turn("unknown", 10, { status: "interrupted", outcome: "unknown", error: "原诊断" });
  rt.request().resolve([known]); await rt.act(() => {});
  const failure = new AppResponseError({ code: 30101, message: "Turn read failed", data: { errorId: "read:failure" } });
  rt.focus(); rt.request().reject(failure); await rt.act(() => {});
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  const before = rt.readCount();
  const updated = { ...known, revision: 2, error: "补充诊断" };
  rt.emit(updated);
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  rt.emit(updated);
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  rt.emit(turn("another", 20, { status: "failed", outcome: "failed", error: "新诊断" }));
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  assert.equal(rt.readCount(), before);
  assert.equal((await rt.render()).sessionAgentTurns.find(item => item.id === known.id)?.outcome, "unknown");
  assert.equal((await rt.render()).sessionAgentTurns.find(item => item.id === known.id)?.error, "补充诊断");
  (await rt.render()).beginAgentTurn({ sessionId: "one", streamSessionId: "one", requestedTurnId: "new", startedAtMs: 30 });
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  assert.equal((await rt.render()).latestAgentTurn, null);
  assert.equal((await rt.render()).sendingAgentMessage, true);
  rt.focus(); rt.request().reject(failure); await rt.act(() => {});
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, failure);
  rt.focus(); rt.request().resolve([]); await rt.act(() => {});
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, null);
  assert.equal((await rt.render()).sessionAgentTurns.find(item => item.id === known.id)?.error, "补充诊断");
});

test("投影更新在Turn读取失败前到达，当前消费者继续对账并保留原诊断", async () => {
  const rt = runtime();
  const reports: ErrorReport[] = [];
  const unsubscribe = errorReporter.subscribe(report => { if (!report.dismissed) reports.push(report); });
  reports.length = 0;
  onTestFinished(() => { unsubscribe(); reports.forEach(report => errorReporter.dismiss(report.id)); });
  await rt.render(); await rt.act(() => {});
  const known = turn("known", 1);
  rt.request().resolve([known]); await rt.act(() => {});
  rt.focus();
  const old = rt.request();
  await rt.refresh();
  const failure = new AppResponseError({ code: 30101, message: "Read failed after update", data: { errorId: "read:invalidated" } });
  old.reject(failure);
  await rt.act(() => {});
  assert.equal(reports.at(-1)?.error, failure);
  assert.deepEqual((await rt.render()).sessionAgentTurns, [known]);
  const latest = { ...known, revision: 2, finishedAtMs: 50 };
  rt.request().resolve([latest]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, latest);
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, null);
});

test("切换、关闭与重新打开隔离 Session 和迟到响应，不恢复上个视图的集合", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {});
  const firstRead = rt.request();
  rt.emit(turn("one-turn", 1));
  assert.equal((await rt.select("two")).sessionAgentTurns.length, 0);
  await rt.act(() => {});
  const secondRead = rt.request();
  assert.equal(secondRead.sessionId, "two");
  firstRead.resolve([turn("late-one", 2)]); await rt.act(() => {});
  rt.emit(turn("wrong-session", 3));
  assert.equal((await rt.render()).sessionAgentTurns.length, 0);
  const second = turn("two-turn", 1, { sessionId: "two" });
  secondRead.resolve([second]); await rt.act(() => {});
  assert.deepEqual((await rt.render()).sessionAgentTurns, [second]);
  rt.focus(); const lateTwo = rt.request();
  assert.equal((await rt.select(null)).sessionAgentTurns.length, 0);
  lateTwo.resolve([turn("late-two", 4, { sessionId: "two" })]); await rt.act(() => {});
  assert.equal((await rt.select("one")).sessionAgentTurns.length, 0);
  await rt.act(() => {});
  rt.request().resolve([]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, null);
  assert.equal((await rt.render()).sessionAgentTurns.length, 0);
});

test("旧读取错误与旧提交finally不会覆盖新Turn的成功或活动", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {});
  rt.request().resolve([turn("initial", 1)]); await rt.act(() => {});
  rt.focus(); const old = rt.request();
  rt.focus();
  old.reject(new AppResponseError({ code: 30101, message: "Late old read failed", data: null })); await rt.act(() => {});
  const observed = turn("observed", 3);
  rt.request().resolve([observed]); await rt.act(() => {});
  assert.equal((await rt.render()).latestAgentTurn, observed);
  assert.equal(rt.args.projectScope.store.getState().sessions.turns.one!.error, null);
  (await rt.render()).beginAgentTurn({ streamSessionId: "one", sessionId: "one", requestedTurnId: "new", startedAtMs: 5 });
  (await rt.render()).finishAgentTurn("one", "one", "old");
  assert.equal((await rt.render()).sendingAgentMessage, true);
  (await rt.render()).finishAgentTurn("one", "one", "new");
  assert.equal((await rt.render()).sendingAgentMessage, false);
});

test("连接重试合流原Session，切换后的迟到错误只写原Session反馈", async () => {
  const rt = runtime();
  await rt.render(); await rt.act(() => {}); rt.request().resolve([]); await rt.act(() => {});
  const one = (await rt.render()).retryAgentSession(session("one"));
  const duplicate = (await rt.render()).retryAgentSession(session("one")); await rt.act(() => {});
  assert.equal(rt.warmRequests.length, 1);
  assert.equal((await rt.render()).preparingSessionId, "one");
  await rt.select("two"); await rt.act(() => {}); rt.request().resolve([]); await rt.act(() => {});
  assert.equal((await rt.render()).preparingSessionId, null);
  const two = (await rt.render()).retryAgentSession(session("two")); await rt.act(() => {});
  assert.equal(rt.warmRequests.length, 2);
  const failure = new AppResponseError({ code: 30101, message: "Original session connection failed", data: null });
  rt.warmRequests[0]!.reject(failure); await one; await duplicate;
  assert.equal((await rt.render()).sessionActivationError, null);
  assert.equal((await rt.render()).preparingSessionId, "two");
  assert.equal(rt.args.projectScope.store.getState().sessions.feedback.one!.error, failure);
  rt.warmRequests[1]!.resolve(); await two;
  assert.equal((await rt.render()).preparingSessionId, null);
});

test("明确停止快照清理后台start提示并恢复输入，新的本地请求仍由原身份结算", async () => {
  const rt = runtime();
  await rt.select(null); await rt.act(() => {});
  const publish = (revision: number, activeTurn: boolean) => {
    publishProjectProjection(rt.args.projectScope, projectProjectionFixture({ projectId: "project", revision,
      sessions: [{ session: session("one"), sessionViews: [], activeTurn, eventCount: revision, unreadCount: 0 }],
    }));
    rt.args.projectedActiveSessionIds = rt.args.projectScope.store.getState().facts.activeSessionIds;
  };
  publish(1, true);
  (await rt.render()).observeAgentTurnStarted({ streamSessionId: "one", sessionId: "one", startedAtMs: 1 });
  assert.equal((await rt.render()).sessionHasActiveTurn("one"), true);
  publish(2, false);
  assert.equal((await rt.render()).sessionHasActiveTurn("one"), false);
  assert.equal((await rt.select("one")).sendingAgentMessage, false);
  (await rt.render()).beginAgentTurn({ streamSessionId: "one", sessionId: "one", startedAtMs: 3, requestedTurnId: "new" });
  publish(3, false);
  assert.equal((await rt.render()).sendingAgentMessage, true, "A summary cannot settle an unadmitted request");
  await rt.act(() => {}); rt.request().resolve([turn("new", 3)]); await rt.act(() => {});
  rt.emit(turn("new", 3));
  assert.equal((await rt.render()).sendingAgentMessage, false);
});

test("历史身份投影解析选中会话而不将终态会话加入活跃列表", async () => {
  const rt = runtime();
  rt.args.agentSessions = [];
  const historical = session("one");
  rt.args.projectScope.store.setState(state => ({ sessions: { ...state.sessions, navigation: {
    one: { value: { session: historical, sessionViews: [], eventCount: 1, unreadCount: 0, activeTurn: false }, loading: false, error: null },
  } } }));
  const view = await rt.render(); await rt.act(() => {});
  assert.equal(view.selectedChatSession, historical);
  assert.deepEqual(view.initializedAgentSessions, []);
  assert.deepEqual(view.chatSessionPool, []);
  assert.deepEqual(rt.args.projectScope.store.getState().facts.sessions, []);
  rt.request().resolve([]); await rt.act(() => {});
});
