import assert from "node:assert/strict";
import { test, vi } from "vitest";
import { ProjectGitCollection, projectGitRefOptions } from "../../../apps/desktop/src/actions/projectGitCollection.ts";
const observation = (ref: string) => [ref];
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(yes => { resolve = yes; });
  return { resolve, promise };
}

test("multiple selectors share a read and receive init without changing their selection", async () => {
  const pending = deferred<string[]>();
  let calls = 0;
  const store = new ProjectGitCollection(() => { calls++; return pending.promise; });
  const seen: string[][] = [];
  store.subscribe("A", () => seen.push(projectGitRefOptions(store.snapshot("A").value, "chosen")));
  const first = store.refresh("A");
  assert.equal(store.refresh("A"), first);
  pending.resolve(observation("init"));
  await first;
  assert.equal(calls, 1);
  assert.deepEqual(seen.at(-1), ["HEAD", "init", "chosen"]);
  assert.deepEqual(projectGitRefOptions(store.snapshot("A").value, "HEAD"), ["HEAD", "init"]);
});

test("late A response cannot overwrite B facts or errors", async () => {
  const pending = deferred<string[]>();
  const store = new ProjectGitCollection(id => id === "A" ? pending.promise : Promise.resolve(observation("B")));
  const old = store.refresh("A");
  await store.refresh("B");
  const current = store.snapshot("B");
  pending.resolve(observation("A"));
  await old;
  assert.equal(store.snapshot("B"), current);
  assert.equal(current.value?.[0], "B");
});

test("failure preserves facts and typed error, retry clears error", async () => {
  const failure = { code: "git_failed", message: "unavailable" };
  let fail = false;
  const store = new ProjectGitCollection(async () => { if (fail) throw failure; return observation("init"); });
  await store.refresh("A");
  fail = true;
  await store.refresh("A");
  assert.equal(store.snapshot("A").error, failure);
  assert.equal(store.snapshot("A").value?.[0], "init");
  assert.equal(store.snapshot("A").loading, false);
  fail = false;
  await store.refresh("A");
  assert.equal(store.snapshot("A").error, null);
});

test("invalidation during a read performs a follow-up read", async () => {
  const pending = deferred<string[]>();
  let calls = 0;
  const store = new ProjectGitCollection(() => ++calls === 1 ? pending.promise : Promise.resolve(observation("new")));
  store.subscribe("A", () => {});
  const first = store.refresh("A");
  await vi.waitUntil(() => calls === 1);
  store.invalidate("A");
  pending.resolve(observation("old"));
  await first;
  assert.equal(calls, 2);
  assert.deepEqual(store.snapshot("A").value, ["new"]);
});
