import { setImmediate as settle } from "node:timers/promises";
import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests";
import type { BoardSummarySignal } from "./boardSummarySubscriptions";
import { createProjectStore } from "../state/project/projectStore";
import type { ChangeListQuery, ChangeQueryPage } from "../types/changeQuery";
import type { ChangeSummaryProjection } from "../types/projection";

const summary = (id: string, title: string, stage: "Draft" | "Running" = "Draft") => ({ change: { id, title, stage } } as ChangeSummaryProjection);
const page = (items: ChangeSummaryProjection[]): ChangeQueryPage => ({ items, matchedCount: items.length, totalCount: items.length + 1, nextCursor: "next", version: "v" });
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

function setup() {
  const owner = createProjectStore("P");
  const reads: ChangeListQuery[] = [], batches: ChangeListQuery[][] = [], identities: string[][] = [], summaryReads: string[][] = [];
  const seen = new Map<string, number[]>();
  let facts = [summary("c1", "old"), summary("c2", "stable"), summary("r1", "running", "Running")];
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let hostRevision = 0;
  let syncReads = 0;
  const current = (query: ChangeListQuery) => facts.filter(item => (!query.stage || item.change.stage === query.stage));
  const cache = new ChangeQueryRequests(async (_project, query) => {
    reads.push(query);
    return page(current(query));
  }, () => owner, callback => { notify = callback; return () => {}; }, undefined,
  async (_project, ids, queries) => {
    identities.push(ids);
    return queries.map(query => current(query).filter(item => ids.includes(item.change.id)).map(item => item.change.id));
  }, async (_project, queries) => {
    batches.push(queries);
    return queries.map(query => ({ matchedCount: current(query).length, totalCount: facts.length }));
  }, async (_project, ids) => {
    summaryReads.push(ids);
    return facts.filter(item => ids.includes(item.change.id));
  }, async () => {
    const revision = hostRevision;
    syncReads++;
    return [{ projectId: "P", revision }];
  });
  const releases: (() => void)[] = [];
  return {
    owner, cache, reads, batches, identities, summaryReads, seen,
    replace: (value: ChangeSummaryProjection[]) => { facts = value; },
    setHostRevision: (value: number) => { hostRevision = value; },
    syncReads: () => syncReads,
    signal: (signal: BoardSummarySignal) => notify(signal),
    async retain(query: ChangeListQuery) {
      const key = changeQueryKey(query), notifications: number[] = [];
      seen.set(key, notifications);
      releases.push(cache.retain(owner, key, { identity: key, query }, sequence => notifications.push(sequence)));
      await cache.read("P", query, 0);
      return key;
    },
    state(key: string) { return owner.store.getState().queryPages[key]!; },
    close() { cache.releaseProject("P"); releases.splice(0).forEach(release => release()); },
  };
}

