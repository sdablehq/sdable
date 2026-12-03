import { setImmediate as flush } from "node:timers/promises";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import { emit as emitEvent } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { invoke } from "@tauri-apps/api/core";
import { createProjectStore } from "./projectStore";
import { previewActivityIdentity, retainPreviewActivity } from "./previewActivity";
import type { AttemptServiceBinding, PreviewActivity } from "../../types/runtime";

const host = vi.hoisted(() => ({ query: vi.fn(), listen: vi.fn(), unlisten: vi.fn(), report: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ getPreviewActivity: host.query }));
vi.mock("../../lib/errorReporting", async original => ({ ...await original<typeof import("../../lib/errorReporting")>(), reportError: host.report }));

const binding = (patch: Partial<AttemptServiceBinding> = {}): AttemptServiceBinding => ({
  projectId: "P", changeId: "C", attemptId: "A", serviceId: "web", runtimeRevision: 1,
  runtimeBasisDigest: "basis:one", runtimeInstanceName: "instance:one", worktreePath: "workspace",
  state: "ready", observations: [], ...patch,
});
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function retain(scope: ReturnType<typeof createProjectStore>, target = binding()) {
  const release = retainPreviewActivity(scope, target);
  let active = true;
  const stop = () => { if (active) { active = false; release(); } };
  onTestFinished(stop);
  return stop;
}
function emit(activity: PreviewActivity, target = binding()) {
  return emitEvent("sdable-preview-activity", { projectId: target.projectId, attemptId: target.attemptId, serviceId: target.serviceId, activity });
}
beforeEach(() => {
  vi.resetAllMocks();
  vi.stubGlobal("window", Object.assign(new EventTarget(), { crypto: globalThis.crypto }));
  mockIPC(command => { throw new Error(`Unexpected IPC: ${command}`); }, { shouldMockEvents: true });
  const { __TAURI_INTERNALS__: tauri } = window as unknown as {
    __TAURI_INTERNALS__: { invoke: typeof invoke };
  };
  const send = tauri.invoke;
  vi.spyOn(tauri, "invoke").mockImplementation(async (command, args, options) => {
    if (command === "plugin:event|listen") await host.listen();
    if (command === "plugin:event|unlisten") host.unlisten();
    return send(command, args, options);
  });
  onTestFinished(() => {
    vi.restoreAllMocks();
    clearMocks();
    vi.unstubAllGlobals();
  });
});

