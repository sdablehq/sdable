import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createElement, type PropsWithChildren } from "react";
import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { getProjectionSignal } from "../../actions/subscriptions";
import { assert, expect } from "vitest";
import { afterEach, beforeEach, test, vi } from "vitest";
import { createProjectScopes } from "../../state/project/projectScopes";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import type { ProjectStore } from "../../state/project/projectStore";
import type { ChangeQueryPage, ChangeListQuery } from "../../types/changeQuery";
import { setProjectionExitPaused } from "../../actions/readAdmission";
import { useChangeQueryPage } from "./useChangeQueryPage";
import { changeQueryKey } from "../../actions/changeQueryRequests";
import { changeQueries } from "../../state/project/changeQueries";

const hooks = vi.hoisted(() => ({
  project: null as ProjectStore | null,
  collection: null as ReturnType<typeof createProjectScopes> | null,
  workspace: null as ReturnType<typeof createWorkspaceStore> | null,
  summaries: async (_project: string, _ids: string[]) => [] as import("../../types/projection").ChangeSummaryProjection[],
  counts: undefined as ((queries: ChangeListQuery[]) => Promise<import("../../types/changeQuery").ChangeCountProjection[]>) | undefined,
  query: (_project: string, _query: ChangeListQuery): Promise<ChangeQueryPage> => Promise.reject(new Error("Unconfigured query")),
}));
vi.mock("../../lib/desktop", () => ({
  projectScopes: { scope: (id: string) => hooks.collection!.scope(id) },
  getChangeQueryMatches: async (project: string, ids: string[], queries: ChangeListQuery[]) => {
    const rows = await hooks.summaries(project, ids);
    return queries.map(query => rows.filter(row => (!query.stage || row.change.stage === query.stage) && (!query.activeOnly || !["Done", "Cancelled"].includes(row.change.stage))).map(row => row.change.id));
  },
  queryChanges: (project: string, query: ChangeListQuery) => hooks.query(project, query),
  queryChangeCounts: (_project: string, queries: ChangeListQuery[]) => hooks.counts ? hooks.counts(queries) : Promise.resolve(queries.map(query => {
    const page = hooks.project?.store.getState().queryPages[changeQueryKey(query)]?.page;
    return { matchedCount: page?.matchedCount ?? 0, totalCount: page?.totalCount ?? 0 };
  })),
  readChangeSummaries: async (_project: string, _ids: string[]) => [] as import("../../types/projection").ChangeSummaryProjection[],
  getProjectionInvalidationRevision: async () => 0,
  getChangeSummarySyncRevisions: async (ids: string[]) => ids.map(projectId => ({ projectId, revision: 0 })),
}));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => hooks.project }));
const projects = new Set<string>();
beforeEach(() => mockIPC(() => undefined, { shouldMockEvents: true }));
afterEach(async () => {
  await cleanup();
  for (const projectId of projects) changeQueries.releaseProject(projectId);
  projects.clear();
  hooks.counts = undefined;
  setProjectionExitPaused(false);
  clearMocks();
  vi.useRealTimers();
});
function board(projectId: string, revision: number, changeId: string | null, overrides: Partial<import("../../actions/boardSummarySubscriptions").BoardSummarySignal> = {}) {
  return emit("sdable-change-summaries-changed", {
    projectId, revision, changeId, membership: true, metadata: false, total: false, previousStage: null, removed: false, unresolved: false, ...overrides,
  });
}

function invalidate(domain: string, projectId: string, resourceId: string | null) {
  return emit("sdable-projection-invalidated", { domain, projectId, resourceId, revision: getProjectionSignal().revision + 1 });
}