test("a content-only summary change replaces only the named card without a query read", async () => {
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    const before = h.state(draft).page!;
    const stable = before.items[1];
    h.replace([summary("c1", "new"), summary("c2", "stable"), summary("r1", "running", "Running")]);
    h.signal({ projectId: "P", revision: 1, changeId: "c1", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await vi.waitUntil(() => h.state(draft).page?.items[0]?.change.title === "new");
    assert.deepEqual(h.summaryReads, [["c1"]]);
    assert.equal(h.reads.length, 1, "no list or cursor read is created");
    assert.equal(h.batches.length, 0, "counts are independent of card content");
    assert.equal(h.state(draft).page!.items[0]!.change.title, "new");
    assert.equal(h.state(draft).page!.items[1], stable, "unrelated cards keep their identity");
    assert.equal(h.state(draft).page!.matchedCount, before.matchedCount);
    assert.equal(h.state(draft).page!.nextCursor, before.nextCursor);
    assert.deepEqual(h.seen.get(draft), [], "the numeric window and pagination do not move");
  } finally { h.close(); }
});

test("content-only updates are not read for a page without a consumer", async () => {
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    h.close();
    h.signal({ projectId: "P", revision: 1, changeId: "c1", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await settle();
    assert.deepEqual(h.summaryReads, []);
    assert.equal(h.reads.length, 1);
    assert.equal(h.state(draft), undefined);
  } finally { h.close(); }
});

test("membership changes invalidate only the affected visible queries and counts", async () => {
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 1 });
    const running = await h.retain({ stage: "Running", limit: 1 });
    h.replace([summary("c2", "stable"), summary("r1", "running", "Running"), summary("c1", "old", "Running")]);
    h.signal({ projectId: "P", revision: 1, changeId: "c1", membership: true, metadata: true, total: false, previousStage: "Draft", removed: false, unresolved: false });
    await vi.waitUntil(() => h.seen.get(draft)?.includes(1) && h.seen.get(running)?.includes(1));
    assert.deepEqual(h.identities, [["c1"]]);
    assert.deepEqual([...new Set(h.seen.get(draft))], [1], "merged count and membership notifications share one observation");
    assert.deepEqual([...new Set(h.seen.get(running))], [1], "the destination column reconciles through its own counts");
    assert.equal(h.reads.length, 2, "invalidation alone does not create a read without a consumer request");
  } finally { h.close(); }
});

test("duplicate deliveries are ignored and an unknown identity recovers only visible pages", async () => {
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    h.signal({ projectId: "P", revision: 1, changeId: null, membership: true, metadata: true, total: true, previousStage: null, removed: false, unresolved: true });
    h.signal({ projectId: "P", revision: 1, changeId: "c1", membership: true, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    h.signal({ projectId: "P", revision: 2, changeId: "c1", membership: true, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await settle();
    assert.deepEqual(h.seen.get(draft), [1, 2]);
    assert.deepEqual(h.summaryReads, []);
    assert.equal(h.reads.length, 1, "no history traversal or hidden page read");
  } finally { h.close(); }
});

test("a Board seed does not read again while idle, even with an undelivered last event", async () => {
  vi.useFakeTimers();
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    await vi.advanceTimersByTimeAsync(0);
    assert.equal(h.syncReads(), 1);
    h.setHostRevision(1);
    await vi.advanceTimersByTimeAsync(15_000);
    assert.equal(h.syncReads(), 1);
    assert.equal(h.reads.length, 1);
    assert.deepEqual(h.seen.get(draft), []);

    h.signal({ projectId: "P", revision: 2, changeId: "c2", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await vi.advanceTimersByTimeAsync(0);
    assert.deepEqual(h.seen.get(draft), [1], "a delivered sequence gap invalidates only the retained page");
    assert.equal(h.syncReads(), 1);
  } finally { h.close(); }
});

test("becoming visible checks the Board basis once after a missed notification", async () => {
  vi.useFakeTimers();
  const visibility = Object.assign(new EventTarget(), { visibilityState: "hidden" });
  vi.stubGlobal("document", visibility);
  const h = setup();
  try {
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    await vi.advanceTimersByTimeAsync(0);
    h.setHostRevision(1);
    await vi.advanceTimersByTimeAsync(15_000);
    assert.equal(h.syncReads(), 1);
    visibility.visibilityState = "visible";
    visibility.dispatchEvent(new Event("visibilitychange"));
    await vi.advanceTimersByTimeAsync(0);
    assert.equal(h.syncReads(), 2);
    assert.deepEqual(h.seen.get(draft), [1]);
  } finally { h.close(); }
});

test("a page read begun before a content event cannot publish its stale card", async () => {
  const owner = createProjectStore("P");
  const query: ChangeListQuery = { stage: "Draft", limit: 20 };
  const key = changeQueryKey(query);
  let facts = [summary("c1", "old"), summary("c2", "stable")];
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let release: (() => void) | undefined;
  const gate = new Promise<void>(resolve => { release = resolve; });
  let calls = 0;
  const cache = new ChangeQueryRequests(async () => {
    calls += 1;
    const snapshot = page(facts);
    if (calls === 2) await gate;
    return snapshot;
  }, () => owner, callback => { notify = callback; return () => {}; }, undefined, undefined, undefined,
  async (_project, ids) => facts.filter(item => ids.includes(item.change.id)),
  async () => [{ projectId: "P", revision: 0 }]);
  const stop = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    await cache.read("P", query, 0);
    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.change.title, "old");

    const refreshing = cache.read("P", query, 0);
    await vi.waitUntil(() => calls >= 2);
    assert.equal(calls, 2, "the refresh snapshot was taken before the event");

    facts = [summary("c1", "new"), summary("c2", "stable")];
    notify({ projectId: "P", revision: 1, changeId: "c1", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await vi.waitUntil(() => owner.store.getState().queryPages[key]?.page?.items[0]?.change.title === "new");
    release!();
    await refreshing;


    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.change.title, "new");
    assert.ok(calls >= 3, "the stale response is merged by another read");
  } finally { stop(); cache.releaseProject("P"); }
});

test("a failed summary read keeps the card and recovers on retry", async () => {
  const owner = createProjectStore("P");
  const query: ChangeListQuery = { stage: "Draft", limit: 20 };
  const key = changeQueryKey(query);
  let facts = [summary("c1", "old")];
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let fail = false;
  const cache = new ChangeQueryRequests(async () => page(facts), () => owner,
    callback => { notify = callback; return () => {}; }, undefined, undefined, undefined,
    async () => { if (fail) throw new Error("summary read failed"); return facts; },
    async () => [{ projectId: "P", revision: 0 }]);
  const stop = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    await cache.read("P", query, 0);
    fail = true;
    facts = [summary("c1", "new")];
    notify({ projectId: "P", revision: 1, changeId: "c1", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });
    await vi.waitUntil(() => Boolean(owner.store.getState().queryPages[key]?.error));

    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.change.title, "old");
    assert.ok(owner.store.getState().queryPages[key]!.error, "the actual failure is retained");

    fail = false;
    await cache.reconcileResources("P", key, true);

    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.change.title, "new");
    assert.equal(owner.store.getState().queryPages[key]!.error, null);
  } finally { stop(); cache.releaseProject("P"); }
});