test("unmount and reentry share the complete pending activity reader and publish its successful result", async () => {
  const scope = createProjectStore("P");
  const result = deferred<PreviewActivity>();
  host.query.mockReturnValue(result.promise);
  const leave = retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  leave();
  const reentered = retain(scope);
  await flush();
  const queryCount = host.query.mock.calls.length;
  const subscriptionCount = host.listen.mock.calls.length;
  result.resolve({ viewerCount: 2 });
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 2);
  expect(queryCount).toBe(1);
  expect(subscriptionCount).toBe(1);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 2 });
  reentered();
  expect(scope.canRelease()).toBe(true);
  expect(scope.store.getState().operations.activities).toEqual({});
});
test("reentry shares a failing activity read and a real update recovers without an automatic query", async () => {
  const scope = createProjectStore("P");
  const result = deferred<PreviewActivity>();
  const failure = new Error("activity read failed after reentry");
  host.query.mockReturnValueOnce(result.promise);
  const leave = retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  leave();
  retain(scope);
  result.reject(failure);
  await vi.waitUntil(() => host.report.mock.calls.length >= 1);
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(host.listen).toHaveBeenCalledTimes(1);
  expect(host.report).toHaveBeenCalledExactlyOnceWith(failure);
  expect(scope.store.getState().operations.activities).toEqual({});
  await emit({ viewerCount: 3 });
  await flush();
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 3 });
});
test("a retained failed reader retries from a new consumer using its existing subscription", async () => {
  const scope = createProjectStore("P");
  const result = deferred<PreviewActivity>();
  host.query.mockRejectedValueOnce(new Error("activity read failed")).mockReturnValueOnce(result.promise);
  retain(scope);
  await vi.waitUntil(() => host.report.mock.calls.length >= 1);
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(host.report).toHaveBeenCalledTimes(1);
  retain(scope);
  retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 2);
  expect(host.query).toHaveBeenCalledTimes(2);
  expect(host.listen).toHaveBeenCalledTimes(1);
  result.resolve({ viewerCount: 4 });
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 4);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 4 });
});
test("a consumer arriving as failure is reported can recover before the old request cleanup", async () => {
  const scope = createProjectStore("P");
  const first = deferred<PreviewActivity>();
  host.query.mockReturnValueOnce(first.promise).mockResolvedValueOnce({ viewerCount: 9 });
  host.report.mockImplementationOnce(() => { queueMicrotask(() => { retain(scope); }); });
  retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  first.reject(new Error("activity failed"));
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 9);
  expect(host.query).toHaveBeenCalledTimes(2);
  expect(host.listen).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 9 });
});
test.each(["success", "failure"] as const)("unobserved activity %s settles before reader cleanup and a later consumer reads new facts", async outcome => {
  const scope = createProjectStore("P");
  const result = deferred<PreviewActivity>();
  host.query.mockReturnValueOnce(result.promise).mockResolvedValueOnce({ viewerCount: 5 });
  const leave = retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  leave();
  expect(scope.canRelease()).toBe(false);
  if (outcome === "success") result.resolve({ viewerCount: 2 });
  else result.reject(new Error("unobserved activity failed"));
  await vi.waitUntil(() => scope.canRelease());
  expect(scope.canRelease()).toBe(true);
  expect(scope.store.getState().operations.activities).toEqual({});
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(host.report).toHaveBeenCalledTimes(outcome === "failure" ? 1 : 0);
  retain(scope);
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 5);
  expect(host.query).toHaveBeenCalledTimes(2);
  expect(host.listen).toHaveBeenCalledTimes(2);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 5 });
});
test("reentry during subscription setup retains both setup and the ensuing query", async () => {
  const scope = createProjectStore("P");
  const setup = deferred<void>();
  const result = deferred<PreviewActivity>();
  host.listen.mockReturnValueOnce(setup.promise);
  host.query.mockReturnValueOnce(result.promise);
  const leave = retain(scope);
  await vi.waitUntil(() => host.listen.mock.calls.length >= 1);
  leave();
  expect(scope.canRelease()).toBe(false);
  const reentered = retain(scope);
  await flush();
  expect(host.listen).toHaveBeenCalledTimes(1);
  expect(host.query).not.toHaveBeenCalled();
  setup.resolve();
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  expect(host.query).toHaveBeenCalledExactlyOnceWith("P", "A", "web");
  result.resolve({ viewerCount: 6 });
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 6);
  expect(host.unlisten).not.toHaveBeenCalled();
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 6 });
  reentered();
  expect(host.unlisten).toHaveBeenCalledTimes(1);
  expect(scope.canRelease()).toBe(true);
});
test("an abandoned subscription setup is cleaned only after its physical read settles", async () => {
  const scope = createProjectStore("P");
  const setup = deferred<void>();
  const result = deferred<PreviewActivity>();
  host.listen.mockReturnValueOnce(setup.promise);
  host.query.mockReturnValueOnce(result.promise);
  const leave = retain(scope);
  await vi.waitUntil(() => host.listen.mock.calls.length >= 1);
  leave();
  setup.resolve();
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  expect(scope.canRelease()).toBe(false);
  expect(host.unlisten).not.toHaveBeenCalled();
  result.resolve({ viewerCount: 1 });
  await vi.waitUntil(() => scope.canRelease());
  expect(scope.canRelease()).toBe(true);
  expect(host.unlisten).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().operations.activities).toEqual({});
});
test("failed subscription setup reports its failure and reentry creates one recovery subscription", async () => {
  const scope = createProjectStore("P");
  const failure = new Error("subscription failed");
  host.listen.mockRejectedValueOnce(failure);
  host.query.mockResolvedValueOnce({ viewerCount: 7 });
  retain(scope);
  await vi.waitUntil(() => host.report.mock.calls.length >= 1);
  expect(host.report).toHaveBeenCalledExactlyOnceWith(failure);
  expect(host.query).not.toHaveBeenCalled();
  retain(scope);
  retain(scope);
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 7);
  expect(host.listen).toHaveBeenCalledTimes(2);
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 7 });
});
test.each(["success", "failure"] as const)("ordinary consumers share one reader and full event updates survive earlier query %s without new reads", async outcome => {
  const scope = createProjectStore("P");
  const result = deferred<PreviewActivity>();
  host.query.mockReturnValueOnce(result.promise);
  const first = retain(scope);
  const second = retain(scope);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  first();
  await emit({ viewerCount: 90 }, binding({ projectId: "other" }));
  await emit({ viewerCount: 90 }, binding({ attemptId: "other" }));
  await emit({ viewerCount: 90 }, binding({ serviceId: "other" }));
  expect(scope.store.getState().operations.activities).toEqual({});
  for (let i = 1; i <= 5; i++) await emit({ viewerCount: i });
  if (outcome === "success") result.resolve({ viewerCount: 0 });
  else result.reject(new Error("earlier activity read failed"));
  await flush();
  expect(host.query).toHaveBeenCalledTimes(1);
  expect(host.listen).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 5 });
  second();
  expect(scope.canRelease()).toBe(true);
});
test.each([
  { attemptId: "other" }, { serviceId: "other" }, { runtimeRevision: 2 }, { runtimeBasisDigest: "basis:other" },
])("activity readers retain the complete binding query independently: %o", async patch => {
  const scope = createProjectStore("P");
  const other = binding(patch);
  const first = deferred<PreviewActivity>();
  const second = deferred<PreviewActivity>();
  host.query.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  const leaveFirst = retain(scope);
  retain(scope, other);
  await vi.waitUntil(() => host.query.mock.calls.length >= 2);
  leaveFirst();
  const reentered = retain(scope);
  await flush();
  first.resolve({ viewerCount: 1 });
  second.resolve({ viewerCount: 2 });
  await vi.waitUntil(() => scope.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 1 && scope.store.getState().operations.activities[previewActivityIdentity(other)]?.viewerCount === 2);
  expect(host.query).toHaveBeenCalledTimes(2);
  expect(host.listen).toHaveBeenCalledTimes(2);
  expect(scope.store.getState().operations.activities).toEqual({
    [previewActivityIdentity(binding())]: { viewerCount: 1 }, [previewActivityIdentity(other)]: { viewerCount: 2 },
  });
  reentered();
  expect(scope.store.getState().operations.activities).toEqual({ [previewActivityIdentity(other)]: { viewerCount: 2 } });
});
test("late Project A results settle only in A while Project B has the same Attempt and Service identities", async () => {
  const a = createProjectStore("P");
  const b = createProjectStore("Q");
  const first = deferred<PreviewActivity>();
  const second = deferred<PreviewActivity>();
  host.query.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  const leave = retain(a);
  await vi.waitUntil(() => host.query.mock.calls.length >= 1);
  leave();
  retain(b, binding({ projectId: "Q" }));
  await vi.waitUntil(() => host.query.mock.calls.length >= 2);
  second.resolve({ viewerCount: 2 });
  await vi.waitUntil(() => b.store.getState().operations.activities[previewActivityIdentity(binding())]?.viewerCount === 2);
  first.resolve({ viewerCount: 1 });
  await vi.waitUntil(() => a.canRelease());
  expect(a.canRelease()).toBe(true);
  expect(a.store.getState().operations.activities).toEqual({});
  expect(b.store.getState().operations.activities[previewActivityIdentity(binding())]).toEqual({ viewerCount: 2 });
  expect(host.query.mock.calls).toEqual([["P", "A", "web"], ["Q", "A", "web"]]);
});
