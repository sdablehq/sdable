import assert from "node:assert/strict";
import { beforeEach, test, vi } from "vitest";
import { AUTO_READ_MAX_CONCURRENT, resetAutoReadScheduler, scheduleAutoRead } from "./autoRead";

beforeEach(() => resetAutoReadScheduler());

test("one target keeps a single in-flight read even when visibility retriggers", async () => {
  let runs = 0;
  let release: (() => void) | undefined;
  const first = scheduleAutoRead("session/event/part", () => {
    runs += 1;
    return new Promise<void>(resolve => { release = resolve; });
  });
  const second = scheduleAutoRead("session/event/part", () => {
    runs += 1;
    return Promise.resolve();
  });
  assert.equal(first, second);
  await vi.waitUntil(() => release);
  assert.equal(runs, 1);
  release!();
  await first;
  assert.equal(runs, 1);

  await scheduleAutoRead("session/event/part", () => { runs += 1; return Promise.resolve(); });
  assert.equal(runs, 2);
});

test("the scheduler keeps a bounded global concurrency and drains waiting targets", async () => {
  let active = 0;
  let peak = 0;
  const releases: (() => void)[] = [];
  const tasks = Array.from({ length: AUTO_READ_MAX_CONCURRENT + 2 }, (_, index) =>
    scheduleAutoRead(`target-${index}`, async () => {
      active += 1;
      peak = Math.max(peak, active);
      await new Promise<void>(resolve => { releases[index] = resolve; });
      active -= 1;
    }));
  await vi.waitUntil(() => releases.length === AUTO_READ_MAX_CONCURRENT);
  assert.equal(active, AUTO_READ_MAX_CONCURRENT);
  assert.equal(peak, AUTO_READ_MAX_CONCURRENT);
  releases[0]!();
  await vi.waitUntil(() => releases[AUTO_READ_MAX_CONCURRENT]);
  assert.equal(peak, AUTO_READ_MAX_CONCURRENT);
  for (let index = 1; index < tasks.length; index += 1) {
    const release = await vi.waitUntil(() => releases[index]);
    release();
  }
  await Promise.all(tasks);
  assert.equal(active, 0);
});

test("a failed target does not poison later reads of the same identity", async () => {
  await assert.rejects(scheduleAutoRead("target", async () => { throw new Error("read failed"); }), /read failed/);
  let ran = false;
  await scheduleAutoRead("target", async () => { ran = true; });
  assert.equal(ran, true);
});
