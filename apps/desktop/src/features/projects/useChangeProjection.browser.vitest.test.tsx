import { assert } from "vitest";
import { cleanup, renderHook } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { afterAll, afterEach, beforeAll, beforeEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import { getProjectionSignal, VISIBILITY_RECONCILE_DEBOUNCE_MS, type ProjectionSignal } from "../../actions/subscriptions";
import type { ChangeProjection } from "../../types/projection";
import { agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { useChangeProjection } from "./useChangeProjection";

const hooks = vi.hoisted(() => ({
  projects: new Map<string, ProjectStore>(),
}));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: (id: string) => hooks.projects.get(id) }));
beforeEach(() => { vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] }); localStorage.setItem("sdable.locale", "zh-CN"); });
afterEach(async () => {
  await cleanup();
  hooks.projects.clear(); vi.unstubAllGlobals(); vi.useRealTimers();
});

function consumer(project: ProjectStore, visible = true) {
  hooks.projects.set(project.projectId, project);
  return renderHook(() => useChangeProjection(project.projectId, "change", null, 0, visible));
}

type PendingRead = { resolve: (value: ChangeProjection) => void; reject: (error: Error) => void };
let requests: PendingRead[] = [];

beforeAll(() => {
  mockIPC((command, args) => {
    if (command === "get_projection_invalidation_revision") return getProjectionSignal().revision;
    assert.deepEqual(args, { projectId: "project", changeId: "change" });
    assert.equal(command, "get_change_projection", "Navigation and recovery only read Host facts");
    return new Promise<ChangeProjection>((resolve, reject) => requests.push({ resolve, reject }));
  }, { shouldMockEvents: true });
});
afterAll(clearMocks);

function hostReads() {
  requests = [];
  return requests;
}
function detail(revision: number, allowed = true): ChangeProjection {
  const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  return { ...runtime, change: changeFixture({ id: "change", projectId: "project", stage: "Draft", revision }),
    capabilities: { ...runtime.capabilities, editDraft: allowed ? { status: "allowed" } : { status: "notApplicable" } } };
}
async function notify(patch: Partial<ProjectionSignal> = {}) {
  await emit("sdable-projection-invalidated", {
    revision: getProjectionSignal().revision + 1, domain: "change",
    projectId: "project", resourceId: "change", ...patch,
  });
}

test.each(["success", "failure"] as const)("详情在途卸载间隙收到通知，旧%s结算后只补读一次且不能恢复旧能力", async outcome => {
  const project = createProjectStore("project"), requests = hostReads(), first = await consumer(project);

  await first.unmount();
  assert.equal(project.canRelease(), false);
  await notify(); await notify();
  const reentered = await consumer(project);

  assert.equal(requests.length, 1, "Reentry joins the physical request");
  if (outcome === "success") requests[0]!.resolve(detail(1));
  else requests[0]!.reject(new Error("Obsolete detail read failed"));
  await first.act(async () => {});
  assert.equal(requests.length, 2, "Updates received after unmount require one shared reconciliation");
  assert.equal(reentered.result.current.currentDetail, null, "The obsolete settlement cannot grant current capability");
  requests[1]!.resolve(detail(2, false)); await first.act(async () => {});
  assert.equal(reentered.result.current.currentDetail?.change.revision, 2);
  assert.equal(reentered.result.current.currentDetail?.capabilities.editDraft.status, "notApplicable");
  assert.equal(reentered.result.current.error, null);
  assert.equal(requests.length, 2);
  await reentered.unmount();
  assert.equal(project.canRelease(), false);
  vi.advanceTimersByTime(30 * 60 * 1000);
  assert.equal(project.canRelease(), true);
  assert.deepEqual(project.store.getState().details, {});
});

test("没有通知的详情卸载重入共享原请求，不制造额外刷新", async () => {
  const project = createProjectStore("project"), requests = hostReads(), first = await consumer(project);
  await first.unmount();
  const reentered = await consumer(project);

  assert.equal(requests.length, 1);
  requests[0]!.resolve(detail(1)); await first.act(async () => {});
  assert.equal(reentered.result.current.currentDetail?.change.revision, 1);
  assert.equal(requests.length, 1);
});

