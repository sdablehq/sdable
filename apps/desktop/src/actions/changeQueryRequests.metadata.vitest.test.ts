import { setImmediate as settle } from "node:timers/promises";
import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests";
import { createProjectStore } from "../state/project/projectStore";
import { setProjectionExitPaused } from "./readAdmission";
import type { ChangeListQuery, ChangeCountProjection } from "../types/changeQuery";
import type { ChangeSummaryProjection } from "../types/projection";

const summary = (id: string, stage: string) => ({ change: { id, stage } } as ChangeSummaryProjection);
afterEach(() => setProjectionExitPaused(false));

function fixture() {
  const owner = createProjectStore("P");
  let facts = [summary("d1", "Draft"), summary("off-page", "Draft"), summary("r1", "Running"), summary("stop", "Running")];
  let failure: unknown = null;
  let delayed: (() => Promise<ChangeCountProjection[]>) | null = null;
  const reads: ChangeListQuery[] = [], batches: ChangeListQuery[][] = [], identities: string[][] = [];
  const selected = (q: ChangeListQuery) => facts.filter(p => (!q.stage || p.change.stage === q.stage) && (!q.activeOnly || !["Done", "Cancelled"].includes(p.change.stage)));
  const counts = (queries: ChangeListQuery[]) => queries.map(q => ({ matchedCount: selected(q).length, totalCount: selected(q).length,
    ...(q.stage === "Running" ? { hasStoppableChanges: selected(q).some(p => p.change.id === "stop") } : {}) }));
  const cache = new ChangeQueryRequests(async (_id, query) => {
    reads.push(query);
    return { items: selected(query).slice(0, 1), nextCursor: "unchanged-position", version: "v", ...counts([query])[0]! };
  }, () => owner, undefined, undefined, async (_id, ids, queries) => {
    identities.push(ids); return queries.map(query => selected(query).filter(p => ids.includes(p.change.id)).map(p => p.change.id));
  }, async (_id, queries) => {
    batches.push(queries);
    if (failure) throw failure;
    return delayed ? delayed() : counts(queries);
  });
  const releases: (() => void)[] = [];
  const refreshes: Promise<unknown>[] = [];
  return { owner, cache, reads, batches, identities,
    replace: (value: ChangeSummaryProjection[]) => { facts = value; },
    fail: (value: unknown) => { failure = value; },
    delay: (value: () => Promise<ChangeCountProjection[]>) => { delayed = value; },
    async mount(query: ChangeListQuery, retained = true) {
      const key = changeQueryKey(query);
      releases.push(cache.retain(owner, key, retained ? { identity: key, query } : undefined,
        sequence => { refreshes.push(cache.read("P", { ...query, cursor: null }, sequence)); }));
      await cache.read("P", query, 0);
      return key;
    },
    state(key: string) { return owner.store.getState().queryPages[key]!; },
    async reconcile() { await cache.reconcileResources("P");  await Promise.all(refreshes.splice(0)); },
    unmount() { releases.splice(0).forEach(release => release()); },
    close() { cache.releaseProject("P"); releases.splice(0).forEach(release => release()); },
  };
}

test("off-page migration refreshes old and new columns; activeOnly Rail retains query identity", async () => {
  const h = fixture();
  try {
    const draft = await h.mount({ stage: "Draft", limit: 1 });
    const running = await h.mount({ stage: "Running", limit: 1 });
    const rail = await h.mount({ activeOnly: true, limit: 1 }, false);
    h.replace([summary("d1", "Draft"), summary("off-page", "Running"), summary("r1", "Running"), summary("stop", "Running")]);
    h.cache.invalidate("P", "off-page", 10);
    await h.reconcile();
    assert.equal(h.state(draft).page!.matchedCount, 1);
    assert.equal(h.state(running).page!.matchedCount, 3);
    assert.equal(h.state(rail).page!.matchedCount, 4);
    assert.equal(h.cache.isStale(h.owner, draft), false, "visible column refresh reconciles the changed set");
    assert.deepEqual(h.reads.slice(3).map(q => q.stage ?? "Rail").sort(), ["Draft", "Rail", "Running"]);
    assert.equal(h.batches[0]!.length, 3);
  } finally { h.close(); }
});

