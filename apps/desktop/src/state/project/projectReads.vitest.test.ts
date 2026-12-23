import assert from "node:assert/strict";
import { setImmediate } from "node:timers/promises";
import { afterEach, test, vi } from "vitest";
import { createProjectStore, publishAcceptObservation, publishExecutionProgress, publishProjectProjection, publishScopedExecutions } from "./projectStore";
import { createProjectScopes } from "./projectScopes";
import { ChangeDetailReads, currentChangeDetail } from "../../actions/changeDetailReads";
import { readContent, retainContent } from "./contentReads";
import { setProjectionExitPaused } from "../../actions/readAdmission";
import { errorReporter } from "../../lib/errorReporting";
import { projectProjectionFixture } from "../../../../../quality/fixtures/data/project-projection";
import { actionExecutionFixture, agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ChangeProjection, ProjectProjection } from "../../types/projection";

const deferred = <T>() => {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
};

afterEach(() => { setProjectionExitPaused(false); vi.useRealTimers(); });

test("one admitted Project snapshot publishes related Change and Session facts without retaining Action history", () => {
  const scope = createProjectStore("p");
  const change = changeFixture({ id: "c", projectId: "p", stage: "Running", revision: 2 });
  const session = agentSessionFixture({ id: "s", projectId: "p", adapter: "codex", status: "connected" });
  const observed: unknown[] = [];
  const stop = scope.store.subscribe(({ facts }) => observed.push([
    facts.changes[0]?.revision, facts.activeSessionIds, facts.executions[0]?.revision,
  ]));
  const snapshot = projectProjectionFixture({
    projectId: "p", revision: 2,
    changes: [{ ...changeRuntimeFixture({ state: { stage: "running", activity: { kind: "executing" }, attention: null, notices: [] } }), change }],
    sessions: [{ session, sessionViews: [], activeTurn: true, eventCount: 4, unreadCount: 1 }],
  });
  publishProjectProjection(scope, snapshot);
  assert.deepEqual(observed, [[2, ["s"], undefined]]);
  const stableChange = scope.store.getState().facts.changes[0];
  const stableSession = scope.store.getState().facts.sessions[0];
  publishProjectProjection(scope, { ...snapshot, revision: 3, changes: snapshot.changes.map(item => ({ ...item, change: { ...item.change } })), sessions: snapshot.sessions.map(item => ({ ...item, session: { ...item.session } })) });
  assert.equal(scope.store.getState().facts.changes[0], stableChange);
  assert.equal(scope.store.getState().facts.sessions[0], stableSession);
  publishProjectProjection(scope, projectProjectionFixture({ projectId: "p", revision: 1 }));
  assert.equal(scope.store.getState().facts.changes[0], stableChange);
  stop();
});

test("invalid Session view membership does not replace the last Project snapshot", () => {
  const scope = createProjectStore("p");
  const session = agentSessionFixture({ id: "s", projectId: "p", adapter: "codex", status: "connected" });
  const snapshot = projectProjectionFixture({ projectId: "p", revision: 1, sessions: [{ session, sessionViews: [], activeTurn: false, eventCount: 0, unreadCount: 0 }] });
  publishProjectProjection(scope, snapshot);
  const invalid = { ...snapshot, revision: 2, sessions: [{ ...snapshot.sessions[0]!, sessionViews: ["unknown"] }] } as unknown as ProjectProjection;
  assert.throws(() => publishProjectProjection(scope, invalid), /Invalid session view projection/);
  assert.equal(scope.store.getState().facts.projection, snapshot);
});

