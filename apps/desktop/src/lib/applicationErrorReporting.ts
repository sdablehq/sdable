import { isNotAdmitted } from "./lifecycleResult.ts";
import type { ActionExecution } from "../types/action";
import type { AppExitRequest } from "../types/appExit";
import type { PreparationSnapshot } from "../features/projects/useStoragePreparation";
import type { AppResponse } from "./errors";
import type { StartupDiagnostic } from "../types/startup";
import { applicationErrorResults } from "./applicationErrorResults.ts";
import { invoke, isDesktopShellAvailable, listActionExecutions } from "./desktop.ts";
import { listen } from "./events.ts";
import { reportError } from "./errorReporting.ts";
import { applicationStore } from "../state/application/applicationStore";

export function installApplicationErrorReporting(): () => void {
  const onError = (event: ErrorEvent) => reportError(event.error ?? event.message);
  const onRejection = (event: PromiseRejectionEvent) => {
    if (isNotAdmitted(event.reason)) event.preventDefault();
    else reportError(event.reason);
  };
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  const stops: (() => void)[] = [];
  let disposed = false;
  let reading = false;
  let refreshAgain = false;
  let updateObserved = false;
  const failedReads = new Set<string>();
  const actionKey = (projectId: string, executionId: string) => JSON.stringify(["action", projectId, executionId]);
  const recoveryVersions = new Map<string, string>();
  const recover = (key: string, version: string) => {
    if (recoveryVersions.get(key) === version) return false;
    recoveryVersions.set(key, version);
    failedReads.delete(key);
    return true;
  };
  const read = async (key: string, operation: () => Promise<unknown>) => {
    if (disposed || failedReads.has(key)) return;
    try { await operation(); }
    catch (error) {
      if (!isNotAdmitted(error)) failedReads.add(key);
    }
  };

  const readExecution = ({ projectId, executionId }: { projectId: string; executionId: string }) =>
    read(actionKey(projectId, executionId), async () => {
      const executions = await listActionExecutions(projectId, { kind: "action", actionId: executionId });
      applicationErrorResults.executions.reconcile(projectId, executions, [executionId]);
    });

  const reconcile = async () => {
    if (disposed || !isDesktopShellAvailable()) return;
    if (reading) { refreshAgain = true; return; }
    reading = true;
    try {
      do {
        refreshAgain = false;
        const requested = applicationErrorResults.executions.pendingReferences();
        await Promise.allSettled([
          read("diagnostics", () => invoke("get_startup_diagnostics")),
          ...requested.map(readExecution),
          ...applicationErrorResults.pendingPreparations().map(ref => read(`preparation:${ref.projectId ?? "application"}`, () => ref.projectId
            ? invoke("get_project_preparation", { projectId: ref.projectId }) : invoke("get_startup_preparation"))),
          ...(applicationErrorResults.exitPending() ? [read("exit", () => invoke("get_app_exit_request"))] : []),
          ...(applicationErrorResults.updatePending() ? [read("update", () => invoke("get_app_update"))] : []),
        ]);
      } while (refreshAgain && !disposed);
    } finally { reading = false; }
  };
  const refresh = () => { void reconcile(); };
  const visible = () => { if (document.visibilityState === "visible") refresh(); };
  const observeUpdateWhenReady = () => {
    if (updateObserved || disposed) return;
    const application = applicationStore.getState().preparation.application;
    if (!application || application.projectId !== null
      || application.status !== "ready" || application.lifecyclePhase !== "Running") return;
    updateObserved = true;
    void invoke("get_app_update").catch(() => undefined);
  };

  if (isDesktopShellAvailable()) {
    const subscriptions = [
      listen<ActionExecution>("sdable-action-execution-progress", ({ payload }) => {
        recover(actionKey(payload.projectId, payload.id), `${payload.id}:${payload.revision}`);
        applicationErrorResults.executions.observe(payload, "live");
      }),
      listen<{ sessionId: string; error: AppResponse }>("sdable-session-queue-error", ({ payload }) => reportError(payload.error)),
      listen<PreparationSnapshot>("sdable-storage-preparation", ({ payload }) => {
        const version = `${payload.requestId}:${payload.revision}`;
        const changed = recover(`preparation:${payload.projectId ?? "application"}`, version);
        applicationErrorResults.observePreparation(payload);
        if (changed && payload.projectId && payload.status === "ready") {
          const pending = applicationErrorResults.executions.pendingReferences().filter(ref => ref.projectId === payload.projectId);
          for (const ref of pending) {
            recover(actionKey(ref.projectId, ref.executionId), version);
            void readExecution(ref);
          }
        }
      }),
      listen<AppExitRequest>("sdable-app-exit-requested", ({ payload }) => { recover("exit", JSON.stringify(payload)); applicationErrorResults.observeExit(payload); }),
      listen<{ phase: string; error: AppResponse | null }>("sdable-app-update", ({ payload }) => { recover("update", JSON.stringify(payload)); applicationErrorResults.observeUpdate(payload); }),
    ];
    for (const subscription of subscriptions) {
      void subscription.then(stop => { if (disposed) stop(); else stops.push(stop); }).catch(() => undefined);
    }
    stops.push(applicationErrorResults.executions.subscribe(ref => { void readExecution(ref); }));
    stops.push(applicationStore.subscribe(observeUpdateWhenReady));
    observeUpdateWhenReady();
    const startReconciliation = () => {
      if (disposed) return;
      window.addEventListener("focus", refresh);
      document.addEventListener("visibilitychange", visible);
      refresh();
    };
    void listen<StartupDiagnostic | null>("sdable-host-diagnostics-changed", event => {
      if (!disposed && event?.payload) applicationErrorResults.observeStartupDiagnostic(event.payload);
      refresh();
    }).then(stop => {
      if (disposed) stop();
      else stops.push(stop);
      startReconciliation();
    }, startReconciliation);
  }

  return () => {
    disposed = true;
    stops.forEach(stop => stop());
    window.removeEventListener("focus", refresh);
    document.removeEventListener("visibilitychange", visible);
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
  };
}
