import { setImmediate as settle } from "node:timers/promises";
import assert from "node:assert/strict";
import { test, vi } from "vitest";
import { createProjectionRead } from "./projectionRead";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}


const refusal = Object.freeze({ kind: "notAdmitted", reason: "applicationClosing" });
const isDeferred = (error: unknown) => error === refusal;

function harness(canRead: () => boolean = () => true, deferredError?: (error: unknown) => boolean) {
  const queries: ReturnType<typeof deferred<number>>[] = [];
  const values: number[] = [];
  const failures: unknown[] = [];
  const lifetime = { held: 0, released: 0, onRelease: null as (() => void) | null };
  const reader = createProjectionRead(
    () => { const query = deferred<number>(); queries.push(query); return query.promise; },
    value => { values.push(value); },
    error => { failures.push(error); throw error; },
    () => {
      lifetime.held += 1;
      return () => { lifetime.held -= 1; lifetime.released += 1; lifetime.onRelease?.(); };
    },
    canRead,
    deferredError,
  );
  return { reader, queries, values, failures, lifetime };
}

for (const timing of ["before", "after"] as const) {
  test(`business demand recovers once when admission resumes ${timing} deferred settlement`, async () => {
    let admitted = true;
    const h = harness(() => admitted, isDeferred);
    const initial = h.reader.refresh();
    await vi.waitUntil(() => h.queries.length >= 1);
    h.queries[0]!.resolve(1);
    await initial;

    const pending = h.reader.refresh();
    const result = Promise.allSettled([pending]);
    await vi.waitUntil(() => h.queries.length >= 2);
    admitted = false;
    if (timing === "before") {
      admitted = true;
      assert.equal(h.reader.resume(), pending);
    }
    h.queries[1]!.reject(refusal);
    let resumed = pending;
    if (timing === "after") {
      assert.deepEqual(await result, [{ status: "rejected", reason: refusal }]);
      assert.deepEqual(h.failures, [refusal]);
      assert.equal(h.failures[0], refusal);
      assert.equal(h.reader.needsRead(), true);
      assert.equal(h.lifetime.held, 0);
      assert.deepEqual(h.values, [1]);
      admitted = true;
      resumed = h.reader.resume();
    }
    await vi.waitUntil(() => h.queries.length >= 3);
    assert.equal(h.queries.length, 3);
    assert.equal(h.lifetime.held, 1);
    assert.deepEqual(h.values, [1]);
    h.queries[2]!.resolve(2);
    await resumed;
    if (timing === "before") {
      assert.deepEqual(await result, [{ status: "fulfilled", value: undefined }]);
      assert.deepEqual(h.failures, []);
    }
    assert.deepEqual(h.values, [1, 2]);
    assert.equal(h.reader.needsRead(), false);
    assert.equal(h.lifetime.held, 0);
    const releases = h.lifetime.released;
    await h.reader.resume();
    assert.equal(h.queries.length, 3);
    assert.equal(h.lifetime.released, releases);
  });
}

test("a recovery signal is consumed by one query and consecutive refusals cannot loop", async () => {
  let admitted = false;
  const h = harness(() => admitted, isDeferred);
  await h.reader.refresh();
  admitted = true;
  const pending = h.reader.resume();
  const result = Promise.allSettled([pending]);
  await vi.waitUntil(() => h.queries.length >= 1);
  admitted = false;
  admitted = true;
  assert.equal(h.reader.resume(), pending);
  h.queries[0]!.reject(refusal);
  await vi.waitUntil(() => h.queries.length >= 2);
  assert.equal(h.queries.length, 2);
  assert.equal(h.lifetime.held, 1);
  h.queries[1]!.reject(refusal);
  assert.deepEqual(await result, [{ status: "rejected", reason: refusal }]);
  await settle();
  assert.equal(h.queries.length, 2);
  assert.deepEqual(h.failures, [refusal]);
  assert.equal(h.failures[0], refusal);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), true);
  assert.equal(h.lifetime.held, 0);
});

for (const trigger of ["entry", "business", "departed entry"] as const) {
  test(`a fresh ${trigger} is checked when an older query is refused`, async () => {
    let visible = true;
    const h = harness(() => true, isDeferred);
    const pending = h.reader.refresh();
    await vi.waitUntil(() => h.queries.length >= 1);
    assert.equal(h.reader.refresh(trigger === "business" ? undefined : () => visible), pending);
    if (trigger === "departed entry") visible = false;
    h.queries[0]!.reject(refusal);
    if (visible) await vi.waitUntil(() => h.queries.length >= 2); else await pending;
    assert.equal(h.queries.length, visible ? 2 : 1);
    assert.deepEqual(h.failures, []);
    assert.deepEqual(h.values, []);
    if (visible) h.queries[1]!.resolve(2);
    await pending;
    assert.deepEqual(h.values, visible ? [2] : []);
    assert.equal(h.reader.needsRead(), !visible);
    assert.equal(h.lifetime.held, 0);
  });
}