test("shared Change detail retains prior facts on failure and reconciles a newer basis after read admission resumes", async () => {
  const scope = createProjectStore("p");
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const stop = reads.retain(scope, "c");
  const detail = (revision: number): ChangeProjection => ({
    ...changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } }),
    actionExecutions: [],
    actionApplicability: [],
    change: changeFixture({ id: "c", projectId: "p", stage: "Draft", revision }),
  });
  const first = reads.read(scope, "c", 1, 1);
  assert.equal(reads.read(scope, "c", 1, 1), first);
  await vi.waitUntil(() => calls.length === 1);
  calls[0]!.resolve(detail(1)); await first;
  const refresh = reads.read(scope, "c", 2, 2);
  await vi.waitUntil(() => calls.length === 2);
  const failure = new Error("locked");
  calls[1]!.reject(failure); await refresh;
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 1);
  assert.equal(scope.store.getState().details.c?.error, failure);
  const retry = reads.read(scope, "c", 2, 2, true);
  await vi.waitUntil(() => calls.length === 3);
  reads.read(scope, "c", 3, 3);
  setProjectionExitPaused(true);
  calls[2]!.resolve(detail(2)); await retry;
  assert.equal(calls.length, 3, "pause does not launch the superseding read");
  setProjectionExitPaused(false);
  const resumed = reads.read(scope, "c", 3, 3);
  await vi.waitUntil(() => calls.length === 4); calls[3]!.resolve(detail(3)); await resumed;
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 3);
  assert.equal(scope.store.getState().details.c?.error, null);
  publishProjectProjection(scope, projectProjectionFixture({ projectId: "p", revision: 4, changes: [] }));
  assert.equal(scope.store.getState().details.c?.value?.change.id, "c", "a partial summary does not delete an independently read detail");
  stop();
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 3);
});

test("two detail consumers reconcile one notification and a new consumer does not reset that observation", async () => {
  const scope = createProjectStore("p");
  let calls = 0;
  const reads = new ChangeDetailReads(async () => {
    calls++;
    return { ...changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } }),
      actionExecutions: [], actionApplicability: [],
      change: changeFixture({ id: "c", projectId: "p", stage: "Draft", revision: 1 }) };
  });
  const releaseA = reads.retain(scope, "c"), releaseB = reads.retain(scope, "c");
  await reads.read(scope, "c", 1, 0);
  reads.invalidate(scope, "c", 5);
  const pending = reads.read(scope, "c", 1, 0);
  reads.invalidate(scope, "c", 5);
  assert.equal(reads.read(scope, "c", 1, 0), pending);
  await pending;
  releaseA();
  const releaseC = reads.retain(scope, "c");
  await reads.read(scope, "c", 1, 0);
  assert.equal(calls, 2);
  releaseB(); releaseC();
});

function capabilityDetail(revision: number, allowed = true): ChangeProjection {
  const detail = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  return { ...detail, actionExecutions: [], actionApplicability: [], change: changeFixture({ id: "c", projectId: "p", stage: "Draft", revision }),
    capabilities: { ...detail.capabilities, editDraft: allowed ? { status: "allowed" } : { status: "notApplicable" } } };
}

test("a detail notification invalidates capabilities independently of partial summaries and survives read failure", async () => {
  const scope = createProjectStore("p");
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const release = reads.retain(scope, "c");
  const first = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1); calls[0]!.resolve(capabilityDetail(1)); await first;
  const original = scope.store.getState().details.c!.value;
  publishProjectProjection(scope, projectProjectionFixture({ projectId: "p", revision: 2, changes: [] }));
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), original, "A missing summary alone is not an invalidation");
  reads.invalidate(scope, "c", 10);
  assert.equal(scope.store.getState().details.c!.value, original, "Invalidation retains old readable content");
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null, "A known invalidation immediately removes current capabilities");
  const refresh = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 2);
  const failure = new Error("Host detail temporarily locked");
  calls[1]!.reject(failure); await refresh;
  const failed = scope.store.getState().details.c!;
  assert.equal(failed.error, failure);
  assert.equal(failed.value, original);
  assert.equal(currentChangeDetail(failed), null, "Failure cannot make the invalidated value current again");
  const retry = reads.read(scope, "c", null, 0, true);
  await vi.waitUntil(() => calls.length === 3); calls[2]!.resolve(capabilityDetail(2, false)); await retry;
  const recovered = scope.store.getState().details.c!;
  assert.equal(recovered.error, null);
  assert.equal(currentChangeDetail(recovered)?.change.revision, 2);
  assert.equal(currentChangeDetail(recovered)?.capabilities.editDraft.status, "notApplicable");
  reads.invalidate(scope, "c", 10);
  await reads.read(scope, "c", null, 0);
  assert.equal(calls.length, 3, "A duplicate notification does not invalidate a reconciled result");
  release();
});

