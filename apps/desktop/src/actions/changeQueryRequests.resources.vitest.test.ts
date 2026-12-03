import { setImmediate as settle } from "node:timers/promises";
import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests";
import { createProjectStore } from "../state/project/projectStore";
import { setProjectionExitPaused } from "./readAdmission";
import type { ChangeStage } from "../types/change";
import type { ChangeSummaryProjection } from "../types/projection";
import type { ChangeListQuery, ChangeQueryPage } from "../types/changeQuery";

const summary = (id: string, stage: ChangeStage) => ({ change: { id, stage } } as ChangeSummaryProjection);
const page = (items: ChangeSummaryProjection[]): ChangeQueryPage => ({ items, matchedCount: items.length, totalCount: items.length, nextCursor: "history", version: "1" });
afterEach(() => setProjectionExitPaused(false));

function setup(reader: (projectId: string, ids: string[]) => Promise<ChangeSummaryProjection[]>) {
  const owner = createProjectStore("P"), reads: ChangeListQuery[] = [];
  let facts = [summary("c", "Draft")];
  const cache = new ChangeQueryRequests(async (_p, query) => {
    reads.push(query); return page(facts.filter(item => item.change.stage === query.stage));
  }, () => owner, undefined, undefined, async (projectId, ids, queries) => {
    const rows = await reader(projectId, ids);
    return queries.map(query => rows.filter(row => (!query.stage || row.change.stage === query.stage) && (!query.activeOnly || !["Done", "Cancelled"].includes(row.change.stage)) && (!query.excludeStage || row.change.stage !== query.excludeStage)).map(row => row.change.id));
  });
  const stops: (() => void)[] = [], refreshes: Promise<unknown>[] = [];
  return {
    cache, owner, reads,
    replace(value: ChangeSummaryProjection[]) { facts = value; },
    async retain(stage: ChangeStage, visible = true, cursor: string | null = null) {
      const query = { stage, limit: 20, cursor }, key = changeQueryKey(query);
      const stop = cache.retain(owner, key, { identity: stage, query }, visible ? sequence => {
        refreshes.push(cache.reconcileResources("P").then(() => cache.read("P", { ...query, cursor: null }, sequence)));
      } : undefined);
      if (visible) stops.push(stop);
      await cache.read("P", query, 0);
      if (!visible) stop();
      return key;
    },
    async refreshed() { await vi.waitUntil(() => refreshes.length > 0); await Promise.all(refreshes.splice(0)); },
    close() { cache.releaseProject("P"); for (const stop of stops) stop(); },
  };
}

test.each(["Running", "Done", "Cancelled"] as const)("a resource migration to %s refreshes old/new columns and their counts, leaving other columns intact", async stage => {
  const identityCalls: string[][] = [];
  const h = setup(async (_p, ids) => { identityCalls.push(ids); return [summary("c", stage)]; });
  try {
    const draft = await h.retain("Draft"), target = await h.retain(stage), unrelated = await h.retain("Ready");
    const original = h.owner.store.getState().queryPages[unrelated];
    h.replace([summary("c", stage)]);
    h.cache.invalidate("P", "c", 10); h.cache.invalidate("P", "c", 11);
    assert.equal(h.cache.isStale(h.owner, draft), true);
    await h.refreshed();
    assert.deepEqual(identityCalls, [["c"]]);
    assert.equal(h.owner.store.getState().queryPages[draft]!.page!.matchedCount, 0);
    assert.equal(h.owner.store.getState().queryPages[target]!.page!.matchedCount, 1);
    assert.equal(h.owner.store.getState().queryPages[target]!.page!.items[0]!.change.id, "c");
    assert.equal(h.owner.store.getState().queryPages[unrelated], original);
    assert.deepEqual(h.reads.slice(3).map(query => query.stage).sort(), ["Draft", stage].sort());
  } finally { h.close(); }
});

test("missing identity means deletion; it does not infer a terminal Stage from Rail absence", async () => {
  const h = setup(async () => []);
  try {
    const draft = await h.retain("Draft"), done = await h.retain("Done");
    const original = h.owner.store.getState().queryPages[done];
    h.replace([]); h.cache.invalidate("P", "c", 10); await h.refreshed();
    assert.equal(h.owner.store.getState().queryPages[draft]!.page!.items.length, 0);
    assert.equal(h.owner.store.getState().queryPages[done], original);
    assert.deepEqual(h.reads.slice(2).map(query => query.stage), ["Draft"]);
  } finally { h.close(); }
});

