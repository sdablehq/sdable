import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { useEffect, useRef, useState } from "react";
import { listen } from "../../lib/events";
import { invoke, isDesktopShellAvailable, projectScopes } from "../../lib/desktop";
import { clearRetainedHistories } from "../../state/project/historyRetention";
import { refreshRegisteredProjects } from "../../state/application/projectRegistry";

import type { PreparationSnapshot } from "../../types/storage.ts";
export type { PreparationSnapshot, StorageUpgradeObject, StorageUpgradeStatus, StorageUpgradeStep } from "../../types/storage.ts";

function publishSnapshot(snapshot: PreparationSnapshot) {
  const previous = snapshot.projectId ? applicationStore.getState().preparation.projects[snapshot.projectId] ?? null
    : applicationStore.getState().preparation.application;
  if (newer(previous, snapshot) !== snapshot) return;
  if (snapshot.projectId && (snapshot.status === "removed" || snapshot.status === "closed" && snapshot.lifecyclePhase === "Inactive")
    && !(previous?.status === snapshot.status && previous.lifecyclePhase === snapshot.lifecyclePhase)) {
    clearRetainedHistories(projectScopes.scope(snapshot.projectId));
  }
  applicationStore.setState(current => ({ preparation: snapshot.projectId
    ? { ...current.preparation, projects: { ...current.preparation.projects, [snapshot.projectId]: newer(current.preparation.projects[snapshot.projectId] ?? null, snapshot) } }
    : { ...current.preparation, application: newer(current.preparation.application, snapshot) } }));
  if (snapshot.projectId && snapshot.status === "removed" && (previous?.status !== "removed"
    || previous.requestId !== snapshot.requestId || previous.revision !== snapshot.revision
    || applicationStore.getState().projectOperations.refresh?.error)) {
    void refreshRegisteredProjects().catch(() => {  });
  }
}
export function publishProjectPreparation(snapshot: PreparationSnapshot) {
  publishSnapshot(snapshot);
}

const PROJECT_PREPARATION_READ_INTERVAL_MS = 2_500;

let startupRead: Promise<PreparationSnapshot> | null = null;
const projectReads = new Map<string, Promise<PreparationSnapshot | null>>();
const actionRequests = new Map<string, symbol>();
function beginAction(scope: string) {
  const request = Symbol();
  actionRequests.set(scope, request);
  return request;
}
function finishAction(scope: string, request: symbol) {
  if (actionRequests.get(scope) === request) actionRequests.delete(scope);
}
function readStartupPreparation(): Promise<PreparationSnapshot> {
  if (startupRead) return startupRead;
  startupRead = invoke<PreparationSnapshot>("get_startup_preparation").then(snapshot => { publishSnapshot(snapshot); return snapshot; }).finally(() => { startupRead = null; });
  return startupRead;
}

export function readProjectPreparation(projectId: string, reportFailure = true): Promise<PreparationSnapshot | null> {
  const pending = projectReads.get(projectId);
  if (pending) return pending;
  const request = invoke<PreparationSnapshot | null>("get_project_preparation", { projectId }, { reportFailure }).then(snapshot => { if (snapshot) publishSnapshot(snapshot); return snapshot; }).finally(() => { projectReads.delete(projectId); });
  projectReads.set(projectId, request);
  return request;
}

function newer(current: PreparationSnapshot | null, incoming: PreparationSnapshot): PreparationSnapshot {
  if (!current) return incoming;
  if (incoming.revision > current.revision) return incoming;
  return incoming.revision === current.revision && incoming.requestId === current.requestId ? incoming : current;
}