test("an explicit failed detail refresh keeps its old facts but cannot grant current capabilities", async () => {
  const scope = createProjectStore("p");
  let fail = false;
  const reads = new ChangeDetailReads(async () => { if (fail) throw new Error("read failed"); return capabilityDetail(1); });
  const release = reads.retain(scope, "c");
  await reads.read(scope, "c", 1, 0);
  const old = scope.store.getState().details.c!.value;
  fail = true;
  await reads.read(scope, "c", 1, 0, true);
  assert.equal(scope.store.getState().details.c!.value, old);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null);
  fail = false;
  await reads.read(scope, "c", 1, 0, true);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!)?.change.revision, 1);
  release();
});

test.each(["success", "failure"] as const)("a new invalidation during an older %s stays non-current through navigation and one shared reconciliation", async outcome => {
  const scope = createProjectStore("p");
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const leave = reads.retain(scope, "c");
  const first = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1); calls[0]!.resolve(capabilityDetail(1)); await first;
  reads.invalidate(scope, "c", 10);
  const pending = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 2);
  reads.invalidate(scope, "c", 11);
  leave();
  const reentered = reads.retain(scope, "c");
  assert.equal(reads.read(scope, "c", null, 0), pending);
  if (outcome === "success") calls[1]!.resolve(capabilityDetail(1));
  else calls[1]!.reject(new Error("older read failed"));
  await vi.waitUntil(() => calls.length === 3);
  assert.equal(calls.length, 3, "The later notification requires one shared reconciliation");
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null, "An obsolete settlement cannot restore current capability");
  calls[2]!.resolve(capabilityDetail(2, false)); await pending;
  assert.equal(currentChangeDetail(scope.store.getState().details.c!)?.change.revision, 2);
  reentered();
  assert.equal(scope.canRelease(), false);
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 2);
});

test.each(["success", "failure"] as const)("a notification after detail %s settlement but before cleanup starts one current read", async outcome => {
  const scope = createProjectStore("p");
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const release = reads.retain(scope, "c");
  const pending = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1);
  if (outcome === "success") calls[0]!.resolve(capabilityDetail(1));
  else calls[0]!.reject(new Error("Older read failed"));
  queueMicrotask(() => { reads.invalidate(scope, "c", 10); void reads.read(scope, "c", null, 0); });
  await vi.waitUntil(() => calls.length === 2);
  assert.equal(calls.length, 2, "An update in the finalization window cannot join an already settled body and disappear");
  const failure = new Error("Current read unavailable");
  calls[1]!.reject(failure); await pending;
  assert.equal(scope.store.getState().details.c!.error, failure);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null);
  await setImmediate();
  assert.equal(calls.length, 2, "A failed current attempt alone cannot schedule another read");
  const retry = reads.read(scope, "c", null, 0, true);
  await vi.waitUntil(() => calls.length === 3); calls[2]!.resolve(capabilityDetail(2, false)); await retry;
  assert.equal(currentChangeDetail(scope.store.getState().details.c!)?.change.revision, 2);
  release();
  assert.equal(scope.canRelease(), false);
});