test("identity failure preserves original pages and error; explicit retry completes migration", async () => {
  const error = new Error("summary read offline"); let fails = true, identityCalls = 0;
  const h = setup(async () => { identityCalls++; if (fails) throw error; return [summary("c", "Running")]; });
  try {
    const draft = await h.retain("Draft"), running = await h.retain("Running");
    const original = h.owner.store.getState().queryPages[draft]!.page;
    h.cache.invalidate("P", "c", 10); await vi.waitUntil(() => h.owner.store.getState().queryPages[draft]?.error === error);
    assert.equal(h.owner.store.getState().queryPages[draft]!.page, original);
    assert.equal(h.owner.store.getState().queryPages[draft]!.error, error);
    assert.equal(h.cache.isStale(h.owner, draft), true);
    assert.equal(h.reads.length, 2);
    await settle(); assert.equal(identityCalls, 1, "Failure cannot spin an automatic retry loop");
    fails = false; h.replace([summary("c", "Running")]);
    await h.cache.reconcileResources("P"); await h.refreshed();
    assert.equal(identityCalls, 2);
    assert.equal(h.owner.store.getState().queryPages[draft]!.error, null);
    assert.equal(h.owner.store.getState().queryPages[draft]!.page!.matchedCount, 0);
    assert.equal(h.owner.store.getState().queryPages[running]!.page!.matchedCount, 1);
  } finally { h.close(); }
});

test("identity batches are bounded and retained-only pages never trigger hidden page reads", async () => {
  const calls: string[][] = [];
  const h = setup(async (_p, ids) => { calls.push(ids); return ids.map(id => summary(id, "Running")); });
  try {
    const running = await h.retain("Running", false);
    for (let n = 0; n < 205; n++) h.cache.invalidate("P", String(n), n + 1);
    await h.cache.reconcileResources("P");
    assert.equal(calls.length, 0, "No consumer means no identity I/O");
    const leave = h.cache.retain(h.owner, running);
    await h.cache.reconcileResources("P");
    assert.deepEqual(calls.map(ids => ids.length), [100, 100, 5]);
    leave();
    assert.equal(h.reads.length, 1);
    assert.equal(h.cache.isStale(h.owner, running), true);
    h.cache.invalidate("unretained", "c", 999); await settle();
    assert.equal(calls.length, 3);
  } finally { h.close(); }
});

test("readAdmission defers identity reads and project release fences an in-flight identity result", async () => {
  let calls = 0, resolve: (value: ChangeSummaryProjection[]) => void = () => {};
  const h = setup(async () => { calls++; return new Promise(done => { resolve = done; }); });
  try {
    await h.retain("Draft"); await h.retain("Running");
    setProjectionExitPaused(true); h.cache.invalidate("P", "c", 10); await settle();
    assert.equal(calls, 0);
    setProjectionExitPaused(false); await vi.waitUntil(() => calls >= 1); assert.equal(calls, 1);
    h.cache.releaseProject("P"); resolve([summary("c", "Running")]); await settle();
    assert.deepEqual(h.owner.store.getState().queryPages, {});
    assert.equal(h.reads.length, 2);
  } finally { h.close(); }
});

test("a newer resource update retires its older identity result before choosing a destination Stage", async () => {
  const requests: ((value: ChangeSummaryProjection[]) => void)[] = [];
  const h = setup(async () => new Promise(resolve => requests.push(resolve)));
  try {
    const draft = await h.retain("Draft"), running = await h.retain("Running"), done = await h.retain("Done");
    const untouched = h.owner.store.getState().queryPages[running];
    h.cache.invalidate("P", "c", 10); await vi.waitUntil(() => requests.length >= 1);
    h.cache.invalidate("P", "c", 11);
    requests[0]!([summary("c", "Running")]); await vi.waitUntil(() => requests.length >= 2);
    assert.equal(requests.length, 2);
    h.replace([summary("c", "Done")]); requests[1]!([summary("c", "Done")]); await h.refreshed();
    assert.equal(h.owner.store.getState().queryPages[draft]!.page!.matchedCount, 0);
    assert.equal(h.owner.store.getState().queryPages[done]!.page!.matchedCount, 1);
    assert.equal(h.owner.store.getState().queryPages[running], untouched);
  } finally { h.close(); }
});