export function useStoragePreparation(projectId: string | null, sourcePath: string | null, managementPath: string | null, openingAttempt = 0) {
  const desktop = isDesktopShellAvailable();
  const state = useApplicationStore(data => data.preparation);
  const { application, projects } = state;
  const project = projectId ? projects[projectId] ?? null : null;
  const scope = projectId ? JSON.stringify([projectId, sourcePath, managementPath]) : "application";
  const openingKey = JSON.stringify([scope, openingAttempt]);
  const currentOpening = useRef(openingKey);
  currentOpening.current = openingKey;
  const [acceptedOpening, setAcceptedOpening] = useState<{ key: string; requestId: string } | null>(null);
  const returnIntent = useRef<{ id: string; scope: string; source: string | null; management: string | null; isCurrent: () => boolean; reopen: () => void } | null>(null);
  const [returnPending, setReturnPending] = useState(false);
  const waitingRequestId = acceptedOpening?.key === openingKey && acceptedOpening.requestId === project?.requestId
    && project.status === "preparing" ? project.requestId : null;
  const registryError = useApplicationStore(data => data.projectOperations.refresh?.error ?? null);
  const readError = state.readErrors[scope] ?? state.readErrors.application ?? null;
  const actionError = state.actionErrors[scope] ?? state.actionErrors.application ?? null;
  function acknowledgeProject(snapshot: PreparationSnapshot, id: string) {
    if (currentOpening.current === openingKey && id === projectId && snapshot.projectId === id
      && applicationStore.getState().preparation.projects[id]?.requestId === snapshot.requestId
      && snapshot.projectSourcePath === sourcePath && snapshot.projectManagementPath === managementPath) setAcceptedOpening({ key: openingKey, requestId: snapshot.requestId });
  }
  function setApplication(value: (current: PreparationSnapshot | null) => PreparationSnapshot) {
    applicationStore.setState(current => ({ preparation: { ...current.preparation, application: value(current.preparation.application) } }));
  }
  function setReadError(error: unknown, target = scope) {
    applicationStore.setState(current => ({ preparation: { ...current.preparation, readErrors: { ...current.preparation.readErrors, [target]: error } } }));
  }
  function setActionError(error: unknown, target = scope, request?: symbol) {
    if (request !== undefined && actionRequests.get(target) !== request) return;
    applicationStore.setState(current => ({ preparation: { ...current.preparation, actionErrors: { ...current.preparation.actionErrors, [target]: error } } }));
  }

  function cancelReturnRecovery() {
    returnIntent.current = null;
    setReturnPending(false);
  }

  async function readReturnRecovery(intent: NonNullable<typeof returnIntent.current>): Promise<boolean> {
    const valid = () => {
      if (returnIntent.current !== intent) return false;
      if (intent.isCurrent()) return true;
      returnIntent.current = null;
      setReturnPending(false);
      return false;
    };
    try {
      const previous = projectReads.get(intent.id);
      if (previous) await previous.catch(() => null);
      if (!valid()) return false;
      const snapshot = await readProjectPreparation(intent.id);
      if (!valid()) return false;
      const latest = applicationStore.getState().preparation.projects[intent.id];
      if (!snapshot || latest?.requestId !== snapshot.requestId || latest.revision !== snapshot.revision) {
        throw new Error("返回应用后无法确认项目准备状态，请重试读取。");
      }
      setReadError(null, intent.scope);
      returnIntent.current = null;
      setReturnPending(false);
      if (snapshot.projectId === intent.id && snapshot.projectSourcePath === intent.source
        && snapshot.projectManagementPath === intent.management && snapshot.status === "closed"
        && snapshot.lifecyclePhase === "Inactive") intent.reopen();
      return true;
    } catch (error) {
      if (valid()) setReadError(error, intent.scope);
      return false;
    }
  }

  function recoverAfterReturn(isCurrent: () => boolean, reopen: () => void) {
    if (!projectId || !isCurrent()) return;
    const intent = { id: projectId, scope, source: sourcePath, management: managementPath, isCurrent, reopen };
    returnIntent.current = intent;
    setReturnPending(true);
    void readReturnRecovery(intent);
  }

  useEffect(() => {
    if (!desktop) return;
    let disposed = false;
    let stop: (() => void) | null = null;
    void listen<PreparationSnapshot>("sdable-storage-preparation", ({ payload }) => {
      if (disposed) return;
      publishSnapshot(payload);
    }).then((listener) => {
      if (disposed) { listener(); return; }
      stop = listener;
      return readStartupPreparation();
    }).then((snapshot) => {
      if (!disposed && snapshot) { setApplication((current) => newer(current, snapshot)); setReadError(null, "application"); }
    }).catch((error: unknown) => {
      if (!disposed) setReadError(error, "application");
    });
    return () => { disposed = true; stop?.(); };
  }, [desktop]);

  useEffect(() => {
    if (!desktop) return;
    let disposed = false;
    const refresh = () => {
      void readStartupPreparation().then((snapshot) => {
        if (!disposed) { setApplication((current) => newer(current, snapshot)); setReadError(null, "application"); }
      }).catch((error: unknown) => {
        if (!disposed) setReadError(error, "application");
      });
    };
    const onVisible = () => { if (document.visibilityState === "visible") refresh(); };
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      disposed = true;
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [desktop, application?.status, application?.lifecyclePhase]);

  useEffect(() => {
    if (!desktop || !projectId || returnPending || application?.lifecyclePhase !== "Running" || application.status === "blocked") return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const isCurrent = () => !disposed && !returnIntent.current && currentOpening.current === openingKey;
    const isWaiting = () => {
      if (!isCurrent() || waitingRequestId === null) return false;
      const current = applicationStore.getState().preparation;
      const snapshot = current.projects[projectId];
      return current.application?.lifecyclePhase === "Running" && current.application.status !== "blocked"
        && snapshot?.requestId === waitingRequestId && snapshot.status === "preparing"
        && snapshot.projectSourcePath === sourcePath && snapshot.projectManagementPath === managementPath;
    };
    const refresh = async (reportFailure: boolean) => {
      try {
        const snapshot = await readProjectPreparation(projectId, reportFailure);
        if (isCurrent() && snapshot && snapshot.projectSourcePath === sourcePath && snapshot.projectManagementPath === managementPath) {
          setReadError(null);
        }
      } catch (error) {
        if (reportFailure && isCurrent()) setReadError(error);
      }
    };
    function schedule() {
      if (!isWaiting()) return;
      timer = setTimeout(() => {
        if (isWaiting()) void refresh(false).then(schedule);
      }, PROJECT_PREPARATION_READ_INTERVAL_MS);
    }
    const onFocus = () => { void refresh(true); };
    const onVisible = () => { if (document.visibilityState === "visible") onFocus(); };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisible);
    schedule();
    return () => {
      disposed = true;
      clearTimeout(timer);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [desktop, projectId, sourcePath, managementPath, openingKey, waitingRequestId, returnPending, application?.status, application?.lifecyclePhase]);

  useEffect(() => {
    if (!desktop || !projectId || application?.lifecyclePhase !== "Running" || application.status === "blocked") return;
    let disposed = false;
    const request = beginAction(scope);
    setActionError(null, scope, request);
    void invoke<PreparationSnapshot>("prepare_project", { projectId }).then((snapshot) => {
      publishSnapshot(snapshot);
      if (!disposed) acknowledgeProject(snapshot, projectId);
    }).catch((error: unknown) => {
      if (!disposed) setActionError(error, scope, request);
    }).finally(() => { finishAction(scope, request); });
    return () => { disposed = true; };
  }, [desktop, projectId, sourcePath, managementPath, application?.status, application?.lifecyclePhase, openingKey]);

  async function retryApplication(): Promise<boolean> {
    const current = applicationStore.getState().preparation;
    if (current.readErrors.application && !current.actionErrors.application && current.application?.status !== "blocked") {
      setReadError(null, "application");
      try {
        await readStartupPreparation();
        return true;
      } catch (error) {
        setReadError(error, "application");
        return false;
      }
    }
    const request = beginAction("application");
    setActionError(null, "application", request);
    try {
      const snapshot = await invoke<PreparationSnapshot>("retry_startup_preparation");
      setApplication((current) => newer(current, snapshot));
      return true;
    } catch (error) {
      setActionError(error, "application", request);
      return false;
    } finally { finishAction("application", request); }
  }

  async function retryProject(id: string): Promise<boolean> {
    const actionScope = id === projectId ? scope : id;
    if (returnIntent.current?.id === id) return readReturnRecovery(returnIntent.current);
    const current = applicationStore.getState().preparation;
    if (!current.actionErrors[actionScope] && current.actionErrors.application) return retryApplication();
    if (current.readErrors[actionScope] && !current.actionErrors[actionScope]
      && current.projects[id]?.status !== "blocked" && current.projects[id]?.status !== "removed") {
      setReadError(null, actionScope);
      try {
        await readProjectPreparation(id);
        return true;
      } catch (error) {
        setReadError(error, actionScope);
        return false;
      }
    }
    if (!current.actionErrors[actionScope] && current.readErrors.application
      && current.projects[id]?.status !== "blocked" && current.projects[id]?.status !== "removed") return retryApplication();
    const request = beginAction(actionScope);
    setActionError(null, actionScope, request);
    try {
      if (applicationStore.getState().preparation.projects[id]?.status === "removed") {
        await refreshRegisteredProjects();
        return true;
      }
      const snapshot = await invoke<PreparationSnapshot>("retry_project_preparation", { projectId: id });
      publishSnapshot(snapshot);
      acknowledgeProject(snapshot, id);
      return true;
    } catch (error) {
      setActionError(error, actionScope, request);
      return false;
    } finally { finishAction(actionScope, request); }
  }

  const projectReady = !returnPending && acceptedOpening?.key === openingKey && acceptedOpening.requestId === project?.requestId && project?.lifecyclePhase === "Active" && project.status !== "blocked" && project.status !== "removed"
    && project.projectSourcePath === sourcePath && project.projectManagementPath === managementPath;
  return { application, project, projectReady, returnPending,
    readError: actionError ?? (project?.status === "removed" ? registryError : null) ?? readError,
    retryApplication, retryProject, recoverAfterReturn, cancelReturnRecovery };
}
