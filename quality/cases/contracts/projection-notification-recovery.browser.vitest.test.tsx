import { renderHook } from "vitest-browser-react/pure";
import { assert } from "vitest";
import { beforeEach, test, vi } from "vitest";
import { emit as emitEvent } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { ProjectStore } from "../../../apps/desktop/src/state/project/projectStore";
import type { ChangeProjection } from "../../../apps/desktop/src/types/projection";
import type { ProjectionSignal } from "../../../apps/desktop/src/actions/subscriptions";
import { agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../fixtures/data/domain-data";
import { sessionIsActive } from "../../../apps/desktop/src/features/projects/sessionRailPresentation";

const boundary = vi.hoisted(() => ({
  project: null as ProjectStore | null,
}));
vi.mock("../../../apps/desktop/src/state/project/useProjectStore", () => ({ useProjectScope: () => boundary.project }));
let releaseObserver: (() => void) | undefined;
beforeEach(async () => {
  localStorage.setItem("sdable.locale", "zh-CN");
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"] });
});
beforeEach(() => () => {
  releaseObserver?.();
  releaseObserver = undefined;
  vi.advanceTimersByTime(30 * 60 * 1000);
  vi.useRealTimers();  vi.unstubAllGlobals(); vi.restoreAllMocks();
});

function detail(revision: number): ChangeProjection {
  const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  return { ...runtime, change: changeFixture({ id: "selected", projectId: "A", stage: "Draft", revision }),
    capabilities: { ...runtime.capabilities, editDraft: revision === 1 ? { status: "allowed" } : { status: "notApplicable" } } };
}

async function start(includeGit = false) {
  const { getProjectionSignal } = await import("../../../apps/desktop/src/actions/subscriptions");
  const baseline = getProjectionSignal().revision;
  const authority = { revision: 1, detail: detail(1), failure: false };
  let detailReads = 0, gitReads = 0;
  mockIPC((command, args) => {
    if (command === "get_projection_invalidation_revision") return baseline + authority.revision;
    if (includeGit && command === "inspect_project_git") {
      gitReads++;
      return [`r${authority.revision}`];
    }
    assert.equal(command, "get_change_projection", "Only projection reads are allowed");
    assert.deepEqual(args, { projectId: "A", changeId: "selected" });
    detailReads++;
    if (authority.failure) throw new Error("Detail unavailable after a missed notification");
    return authority.detail;
  }, { shouldMockEvents: true });
  const subscriptions = await import("../../../apps/desktop/src/actions/subscriptions");
  const { projectScopes } = await import("../../../apps/desktop/src/lib/desktop");
  const { useChangeProjection } = await import("../../../apps/desktop/src/features/projects/useChangeProjection");
  const git = includeGit ? await import("../../../apps/desktop/src/features/projects/useProjectGit") : null;
  const { setProjectionExitPaused } = await import("../../../apps/desktop/src/actions/readAdmission");
  const signals: ProjectionSignal[] = [];
  await new Promise<void>(resolve => {
    releaseObserver = subscriptions.subscribeProjectionSignals(signal => signals.push(signal), resolve);
  });
  const emit = (projectId: string, resourceId = "other") =>
    emitEvent("sdable-projection-invalidated", { revision: baseline + authority.revision, projectId, resourceId, domain: "change" });
  await emit("A");
  boundary.project = projectScopes.scope("A");
  const view = await renderHook(() => {
    const value = useChangeProjection("A", "selected", null, 0);
    git?.useProjectGit("A");
    return value;
  });
  const read = () => view.result.current;
  await view.act(() => {});
  assert.equal(detailReads, 1);
  assert.equal(read().currentDetail?.capabilities.editDraft.status, "allowed");
  authority.revision = 2;
  emit("A"); await view.act(() => {});
  assert.equal(detailReads, 1, "A contiguous unrelated event must keep the selected detail cached");
  const reconcile = async () => { vi.advanceTimersByTime(1000); await view.act(() => {}); };
  return { authority, baseline, emit, read, reconcile, signals, act: view.act, setProjectionExitPaused, counts: () => ({ detailReads, gitReads }) };
}

test.each(["no-later-event", "same-project", "other-project"])("丢失详情通知后%s仍通过共享订阅恢复独立详情", async later => {
  const view = await start();
  view.authority.detail = detail(2);
  view.authority.revision = 3;
  if (later !== "no-later-event") {
    view.authority.revision = 4;
    view.emit(later === "same-project" ? "A" : "B");
    await view.act(() => {});
  }
  for (let count = 0; count < 3; count++) await view.reconcile();
  assert.equal(vi.getTimerCount(), 0, "No timer is scheduled to detect a dropped notification");
  if (later === "no-later-event") {
    assert.equal(view.counts().detailReads, 1);
    assert.equal(view.read().currentDetail?.change.revision, 1);
    return;
  }
  assert.equal(view.counts().detailReads, 2, "A detected gap reaches the independently retained detail");
  assert.equal(view.read().currentDetail?.change.revision, 2);
  assert.equal(view.read().currentDetail?.capabilities.editDraft.status, "notApplicable");
  assert.equal(boundary.project!.store.getState().facts.changes.length, 0);
  if (later !== "no-later-event") {
    assert.ok(view.signals.some(signal => signal.reason === "invalidation" && signal.projectId === null && signal.domain === null));
    assert.ok(view.signals.some(signal => signal.reason === "invalidation" && signal.revision === view.baseline + 4 && signal.resourceId === "other"),
      "The known event remains available to consumers with a narrower contract");
  }
});

test("通知缺口的详情补读失败保留旧内容但禁用旧能力，显式重试恢复", async () => {
  const view = await start(), original = view.read().detail;
  view.authority.detail = detail(2); view.authority.failure = true; view.authority.revision = 4;
  view.emit("B"); await view.act(() => {});
  assert.equal(view.counts().detailReads, 2);
  assert.equal(view.read().detail, original);
  assert.equal(view.read().currentDetail, null);
  assert.ok(view.read().error);
  await view.reconcile(); await view.reconcile();
  assert.equal(view.counts().detailReads, 2, "An unchanged high-water mark does not spin on a failed detail read");
  view.authority.failure = false;
  view.read().retry(); await view.act(() => {});
  assert.equal(view.counts().detailReads, 3);
  assert.equal(view.read().currentDetail?.change.revision, 2);
  assert.equal(view.read().error, null);
});

test("暂停期间发现的全局通知缺口在恢复准入后仍到达详情owner", async () => {
  const view = await start();
  view.setProjectionExitPaused(true);
  view.authority.detail = detail(2); view.authority.revision = 4; view.emit("B"); await view.act(() => {});
  assert.equal(view.counts().detailReads, 1);
  view.setProjectionExitPaused(false); await view.act(() => {});
  const state = boundary.project!.store.getState().details.selected!;
  assert.deepEqual({ current: view.read().currentDetail?.change.revision ?? null,
    stored: state.value?.change.revision, loading: state.loading, invalidated: state.invalidated, error: state.error },
  { current: 2, stored: 2, loading: false, invalidated: false, error: null });
  assert.equal(view.read().currentDetail?.capabilities.editDraft.status, "notApplicable");
  const count = view.counts().detailReads;
  await view.reconcile();
  assert.equal(view.counts().detailReads, count, "The deferred gap is not replayed after reconciliation");
});

test("全局缺口同时到达原Git事实读取入口，连续跨项目事件仍被过滤", async () => {
  const view = await start(true), before = view.counts().gitReads;
  view.authority.revision = 3; view.emit("B"); await view.act(() => {});
  assert.equal(view.counts().gitReads, before);
  view.authority.revision = 5; view.emit("B"); await view.act(() => {});
  assert.equal(view.counts().gitReads, before + 1);
  assert.equal(boundary.project!.store.getState().git.value?.[0], "r5");
});

test.each(["success", "failure"] as const)("Git导航空隙中的更新在旧读取%s后仍完成对账", async outcome => {
  let resolve!: (value: unknown) => void, reject!: (error: Error) => void;
  const first = new Promise((yes, no) => { resolve = yes; reject = no; });
  const git = (ref: string) => [ref];
  let reads = 0;
  mockIPC(command => {
    if (command === "get_projection_invalidation_revision") return 1;
    assert.equal(command, "inspect_project_git", "Navigation reconciliation only reads Git facts");
    return ++reads === 1 ? first : git("new");
  }, { shouldMockEvents: true });
  const { subscribeProjectionSignals } = await import("../../../apps/desktop/src/actions/subscriptions");
  const { projectScopes } = await import("../../../apps/desktop/src/lib/desktop");
  const { useProjectGit } = await import("../../../apps/desktop/src/features/projects/useProjectGit");
  await new Promise<void>(resolve => { releaseObserver = subscribeProjectionSignals(() => {}, resolve); });
  boundary.project = projectScopes.scope("A");
  const firstView = await renderHook(() => useProjectGit("A"));
  await firstView.act(() => {});
  await firstView.unmount();
  assert.equal(boundary.project.canRelease(), false);
  await emitEvent("sdable-projection-invalidated", { revision: 1, domain: "change", projectId: "A", resourceId: "other" });
  const reentered = await renderHook(() => useProjectGit("A"));
  if (outcome === "success") resolve(git("old")); else reject(new Error("old Git read failed"));
  await reentered.act(() => {});
  assert.equal(reads, 2);
  assert.equal(boundary.project.store.getState().git.value?.[0], "new");
  assert.equal(boundary.project.store.getState().git.error, null);
  await reentered.unmount();
  assert.equal(boundary.project.canRelease(), true);
  await emitEvent("sdable-projection-invalidated", { revision: 2, domain: "change", projectId: "A", resourceId: "other" });
  await reentered.act(() => {});
  assert.equal(reads, 2, "A released reader does not continue querying without consumers");
});

test("可见治理空间在通知缺口后按空间清理旧活动，缺项和未结算提交保留", async () => {
  const { getProjectionSignal } = await import("../../../apps/desktop/src/actions/subscriptions");
  const baseline = getProjectionSignal().revision;
  const authority = { revision: 1 };
  const sessions = ["parent", "child", "missing", "pending"].map(id => agentSessionFixture({
    id, projectId: "A", sessionSpace: "specs", adapter: "codex", status: "connected", parentSessionId: id === "child" ? "parent" : null,
  }));
  let reads = 0;
  mockIPC((command, args) => {
    if (command === "get_projection_invalidation_revision") return baseline + authority.revision;
    assert.equal(command, "get_project_related_projection");
    assert.deepEqual(args, { projectId: "A", domain: "session", sessionSpace: "specs" });
    reads++;
    return { sessions: sessions.filter(session => authority.revision === 1 || session.id !== "missing").map(session => ({
      session, sessionViews: [], eventCount: 1, unreadCount: 0, activeTurn: authority.revision === 1,
    })) };
  }, { shouldMockEvents: true });
  const { useWorkspaceSessionNavigation } = await import("../../../apps/desktop/src/features/projects/useWorkspaceSessionNavigation");
  const { projectScopes } = await import("../../../apps/desktop/src/lib/desktop");
  const { updateSessionData } = await import("../../../apps/desktop/src/state/project/sessionState");
  const scope = projectScopes.scope("A");
  const view = await renderHook(() => useWorkspaceSessionNavigation(scope, "specs", true));
  await view.act(() => {});
  updateSessionData(scope, state => ({ ...state, activeTurns: Object.fromEntries(sessions.map(session => [session.id, {
    sessionId: session.id, streamSessionId: session.id, startedAtMs: 1,
    ...(session.id === "pending" ? { requestedTurnId: "new-submission" } : {}),
  }])) }));
  const isActive = (id: string) => {
    const state = scope.store.getState();
    return sessionIsActive(state.facts.activeSessionIds, Object.values(state.sessions.activeTurns).map(turn => turn.sessionId), id);
  };
  assert.equal(isActive("parent"), true);
  assert.equal(isActive("child"), true);
  const observed: boolean[][] = [];
  releaseObserver = scope.store.subscribe((next, previous) => {
    if (next.facts === previous.facts && next.sessions.activeTurns === previous.sessions.activeTurns) return;
    const local = Object.values(next.sessions.activeTurns).map(turn => turn.sessionId);
    observed.push([sessionIsActive(next.facts.activeSessionIds, local, "parent"), sessionIsActive(next.facts.activeSessionIds, local, "child")]);
  });
  authority.revision = 3;
  await emitEvent("sdable-projection-invalidated", { revision: baseline + 3, domain: "change", projectId: "B", resourceId: "other" });
  await view.act(() => {});
  assert.equal(reads, 2);
  assert.equal(scope.store.getState().facts.projection, null);
  assert.deepEqual(observed, [[false, false]], "Snapshot and local activity settle in one publication");
  assert.equal(isActive("parent"), false);
  assert.equal(isActive("child"), false);
  assert.equal(isActive("missing"), true, "An omitted row does not say the Session stopped");
  assert.equal(isActive("pending"), true, "An unadmitted local submission still owns its request");
  assert.equal(scope.store.getState().sessions.activeTurns.pending?.requestedTurnId, "new-submission");
});