test("idle retention does not extend on invalidation, and an expired hold settles before eviction", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  let calls = 0, subscriptions = 0;
  const reads = new ChangeDetailReads(async () => { calls++; return capabilityDetail(1); }, () => {
    subscriptions++; return () => { subscriptions--; };
  });
  const leaveA = reads.retain(scope, "c");
  const leaveB = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  leaveA();
  vi.advanceTimersByTime(30 * 60_000);
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 1);
  leaveB();
  vi.advanceTimersByTime(29 * 60_000);
  reads.invalidate(scope, "c", 1);
  assert.equal(calls, 1);
  const leaveAgain = reads.retain(scope, "c");
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null);
  await reads.read(scope, "c", null, 0);
  assert.equal(calls, 2);
  leaveAgain();
  const settle = scope.holdRequest();
  vi.advanceTimersByTime(30 * 60_000);
  assert.equal(scope.canRelease(), false);
  assert.equal(subscriptions, 0);
  assert.equal(scope.store.getState().details.c, undefined);
  settle();
  assert.equal(scope.canRelease(), true);
  assert.equal(subscriptions, 0);
  assert.equal(reads.invalidate(scope, "c", 2), false);
  assert.equal(scope.store.getState().details.c, undefined);
});

test.each(["success", "failure"] as const)("expired in-flight %s settles in its original scope before eviction", async outcome => {
  vi.useFakeTimers();
  const a = createProjectStore("p"), b = createProjectStore("other");
  const pending = deferred<ChangeProjection>();
  const query = vi.fn(() => pending.promise);
  const reads = new ChangeDetailReads(query);
  const leave = reads.retain(a, "c");
  const read = reads.read(a, "c", null, 0);
  await vi.waitUntil(() => query.mock.calls.length === 1);
  leave();
  vi.advanceTimersByTime(30 * 60_000);
  assert.equal(a.canRelease(), false);
  assert.equal(reads.read(a, "c", null, 0), read);
  if (outcome === "success") pending.resolve(capabilityDetail(1));
  else pending.reject(new Error("original failure"));
  await read;
  assert.equal(a.store.getState().details.c, undefined);
  assert.equal(a.canRelease(), true);
  assert.deepEqual(b.store.getState().details, {});
});

test("a departed consumer's failed read reaches the original error reporter", async () => {
  const scope = createProjectStore("p");
  const pending = deferred<ChangeProjection>();
  const query = vi.fn(() => pending.promise);
  const reads = new ChangeDetailReads(query);
  const reports: unknown[] = [];
  const unsubscribe = errorReporter.subscribe(report => reports.push(report.error));
  const before = reports.length;
  const leave = reads.retain(scope, "c");
  const read = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => query.mock.calls.length === 1); leave();
  const failure = new Error("original departed read failure");
  pending.reject(failure);
  await read;
  assert.equal(reports.length, before + 1);
  assert.equal((reports.at(-1) as Error).cause, failure);
  unsubscribe();
});

test("a suspended timer is checked on access and the parent keeps the original scope during retention", async () => {
  vi.useFakeTimers();
  const collection = createProjectScopes();
  const scope = collection.scope("p");
  let calls = 0;
  const reads = new ChangeDetailReads(async () => { calls++; return capabilityDetail(calls); });
  const leave = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  leave();
  for (let index = 0; index < 12; index++) collection.scope(`other-${index}`);
  assert.equal(collection.scope("p"), scope);
  vi.setSystemTime(Date.now() + 31 * 60_000);
  const again = reads.retain(scope, "c");
  assert.equal(scope.store.getState().details.c?.value, null);
  await reads.read(scope, "c", null, 0);
  assert.equal(calls, 2);
  again();
});

test("notifications do not extend idle retention or load an unconsumed Change", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  let calls = 0;
  const reads = new ChangeDetailReads(async () => { calls++; return capabilityDetail(1); });
  const leave = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  leave();
  vi.advanceTimersByTime(29 * 60_000);
  assert.equal(reads.invalidate(scope, "missing", 1), false);
  reads.invalidate(scope, "c", 1);
  reads.invalidate(scope, "c", 2);
  assert.equal(calls, 1);
  vi.advanceTimersByTime(60_000);
  assert.equal(scope.store.getState().details.c, undefined);
  assert.equal(scope.store.getState().details.missing, undefined);
  assert.equal(reads.invalidate(scope, "c", 3), false);
  assert.equal(calls, 1);
});

