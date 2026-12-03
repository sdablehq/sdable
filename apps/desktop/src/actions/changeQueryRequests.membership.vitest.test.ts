import assert from "node:assert/strict";
import { test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests";
import { createProjectStore } from "../state/project/projectStore";
import type { ChangeListQuery, ChangeQueryPage } from "../types/changeQuery";
import type { ChangeSummaryProjection } from "../types/projection";
import { boardTimeRange, type BoardTimeSelection } from "../features/projects/boardTimeRange";

const history: ChangeListQuery = { stage: "Draft", stageEnteredFromMs: 1000, stageEnteredBeforeMs: 2000, cursor: "history", limit: 20 };
const page = (): ChangeQueryPage => ({ items: [{ change: { id: "visible", stage: "Draft" } } as ChangeSummaryProjection],
  matchedCount: 1, totalCount: 2, nextCursor: "older", version: "v" });

function setup() {
  const owner = createProjectStore("P");
  const replies = new Map<string, string[]>(), notifications = new Map<string, number[]>();
  const reads: ChangeListQuery[] = [], matches: { ids: string[]; queries: ChangeListQuery[] }[] = [];
  const metadata = { matchedCount: 1, totalCount: 2 };
  let reader: () => Promise<ChangeQueryPage> = async () => page();
  const cache = new ChangeQueryRequests(async (_p, q) => { reads.push(q); return reader(); }, () => owner,
    undefined, undefined, async (_p, ids, queries) => {
      matches.push({ ids, queries }); return queries.map(q => replies.get(changeQueryKey(q)) ?? []);
    }, async (_p, queries) => queries.map(() => ({ ...metadata })));
  const releases: (() => void)[] = [];
  return { owner, cache, replies, notifications, reads, matches, metadata,
    setReader(value: typeof reader) { reader = value; },
    async retain(q: ChangeListQuery, timeSelection?: BoardTimeSelection) {
      const key = changeQueryKey(q), seen: number[] = []; notifications.set(key, seen);
      releases.push(cache.retain(owner, key, { identity: key, query: q, ...(timeSelection ? { timeSelection } : {}) }, seq => seen.push(seq)));
      await cache.read("P", q, 0); return key;
    },
    async event(id: string, sequence: number) { cache.invalidate("P", id, sequence); await cache.reconcileResources("P"); },
    releaseLast() { releases.pop()?.(); },
    close() { cache.releaseProject("P"); releases.forEach(release => release()); },
  };
}

test("same-Stage update outside [1000,2000) preserves retained history; a visible update still invalidates it", async () => {
  const h = setup();
  try {
    const key = await h.retain(history), original = h.owner.store.getState().queryPages[key];
    await h.event("outside", 10);
    assert.deepEqual(h.matches[0], { ids: ["outside"], queries: [history] });
    assert.deepEqual(h.notifications.get(key), []);
    assert.equal(h.cache.isStale(h.owner, key), false);
    assert.equal(h.owner.store.getState().queryPages[key], original);
    assert.equal(h.reads.length, 1);
    await h.event("visible", 11);
    assert.deepEqual(h.notifications.get(key), [11]);
    assert.equal(h.cache.isStale(h.owner, key), true);
  } finally { h.close(); }
});

test("off-page membership and ordering changes notify even with equal counts; off-page deletion reconciles counts", async () => {
  const h = setup();
  try {
    const key = await h.retain(history);
    h.replies.set(key, ["outside"]);
    await h.event("outside", 10);
    assert.deepEqual(h.notifications.get(key), [10], "a newly matching or reordered off-page resource invalidates the cursor");
    await h.cache.read("P", history, 10);
    h.replies.clear(); h.metadata.matchedCount = 0; h.metadata.totalCount = 1;
    await h.event("deleted", 11);
    assert.deepEqual(h.notifications.get(key), [10, 11]);
    assert.equal(h.owner.store.getState().queryPages[key]?.page?.matchedCount, 0);
    assert.equal(h.cache.isStale(h.owner, key), true);
  } finally { h.close(); }
});

test("time, search, Stage, exclusion and activeOnly retain independent complete query identities", async () => {
  const h = setup();
  const rail = { stageEnteredFromMs: 1000, stageEnteredBeforeMs: 2000, cursor: "history", limit: 20 };
  const queries: ChangeListQuery[] = [history,
    { ...history, stageEnteredFromMs: 3000, stageEnteredBeforeMs: 4000 },
    { ...history, search: "description needle%_" },
    { ...history, stage: "Running" },
    { ...rail, excludeStage: "Draft" },
    { ...rail, activeOnly: true }];
  try {
    const keys = await Promise.all(queries.map(q => h.retain(q)));
    const originals = keys.map(key => h.owner.store.getState().queryPages[key]);
    h.replies.set(keys[2]!, ["outside"]); h.replies.set(keys[5]!, ["outside"]);
    await h.event("outside", 20);
    assert.deepEqual(h.matches[0]!.queries, queries);
    for (const [index, key] of keys.entries()) {
      const affected = index === 2 || index === 5;
      assert.deepEqual(h.notifications.get(key), affected ? [20] : []);
      assert.equal(h.cache.isStale(h.owner, key), affected);
      if (!affected) assert.equal(h.owner.store.getState().queryPages[key], originals[index]);
    }
  } finally { h.close(); }
});

test("dynamic membership checks the retained window and current evaluation without sliding unrelated scopes", async () => {
  vi.useFakeTimers(); vi.setSystemTime(new Date("2026-11-03T12:00:00Z"));
  const h = setup(), selection = { start: "now-7d", end: "now" };
  try {
    const retained = { ...history, ...boardTimeRange(selection) }, key = await h.retain(retained, selection);
    const fixed = await h.retain(history);
    vi.setSystemTime(new Date("2026-11-03T12:00:01Z"));
    const current = { ...retained, ...boardTimeRange(selection) };
    h.replies.set(changeQueryKey(current), ["new"]);
    await h.event("new", 30);
    assert.deepEqual(h.matches[0]!.queries, [retained, current, history]);
    assert.deepEqual(h.notifications.get(key), [30]);
    assert.deepEqual(h.notifications.get(fixed), []);
    assert.equal(h.cache.isStale(h.owner, fixed), false);
  } finally { h.close(); vi.useRealTimers(); }
});

test("an unrelated resource does not restart an in-flight history read", async () => {
  const h = setup();
  try {
    const key = await h.retain(history);
    let complete!: (value: ChangeQueryPage) => void;
    h.setReader(() => new Promise(resolve => { complete = resolve; }));
    const pending = h.cache.read("P", history, 0);
    await vi.waitUntil(() => h.reads.length === 2); await h.event("outside", 10);
    complete(page()); await pending;
    assert.equal(h.reads.length, 2);
    assert.deepEqual(h.notifications.get(key), []);
    assert.equal(h.cache.isStale(h.owner, key), false);
  } finally { h.close(); }
});


test("total-only metadata updates counts while preserving the matching history window", async () => {
  const h = setup();
  try {
    const key = await h.retain(history), original = h.owner.store.getState().queryPages[key]!.page!;
    h.metadata.totalCount = 1;
    await h.event("outside", 40);
    const current = h.owner.store.getState().queryPages[key]!.page!;
    assert.equal(current.totalCount, 1);
    assert.equal(current.items, original.items);
    assert.equal(current.nextCursor, original.nextCursor);
    assert.deepEqual(h.notifications.get(key), []);
    assert.equal(h.cache.isStale(h.owner, key), false);
    assert.equal(h.reads.length, 1);
  } finally { h.close(); }
});

test("an idle retained window does not create membership queries beside a visible window", async () => {
  const h = setup();
  try {
    await h.retain(history); h.releaseLast();
    const visible = { ...history, stage: "Running" as const };
    await h.retain(visible);
    await h.event("outside", 41);
    assert.deepEqual(h.matches[0]!.queries, [visible]);
    assert.equal(h.reads.length, 2);
  } finally { h.close(); }
});