test("an event during the first bounded read is merged into that read", async () => {
  const owner = createProjectStore("P");
  const query: ChangeListQuery = { stage: "Draft", limit: 20 };
  const key = changeQueryKey(query);
  let facts = [summary("c1", "old")];
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let release: (() => void) | undefined;
  const gate = new Promise<void>(resolve => { release = resolve; });
  let calls = 0;
  const cache = new ChangeQueryRequests(async () => {
    calls += 1;
    const snapshot = page(facts);
    if (calls === 1) await gate;
    return snapshot;
  }, () => owner, callback => { notify = callback; return () => {}; }, undefined, undefined, undefined,
  async (_project, ids) => facts.filter(item => ids.includes(item.change.id)),
  async () => [{ projectId: "P", revision: 0 }]);
  const stop = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    const reading = cache.read("P", query, 0);
    await vi.waitUntil(() => calls >= 1);
    assert.equal(calls, 1, "the first snapshot was taken before the event");

    facts = [summary("c1", "new")];
    notify({ projectId: "P", revision: 1, changeId: "c1", membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false });

    release!();
    await reading;


    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.change.title, "new");
    assert.ok(calls >= 2, "the first snapshot is re-read instead of displayed");
  } finally { stop(); cache.releaseProject("P"); }
});

test("a membership change during the first bounded read re-reads the window", async () => {
  const owner = createProjectStore("P");
  const query: ChangeListQuery = { stage: "Draft", limit: 20 };
  const key = changeQueryKey(query);
  let facts = [summary("c1", "old")];
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let release: (() => void) | undefined;
  const gate = new Promise<void>(resolve => { release = resolve; });
  let calls = 0;
  const cache = new ChangeQueryRequests(async () => {
    calls += 1;
    const fresh = facts.filter(item => item.change.stage === query.stage);
    if (calls === 1) await gate;
    return page(fresh);
  }, () => owner, callback => { notify = callback; return () => {}; }, undefined, undefined, undefined,
  async (_project, ids) => facts.filter(item => ids.includes(item.change.id)),
  async () => [{ projectId: "P", revision: 0 }]);
  const stop = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    const reading = cache.read("P", query, 0);
    await vi.waitUntil(() => calls >= 1);
    assert.equal(calls, 1, "the first snapshot still contains the source column card");

    facts = [summary("c1", "old", "Running")];
    notify({ projectId: "P", revision: 1, changeId: "c1", membership: true, metadata: true, total: false, previousStage: "Draft", removed: false, unresolved: false });

    release!();
    await reading;


    assert.deepEqual(owner.store.getState().queryPages[key]!.page!.items, []);
    assert.ok(calls >= 2, "the moved card is not reinserted by the old snapshot");
  } finally { stop(); cache.releaseProject("P"); }
});