test("a clean detail is reused before expiry and a later departure starts a new idle period", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  let calls = 0;
  const reads = new ChangeDetailReads(async () => { calls++; return capabilityDetail(1); });
  const leave = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  leave();
  vi.advanceTimersByTime(29 * 60_000);
  const again = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  assert.equal(calls, 1);
  vi.advanceTimersByTime(2 * 60_000);
  assert.equal(scope.store.getState().details.c?.value?.change.id, "c");
  again();
  vi.advanceTimersByTime(30 * 60_000);
  assert.equal(scope.store.getState().details.c, undefined);
});

test("expiry removes matching detail, action and acceptance copies without removing another Change", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  const reads = new ChangeDetailReads(async () => capabilityDetail(1));
  const leave = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  const execution = (changeId: string) => actionExecutionFixture({ id: changeId, projectId: "p", changeId, sourceCommandId: changeId, kind: "acceptChange", status: "failed" });
  const observation = (changeId: string) => ({ requestCommandId: changeId, observationRevision: 1, actionExecution: null,
    closingState: "notClosing" as const, closingObservation: null,
    progress: { projectId: "p", changeId, commandId: changeId, revision: 1, done: false, failed: false, failure: null, steps: [] } });
  scope.store.setState(state => ({ facts: { ...state.facts, executions: [execution("c"), execution("other")] },
    acceptObservations: { c: observation("c"), other: observation("other") },
    operations: { ...state.operations, receipts: {
      c: { kind: "change", value: changeFixture({ id: "c", projectId: "p", stage: "Draft" }) },
      other: { kind: "change", value: changeFixture({ id: "other", projectId: "p", stage: "Draft" }) },
    } } }));
  const leaveOther = reads.retain(scope, "other");
  const releaseExecution = scope.retainExecution("c");
  leave();
  vi.advanceTimersByTime(30 * 60_000);
  assert.equal(scope.store.getState().details.c, undefined);
  assert.deepEqual(scope.store.getState().facts.executions.map(item => item.id), ["c", "other"]);
  assert.deepEqual(Object.keys(scope.store.getState().acceptObservations), ["c", "other"]);
  assert.deepEqual(Object.keys(scope.store.getState().operations.receipts), ["other"]);
  assert.equal(publishAcceptObservation(scope, observation("c")), false);
  releaseExecution();
  assert.deepEqual(scope.store.getState().facts.executions.map(item => item.id), ["other"]);
  assert.deepEqual(Object.keys(scope.store.getState().acceptObservations), ["other"]);
  leaveOther();
});

test("one target detail read publishes its acceptance observation with the detail", async () => {
  const scope = createProjectStore("p");
  const observation = { requestCommandId: "request", observationRevision: 1, actionExecution: null,
    closingState: "notClosing" as const, closingObservation: null,
    progress: { projectId: "p", changeId: "c", commandId: "receipt", revision: 1, done: false, failed: false, failure: null, steps: [] } };
  const action = actionExecutionFixture({ id: "a", projectId: "p", changeId: "c", kind: "acceptChange", status: "active" });
  const reads = new ChangeDetailReads(async () => ({ ...capabilityDetail(1), acceptObservation: observation, actionExecutions: [action] }));
  const release = reads.retain(scope, "c");
  const seen: unknown[] = [];
  const unsubscribe = scope.store.subscribe(state => {
    if (state.details.c?.value) seen.push([state.details.c.value.change.id, Object.values(state.acceptObservations)[0]?.requestCommandId, state.facts.executions[0]?.id]);
  });
  await reads.read(scope, "c", null, 0);
  assert.ok(seen.length > 0);
  assert.ok(seen.every(value => JSON.stringify(value) === JSON.stringify(["c", "request", "a"])));
  unsubscribe(); release();
});