test("a resource that was outside retained pages can enter a retained Stage without reading unrelated columns", async () => {
  const h = setup(async () => [summary("new", "Running")]);
  try {
    const draft = await h.retain("Draft"), running = await h.retain("Running");
    const untouched = h.owner.store.getState().queryPages[draft];
    h.replace([summary("c", "Draft"), summary("new", "Running")]);
    h.cache.invalidate("P", "new", 8); await h.refreshed();
    assert.equal(h.owner.store.getState().queryPages[running]!.page!.matchedCount, 1);
    assert.equal(h.owner.store.getState().queryPages[draft], untouched);
  } finally { h.close(); }
});

test("a retained destination history cursor is invalidated without querying that hidden page", async () => {
  const h = setup(async () => [summary("c", "Running")]);
  try {
    await h.retain("Draft", false);
    const history = await h.retain("Running", false, "history");
    h.cache.invalidate("P", "c", 10);
    const visible = h.cache.retain(h.owner, history);
    await h.cache.reconcileResources("P");
    visible();
    assert.equal(h.reads.length, 2);
    assert.equal(h.cache.isStale(h.owner, history), true);
    const seen: number[] = [];
    const leave = h.cache.retain(h.owner, history, undefined, sequence => seen.push(sequence));
    assert.deepEqual(seen, [10], "Reentry learns that its retained history must return to a first page");
    leave();
  } finally { h.close(); }
});

test("resource errors and reconciliation use the complete query identity within one Stage", async () => {
  const owner = createProjectStore("P"), error = new Error("source identity unavailable");
  let fails = true;
  const cache = new ChangeQueryRequests(async (_p, q) => page(q.stageEnteredFromMs === 1 ? [summary("c", "Draft")] : []),
    () => owner, undefined, undefined, async (_p, _ids, queries) => { if (fails) throw error; return queries.map(query => query.stageEnteredFromMs === 1 ? ["c"] : []); });
  const source = { stage: "Draft" as const, stageEnteredFromMs: 1, stageEnteredBeforeMs: 2, limit: 20 };
  const unrelated = { ...source, stageEnteredFromMs: 3, stageEnteredBeforeMs: 4, cursor: "history", limit: 10 };
  const sourceKey = changeQueryKey(source), unrelatedKey = changeQueryKey(unrelated);
  const releases = [cache.retain(owner, sourceKey, { identity: "source", query: source }),
    cache.retain(owner, unrelatedKey, { identity: "other", query: unrelated })];
  try {
    await cache.read("P", source, 0); await cache.read("P", unrelated, 0);
    const original = owner.store.getState().queryPages[unrelatedKey];
    cache.invalidate("P", "c", 12);
    await cache.reconcileResources("P", unrelatedKey);
    assert.equal(cache.resourceError(owner, unrelatedKey), null);
    assert.equal(cache.isStale(owner, unrelatedKey), false);
    assert.equal(cache.resourceError(owner, sourceKey), error);
    await assert.rejects(cache.reconcileResources("P", sourceKey), e => e === error);
    assert.equal(owner.store.getState().queryPages[unrelatedKey], original);
    fails = false; await cache.reconcileResources("P", sourceKey);
    assert.equal(cache.resourceError(owner, sourceKey), null);
    assert.equal(owner.store.getState().queryPages[unrelatedKey]?.page, original?.page);
  } finally { cache.releaseProject("P"); releases.forEach(release => release()); }
});

test("explicit retry waits for an older failing membership read before starting a fresh read", async () => {
  let reject!: (error: Error) => void;
  let calls = 0;
  const h = setup(async () => {
    calls++;
    return calls === 1 ? new Promise((_resolve, fail) => { reject = fail; }) : [summary("c", "Draft")];
  });
  try {
    const key = await h.retain("Draft");
    h.cache.invalidate("P", "c", 50);
    await vi.waitUntil(() => calls >= 1);
    const retry = h.cache.reconcileResources("P", key, true);
    assert.equal(calls, 1, "retry must not run in parallel with its older attempt");
    reject(new Error("older read failed"));
    await retry;
    assert.equal(calls, 2);
    assert.equal(h.cache.resourceError(h.owner, key), null);
    await h.refreshed();
  } finally { h.close(); }
});