test.each(["success", "failure"] as const)("收到间隙通知后无人重入，详情%s结算只释放订阅与缓存", async outcome => {
  const project = createProjectStore("project"), requests = hostReads(), first = await consumer(project);
  await first.unmount(); await notify();
  assert.equal(project.canRelease(), false);
  if (outcome === "success") requests[0]!.resolve(detail(1));
  else requests[0]!.reject(new Error("Departed detail failed"));
  await first.act(async () => {});
  assert.equal(requests.length, 1, "A departed consumer cannot schedule reconciliation");
  assert.equal(project.canRelease(), false);
  vi.advanceTimersByTime(30 * 60 * 1000);
  assert.equal(project.canRelease(), true);
  assert.deepEqual(project.store.getState().details, {});
  await notify(); await first.act(async () => {});
  assert.equal(requests.length, 1, "Released subscriptions do not recreate requests");
  const reentered = await consumer(project);

  assert.equal(requests.length, 2);
  requests[1]!.resolve(detail(2, false)); await first.act(async () => {});
  assert.equal(reentered.result.current.currentDetail?.change.revision, 2);
});

test("详情共享材料失效订阅，过滤会话和轮次活动并响应正式变更与全局对账", async () => {
  const project = createProjectStore("project"), requests = hostReads();
  const session = agentSessionFixture({ id: "session", projectId: "project", adapter: "codex", status: "connected",
    subject: { kind: "change", changeId: "change" } });
  project.store.setState(state => ({ facts: { ...state.facts, sessions: [session] } }));
  const first = await consumer(project), second = await consumer(project);
  assert.equal(requests.length, 1);
  requests[0]!.resolve(detail(1)); await first.act(async () => {});
  await notify({ projectId: "other-project" }); await notify({ resourceId: "other-change" });
  await notify({ resourceId: "unknown-session" });
  await first.act(async () => {});
  assert.equal(requests.length, 1);
  await first.unmount();
  await notify({ resourceId: "session", domain: "session" });
  await notify({ domain: "session" });
  await notify({ coordinatorOnly: true });
  await notify({ coordinatorOnly: true, workRoundSummary: { summary: null } });
  await first.act(async () => {});
  assert.equal(requests.length, 1);
  assert.equal(second.result.current.currentDetail?.change.revision, 1);
  await notify();
  await first.act(async () => {});
  assert.equal(requests.length, 2);
  assert.equal(second.result.current.currentDetail, null);
  requests[1]!.resolve(detail(2, false)); await first.act(async () => {});
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.advanceTimersByTimeAsync(VISIBILITY_RECONCILE_DEBOUNCE_MS);
  await first.act(async () => {});
  assert.equal(requests.length, 3);
  requests[2]!.resolve(detail(3, false)); await first.act(async () => {});
  assert.equal(second.result.current.currentDetail?.change.revision, 3);
  await second.unmount();
  vi.advanceTimersByTime(30 * 60 * 1000);
});

test("Board view neither retains nor reads the selected Change detail", async () => {
  const project = createProjectStore("project"), requests = hostReads(), hidden = await consumer(project, false);

  assert.equal(requests.length, 0, "A hidden detail does not read Host facts");
  assert.equal(project.hasChangeDemand("change"), false, "Board cards do not consume detail");
  const shown = await consumer(project, true);

  assert.equal(requests.length, 1, "Opening the detail starts one shared read");
  requests[0]!.resolve(detail(1)); await hidden.act(async () => {});
  assert.equal(shown.result.current.currentDetail?.change.revision, 1);
  await shown.unmount();
  assert.equal(project.canRelease(), false);
  vi.advanceTimersByTime(30 * 60 * 1000);
  assert.equal(project.canRelease(), true, "Idle time starts after the actual consumer leaves");
});