test("an early resume consumer that departs cannot authorize a hidden recovery query", async () => {
  let visible = true;
  const h = harness(() => true, isDeferred);
  const pending = h.reader.refresh();
  const result = Promise.allSettled([pending]);
  await vi.waitUntil(() => h.queries.length >= 1);
  assert.equal(h.reader.resume(() => visible), pending);
  visible = false;
  h.queries[0]!.reject(refusal);
  assert.deepEqual(await result, [{ status: "rejected", reason: refusal }]);
  await settle();
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.failures, [refusal]);
  assert.equal(h.failures[0], refusal);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), true, "Business demand remains for a future authorized recovery");
  assert.equal(h.lifetime.held, 0);
});

test("a superseded physical refusal cannot revive demand or an earlier recovery signal", async () => {
  const h = harness(() => true, isDeferred);
  const pending = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 1);
  h.reader.resume();
  h.reader.supersede();
  h.queries[0]!.reject(refusal);
  await pending;
  await h.reader.resume();
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.failures, []);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  assert.equal(h.lifetime.released, 1);
});

test("an early recovery signal cannot turn an ordinary failure into an automatic retry", async () => {
  const h = harness(() => true, isDeferred);
  const pending = h.reader.refresh();
  const result = Promise.allSettled([pending]);
  await vi.waitUntil(() => h.queries.length >= 1);
  h.reader.resume();
  const failure = new Error("actual read failure");
  h.queries[0]!.reject(failure);
  assert.deepEqual(await result, [{ status: "rejected", reason: failure }]);
  await h.reader.resume();
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.failures, [failure]);
  assert.equal(h.failures[0], failure);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
});

for (const anotherConsumer of [false, true]) {
  test(`recovery dispatch rechecks current consumers before issuing a query: another=${anotherConsumer}`, async () => {
    let admitted = false, visible = true;
    const h = harness(() => admitted, isDeferred);
    await h.reader.refresh();
    admitted = true;
    const resumed = h.reader.resume(() => visible);
    if (anotherConsumer) assert.equal(h.reader.resume(() => true), resumed);
    visible = false;
    if (anotherConsumer) await vi.waitUntil(() => h.queries.length >= 1); else await resumed;
    const queries = h.queries.length;
    h.queries[0]?.resolve(2);
    await resumed;
    assert.equal(queries, anotherConsumer ? 1 : 0);
    assert.equal(h.reader.needsRead(), !anotherConsumer);
    assert.equal(h.lifetime.held, 0);
  });
}

test("default refreshes in the same job share one physical read and request lifetime", async () => {
  const h = harness();
  const first = h.reader.refresh();
  assert.equal(h.reader.refresh(), first);
  assert.equal(h.reader.ensure(), first);
  assert.equal(h.lifetime.held, 1);
  await vi.waitUntil(() => h.queries.length >= 1);
  assert.equal(h.queries.length, 1);
  h.queries[0]!.resolve(1);
  await first;
  assert.deepEqual(h.values, [1]);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  assert.equal(h.lifetime.released, 1);
});

test("resume without demand or after a clean read does not query or retain a request", async () => {
  const h = harness();
  await h.reader.resume();
  assert.equal(h.queries.length, 0);
  assert.equal(h.lifetime.released, 0);
  assert.equal(h.lifetime.held, 0);
  const pending = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 1);
  h.queries[0]!.resolve(1);
  await pending;
  await h.reader.resume();
  await h.reader.resume();
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.values, [1]);
  assert.equal(h.lifetime.released, 1);
  assert.equal(h.lifetime.held, 0);
});