test.each(["Done", "deleted"])("off-page only stoppable Running becomes %s: metadata clears Stop and refreshes the visible page", async destination => {
  const h = fixture();
  try {
    const running = await h.mount({ stage: "Running", limit: 1 });
    h.replace([summary("d1", "Draft"), summary("r1", "Running"), ...(destination === "Done" ? [summary("stop", "Done")] : [])]);
    h.cache.invalidate("P", "stop", 11);
    await h.reconcile();
    assert.equal(h.state(running).page!.hasStoppableChanges, false);
    assert.equal(h.state(running).page!.matchedCount, 1);
    assert.equal(h.reads.length, 2);
  } finally { h.close(); }
});

test("Rail new membership and departure refresh its finite page without retention", async () => {
  const h = fixture();
  try {
    const rail = await h.mount({ activeOnly: true, limit: 1 }, false);
    h.replace([summary("new", "Draft"), summary("d1", "Draft")]);
    h.cache.invalidate("P", "new", 1); await h.reconcile();
    assert.equal(h.state(rail).page!.items[0]!.change.id, "new");
    h.replace([summary("new", "Done"), summary("d1", "Draft")]);
    h.cache.invalidate("P", "new", 2); await h.reconcile();
    assert.equal(h.state(rail).page!.items[0]!.change.id, "d1");
    assert.equal(h.reads.length, 3);
  } finally { h.close(); }
});

test("metadata failure retains original error and payload, retry repairs it without reading unrelated pages", async () => {
  const h = fixture(), error = new Error("counts unavailable");
  try {
    const draft = await h.mount({ stage: "Draft", limit: 1 });
    const original = h.state(draft).page!;
    h.fail(error); h.cache.invalidate("P", "missing", 3);
    await assert.rejects(h.cache.reconcileResources("P"), e => e === error);

    assert.equal(h.state(draft).error, error);
    assert.equal(h.state(draft).page!.items, original.items);
    const calls = h.batches.length;
    await settle(); assert.equal(h.batches.length, calls);
    h.fail(null); await h.reconcile();
    assert.equal(h.state(draft).error, null);
    assert.equal(h.reads.length, 1);
  } finally { h.close(); }
});

test("idle scopes do not read metadata or identities, admission and release fence pending results", async () => {
  const h = fixture();
  try {
    const draft = await h.mount({ stage: "Draft", limit: 1 });
    h.unmount(); h.cache.invalidate("P", "missing", 1); await h.reconcile();
    assert.equal(h.batches.length, 0); assert.equal(h.identities.length, 0);
    setProjectionExitPaused(true);
    await h.mount({ stage: "Draft", limit: 1 });
    await settle(); assert.equal(h.batches.length, 0);
    let resolve!: (value: ChangeCountProjection[]) => void;
    h.delay(() => new Promise(done => { resolve = done; }));
    setProjectionExitPaused(false); await vi.waitUntil(() => h.batches.length >= 1);
    assert.equal(h.batches.length, 1);
    h.cache.releaseProject("P"); resolve([{ matchedCount: 999, totalCount: 999 }]); await settle();
    assert.equal(h.state(draft), undefined);
  } finally { h.close(); }
});

test("a newer event fences late metadata and reconciles the latest counts", async () => {
  const h = fixture();
  try {
    const draft = await h.mount({ stage: "Draft", limit: 1 });
    let resolve!: (value: ChangeCountProjection[]) => void;
    h.delay(() => new Promise(done => { resolve = done; }));
    h.cache.invalidate("P", "missing", 1); await vi.waitUntil(() => h.batches.length >= 1);
    h.cache.invalidate("P", "missing", 2);
    resolve([{ matchedCount: 999, totalCount: 999 }]); await vi.waitUntil(() => h.batches.length >= 2);
    assert.equal(h.state(draft).page!.matchedCount, 2);
    h.replace([summary("d1", "Draft")]);
    resolve([{ matchedCount: 1, totalCount: 1 }]); await h.reconcile();
    assert.equal(h.state(draft).page!.matchedCount, 1);
  } finally { h.close(); }
});

