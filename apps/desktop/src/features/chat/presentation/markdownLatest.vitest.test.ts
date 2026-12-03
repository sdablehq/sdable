import { setImmediate } from "node:timers/promises";
import { expect, test, vi } from "vitest";
import { LatestMarkdown } from "./markdownLatest";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
test("continuous append publishes progress then runs only the latest snapshot", async () => {
  const owner = new LatestMarkdown<string>();
  const first = deferred<string>();
  const seen: string[] = [];
  const run = vi.fn(() => first.promise);
  const failed = vi.fn();
  owner.submit({ source: "a", run, done: (value) => seen.push(value), failed });
  await vi.waitFor(() => expect(run).toHaveBeenCalledTimes(1));
  const next = vi.fn(async () => "latest");
  for (let i = 2; i <= 100; i++)
    owner.submit({
      source: "a".repeat(i),
      run: next,
      done: (value) => seen.push(value),
      failed,
    });
  expect(next).not.toHaveBeenCalled();
  first.resolve("first readable");
  await vi.waitFor(() => expect(seen).toEqual(["first readable", "latest"]));
  expect(next).toHaveBeenCalledTimes(1);
  expect(failed).not.toHaveBeenCalled();
  owner.dispose();
});
test.each(["replacement", "a"])(
  "replacement or truncation %s rejects stale completion and errors",
  async (source) => {
    const owner = new LatestMarkdown<string>();
    const old = deferred<string>();
    const seen: string[] = [];
    const failed = vi.fn();
    let signal: AbortSignal | undefined;
    owner.submit({
      source: "abc",
      run: (input) => {
        signal = input;
        return old.promise;
      },
      done: (value) => seen.push(value),
      failed,
    });
    await vi.waitFor(() => expect(signal).toBeDefined());
    owner.submit({
      source,
      run: async () => "current",
      done: (value) => seen.push(value),
      failed,
    });
    expect(signal?.aborted).toBe(true);
    old.resolve("stale");
    await vi.waitFor(() => expect(seen).toEqual(["current"]));
    owner.dispose();
    expect(failed).not.toHaveBeenCalled();
  },
);
test("failure does not strand the latest request and disposal blocks late publication", async () => {
  const owner = new LatestMarkdown<string>();
  const old = deferred<string>(),
    next = deferred<string>();
  const failed = vi.fn(),
    done = vi.fn();
  const run = vi.fn(() => old.promise);
  owner.submit({ source: "a", run, done, failed });
  await vi.waitFor(() => expect(run).toHaveBeenCalled());
  const recover = vi.fn(() => next.promise);
  owner.submit({ source: "ab", run: recover, done, failed });
  const failure = new Error("parser failed");
  old.reject(failure);
  await vi.waitFor(() => expect(recover).toHaveBeenCalled());
  expect(failed).toHaveBeenCalledWith(failure);
  owner.dispose();
  next.resolve("late");
  await setImmediate();
  expect(done).not.toHaveBeenCalled();
});