for (const outcome of ["success", "failure"] as const) {
  test(`resume drains a business demand added while paused after initial completion: ${outcome}`, async () => {
    let admitted = true;
    const h = harness(() => admitted);
    const initial = h.reader.refresh();
    await vi.waitUntil(() => h.queries.length >= 1);
    h.queries[0]!.resolve(1);
    await initial;
    admitted = false;
    await h.reader.refresh();
    await h.reader.resume();
    assert.equal(h.queries.length, 1);
    assert.deepEqual(h.values, [1]);
    assert.equal(h.reader.needsRead(), true);
    assert.equal(h.lifetime.held, 0);

    admitted = true;
    const resumed = h.reader.resume();
    const result = Promise.allSettled([resumed]);
    assert.equal(h.reader.resume(), resumed);
    await vi.waitUntil(() => h.queries.length >= 2);
    assert.equal(h.reader.resume(), resumed);
    assert.equal(h.queries.length, 2);
    const failure = new Error("resumed business read failed");
    if (outcome === "success") h.queries[1]!.resolve(2);
    else h.queries[1]!.reject(failure);
    assert.deepEqual(await result, outcome === "success"
      ? [{ status: "fulfilled", value: undefined }]
      : [{ status: "rejected", reason: failure }]);
    assert.deepEqual(h.values, outcome === "success" ? [1, 2] : [1]);
    assert.deepEqual(h.failures, outcome === "failure" ? [failure] : []);
    assert.equal(h.reader.needsRead(), false);
    assert.equal(h.lifetime.held, 0);
    const releases = h.lifetime.released;
    await h.reader.resume();
    await settle();
    assert.equal(h.queries.length, 2, "Repeated resume cannot invent a demand or retry a settled failure");
    assert.equal(h.lifetime.released, releases);

    if (outcome === "failure") {
      const retry = h.reader.refresh();
      await vi.waitUntil(() => h.queries.length >= 3);
      h.queries[2]!.resolve(3);
      await retry;
      assert.deepEqual(h.values, [1, 3]);
      assert.equal(h.lifetime.held, 0);
    }
  });
}

test("resume does not turn expired page demand into an unconditional hidden read", async () => {
  let admitted = false, visible = true;
  const h = harness(() => admitted);
  await h.reader.refresh(() => visible);
  assert.equal(h.reader.needsRead(), true);
  visible = false;
  admitted = true;
  await h.reader.resume();
  assert.equal(h.queries.length, 0);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  const releases = h.lifetime.released;
  await h.reader.resume();
  assert.equal(h.queries.length, 0);
  assert.equal(h.lifetime.released, releases);
});

for (const outcome of ["success", "failure"] as const) {
  test(`default refresh during an in-flight ${outcome} reconciles once and suppresses the superseded result`, async () => {
    const h = harness();
    const pending = h.reader.refresh();
    await vi.waitUntil(() => h.queries.length >= 1);
    assert.equal(h.reader.refresh(), pending);
    assert.equal(h.reader.refresh(), pending);
    assert.equal(h.queries.length, 1);
    if (outcome === "success") h.queries[0]!.resolve(1);
    else h.queries[0]!.reject(new Error("superseded failure"));
    await vi.waitUntil(() => h.queries.length >= 2);
    assert.equal(h.queries.length, 2);
    assert.deepEqual(h.values, []);
    assert.deepEqual(h.failures, []);
    assert.equal(h.lifetime.held, 1);
    h.queries[1]!.resolve(2);
    await pending;
    assert.deepEqual(h.values, [2]);
    assert.equal(h.reader.needsRead(), false);
    assert.equal(h.lifetime.held, 0);
  });
}

test("a paused initial demand stays dirty and resumes through the existing reader", async () => {
  let admitted = false;
  const h = harness(() => admitted);
  await h.reader.refresh();
  assert.equal(h.queries.length, 0);
  assert.equal(h.reader.needsRead(), true);
  assert.equal(h.lifetime.held, 0);
  admitted = true;
  const resumed = h.reader.ensure();
  await vi.waitUntil(() => h.queries.length >= 1);
  assert.equal(h.queries.length, 1);
  h.queries[0]!.resolve(2);
  await resumed;
  assert.deepEqual(h.values, [2]);
  assert.equal(h.reader.needsRead(), false);
});

test("pause prevents a dirty follow-up query without losing its demand on resume", async () => {
  let admitted = true;
  const h = harness(() => admitted);
  const pending = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 1);
  h.reader.invalidate();
  admitted = false;
  h.queries[0]!.resolve(1);
  await pending;
  await settle();
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), true);
  assert.equal(h.lifetime.held, 0);
  admitted = true;
  const resumed = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 2);
  assert.equal(h.queries.length, 2);
  h.queries[1]!.resolve(2);
  await resumed;
  assert.deepEqual(h.values, [2]);
  assert.equal(h.reader.needsRead(), false);
});

for (const outcome of ["success", "failure"] as const) {
  test(`an already admitted ${outcome} still settles after pause and its page departs`, async () => {
    let admitted = true, visible = true;
    const h = harness(() => admitted);
    const pending = h.reader.refresh(() => visible);
    const result = Promise.allSettled([pending]);
    await vi.waitUntil(() => h.queries.length >= 1);
    admitted = false;
    visible = false;
    assert.equal(h.lifetime.held, 1);
    const failure = new Error("admitted read failed");
    if (outcome === "success") h.queries[0]!.resolve(1);
    else h.queries[0]!.reject(failure);
    const settled = await result;
    assert.deepEqual(settled, outcome === "success"
      ? [{ status: "fulfilled", value: undefined }]
      : [{ status: "rejected", reason: failure }]);
    assert.deepEqual(h.values, outcome === "success" ? [1] : []);
    assert.deepEqual(h.failures, outcome === "failure" ? [failure] : []);
    assert.equal(h.queries.length, 1);
    assert.equal(h.reader.needsRead(), false);
    assert.equal(h.lifetime.held, 0);
    assert.equal(h.lifetime.released, 1);
  });
}