test("a stale acceptance result is discarded, retains facts, and reconciles without an error", async () => {
  const scope = createProjectStore("p");
  const observation = { requestCommandId: "request", observationRevision: 1, actionExecution: null,
    closingState: "notClosing" as const, closingObservation: null,
    progress: { projectId: "p", changeId: "c", commandId: "receipt", revision: 1, done: false, failed: false, failure: null, steps: [] } };
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const release = reads.retain(scope, "c");
  const initial = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1);
  calls[0]!.resolve({ ...capabilityDetail(1), acceptObservation: observation });
  await initial;
  const previous = scope.store.getState().details.c!.value;
  publishAcceptObservation(scope, { ...observation, observationRevision: 2 });
  const refreshed = reads.read(scope, "c", null, 0, true);
  await vi.waitUntil(() => calls.length === 2);
  calls[1]!.resolve({ ...capabilityDetail(1), acceptObservation: observation });
  await vi.waitUntil(() => calls.length === 3);
  assert.equal(scope.store.getState().details.c!.value, previous);
  assert.equal(scope.store.getState().details.c!.error, null);
  assert.equal(scope.store.getState().details.c!.invalidated, true);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null);
  assert.equal(calls.length, 3, "the discarded result schedules exactly one reconciliation");
  calls[2]!.resolve({ ...capabilityDetail(1), acceptObservation: { ...observation, observationRevision: 2 } });
  await refreshed;
  assert.equal(scope.store.getState().details.c!.error, null);
  assert.equal(scope.store.getState().details.c!.invalidated, false);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!)?.change.id, "c");
  release();
});

test("a stale Action result is discarded, retains facts, and reconciles without an error", async () => {
  const scope = createProjectStore("p");
  const action = actionExecutionFixture({ id: "a", projectId: "p", changeId: "c", kind: "approveAndRun", status: "active", revision: 1 });
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; });
  const release = reads.retain(scope, "c");
  const initial = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1);
  calls[0]!.resolve({ ...capabilityDetail(1), actionExecutions: [action] });
  await initial;
  const prior = scope.store.getState().details.c!.value;
  publishExecutionProgress(scope, { ...action, revision: 2 });
  const refreshed = reads.read(scope, "c", null, 0, true);
  await vi.waitUntil(() => calls.length === 2);
  calls[1]!.resolve({ ...capabilityDetail(1), actionExecutions: [action] });
  await vi.waitUntil(() => calls.length === 3);
  assert.equal(scope.store.getState().details.c!.value, prior);
  assert.equal(scope.store.getState().facts.executions[0]?.revision, 2);
  assert.equal(scope.store.getState().details.c!.error, null);
  assert.equal(scope.store.getState().details.c!.invalidated, true);
  assert.equal(currentChangeDetail(scope.store.getState().details.c!), null);
  assert.equal(calls.length, 3, "the discarded result schedules exactly one reconciliation");
  calls[2]!.resolve({ ...capabilityDetail(1), actionExecutions: [{ ...action, revision: 2 }] });
  await refreshed;
  assert.equal(scope.store.getState().details.c!.error, null);
  assert.equal(scope.store.getState().details.c!.invalidated, false);
  release();
});

test("a retained command observes a provisional execution before its Change and its durable replacement", () => {
  const scope = createProjectStore("p");
  const release = scope.retainCommandExecutions("command");
  const provisional = actionExecutionFixture({ id: "a", projectId: "p", kind: "defineChange", status: "active", sourceCommandId: "command", revision: 0 });
  publishExecutionProgress(scope, provisional);
  assert.equal(scope.store.getState().facts.executions[0]?.id, "a");
  assert.equal(scope.store.getState().facts.executions[0]?.changeId, undefined);
  const durable = actionExecutionFixture({ id: "a", projectId: "p", changeId: "c", kind: "defineChange", status: "active", sourceCommandId: "command", revision: 0 });
  publishExecutionProgress(scope, durable);
  assert.equal(scope.store.getState().facts.executions[0]?.changeId, "c");
  release();
  assert.equal(scope.store.getState().facts.executions.some(execution => execution.id === "a"), false);
});