test.each(["success", "failure"] as const)("Board observation changes join a complete pending query and recover after %s", async outcome => {
  const projectId = `P:${outcome}`;
  projects.add(projectId);
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId);
  hooks.workspace = createWorkspaceStore();
  const requests: { query: ChangeListQuery; resolve: (page: ChangeQueryPage) => void; reject: (reason: unknown) => void }[] = [];
  hooks.query = (_project, query) => new Promise((resolve, reject) => requests.push({ query, resolve, reject }));
  const current = consumer(projectId);
  await current.render(); await current.act(() => {});
  for (let revision = 2; revision <= 4; revision++) {
    await board(projectId, revision, null, { unresolved: true, total: true, metadata: true });

  }
  await current.act(() => {});
  assert.equal(requests.length, 1, "Board revisions invalidate a query without giving it another physical identity");
  if (outcome === "success") requests[0]!.resolve({ items: [], matchedCount: 1, totalCount: 1, nextCursor: null, version: "1" });
  else requests[0]!.reject(new Error("Old Board page failed"));
  await current.act(() => {});
  assert.equal(requests.length, 2);
  assert.deepEqual(requests[1]!.query, requests[0]!.query);
  const page: ChangeQueryPage = { items: [], matchedCount: 4, totalCount: 4, nextCursor: null, version: "1" };
  requests[1]!.resolve(page); await current.act(() => {});
  assert.equal((await current.render()).page, page);
  assert.equal((await current.render()).error, null);
  assert.equal((await current.render()).loading, false);
  assert.equal((await current.render()).canPaginate, true);
});

function consumer(projectId: string, selection?: { start: string; end: string }, stage: "Draft" | "Done" = "Draft") {
  projects.add(projectId);
  let view: RenderHookResult<ReturnType<typeof useChangeQueryPage>, unknown> | undefined;
  function Wrapper({ children }: PropsWithChildren) {
    return createElement(WorkspaceStoreContext.Provider, { value: hooks.workspace! }, children);
  }
  let act!: RenderHookResult<unknown, unknown>["act"];
  const leave = async () => { await view?.unmount(); view = undefined; };
  async function render() {
    if (view) await view.rerender();
    else view = await renderHook(() => useChangeQueryPage(projectId, { stage, limit: 20 }, selection), { wrapper: Wrapper });
    act = view.act;
    return view.result.current;
  }
  return { leave, render, act(callback: () => unknown) { return act(callback); } };
}

test("dynamic reentry presents retained history, fences its cursor, and retries from a newly evaluated first page", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-02T12:00:00.123Z"));
  const projectId = "P:dynamic";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  const calls: { query: ChangeListQuery; resolve: (page: ChangeQueryPage) => void; reject: (error: Error) => void }[] = [];
  hooks.query = (_project, query) => new Promise((resolve, reject) => calls.push({ query, resolve, reject }));
  const selection = { start: "now-7d", end: "now" };
  let current = consumer(projectId, selection);
  await current.render(); await current.act(() => {});
  const first: ChangeQueryPage = { items: [], matchedCount: 2, totalCount: 2, nextCursor: "history", version: "1" };
  calls[0]!.resolve(first); await current.act(() => {});
  (await current.render()).next(); await current.render(); await current.act(() => {});
  assert.equal(calls[1]!.query.cursor, "history");
  assert.equal(calls[1]!.query.stageEnteredBeforeMs, calls[0]!.query.stageEnteredBeforeMs);
  const history = { ...first, nextCursor: "older", version: "history" };
  calls[1]!.resolve(history); await current.act(() => {}); await current.render(); await current.leave();
  current = consumer(projectId, selection);
  const retained = await current.render();
  assert.equal(retained.page, history);
  assert.equal(retained.updated, true);
  assert.equal(retained.canPaginate, false);
  retained.next(); await current.render(); await current.act(() => {});
  assert.equal(calls[2]!.query.cursor, null);
  calls[2]!.reject(new Error("offline")); await current.act(() => {});
  const failed = await current.render();
  assert.equal(failed.page, history); assert.ok(failed.error); assert.equal(failed.canPaginate, false);
  vi.setSystemTime(new Date("2026-11-02T12:00:01.456Z"));
  failed.retry(); await current.render(); await current.act(() => {});
  assert.equal(calls[3]!.query.cursor, null);
  assert.equal(calls[2]!.query.stageEnteredBeforeMs, new Date("2026-11-02T12:00:00.123Z").getTime() + 1);
  assert.equal(calls[3]!.query.stageEnteredBeforeMs, new Date("2026-11-02T12:00:01.456Z").getTime() + 1);
  calls[3]!.resolve(first); await current.act(() => {});
  assert.equal((await current.render()).page, first);
  assert.equal((await current.render()).canPaginate, true);
});

