import assert from "node:assert/strict";
import { test } from "vitest";
import { createChangeGitGraphCache } from "../../../apps/desktop/src/features/projects/changeGitGraphCache.ts";
import type { ChangeGitGraph } from "../../../apps/desktop/src/types/change.ts";

test("Git observations share pending reads, isolate revisions, refresh and recover failures", async () => {
  const cache = createChangeGitGraphCache();
  const graph = {} as ChangeGitGraph;
  let calls = 0;
  const load = async () => { calls++; return graph; };
  const first = cache.read("a", 1, load);
  assert.equal(cache.read("a", 1, load), first);
  await first;
  await cache.read("a", 1, load);
  assert.equal(calls, 1);
  await cache.read("a", 2, load);
  await cache.read("a", 2, load, true);
  assert.equal(calls, 3);
  await assert.rejects(cache.read("b", 1, async () => { throw new Error("offline"); }));
  await cache.read("b", 1, load);
  assert.equal(calls, 4);
  for (let i = 0; i < 33; i++) await cache.read(`bounded-${i}`, 1, load);
  await cache.read("a", 1, load);
  assert.equal(calls, 38);
});