test("continuous invalidation keeps one physical read in flight and converges", async () => {
  const scope = createProjectStore("p");
  const calls: ReturnType<typeof deferred<ChangeProjection>>[] = [];
  let notify!: (sequence: number) => void;
  const reads = new ChangeDetailReads(() => { const request = deferred<ChangeProjection>(); calls.push(request); return request.promise; },
    (_scope, _id, invalidate) => { notify = invalidate; return () => {}; });
  const release = reads.retain(scope, "c");
  const pending = reads.read(scope, "c", null, 0);
  await vi.waitUntil(() => calls.length === 1);
  assert.equal(calls.length, 1);
  for (let sequence = 1; sequence <= 5; sequence++) notify(sequence);
  assert.equal(calls.length, 1, "invalidations during a read never start another physical read");
  calls[0]!.resolve(capabilityDetail(2));
  await vi.waitUntil(() => calls.length === 2);
  assert.equal(calls.length, 2, "settlement schedules at most one merged reconciliation");
  calls[1]!.resolve(capabilityDetail(3));
  await pending;
  assert.equal(calls.length, 2, "a settled merged reconciliation does not loop");
  assert.equal(scope.store.getState().details.c?.value?.change.revision, 3);
  assert.equal(scope.store.getState().details.c?.invalidated, false);
  release();
});

test("session and exact Action consumers protect shared observations independently", () => {
  const scope = createProjectStore("p");
  const action = actionExecutionFixture({ id: "a", projectId: "p", changeId: "c", sessionId: "s", kind: "agentTurn", status: "active", revision: 1 });
  publishScopedExecutions(scope, { kind: "session", sessionId: "s" }, [action]);
  assert.deepEqual(scope.store.getState().facts.executions, []);
  const releaseSession = scope.retainSessionExecutions("s");
  publishScopedExecutions(scope, { kind: "session", sessionId: "s" }, [action]);
  assert.throws(() => publishScopedExecutions(scope, { kind: "session", sessionId: "s" }, [{ ...action, projectId: "other" }]), /another resource/);
  assert.equal(scope.store.getState().facts.executions[0], action);
  const releaseAction = scope.retainExecution("a");
  publishExecutionProgress(scope, { ...action, revision: 2 });
  releaseSession();
  assert.equal(scope.store.getState().facts.executions[0]?.revision, 2);
  releaseAction();
  assert.deepEqual(scope.store.getState().facts.executions, []);
  publishExecutionProgress(scope, { ...action, revision: 3 });
  assert.deepEqual(scope.store.getState().facts.executions, []);
});

test("idle Change observations ignore Action and acceptance events without creating payload", async () => {
  const scope = createProjectStore("p");
  const reads = new ChangeDetailReads(async () => capabilityDetail(1));
  const leave = reads.retain(scope, "c");
  await reads.read(scope, "c", null, 0);
  const action = actionExecutionFixture({ id: "a", projectId: "p", changeId: "c", kind: "acceptChange", status: "active", revision: 1 });
  scope.store.setState(state => ({ facts: { ...state.facts, executions: [action] } }));
  leave();
  publishExecutionProgress(scope, { ...action, revision: 2 });
  const view = { requestCommandId: "request", observationRevision: 1, actionExecution: action,
    closingState: "notClosing" as const, closingObservation: null,
    progress: { projectId: "p", changeId: "c", commandId: "receipt", revision: 1, done: false, failed: false, failure: null, steps: [] } };
  assert.equal(publishAcceptObservation(scope, view), false);
  assert.equal(scope.store.getState().facts.executions[0]?.revision, 1);
  assert.deepEqual(scope.store.getState().acceptObservations, {});
});