test("unrelated domain signals leave the visible Board window and request count unchanged", async () => {
  const projectId = "P:domains";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  const calls: ChangeListQuery[] = [];
  hooks.query = async (_project, query) => { calls.push(query); return { items: [], matchedCount: 0, totalCount: 0, nextCursor: null, version: "1" }; };
  const current = consumer(projectId, { start: "now-7d", end: "now" });
  await current.render(); await current.act(() => {}); await current.render();
  for (const domain of ["session", "preview", "behavior"]) {
    await invalidate(domain, projectId, null);
    await current.render(); await current.act(() => {});
  }
  assert.equal(calls.length, 1);
  assert.equal((await current.render()).canPaginate, true);
});

test("fixed range reentry preserves its history cursor and Change invalidation returns to that same fixed first page", async () => {
  const projectId = "P:fixed";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  const calls: ChangeListQuery[] = [];
  hooks.query = async (_project, query) => { calls.push(query); return { items: [], matchedCount: 1, totalCount: 1, nextCursor: "history", version: "1" }; };
  const selection = { start: "2026-10-01T00:00:00", end: "2026-11-01T00:00:00" };
  let current = consumer(projectId, selection);
  await current.render(); await current.act(() => {});
  (await current.render()).next(); await current.render(); await current.act(() => {}); await current.render(); await current.leave();
  current = consumer(projectId, selection);
  assert.ok((await current.render()).page); await current.render(); await current.act(() => {});
  assert.equal(calls[2]!.cursor, "history");
  await invalidate("change", projectId, null);
  await board(projectId, 100, null, { unresolved: true, total: true, metadata: true });
  await vi.waitUntil(async () => calls.length >= 4);
  await current.render();
  assert.equal(calls[3]!.cursor, null);
  for (const query of calls) {
    assert.equal(query.stageEnteredFromMs, calls[0]!.stageEnteredFromMs);
    assert.equal(query.stageEnteredBeforeMs, calls[0]!.stageEnteredBeforeMs);
  }
});

test("readAdmission pauses new visible reads and only resumes still mounted consumers", async () => {
  const projectId = "P:admission";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  let calls = 0;
  hooks.query = async () => { calls++; return { items: [], matchedCount: 0, totalCount: 0, nextCursor: null, version: "1" }; };
  setProjectionExitPaused(true);
  const current = consumer(projectId, { start: "now-7d", end: "now" });
  await current.render(); await current.act(() => {});
  assert.equal(calls, 0);
  setProjectionExitPaused(false); await current.act(() => {}); await current.render();
  assert.equal(calls, 1);
  setProjectionExitPaused(true);
  await board(projectId, 20, null, { unresolved: true, total: true, metadata: true });
  await current.render(); await current.act(() => {}); assert.equal(calls, 1);
  await current.leave();
  setProjectionExitPaused(false); await current.act(() => {}); assert.equal(calls, 1);
});

test("resource summary failure keeps a dynamic visible page readable and explicit retry recovers its Stage migration", async () => {
  const projectId = "P:resource-retry";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  let moved = false, fails = true, identityReads = 0;
  const original = { change: { id: "c", stage: "Draft" } } as import("../../types/projection").ChangeSummaryProjection;
  const requests: ChangeListQuery[] = [];
  hooks.query = async (_project, query) => {
    requests.push(query); return { items: moved ? [] : [original], matchedCount: moved ? 0 : 1, totalCount: moved ? 0 : 1, nextCursor: "history", version: "1" };
  };
  hooks.summaries = async () => { identityReads++; if (fails) throw new Error("resource offline"); return [{ change: { id: "c", stage: "Done" } } as typeof original]; };
  const current = consumer(projectId, { start: "now-7d", end: "now" });
  await current.render(); await current.act(() => {}); const first = (await current.render()).page;
  await invalidate("change", projectId, "c");
  await board(projectId, 70, "c");
  changeQueries.invalidate(projectId, "c", 71);
  await expect(changeQueries.reconcileResources(projectId)).rejects.toThrow();
  await vi.waitUntil(async () => (await current.render()).error != null);
  const failed = await current.render();
  assert.deepEqual(failed.page, first); assert.ok(failed.error); assert.equal(failed.canPaginate, false);
  assert.equal(requests.length, 1);
  fails = false; moved = true;
  failed.retry(); await current.render(); await current.act(() => {}); await current.render(); await current.act(() => {});
  assert.ok(identityReads >= 2);
  assert.equal(requests.length, 2, "Identity retry cannot query its retired numeric window before the new Stage is known");
  assert.equal((await current.render()).page!.matchedCount, 0);
  assert.equal((await current.render()).error, null);
  assert.equal((await current.render()).canPaginate, true);
});

