import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { renderHook } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { invoke } from "@tauri-apps/api/core";
import { flushSync } from "react-dom";
import { useSelectedAttemptRuntime } from "../../../apps/desktop/src/features/projects/useSelectedAttemptRuntime.ts";
import type { AttemptServiceBinding, PreviewActivity } from "../../../apps/desktop/src/types/runtime.ts";
import { errorReporter } from "../../../apps/desktop/src/lib/errorReporting.ts";
import type { Attempt } from "../../../apps/desktop/src/types/change.ts";
import { projectScopes } from "../../../apps/desktop/src/lib/desktop.ts";
import { publishProjectProjection } from "../../../apps/desktop/src/state/project/projectStore.ts";
import { projectProjectionFixture } from "../../fixtures/data/project-projection.ts";

let projectId: string;
let subscriptionFailure: Error | null = null;
const reads: { resolve: (activity: PreviewActivity) => void; reject: (error: Error) => void }[] = [];
function internals() {
  return (window as unknown as { __TAURI_INTERNALS__: { invoke: typeof invoke } }).__TAURI_INTERNALS__;
}

beforeEach(() => {
  projectId = crypto.randomUUID();
  mockIPC(command => {
    if (command !== "get_preview_activity") throw new Error(`Unexpected IPC: ${command}`);
    return new Promise<PreviewActivity>((resolve, reject) => reads.push({ resolve, reject }));
  }, { shouldMockEvents: true });
  const tauri = internals();
  const send = tauri.invoke;
  vi.spyOn(tauri, "invoke").mockImplementation(async (command, args, options) => {
    if (subscriptionFailure && command === "plugin:event|listen" && (args as { event?: string })?.event === "sdable-preview-activity") {
      throw subscriptionFailure;
    }
    return send(command, args, options);
  });
});
afterEach(() => {
  for (const read of reads) read.resolve({ viewerCount: 0 });
});
beforeEach(() => () => {
  vi.restoreAllMocks();
  subscriptionFailure = null;
  reads.length = 0;
});

function required<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("Expected an observed test value");
  return value;
}

function binding(id: string, revision = 1): AttemptServiceBinding {
  return {
    projectId, changeId: "change", attemptId: "attempt", serviceId: id,
    runtimeRevision: revision, runtimeBasisDigest: `basis-${revision}`, runtimeInstanceName: id,
    worktreePath: "/isolated", state: "stopped", observations: [],
    preview: { kind: "web", state: "stopped", presentation: "embeddedWeb" },
  };
}

let projectionRevision = 0;
function publishServices(attemptServices: AttemptServiceBinding[]) {
  publishProjectProjection(projectScopes.scope(projectId),
    projectProjectionFixture({ projectId, revision: ++projectionRevision, attemptServices }));
}

async function mount() {
  publishServices([]);
  return renderHook(() => useSelectedAttemptRuntime({
    previewEnabled: true, desktop: true, projectId, selectedAttempt: { id: "attempt" } as Attempt,
  }));
}

const captureNotice = () => ({
  projectId, attemptId: "attempt", serviceId: "web",
  activity: { viewerCount: 0, automation: "agentCapture" },
});

test("projected candidates preserve unique/explicit selection and empty activity observation", async () => {
  const view = await mount();
  const model = () => view.result.current;
  const history = { ...binding("old"), preview: null };
  flushSync(() => publishServices([history, binding("web")]));
  await expect.poll(() => reads.length).toBe(1);
  expect(model().selectedAttemptService?.serviceId).toBe("web");
  required(reads[0]).resolve({ viewerCount: 0 });
  await expect.poll(() => model().previewActivityKnown).toBe(true);
  flushSync(() => publishServices([history, binding("web"), binding("other")]));
  expect(model().selectedAttemptService).toBeNull();
  flushSync(() => model().setSelectedPreviewServiceId("other"));
  await expect.poll(() => reads.length).toBe(2);
  expect(model().selectedAttemptService?.serviceId).toBe("other");
  flushSync(() => publishServices([history, binding("web")]));
  await expect.poll(() => model().selectedPreviewServiceId).toBeNull();
  await expect.poll(() => reads.length).toBe(3);
  expect(model().selectedAttemptService?.serviceId).toBe("web");
  flushSync(() => publishServices([history]));
  expect(model().selectedAttemptService).toBeNull();
  expect(model().previewActivityKnown).toBe(false);
  expect(reads).toHaveLength(3);
});

test("same service new basis invalidates late reads, then removal and read failure recover", async () => {
  const view = await mount();
  const model = () => view.result.current;
  flushSync(() => publishServices([binding("web")]));
  await expect.poll(() => reads.length).toBe(1);
  await emit("sdable-preview-activity", captureNotice());
  await expect.poll(() => model().capturingPreview).toBe(true);
  flushSync(() => publishServices([binding("web", 2)]));
  await expect.poll(() => reads.length).toBe(2);
  await expect.poll(() => model().capturingPreview).toBe(false);
  await view.act(() => required(reads[0]).resolve({ viewerCount: 0, automation: "agentCapture" }));
  expect(model().previewActivityKnown).toBe(false);
  await view.act(() => required(reads[1]).reject(new Error("Basis changed during read")));
  expect(model().previewActivityKnown).toBe(false);
  flushSync(() => publishServices([]));
  await view.act(() => emit("sdable-preview-activity", captureNotice()));
  expect(model().capturingPreview).toBe(false);
  flushSync(() => publishServices([binding("web", 3)]));
  await expect.poll(() => reads.length).toBe(3);
  required(reads[2]).resolve({ viewerCount: 0, automation: "viewer" });
  await expect.poll(() => model().previewActivityKnown).toBe(true);
  expect(model().capturingPreview).toBe(false);
});


test("real subscription and command failure boundaries report failures and a later projected target recovers", async () => {
  const reports: unknown[] = [];
  const unsubscribe = errorReporter.subscribe(report => reports.push(report.error));
  const before = reports.length;
  const view = await mount();
  const model = () => view.result.current;
  try {
    subscriptionFailure = new Error("subscription unavailable");
    flushSync(() => publishServices([binding("web")]));
    await expect.poll(() => reports.length).toBe(before + 1);
    expect(reads).toHaveLength(0);
    expect(model().previewActivityKnown).toBe(false);
    subscriptionFailure = null;
    flushSync(() => publishServices([binding("web", 2)]));
    await expect.poll(() => reads.length).toBe(1);
    required(reads[0]).reject(new Error("current Basis rejected"));
    await expect.poll(() => reports.length).toBe(before + 2);
    expect(model().previewActivityKnown).toBe(false);
    flushSync(() => publishServices([binding("web", 3)]));
    await expect.poll(() => reads.length).toBe(2);
    required(reads[1]).resolve({ viewerCount: 0 });
    await expect.poll(() => model().previewActivityKnown).toBe(true);
  } finally { unsubscribe(); }
});