function activitySignal(revision: number, changeId: string, changeRevision: number, working: boolean): BoardSummarySignal {
  return {
    projectId: "P", revision, changeId, membership: false, metadata: false, total: false,
    previousStage: null, removed: false, unresolved: false,
    workRound: { changeRevision, status: { playing: true, working, awaitingHuman: false } },
  };
}

test("a Coordinator patch updates only the visible matching Running card without any Board read", async () => {
  const h = setup();
  try {
    const active = summary("r1", "running", "Running");
    active.change.revision = 7;
    const draftCard = summary("c1", "draft");
    draftCard.change.revision = 7;
    h.replace([draftCard, active, summary("r2", "stable", "Running")]);
    const running = await h.retain({ stage: "Running", limit: 20 });
    const draft = await h.retain({ stage: "Draft", limit: 20 });
    const numbered = await h.retain({ stage: "Running", page: 1, limit: 20 });
    const before = h.state(running).page!;
    h.signal(activitySignal(1, "r1", 7, true));
    const patched = h.state(running).page!;
    assert.equal(patched.items[0]!.workRound?.working, true);
    assert.equal(patched.items[0]!.change, before.items[0]!.change);
    assert.equal(patched.items[1], before.items[1]);
    assert.equal(patched.nextCursor, before.nextCursor);
    assert.equal(patched.matchedCount, before.matchedCount);

    h.signal(activitySignal(1, "r1", 7, true));
    h.signal(activitySignal(2, "r1", 6, false));
    h.signal(activitySignal(3, "c1", 7, true));
    h.signal(activitySignal(4, "absent", 7, true));
    await settle();
    const latest = h.state(running).page!;
    assert.equal(latest.items[0]!.workRound?.working, false, "the latest observation wins regardless of the material revision");
    assert.equal(latest.items[1], patched.items[1]);
    assert.equal(h.state(draft).page!.items[0], draftCard);
    assert.equal(h.state(numbered).page!.items[0], active);
    assert.deepEqual([h.reads.length, h.summaryReads.length, h.batches.length, h.identities.length], [3, 0, 0, 0]);
    assert.deepEqual(h.seen.get(running), []);
  } finally { h.close(); }
});

test("status-only notifications replace the executor wait and the exact pending blocker without reloading", async () => {
  const h = setup();
  try {
    h.replace([summary("r1", "running", "Running")]);
    const running = await h.retain({ stage: "Running", limit: 20 });
    const pending = { count: 2, firstId: "one", firstTitle: "First?", workerSessionId: "worker" };
    const base = { playing: true, working: false, awaitingHuman: false };
    const statuses = [
      base,
      { ...base, executorWait: "waiting" as const },
      { ...base, executorWait: "needsAction" as const },
      { ...base, working: true, executorWait: "needsAction" as const },
      { ...base, working: true },
      { ...base, working: true, awaitingHuman: true, pendingBlockers: pending },
      { ...base, awaitingHuman: true, pendingBlockers: pending },
      { ...base, awaitingHuman: true, pendingBlockers: { ...pending, firstTitle: "Updated?" } },
      { ...base, awaitingHuman: true, pendingBlockers: { ...pending, count: 1, firstId: "two" } },
      base,
    ];
    for (const [index, status] of statuses.entries()) {
      h.signal({ ...activitySignal(index + 1, "r1", 7, false), workRound: { changeRevision: 7, status } });
      assert.deepEqual(h.state(running).page!.items[0]!.workRound, status);
    }
    assert.equal(h.reads.length, 1);
    assert.equal(h.summaryReads.length, 0);
  } finally { h.close(); }
});

