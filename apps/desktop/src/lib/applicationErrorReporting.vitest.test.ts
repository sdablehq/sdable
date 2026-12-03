import assert from "node:assert/strict";
import { afterEach, beforeEach, test, vi } from "vitest";
import { setImmediate } from "node:timers/promises";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

const fixture = vi.hoisted(() => ({
  calls: [] as string[],
  failDiagnostics: false,
  unavailableProject: null as string | null,
  subscribed: undefined as (() => void) | undefined,
  actionReads: [] as unknown[],
}));
vi.mock("./desktop.ts", () => ({
  isDesktopShellAvailable: () => true,
  invoke: async (command: string) => { fixture.calls.push(command); if (command === "get_startup_diagnostics" && fixture.failDiagnostics) throw new Error("diagnostic storage unavailable"); return []; },
  listActionExecutions: async (projectId: string, scope: unknown) => {
    fixture.actionReads.push({ projectId, scope });
    if (fixture.unavailableProject === projectId) throw new Error("Project read unavailable");
    return [];
  },
}));
vi.mock("@tauri-apps/api/event", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@tauri-apps/api/event")>();
  const listen: typeof actual.listen = async (event, callback, options) => {
    const stop = await actual.listen(event, callback, options);
    if (event === "sdable-host-diagnostics-changed") {
      await new Promise<void>(resolve => { fixture.subscribed = resolve; });
    }
    return stop;
  };
  return { ...actual, listen };
});
import { installApplicationErrorReporting } from "./applicationErrorReporting.ts";
import { applicationErrorResults } from "./applicationErrorResults.ts";
import { applicationStore } from "../state/application/applicationStore";

const readyApplication = {
  requestId: "application-ready",
  scope: "application",
  projectId: null,
  projectSourcePath: null,
  projectManagementPath: null,
  revision: 1,
  status: "ready" as const,
  lifecyclePhase: "Running" as const,
  phase: "Ready",
  startedAtMs: 1,
  finishedAtMs: 2,
  error: null,
};
beforeEach(() => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), { crypto: globalThis.crypto }));
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  mockIPC(() => undefined, { shouldMockEvents: true });
  fixture.subscribed = undefined;
  applicationStore.setState(state => ({ preparation: { ...state.preparation, application: null } }));
  fixture.calls.length = 0;
  fixture.failDiagnostics = false;
  fixture.unavailableProject = null;
});

afterEach(async () => {
  fixture.subscribed?.();
  await setImmediate();
  clearMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

test("重连只回读已跟踪的执行身份", async () => {
  fixture.actionReads.length = 0;
  const stop = installApplicationErrorReporting();
  try {
    applicationErrorResults.executions.track({ projectId: "target-project", executionId: "target-action" });
    await vi.waitUntil(() => fixture.actionReads.length >= 1);
    assert.deepEqual(fixture.actionReads, [{ projectId: "target-project", scope: { kind: "action", actionId: "target-action" } }]);
  } finally { stop(); }
});

test("application diagnostics subscribe before read and reconcile installation, event and visibility without a page", async () => {
  const windowTarget = window;
  const documentTarget = document;
  fixture.calls.length = 0;
  const stop = installApplicationErrorReporting();
  try {
    await vi.waitUntil(() => fixture.subscribed !== undefined);
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 0);
    assert.ok(fixture.subscribed, "the existing diagnostic event must be subscribed first");
    windowTarget.dispatchEvent(new Event("focus"));
    documentTarget.dispatchEvent(new Event("visibilitychange"));
    await setImmediate();
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 0);
    fixture.subscribed();
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 1);
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 1);
    await emit("sdable-host-diagnostics-changed", null);
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 2);
    windowTarget.dispatchEvent(new Event("focus"));
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 3);
    documentTarget.dispatchEvent(new Event("visibilitychange"));
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 4);
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 4);
    stop();
    windowTarget.dispatchEvent(new Event("focus"));
    await setImmediate();
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 4);
  } finally {
    stop();
  }
});


test("an idle visible window does not poll operation diagnostics", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const stop = installApplicationErrorReporting();
  try {
    await vi.waitUntil(() => fixture.subscribed !== undefined);
    fixture.subscribed!();
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 1);
    fixture.calls.length = 0;
    vi.advanceTimersByTime(60_000); await setImmediate();
    assert.deepEqual(fixture.calls, []);
  } finally { stop(); vi.useRealTimers(); }
});

test("failed diagnostic reads do not feed back through notifications or focus", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const target = window;
  fixture.calls.length = 0; fixture.failDiagnostics = true;
  let stop = installApplicationErrorReporting();
  try {
    await vi.waitUntil(() => fixture.subscribed !== undefined);
    fixture.subscribed!();
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 1);
    for (let index = 0; index < 12; index++) {
      await emit("sdable-host-diagnostics-changed", null);
      target.dispatchEvent(new Event("focus"));
      vi.advanceTimersByTime(5000); await setImmediate();
    }
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 1);
    assert.equal(fixture.calls.includes("get_app_update"), false, "update state is not read before application readiness");
    applicationStore.setState(state => ({ preparation: { ...state.preparation, application: readyApplication } }));
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_app_update").length >= 1);
    assert.equal(fixture.calls.filter(call => call === "get_app_update").length, 1);
    await emit("sdable-host-diagnostics-changed", null);
    target.dispatchEvent(new Event("focus"));
    await setImmediate();
    assert.equal(fixture.calls.filter(call => call === "get_app_update").length, 1, "the readiness probe is one-shot");
    stop();
    fixture.failDiagnostics = false;
    const previousSubscription = fixture.subscribed;
    stop = installApplicationErrorReporting();
    await vi.waitUntil(() => fixture.subscribed !== previousSubscription);
    fixture.subscribed!();
    await vi.waitUntil(() => fixture.calls.filter(call => call === "get_startup_diagnostics").length >= 2);
    assert.equal(fixture.calls.filter(call => call === "get_startup_diagnostics").length, 2);
  } finally { stop(); fixture.failDiagnostics = false; vi.useRealTimers(); }
});

test("project readiness recovers a tracked operation whose earlier exact read failed", async () => {
  const projectId = "preparing-project";
  const executionId = "interrupted-operation";
  const expected = { projectId, scope: { kind: "action", actionId: executionId } };
  fixture.actionReads.length = 0;
  fixture.unavailableProject = projectId;
  const stop = installApplicationErrorReporting();
  try {
    await vi.waitUntil(() => fixture.subscribed !== undefined);
    applicationErrorResults.executions.track({ projectId, executionId });
    await vi.waitUntil(() => fixture.actionReads.length >= 1);
    assert.deepEqual(fixture.actionReads, [expected]);
    fixture.unavailableProject = null;
    const ready = { ...readyApplication, requestId: "project-ready", scope: "project", lifecyclePhase: "Active", projectId };
    await emit("sdable-storage-preparation", { ...ready, projectId: "other" });
    await setImmediate();
    assert.deepEqual(fixture.actionReads, [expected]);
    await Promise.all([
      emit("sdable-storage-preparation", ready),
      emit("sdable-storage-preparation", ready),
    ]);
    await vi.waitUntil(() => fixture.actionReads.length >= 2);
    assert.deepEqual(fixture.actionReads, [expected, expected]);
  } finally { stop(); }
});
