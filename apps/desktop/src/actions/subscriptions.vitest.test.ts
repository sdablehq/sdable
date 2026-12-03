import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { setProjectionExitPaused } from "./readAdmission";

const state = vi.hoisted(() => ({ read: async (): Promise<number> => 0 }));
vi.mock("../lib/desktop", () => ({ getProjectionInvalidationRevision: () => state.read(),
  projectScopes: { invalidate() {}, retryDirty() {}, setPaused() {} } }));

import { getProjectionSignal, subscribeProjectionSignals, VISIBILITY_RECONCILE_DEBOUNCE_MS } from "./subscriptions";

beforeEach(() => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), { crypto: globalThis.crypto }));
  mockIPC(command => { throw new Error(`Unexpected command: ${command}`); }, { shouldMockEvents: true });
});
afterEach(() => { clearMocks(); vi.useRealTimers(); vi.unstubAllGlobals(); });

test("visible idle subscribers do not request a projection revision", async () => {
  vi.useFakeTimers();
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  const read = vi.fn(async () => getProjectionSignal().revision + 1);
  state.read = read;
  const release = subscribeProjectionSignals(() => {});
  try {
    await vi.advanceTimersByTimeAsync(15_000);
    expect(read).not.toHaveBeenCalled();
  } finally { release(); }
});

test.each(["rejection", "invalid", "late"] as const)("visibility publishes once with a nondecreasing real revision after %s", async outcome => {
  vi.useFakeTimers();
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  const signals: Array<{ reason: string; revision: number }> = [];
  const release = subscribeProjectionSignals(signal => signals.push(signal));
  try {
    await vi.advanceTimersByTimeAsync(0);
    let resolve!: (revision: number) => void;
    const initial = getProjectionSignal().revision;
    state.read = outcome === "rejection" ? async () => { throw new Error("high-water unavailable"); }
      : outcome === "invalid" ? async () => Number.NaN
      : () => new Promise<number>(done => { resolve = done; });
    signals.length = 0;
    document.dispatchEvent(new Event("visibilitychange"));
    await vi.advanceTimersByTimeAsync(VISIBILITY_RECONCILE_DEBOUNCE_MS);
    if (outcome === "late") {
      await emit("sdable-projection-invalidated", { revision: initial + 1, domain: "session", projectId: "project" });
      resolve(initial);
      await vi.advanceTimersByTimeAsync(0);
    }
    const visible = signals.filter(signal => signal.reason === "visibility");
    expect(visible).toHaveLength(1);
    expect(visible[0]!.revision).toBe(initial + (outcome === "late" ? 1 : 0));
    expect(getProjectionSignal().revision).toBe(visible[0]!.revision);
  } finally { release(); }
});

test("a deferred WorkRound event does not replace material invalidation for the same Change", async () => {
  vi.useFakeTimers();
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "hidden" }));
  const signals: Array<boolean | undefined> = [];
  const release = subscribeProjectionSignals(signal => {
    if (signal.reason === "invalidation" && signal.projectId === "deferred-project" && signal.resourceId === "change") {
      signals.push(signal.coordinatorOnly);
    }
  });
  try {
    await vi.advanceTimersByTimeAsync(0);
    const revision = getProjectionSignal().revision + 1;
    setProjectionExitPaused(true);
    await emit("sdable-projection-invalidated", { revision, domain: "change", projectId: "deferred-project", resourceId: "change" });
    await emit("sdable-projection-invalidated", { revision: revision + 1, domain: "change", projectId: "deferred-project", resourceId: "change", coordinatorOnly: true });
    expect(signals).toEqual([]);
    setProjectionExitPaused(false);
    expect(signals).toEqual([undefined, true]);
  } finally {
    setProjectionExitPaused(false);
    release();
  }
});
