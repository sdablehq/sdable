import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore } from "../../state/project/projectStore";
import type { ActionExecution } from "../../types/action";
import { useSessionActionExecutions } from "./useSessionActionExecutions";
import { getProjectionSignal, VISIBILITY_RECONCILE_DEBOUNCE_MS } from "../../actions/subscriptions";

const list = vi.fn();
beforeEach(() => {
  mockIPC((command, payload) => {
    if (command === "list_action_executions") return list(payload);
    if (command === "get_projection_invalidation_revision") return getProjectionSignal().revision;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
});
afterEach(async () => { await cleanup(); clearMocks(); list.mockReset(); });

test("同一会话共享在途读取，离开后结果在原项目结算", async () => {
  const scope = createProjectStore("p");
  const action: ActionExecution = { id: "a", projectId: "p", sessionId: "s", domain: "session", actor: { kind: "human" },
    kind: "agentTurn", title: "turn", presentation: "inline", status: "completed", startedAtMs: 1, updatedAtMs: 2,
    deadlineAtMs: 3, resultSourceTurnId: null, steps: [], outputs: [], recoverable: false, revision: 1 };
  let finish!: (actions: ActionExecution[]) => void;
  list.mockImplementation(() => new Promise<ActionExecution[]>(resolve => { finish = resolve; }));
  function Consumer() { useSessionActionExecutions(scope, "s"); return null; }
  const view = await render(<><Consumer /><Consumer /></>);
  expect(list).toHaveBeenCalledOnce();
  await view.unmount();
  expect(scope.canRelease()).toBe(false);
  finish([action]);
  await vi.waitFor(() => expect(scope.canRelease()).toBe(true));
  expect(list).toHaveBeenCalledWith({ projectId: "p", scope: { kind: "session", sessionId: "s" } });
});

test("消费中的会话在错过通知后的可见性对账中重新读取", async () => {
  const scope = createProjectStore("p");
  list.mockResolvedValue([]);
  function Consumer() { useSessionActionExecutions(scope, "s"); return null; }
  const view = await render(<Consumer />);
  await vi.waitUntil(() => list.mock.calls.length > 0);
  const readsBeforeVisibility = list.mock.calls.length;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    document.dispatchEvent(new Event("visibilitychange"));
    await vi.advanceTimersByTimeAsync(VISIBILITY_RECONCILE_DEBOUNCE_MS);
  } finally { vi.useRealTimers(); }
  await vi.waitFor(() => expect(list).toHaveBeenCalledTimes(readsBeforeVisibility + 1));
  await view.unmount();
});

test("读取期间丢失通知触发对账，结算后补读当前会话", async () => {
  const scope = createProjectStore("p");
  let finish!: (actions: ActionExecution[]) => void;
  list.mockImplementationOnce(() => new Promise<ActionExecution[]>(resolve => { finish = resolve; })).mockResolvedValueOnce([]);
  function Consumer() { useSessionActionExecutions(scope, "s"); return null; }
  await render(<Consumer />);
  await emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 2, projectId: "p", resourceId: "s", domain: "session" });
  finish([]);
  await vi.waitFor(() => expect(list).toHaveBeenCalledTimes(2));
});