test("only the pending list read can merge concurrent counts for the same fixed window", async () => {
  const owner = createProjectStore("P");
  const query = { stage: "Cancelled" as const, stageEnteredFromMs: 1000, stageEnteredBeforeMs: 2000, limit: 10 };
  const key = changeQueryKey(query);
  const first = Promise.withResolvers<void>();
  const cache = new ChangeQueryRequests(async () => {
    await first.promise;
    return { items: [], countsDeferred: true, matchedCount: 0, totalCount: 0, nextCursor: null, version: "v" };
  }, () => owner, undefined, undefined, undefined, async () => [{ matchedCount: 0, totalCount: 3 }]);
  const release = cache.retain(owner, key, { identity: key, query });
  try {
    const pending = cache.read("P", query, 0);
    cache.requestCounts("P", key);
    await cache.reconcileResources("P");
    first.resolve();
    const page = await pending;
    assert.equal(page.countsDeferred, false);
    assert.equal(page.totalCount, 3);
    assert.equal((await cache.read("P", query, 0)).countsDeferred, true);
  } finally { release(); cache.releaseProject("P"); }
});

test("resource events fence an initial page already in flight and metadata survives its completion", async () => {
  const owner = createProjectStore("P"), query = { stage: "Draft" as const, limit: 1 };
  let resolve!: (value: import("../types/changeQuery").ChangeQueryPage) => void;
  let calls = 0;
  const page = (count: number) => ({ items: [summary("d", "Draft")], matchedCount: count, totalCount: count, nextCursor: null, version: "v" });
  const cache = new ChangeQueryRequests(async () => {
    calls++;
    return calls === 1 ? new Promise(done => { resolve = done; }) : page(1);
  }, () => owner, undefined, undefined, async (_p, _ids, queries) => queries.map(q => q.stage === "Running" ? ["off-page"] : []),
  async () => [{ matchedCount: 1, totalCount: 1 }]);
  const key = changeQueryKey(query);
  const release = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    const pending = cache.read("P", query, 0);
    await vi.waitUntil(() => calls >= 1);
    cache.invalidate("P", "off-page", 3); await cache.reconcileResources("P");
    resolve(page(2)); await pending;
    assert.equal(calls, 2);
    assert.equal(owner.store.getState().queryPages[key]!.page!.matchedCount, 1);
  } finally { cache.releaseProject("P"); release(); }
});

test("numbered project history owns refresh and does not consume Board membership metadata", async () => {
  const h = fixture();
  try {
    const key = await h.mount({ page: 3, limit: 1 }, false);
    const original = h.state(key).page;
    h.replace([]);
    h.cache.invalidate("P", "off-page", 91);
    await h.reconcile();
    assert.equal(h.state(key).page, original);
    assert.equal(h.reads.length, 1);
    assert.equal(h.batches.length, 0);
    assert.equal(h.identities.length, 0);
  } finally { h.close(); }
});

test("a closed numbered page cannot stand in for a Board membership observation", async () => {
  const h = fixture();
  try {
    await h.mount({ page: 1, limit: 1 });
    h.unmount();
    const running = await h.mount({ stage: "Running", limit: 1 });
    h.replace([summary("d1", "Running"), summary("r1", "Running")]);
    h.cache.invalidate("P", "d1", 3, {});
    assert.equal(h.cache.isStale(h.owner, running), true);
    await h.reconcile();
    assert.equal(h.state(running).page!.items[0]!.change.id, "d1");
  } finally { h.close(); }
});
