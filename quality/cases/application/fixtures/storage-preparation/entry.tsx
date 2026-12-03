import "@desktop/styles/app.scss";
import "@desktop/styles/appearance.scss";
import { emit as emitEvent } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { PreparationSnapshot as StoragePreparation } from "@desktop/types/storage";

type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & {
    preparation: Record<string, StoragePreparation>;
    calls: Call[];
    publish: (
      scope: string,
      status: StoragePreparation["status"],
      phase: StoragePreparation["phase"],
      revision: number,
      emit?: boolean,
      extras?: Partial<StoragePreparation>,
    ) => void;
    snapshotReleased: boolean;
    releaseSnapshot: () => void;
    retryProjectSnapshot: StoragePreparation | null;
  };

import { createRoot } from "react-dom/client";
import App from "@desktop/App";
mockWindows("main");
const mode = new URLSearchParams(location.search).get("mode");

const start = Date.now();
const preparationError = (detail: string) => ({
  code: 24117,
  data: {
    module: "project_storage",
    scenario: "preparation",
    technicalDetail: detail,
    context: { projectId: "A", token: "abc123456" },
    sources: [{ message: "storage preflight" }, { message: detail }],
  },
  message: detail,
});
const snapshot = (
  scope: string,
  status: StoragePreparation["status"],
  phase: string,
  revision = 0,
): StoragePreparation => ({
  requestId: "request:" + scope,
  scope,
  projectId: scope === "application" ? null : scope,
  projectSourcePath: scope === "application" ? null : "/source/" + scope,
  projectManagementPath: scope === "application" ? null : "/managed/" + scope,
  revision,
  status,
  lifecyclePhase: status === "ready" ? scope === "application" ? "Running" : "Active" : status === "removed" ? "Inactive" : "Preparing",
  phase,
  startedAtMs: start,
  finishedAtMs: status === "preparing" ? null : start + 100,
  error:
    status === "blocked"
      ? preparationError("Project data failed integrity validation")
      : null,
});
window.preparation = {
  application: snapshot(
    "application",
    mode === "held" ? "preparing" : "ready",
    mode === "held" ? "Inspect" : "Open",
  ),
  A: snapshot("A", "preparing", "Backup"),
  B: snapshot("B", "ready", "Open"),
};
window.calls = [];
window.publish = (scope, status, phase, revision, emit = true, extras = {}) => {
  const value = {
    ...window.preparation[scope],
    ...snapshot(scope, status, phase, revision),
    ...extras,
  };
  window.preparation[scope] = value;
  if (emit) void emitEvent("sdable-storage-preparation", value);
};
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ command, args });

    if (
      command === "plugin:event|unlisten" ||
      command === "get_app_exit_request"
    )
      return null;
    if (command === "get_startup_preparation") {
      const value = { ...window.preparation.application };
      if (mode === "held" && !window.snapshotReleased)
        return new Promise((resolve) => {
          window.releaseSnapshot = () => {
            window.snapshotReleased = true;
            resolve(value);
          };
        });
      return value;
    }
    if (command === "prepare_project" || command === "get_project_preparation")
      return window.preparation[stringArgument(args, "projectId")];
    if (command === "retry_project_preparation") {
      if (window.retryProjectSnapshot) {
        const value = window.retryProjectSnapshot;
        window.preparation[stringArgument(args, "projectId")] = value;
        return value;
      }
      throw new Error("Retry admission rejected by Host");
    }
    if (command === "get_agent_permission_attention")
      return [] satisfies import("@desktop/types/agentInteraction").PermissionAttention[];
    return null;
  },
  { shouldMockEvents: true },
);

createRoot(document.getElementById("root")!).render(<App />);