test("a command response settles in its held original scope after navigation and expiry", () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  const reads = new ChangeDetailReads(async () => capabilityDetail(1));
  const leave = reads.retain(scope, "c");
  const settle = scope.holdRequest();
  leave();
  vi.advanceTimersByTime(30 * 60_000);
  const result = actionExecutionFixture({ id: "result", projectId: "p", changeId: "c", kind: "approveAndRun", status: "completed" });
  const releaseResult = scope.retainExecution(result.id);
  publishScopedExecutions(scope, { kind: "action", actionId: result.id }, [result]);
  assert.equal(scope.store.getState().facts.executions[0]?.id, "result");
  assert.throws(() => publishScopedExecutions(scope, { kind: "action", actionId: result.id }, [{ ...result, projectId: "other" }]));
  settle();
  assert.equal(scope.store.getState().facts.executions[0]?.id, "result");
  releaseResult();
  assert.equal(scope.store.getState().facts.executions.length, 0);
});

test("content invalidation follows its latest loader, isolates other Projects and releases departed originals", async () => {
  const a = createProjectStore("A"), b = createProjectStore("B");
  const stopA = retainContent(a, "originals", "evidence");
  const stopB = retainContent(b, "originals", "evidence");
  const old = deferred<string>(), fresh = deferred<string>();
  let newReads = 0;
  const readOld = vi.fn(() => old.promise);
  const pending = readContent(a, "originals", "evidence", "old", readOld);
  await vi.waitUntil(() => readOld.mock.calls.length === 1);
  const joined = readContent(a, "originals", "evidence", "new", () => { newReads++; return fresh.promise; });
  assert.equal(joined, pending);
  await readContent(b, "originals", "evidence", "B", async () => "B original");
  old.resolve("obsolete"); await vi.waitUntil(() => newReads === 1);
  assert.equal(newReads, 1);
  assert.notEqual(a.store.getState().content.originals.evidence?.value, "obsolete");
  stopA();
  assert.equal(a.canRelease(), false);
  fresh.resolve("new original"); await pending;
  assert.equal(a.store.getState().content.originals.evidence, undefined);
  assert.equal(a.canRelease(), true);
  assert.equal(b.store.getState().content.originals.evidence?.value, "B original");
  const stopAgain = retainContent(a, "originals", "evidence");
  await readContent(a, "originals", "evidence", "new", async () => "read on reentry");
  assert.equal(a.store.getState().content.originals.evidence?.value, "read on reentry");
  const failure = new Error("read failed");
  await readContent(a, "originals", "evidence", "new", async () => { throw failure; }, true);
  assert.equal(a.store.getState().content.originals.evidence?.value, "read on reentry");
  assert.equal(a.store.getState().content.originals.evidence?.error, failure);
  stopAgain(); stopB();
});

test("a second evidence reader shares the first failure and an explicit retry updates both", async () => {
  const scope = createProjectStore("shared-evidence");
  const inline = retainContent(scope, "originals", "evidence");
  const failure = new Error("unavailable");
  const load = vi.fn<() => Promise<string>>().mockRejectedValueOnce(failure).mockResolvedValue("recovered");
  await readContent(scope, "originals", "evidence", "hash", load);
  const dialog = retainContent(scope, "originals", "evidence");
  await readContent(scope, "originals", "evidence", "hash", load);
  assert.equal(load.mock.calls.length, 1);
  assert.equal(scope.store.getState().content.originals.evidence?.error, failure);
  await readContent(scope, "originals", "evidence", "hash", load, true);
  assert.equal(load.mock.calls.length, 2);
  assert.equal(scope.store.getState().content.originals.evidence?.value, "recovered");
  dialog();
  assert.equal(scope.store.getState().content.originals.evidence?.value, "recovered");
  inline();
  assert.equal(scope.store.getState().content.originals.evidence, undefined);
});
