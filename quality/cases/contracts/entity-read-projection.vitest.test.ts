import assert from "node:assert/strict";
import { setImmediate as settle } from "node:timers/promises";
import { onTestFinished, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";

test("the visible subscription waits for events without periodic reads", async () => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), { crypto: globalThis.crypto }));
  vi.stubGlobal("document", Object.assign(new EventTarget(), { visibilityState: "visible" }));
  const intervals = vi.spyOn(globalThis, "setInterval");
  let reads = 0;
  mockIPC(command => {
    if (command !== "get_projection_invalidation_revision") throw new Error(`unexpected invoke: ${command}`);
    reads++;
    return 1;
  }, { shouldMockEvents: true });
  onTestFinished(() => {
    clearMocks();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  const { subscribeProjectionSignals, getProjectionSignal } = await import("../../../apps/desktop/src/actions/subscriptions.ts");
  const seen: number[] = [];
  let listening!: () => void;
  const ready = new Promise<void>(resolve => { listening = resolve; });
  const release = subscribeProjectionSignals(signal => { if (signal.reason === "invalidation") seen.push(signal.revision); }, listening);
  try {
    await ready;
    await settle();
    assert.equal(intervals.mock.calls.length, 0);
    assert.equal(reads, 0);
    await emit("sdable-projection-invalidated", { revision: 2, projectId: "project-1", resourceId: "change", domain: "change" });
    assert.equal(getProjectionSignal().revision, 2);
    assert.deepEqual(seen, [2, 2]);
    assert.equal(reads, 0);
  } finally {
    release();
    await settle();
  }
});