test("departed page demands do not start a query before the first scheduling job", async () => {
  let visible = true;
  const h = harness();
  const pending = h.reader.refresh(() => visible);
  visible = false;
  await pending;
  assert.equal(h.queries.length, 0);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  assert.equal(h.lifetime.released, 1);
});

test("all departed page demands suppress the next query while retaining the original request until settlement", async () => {
  let visible = true;
  const needed = () => visible;
  const h = harness();
  const pending = h.reader.refresh(needed);
  await vi.waitUntil(() => h.queries.length >= 1);
  h.reader.invalidate(needed);
  visible = false;
  assert.equal(h.lifetime.held, 1);
  assert.equal(h.lifetime.released, 0);
  h.queries[0]!.resolve(1);
  await pending;
  assert.equal(h.queries.length, 1);
  assert.deepEqual(h.values, []);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  assert.equal(h.lifetime.released, 1);
});

test("one surviving page demand keeps reconciliation after another page departs", async () => {
  let firstVisible = true;
  const h = harness();
  const pending = h.reader.refresh(() => firstVisible);
  await vi.waitUntil(() => h.queries.length >= 1);
  assert.equal(h.reader.refresh(() => true), pending);
  firstVisible = false;
  h.queries[0]!.resolve(1);
  await vi.waitUntil(() => h.queries.length >= 2);
  assert.equal(h.queries.length, 2);
  h.queries[1]!.resolve(2);
  await pending;
  assert.deepEqual(h.values, [2]);
  assert.equal(h.lifetime.held, 0);
});

test("page departure cannot remove a default business follow-up", async () => {
  let visible = true;
  const needed = () => visible;
  const h = harness();
  const pending = h.reader.refresh(needed);
  await vi.waitUntil(() => h.queries.length >= 1);
  assert.equal(h.reader.refresh(), pending);
  h.reader.invalidate(needed);
  visible = false;
  h.queries[0]!.resolve(1);
  await vi.waitUntil(() => h.queries.length >= 2);
  assert.equal(h.queries.length, 2);
  h.queries[1]!.resolve(2);
  await pending;
  assert.deepEqual(h.values, [2]);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
});

test("latest failure retains published facts, ends loading without looping, and permits explicit retry", async () => {
  const h = harness();
  const initial = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 1);
  h.queries[0]!.resolve(1);
  await initial;
  const failed = h.reader.refresh();
  const failure = new Error("current read failed");
  const rejected = assert.rejects(failed, reason => reason === failure);
  await vi.waitUntil(() => h.queries.length >= 2);
  h.queries[1]!.reject(failure);
  await rejected;
  await settle();
  assert.deepEqual(h.values, [1]);
  assert.deepEqual(h.failures, [failure]);
  assert.equal(h.queries.length, 2);
  assert.equal(h.reader.needsRead(), false);
  assert.equal(h.lifetime.held, 0);
  const retry = h.reader.refresh();
  await vi.waitUntil(() => h.queries.length >= 3);
  h.queries[2]!.resolve(3);
  await retry;
  assert.deepEqual(h.values, [1, 3]);
  assert.equal(h.lifetime.held, 0);
});

for (const outcome of ["success", "failure"] as const) {
  test(`a refresh from ${outcome} settlement cleanup starts a fresh drain`, async () => {
    const h = harness();
    let followUp: Promise<void> | undefined;
    h.lifetime.onRelease = () => {
      if (h.lifetime.released === 1) followUp = h.reader.refresh();
    };
    const first = h.reader.refresh();
    const result = Promise.allSettled([first]);
    await vi.waitUntil(() => h.queries.length >= 1);
    const failure = new Error("first failure");
    if (outcome === "success") h.queries[0]!.resolve(1);
    else h.queries[0]!.reject(failure);
    await result;
    await vi.waitUntil(() => h.queries.length >= 2);
    assert.ok(followUp);
    assert.notEqual(followUp, first);
    assert.equal(h.queries.length, 2);
    assert.equal(h.lifetime.held, 1);
    h.queries[1]!.resolve(2);
    await followUp;
    assert.deepEqual(h.values, outcome === "success" ? [1, 2] : [2]);
    assert.deepEqual(h.failures, outcome === "failure" ? [failure] : []);
    assert.equal(h.lifetime.held, 0);
    assert.equal(h.lifetime.released, 2);
    assert.equal(h.reader.needsRead(), false);
  });
}