test("an identity failure stays with the retained source query and recovers on source reentry", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-02T10:00:00Z"));
  const projectId = "P:retained-source";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  const item = { change: { id: "c", stage: "Draft" } } as import("../../types/projection").ChangeSummaryProjection;
  let moved = false, fails = true;
  hooks.query = async (_project, query) => {
    const items = (!moved && query.stage === "Draft") || (moved && query.stage === "Done") ? [item] : [];
    return { items, matchedCount: items.length, totalCount: items.length, nextCursor: null, version: "1" };
  };
  hooks.summaries = async () => { if (fails) throw new Error("identity unavailable"); return [{ change: { id: "c", stage: "Done" } } as typeof item]; };
  const selection = { start: "now-7d", end: "now" };
  const source = consumer(projectId, selection);
  await source.render(); await source.act(() => {}); await source.render(); await source.leave();
  const target = consumer(projectId, selection, "Done");
  await vi.waitUntil(async () => (await target.render()).canPaginate);
  await invalidate("change", projectId, "c");
  await board(projectId, 80, "c");
  changeQueries.invalidate(projectId, "c", 81);
  await target.act(() => {});
  await vi.waitUntil(async () => (await target.render()).canPaginate);
  assert.equal((await target.render()).error, null);
  assert.equal((await target.render()).canPaginate, true);
  vi.advanceTimersByTime(1000);
  const returning = consumer(projectId, selection);
  await vi.waitUntil(async () => (await returning.render()).error != null);
  const failed = await returning.render(); assert.ok(failed.error); assert.equal(failed.canPaginate, false);
  fails = false; moved = true;
  failed.retry(); await returning.render(); await returning.act(() => {}); await returning.render(); await target.render(); await target.act(() => {});
  assert.equal((await target.render()).error, null);
  assert.equal((await target.render()).page!.matchedCount, 1);
});

test("off-page deletion automatically resets a dynamic history window", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-02T10:00:00Z"));
  const projectId = "P:metadata-cursor";
  hooks.collection = createProjectScopes();
  hooks.project = hooks.collection.scope(projectId); hooks.workspace = createWorkspaceStore();
  let count = 2, reads = 0;
  const item = { change: { id: "visible", stage: "Draft" } } as import("../../types/projection").ChangeSummaryProjection;
  hooks.query = async () => { reads++; return { items: [item], matchedCount: count, totalCount: count, nextCursor: "history", version: String(count) }; };
  hooks.summaries = async () => [];
  hooks.counts = async queries => queries.map(() => ({ matchedCount: count, totalCount: count }));
  const current = consumer(projectId, { start: "now-7d", end: "now" });
  await current.render(); await current.act(() => {});
  (await current.render()).next(); await current.render(); await current.act(() => {});
  assert.equal((await current.render()).hasPrevious, true);
  vi.advanceTimersByTime(1000);
  count = 1;
  await invalidate("change", projectId, "off-page");
  await board(projectId, 90, "off-page", { total: true, metadata: true });
  await vi.waitUntil(async () => reads === 3);
  await current.render(); await current.act(() => {});
  const refreshed = await current.render();
  assert.equal(refreshed.page!.matchedCount, 1);
  assert.equal(refreshed.hasPrevious, false);
  assert.equal(refreshed.canPaginate, true);
  assert.equal(reads, 3);
});
