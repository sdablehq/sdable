import { setImmediate as settle } from "node:timers/promises";
import assert from "node:assert/strict";
import { test, vi } from "vitest";
import { ChangeQueryRequests, changeQueryKey } from "./changeQueryRequests.ts";
import { createProjectStore } from "../state/project/projectStore";
import type { BoardSummarySignal } from "./boardSummarySubscriptions";
import type { ChangeSummaryProjection } from "../types/projection";
import type { ChangeQueryPage } from "../types/changeQuery";


const page = (count: number): ChangeQueryPage => ({ items: [], nextCursor: null, matchedCount: count, totalCount: count, version: "1" });

test("related-Change reads do not coalesce with the unfiltered project query", async () => {
  const requests = new ChangeQueryRequests(async (_project, query) => ({
    items: [], nextCursor: null, matchedCount: query.excludeStage ? 65 : 125,
    totalCount: query.excludeStage ? 65 : 125, version: "1",
  }));
  const all = requests.read("project", { limit: 50 }, 1);
  const related = requests.read("project", { limit: 50, excludeStage: "Cancelled" }, 1);
  assert.notEqual(related, all);
  assert.equal(requests.read("project", { limit: 50, excludeStage: "Cancelled" }, 1), related);
  assert.equal((await all).matchedCount, 125);
  assert.equal((await related).matchedCount, 65);
});

test.each(["success", "failure"] as const)("one complete Change query drains newer observations after its pending %s", async outcome => {
  const calls: { resolve: (value: ChangeQueryPage) => void; reject: (error: unknown) => void }[] = [];
  const queries = new ChangeQueryRequests(() => new Promise((resolve, reject) => calls.push({ resolve, reject })));
  const query = { stage: "Draft" as const, limit: 20 };
  const first = queries.read("P", query, 1);
  const settled = Promise.allSettled([first]);
  await vi.waitUntil(() => calls.length >= 1);
  for (const revision of [2, 3, 4, 2]) assert.equal(queries.read("P", { ...query }, revision), first);
  assert.equal(calls.length, 1);
  if (outcome === "success") calls[0]!.resolve(page(1)); else calls[0]!.reject(new Error("older query failed"));
  await vi.waitUntil(() => calls.length >= 2);
  assert.equal(calls.length, 2, "All newer observations require one reconciliation, not one read per revision");
  calls[1]!.resolve(page(4));
  assert.deepEqual(await settled, [{ status: "fulfilled", value: page(4) }]);
  await settle(); assert.equal(calls.length, 2);
});

test("different Change cursors remain independent and a departed query cannot schedule a follow-up", async () => {
  const scope = createProjectStore("P");
  const calls: { cursor: string | null; resolve: (value: ChangeQueryPage) => void }[] = [];
  const queries = new ChangeQueryRequests((_project, query) => new Promise(resolve => calls.push({ cursor: query.cursor ?? null, resolve })), () => scope);
  const query = { limit: 20 }, key = changeQueryKey(query);
  const leave = queries.retain(scope, key);
  const first = queries.read("P", query, 1);
  assert.equal(queries.read("P", query, 2), first);
  const cursor = queries.read("P", { ...query, cursor: "next" }, 2);
  await vi.waitUntil(() => calls.length >= 2);
  assert.deepEqual(calls.map(call => call.cursor), [null, "next"]);
  leave();
  calls[0]!.resolve(page(1)); calls[1]!.resolve(page(2));
  await first; await cursor; await settle();
  assert.equal(calls.length, 2);
  assert.deepEqual(scope.store.getState().queryPages, {});
  assert.equal(scope.canRelease(), true);
  const retain = queries.retain(scope, key);
  const reentered = queries.read("P", query, 3);
  await vi.waitUntil(() => calls.length >= 3); calls[2]!.resolve(page(3)); await reentered;
  assert.equal(scope.store.getState().queryPages[key]!.page!.matchedCount, 3);
  retain();
});

test("a published Change summary patches one card and merges into a pending read without querying again", async () => {
  const owner = createProjectStore("P");
  const draft = { stage: "Draft" as const, limit: 20 };
  const done = { stage: "Done" as const, limit: 20 };
  const card = (id: string, stage: "Draft" | "Done", revision: number) =>
    ({ change: { id, stage, projectId: "P", revision, title: id + revision } } as ChangeSummaryProjection);
  const first = card("A", "Draft", 1);
  const other = card("B", "Done", 1);
  const reads: string[] = [];
  let listen!: (signal: BoardSummarySignal) => void;
  let finish!: (value: ChangeQueryPage) => void;
  let reconcileCalls = 0;
  const cache = new ChangeQueryRequests((_id, query) => {
    reads.push(query.stage!);
    if (query.stage === "Done") return Promise.resolve({ ...page(1), items: [other] });
    return new Promise(resolve => { finish = resolve; });
  }, () => owner, callback => { listen = callback; return () => {}; }, undefined, undefined, undefined,
  async () => { reconcileCalls++; return []; });
  const removeDraft = cache.retain(owner, changeQueryKey(draft));
  const removeDone = cache.retain(owner, changeQueryKey(done));
  try {
    await cache.read("P", done, 0);
    const donePage = owner.store.getState().queryPages[changeQueryKey(done)];
    const pending = cache.read("P", draft, 0);
    await vi.waitUntil(() => typeof finish === "function");
    const changed = card("A", "Draft", 2);
    const signal = { projectId: "P", revision: 1, changeId: "A", summary: changed,
      membership: false, metadata: false, total: false, previousStage: null, removed: false, unresolved: false };
    listen(signal);
    listen(signal);
    finish({ ...page(1), items: [first] });
    assert.equal((await pending).items[0]?.change.title, "A2");
    listen({ ...signal, revision: 2, summary: card("A", "Draft", 3) });
    await settle();
    const pages = owner.store.getState().queryPages;
    assert.equal(pages[changeQueryKey(draft)]?.page?.items[0]?.change.title, "A3");
    assert.equal(pages[changeQueryKey(done)], donePage);
    assert.deepEqual(reads, ["Done", "Draft"]);
    assert.equal(reconcileCalls, 0);
  } finally { cache.releaseProject("P"); removeDone(); removeDraft(); }
});