test("a Coordinator patch joins the first in-flight page without repeating the query", async () => {
  const owner = createProjectStore("P");
  const query: ChangeListQuery = { stage: "Running", limit: 20 };
  const key = changeQueryKey(query);
  const item = summary("r1", "running", "Running");
  item.change.revision = 7;
  let notify: (signal: BoardSummarySignal) => void = () => {};
  let resolve!: (value: ChangeQueryPage) => void;
  let reads = 0;
  const pending = new Promise<ChangeQueryPage>(done => { resolve = done; });
  const cache = new ChangeQueryRequests(async () => {
    reads++;
    return pending;
  }, () => owner, callback => { notify = callback; return () => {}; }, undefined, undefined, undefined,
  async () => { throw new Error("unexpected single-card read"); },
  async () => [{ projectId: "P", revision: 0 }]);
  const stop = cache.retain(owner, key, { identity: key, query }, () => {});
  try {
    const reading = cache.read("P", query, 0);
    await vi.waitUntil(() => reads >= 1);
    notify(activitySignal(1, "r1", 7, true));
    notify(activitySignal(2, "r1", 6, false));
    resolve(page([item]));
    await reading;
    assert.equal(reads, 1);
    assert.equal(owner.store.getState().queryPages[key]!.page!.items[0]!.workRound?.working, false);
  } finally { stop(); cache.releaseProject("P"); }
});

test("the first page samples after the existing event basis and accepts the next in-flight patch", async () => {
  const owner = createProjectStore("P");
  const query = { stage: "Running" as const, limit: 20 };
  const key = changeQueryKey(query);
  const card = { ...summary("r1", "running", "Running"), workRound: { playing: true, working: false, awaitingHuman: false, round: null, boundSessionIds: [] } };
  card.change = { ...card.change, revision: 7 };
  let deliver: (signal: BoardSummarySignal) => void = () => {};
  let finishSync!: (value: { projectId: string; revision: number }[]) => void;
  let finishPage!: (value: ChangeQueryPage) => void;
  const initialSync = vi.fn(() => new Promise<{ projectId: string; revision: number }[]>(resolve => { finishSync = resolve; }));
  const load = vi.fn(() => new Promise<ChangeQueryPage>(resolve => { finishPage = resolve; }));
  const cache = new ChangeQueryRequests(load, () => owner, callback => {
    deliver = callback;
    return () => {};
  }, undefined, undefined, undefined, undefined, initialSync);
  const release = cache.retain(owner, key, { identity: key, query });
  try {
    const pending = cache.read("P", query, 0);
    await vi.waitUntil(() => initialSync.mock.calls.length >= 1);
    assert.equal(initialSync.mock.calls.length, 1);
    assert.equal(load.mock.calls.length, 0);
    finishSync([{ projectId: "P", revision: 5 }]);
    await vi.waitUntil(() => load.mock.calls.length >= 1);
    deliver({ projectId: "P", revision: 6, changeId: "r1", membership: false, metadata: false,
      total: false, previousStage: null, removed: false, unresolved: false,
      workRound: { changeRevision: 7, status: { playing: true, working: true, awaitingHuman: false } } });
    finishPage(page([card]));
    const result = await pending;
    assert.equal(result.items[0]?.workRound?.working, true);
    assert.equal(load.mock.calls.length, 1);
    assert.equal(initialSync.mock.calls.length, 1);
  } finally {
    release();
    cache.releaseProject("P");
  }
});
