import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests";
import { createProjectStore } from "../state/project/projectStore";
import type { ChangeListQuery, ChangeQueryPage } from "../types/changeQuery";
import type { ChangeSummaryProjection } from "../types/projection";

const page = (id = "c"): ChangeQueryPage => ({ items: [{ change: { id } } as ChangeSummaryProjection], matchedCount: 1, totalCount: 1, nextCursor: "next", version: "1" });
afterEach(() => vi.useRealTimers());

test("Board retains a first page and latest history only, then releases idle pages without business commands", async () => {
  vi.useFakeTimers();
  const project = createProjectStore("P");
  let reads = 0;
  const cache = new ChangeQueryRequests(async () => { reads++; return page(); }, () => project, undefined, 1000);
  const visit = async (cursor: string | null) => {
    const query = { stage: "Draft" as const, limit: 20, cursor }, key = changeQueryKey(query);
    const leave = cache.retain(project, key, { identity: "Draft/7d", query });
    await cache.read("P", query, 0);
    return leave;
  };
  let leave = await visit(null); leave();
  assert.equal(Object.keys(project.store.getState().queryPages).length, 1);
  assert.ok(cache.retained(project, "Draft/7d"));
  for (let n = 1; n <= 20; n++) { leave = await visit(String(n)); leave(); }
  assert.equal(Object.keys(project.store.getState().queryPages).length, 2);
  assert.equal(reads, 21, "Each explicit visit reads one page; nextCursor is never followed automatically");
  assert.equal(project.canRelease(), true);
  await vi.advanceTimersByTimeAsync(1000);
  assert.deepEqual(project.store.getState().queryPages, {});
  assert.equal(cache.retained(project, "Draft/7d"), null);
});

test("Board summary invalidation is project/resource scoped, has no idle read and does not extend TTL", async () => {
  vi.useFakeTimers();
  const project = createProjectStore("P");
  let notify: (signal: { projectId: string; revision: number; changeId: string | null; membership: boolean; metadata: boolean; total: boolean; previousStage: string | null; removed: boolean; unresolved: boolean }) => void = () => {};
  let reads = 0, stopped = 0;
  const cache = new ChangeQueryRequests(async (_p, q) => { reads++; return page(q.stage); }, () => project,
    callback => { notify = callback; return () => { stopped++; }; }, 1000);
  const seen: number[] = [];
  for (const stage of ["Draft", "Running"] as const) {
    const query = { stage, limit: 20 }, key = changeQueryKey(query);
    const leave = cache.retain(project, key, { identity: stage, query }, sequence => seen.push(sequence));
    await cache.read("P", query, 0);
    if (stage === "Running") leave();
  }
  notify({ projectId: "other", revision: 1, changeId: null, membership: true, metadata: true, total: true, previousStage: null, removed: false, unresolved: true });
  notify({ projectId: "P", revision: 1, changeId: "Running", membership: true, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
  assert.deepEqual(seen, [], "a retained page without consumers is not read");
  notify({ projectId: "P", revision: 2, changeId: "Draft", membership: true, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
  assert.deepEqual(seen, [2], "only the affected visible query is invalidated");
  await vi.advanceTimersByTimeAsync(900);
  notify({ projectId: "P", revision: 5, changeId: null, membership: true, metadata: true, total: true, previousStage: null, removed: false, unresolved: true });
  assert.deepEqual(seen, [2, 3], "an unknown identity recovers only the visible bounded page");
  await vi.advanceTimersByTimeAsync(100);
  assert.equal(Object.keys(project.store.getState().queryPages).length, 1);
  assert.equal(reads, 2);
  cache.releaseProject("P");
  assert.equal(stopped, 1);
});

test("project release fences late completions and permits a new independent request", async () => {
  const project = createProjectStore("P");
  const calls: ((value: ChangeQueryPage) => void)[] = [];
  const cache = new ChangeQueryRequests(() => new Promise(resolve => calls.push(resolve)), () => project);
  const query = { stage: "Draft" as const, limit: 20 }, key = changeQueryKey(query);
  const leave = cache.retain(project, key, { identity: "Draft", query });
  const old = cache.read("P", query, 0);
  await vi.waitUntil(() => calls.length === 1);
  cache.releaseProject("P");
  const leaveNew = cache.retain(project, key, { identity: "Draft", query });
  const fresh = cache.read("P", query, 0);
  await vi.waitUntil(() => calls.length === 2);
  calls[0]!(page("old")); await old;
  assert.equal(project.store.getState().queryPages[key]!.page, null);
  calls[1]!(page("new")); await fresh;
  assert.equal(project.store.getState().queryPages[key]!.page!.items[0]!.change.id, "new");
  leave(); leaveNew(); cache.releaseProject("P");
});

test("a failed new numeric range keeps the prior logical page readable while each range remains independent", async () => {
  const project = createProjectStore("P");
  const cache = new ChangeQueryRequests(async (_p, q) => { if (q.stageEnteredBeforeMs === 200) throw Error("offline"); return page(); }, () => project);
  const query: ChangeListQuery = { stage: "Draft", limit: 20, stageEnteredBeforeMs: 100 };
  const key = changeQueryKey(query), leave = cache.retain(project, key, { identity: "Draft/now", query });
  await cache.read("P", query, 0); leave();
  const fallback = cache.retained(project, "Draft/now")!;
  const leaveFallback = cache.retain(project, fallback);
  const next = { ...query, stageEnteredBeforeMs: 200 }, nextKey = changeQueryKey(next);
  const leaveNext = cache.retain(project, nextKey, { identity: "Draft/now", query: next });
  await assert.rejects(cache.read("P", next, 0), /offline/);
  assert.ok(project.store.getState().queryPages[fallback]!.page);
  assert.equal(project.store.getState().queryPages[nextKey]!.page, null);
  leaveFallback(); leaveNext(); cache.releaseProject("P");
});
