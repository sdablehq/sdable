import { IncidentObserver } from "./features/actions/CrashReports";
import { ResourceRecovery } from "./features/settings/ProjectResources";
import { StorageMaintenance } from "./features/projects/StorageMaintenance";
import { applicationStore, type ApplicationUpdate, type ApplicationData } from "./state/application/applicationStore";
import { publishRegisteredProject } from "./state/application/projectRegistry";
import { useApplicationStore } from "./state/application/useApplicationStore";
import { useWorkspaceOwner } from "./state/workspace/useWorkspaceStore";
import { useStore } from "zustand";
import { ProgressSteps } from "./components/ui/ProgressSteps";
import { setProjectionExitPaused } from "./actions/readAdmission";
import { DisclosureSummary } from "./components/ui/Disclosure";
import { useEffect, useRef, useState } from "react";
import { ProjectWindowLayoutProvider } from "./features/projects/ProjectWindowLayoutProvider";
import { listen } from "./lib/events";
import { reportError } from "./lib/errorReporting";
import { ProjectEntry } from "./features/projects/ProjectEntry";
import { subscribeProjectDiscussionRailOrder } from "./features/projects/projectDiscussionRailOrder";
import { forceQuitApp, getAppExitRequest, invoke, isDesktopShellAvailable, getNodeRuntimeStatus, resolveAppExit, returnFromAppUpdate } from "./lib/desktop";
import { getScenarioInitialProject } from "./lib/scenarioPreview";
import type { Project } from "./types/project";
import type { AppExitRequest } from "./types/appExit";
import { ExecutionSteps } from "./features/actions/ExecutionSteps";
import { exitStepTitle } from "./features/actions/exitStepTitle";
import { ActionButton } from "./components/ui/ActionButton";
import { ActionGroup } from "./components/ui/ActionGroup";
import { ProgressDialog } from "./components/ui/ProgressDialog";
import { ErrorProjection } from "./components/ui/ErrorProjection";
import { ErrorProjectionList } from "./components/ui/ErrorProjectionList";
import { toAppResponseError, type ApplicationCommandError } from "./lib/errors";
import { useStoragePreparation } from "./features/projects/useStoragePreparation";
import { ProjectReturnDialog } from "./features/projects/ProjectReturnDialog";
import { useProjectReturn } from "./features/projects/useProjectReturn";
import { StorageUpgradeSteps } from "./features/projects/StorageUpgradeSteps";
import { projectClosingLabel, projectOpeningNodes, projectOpeningProgressIdentity, projectOpeningRemovalLabel } from "./features/projects/projectOpeningProgress";
import { projectOpeningReadsReady, REQUIRED_OPENING_READS } from "./features/projects/projectOpeningRead";
import type { ProjectOpeningIdentity, ProjectOpeningRead, ProjectOpeningReadResult } from "./features/projects/projectOpeningRead";
import { startupRuntime } from "./lib/startupRuntime";
import { NodeRuntimePanel } from "./features/settings/NodeRuntimePanel";
import { runNodeRuntimeAction } from "./state/application/nodeRuntime";
import { setAgentSettingsError } from "./features/settings/useApplicationAgents";
import { isNotAdmitted } from "./lib/lifecycleResult";
import { useUpdateDiscovery } from "./features/settings/useUpdateDiscovery";
import { observeUpdateIntent } from "./features/settings/updateReturnIntent";
import { useLocale } from "./i18n";
import type { Translation } from "./i18n/locales";
import "./styles/app.scss";
import "./styles/app-exit.scss";
import "./styles/line-numbered-textarea.scss";
import "./styles/service-editor.scss";
import "./styles/project-opening.scss";
import "./styles/button-surfaces.scss";
import "./styles/edit-decision-group.scss";
import "./styles/spec-impacts.scss";

type OpeningResult = { status: "completed" | "failed"; error: unknown | null; observedAtMs: number };
type OpeningView = {
  identity: ProjectOpeningIdentity;
  preparationAttempt: number;
  startedAtMs: number;
  reads: Partial<Record<ProjectOpeningRead, OpeningResult>>;
  setupTask?: (() => Promise<void>) | undefined;
  setupPromise?: Promise<void>;
};
type SetupContinuation = {
  projectId: string;
  sourcePath: string;
  managementPath: string;
  task: () => Promise<void>;
  promise: Promise<void>;
  result: OpeningResult | null;
};
const latestExitRequestSequenceRef: { current: bigint | null } = { current: null };
const retiredExitRequestSequenceRef: { current: bigint | null } = { current: null };

function setupKey(project: Pick<Project, "id" | "sourcePath" | "managementPath">): string {
  return JSON.stringify([project.id, project.sourcePath, project.managementPath]);
}

function openingFor(project: Project, attempt: number, setupTask?: () => Promise<void>): OpeningView {
  return { identity: { attempt, projectId: project.id, sourcePath: project.sourcePath, managementPath: project.managementPath }, preparationAttempt: attempt, startedAtMs: Date.now(), reads: {}, setupTask };
}

function OpeningNodeSettings({ t }: { t: Translation }) {
  const runtime = useApplicationStore(state => state.runtime);
  const historical = useApplicationStore(state => state.runtimeHistorical);
  const refreshing = useApplicationStore(state => state.runtimeRefreshing);
  const busy = useApplicationStore(state => state.runtimeBusy);
  const error = useApplicationStore(state => state.runtimeSettingsError);
  function select(kind: "refresh" | "select" | "choose", command: string | null = null) {
    void runNodeRuntimeAction(kind, command, t.unknownError).catch(() => {});
  }
  return <details className="project-opening-more-errors">
    <DisclosureSummary>{t.nodeRuntimeTitle}</DisclosureSummary>
    <NodeRuntimePanel t={t} runtime={runtime} historical={historical} refreshing={refreshing} busy={busy} error={error}
      onRefresh={() => select("refresh")} onSelect={command => select("select", command)} onChoose={() => select("choose")} />
  </details>;
}

export default function App() {
  const workspace = useWorkspaceOwner();
  const selectedProjectId = useStore(workspace.store, state => state.selectedProjectId);
  const selectedProject = useApplicationStore(state => state.projects.find(project => project.id === selectedProjectId) ?? null);
  const [scenarioProject] = useState(() => getScenarioInitialProject());
  function setSelectedProject(project: Project | null) {
    if (project) publishRegisteredProject(project);
    workspace.selectProject(project?.id ?? null);
  }
  useEffect(() => {
    if (scenarioProject) setSelectedProject(scenarioProject);
  }, [scenarioProject]);
  const attempt = useRef(0);
  const returnGeneration = useRef(0);
  const [updateReturn, setUpdateReturn] = useState<{ id: number; project: Project; generation: number; failed: boolean; error?: unknown } | null>(null);
  const setupContinuations = useRef(new Map<string, SetupContinuation>());
  const observedPreparation = useRef<{ projectId: string; requestId: string } | null>(null);
  const [opening, setOpening] = useState<OpeningView | null>(() => scenarioProject?.available ? openingFor(scenarioProject, 0) : null);
  const exitRequest = useApplicationStore(data => data.exit.request);
  const updateClose = useApplicationStore(data => data.updateClose);
  const retiredUpdateCloseSequenceRef = useRef<bigint | null>(null);
  const exitRequestRef = { get current() { return applicationStore.getState().exit.request; } };
  const exitSubmittingRequestId = useApplicationStore(data => data.exit.submittingRequestId);
  function setExitSubmittingRequestId(value: ApplicationUpdate<string | null>) {
    applicationStore.setState(current => ({ exit: { ...current.exit, submittingRequestId: typeof value === "function" ? value(current.exit.submittingRequestId) : value } }));
  }
  const [confirmForceExitRequestId, setConfirmForceExitRequestId] = useState<string | null>(null);
  const exitErrorState = useApplicationStore(data => data.exit.error);
  function setExitErrorState(error: ApplicationData["exit"]["error"]) {
    applicationStore.setState(current => ({ exit: { ...current.exit, error } }));
  }
  const [maintenanceOpen, setMaintenanceOpen] = useState(false);
  const [preparationExitError, setPreparationExitError] = useState<ApplicationCommandError | null>(null);
  const [appOpeningStartedAtMs] = useState(() => Date.now());
  const { t, locale } = useLocale();
  const desktop = isDesktopShellAvailable();
  useEffect(() => desktop ? subscribeProjectDiscussionRailOrder(workspace, reportError) : undefined, [desktop, workspace]);
  const preparation = useStoragePreparation(selectedProject?.available ? selectedProject.id : null, selectedProject?.sourcePath ?? null, selectedProject?.managementPath ?? null, opening?.preparationAttempt ?? 0);
  const projectReturn = useProjectReturn({
    selectedProjectId,
    getSelectedProjectId: () => workspace.store.getState().selectedProjectId,
    selectProject,
  });
  const returnHoldsWorkspace = Boolean(projectReturn.request && selectedProjectId === projectReturn.request.projectId);
  useEffect(() => observeUpdateIntent(event => {
    if (event.kind === "started") {
      returnGeneration.current++;
      preparation.cancelReturnRecovery();
      const id = workspace.store.getState().selectedProjectId;
      const project = applicationStore.getState().projects.find(item => item.id === id && item.available);
      setUpdateReturn(project ? { id: event.id, project, generation: returnGeneration.current, failed: false } : null);
    } else {
      setUpdateReturn(current => current?.id !== event.id ? current : event.kind === "failed"
        ? { ...current, failed: true, error: event.error } : null);
    }
  }), [workspace]);
  const applicationReady = !desktop || (preparation.application?.lifecyclePhase === "Running" && preparation.application.status !== "blocked");
  useEffect(() => {
    if (desktop && applicationReady) {
      startupRuntime.start(getNodeRuntimeStatus);
    }
  }, [desktop, applicationReady]);
  useUpdateDiscovery(desktop && applicationReady);
  const projectReady = !desktop || !selectedProject?.available || preparation.projectReady;
  const activePreparation = !applicationReady ? preparation.application : selectedProject?.available && !projectReady
    && preparation.project?.projectSourcePath === selectedProject.sourcePath
    && preparation.project?.projectManagementPath === selectedProject.managementPath ? preparation.project : null;
  const openingPreparation = !applicationReady ? preparation.application : selectedProject?.available
    && preparation.project?.projectSourcePath === selectedProject.sourcePath
    && preparation.project?.projectManagementPath === selectedProject.managementPath ? preparation.project : null;
  const preparingScope = !applicationReady ? t.storageApplication : selectedProject?.name ?? t.storageProjects;
  const openingMatches = Boolean(opening && selectedProject?.available
    && opening.identity.projectId === selectedProject.id
    && opening.identity.sourcePath === selectedProject.sourcePath
    && opening.identity.managementPath === selectedProject.managementPath);
  const observed = observedPreparation.current;
  const hostRequestChanged = Boolean(openingMatches && selectedProject?.available && preparation.project
    && preparation.project.projectSourcePath === selectedProject.sourcePath
    && preparation.project.projectManagementPath === selectedProject.managementPath
    && observed?.projectId === selectedProject.id && observed.requestId !== preparation.project.requestId);
  const openingReads: OpeningView["reads"] = openingMatches && !hostRequestChanged && !preparation.returnPending ? opening!.reads : {};
  const requiredReads = opening?.setupTask ? (["setup", ...REQUIRED_OPENING_READS] as ProjectOpeningRead[]) : REQUIRED_OPENING_READS;
  const setupReady = !opening?.setupTask || openingReads.setup?.status === "completed";
  const openingReady = !hostRequestChanged && projectOpeningReadsReady(openingReads, Boolean(opening?.setupTask));
  const openingFailures = preparation.returnPending ? [] : requiredReads.flatMap((read) => openingReads[read]?.status === "failed" ? [{ read, result: openingReads[read]! }] : []);
  const openingFailure = openingFailures[0]?.result ?? null;
  const openingVisible = desktop && openingMatches && !returnHoldsWorkspace && (!applicationReady || !projectReady || !openingReady);
  const progressVisible = desktop && !returnHoldsWorkspace && (!applicationReady || openingVisible);
  const visibleProject = applicationReady && (projectReady || returnHoldsWorkspace) && setupReady && !openingVisible ? selectedProject : null;
  const workspaceVisible = desktop && Boolean(visibleProject?.available) && !exitRequest && !updateClose;
  useEffect(() => {
    if (!workspaceVisible) return;
    void invoke("start_workspace_agent_discovery").catch(error => {
      if (!isNotAdmitted(error)) setAgentSettingsError(toAppResponseError(error, t.unknownError));
    });
  }, [workspaceVisible, t.unknownError]);
  const nodeSelectionBusy = useApplicationStore(state => state.runtimeBusy);
  const hostBlocked = activePreparation?.status === "blocked";
  const preparationFailure = Boolean(preparation.readError);
  const blocked = hostBlocked || Boolean(openingFailure) || preparationFailure;
  const canCorrectOpeningRuntime = applicationReady && projectReady && !hostBlocked && !preparationFailure && openingReads.setup?.status === "failed";

  function watchSetup(view: OpeningView, promise: Promise<void>) {
    promise.then(
      () => settleSetup(view, promise, null),
      (error: unknown) => settleSetup(view, promise, error),
    );
  }

  function settleSetup(view: OpeningView, promise: Promise<void>, error: unknown | null) {
    const key = JSON.stringify([view.identity.projectId, view.identity.sourcePath, view.identity.managementPath]);
    const continuation = setupContinuations.current.get(key);
    if (continuation?.promise === promise) {
      if (error === null) setupContinuations.current.delete(key);
      else continuation.result = { status: "failed", error, observedAtMs: Date.now() };
    }
    reportOpeningRead({ identity: view.identity, read: "setup", error });
  }

  function startSetup(view: OpeningView, task: () => Promise<void>) {
    const promise = Promise.resolve().then(task);
    setupContinuations.current.set(JSON.stringify([view.identity.projectId, view.identity.sourcePath, view.identity.managementPath]), {
      projectId: view.identity.projectId, sourcePath: view.identity.sourcePath, managementPath: view.identity.managementPath,
      task, promise, result: null,
    });
    view.setupPromise = promise;
    watchSetup(view, promise);
  }

  function selectProject(project: Project | null, setup?: () => Promise<void>) {
    const sameSelection = project !== null && selectedProject !== null
      && project.id === selectedProject.id && project.sourcePath === selectedProject.sourcePath
      && project.managementPath === selectedProject.managementPath && project.available === selectedProject.available;
    if (!sameSelection || setup) { returnGeneration.current++; preparation.cancelReturnRecovery(); }
    setSelectedProject(project);
    if (sameSelection && !setup) return;
    if (!project?.available) { setOpening(null); return; }
    for (const [key, continuation] of setupContinuations.current) {
      if (continuation.projectId === project.id && (continuation.sourcePath !== project.sourcePath || continuation.managementPath !== project.managementPath)) {
        setupContinuations.current.delete(key);
      }
    }
    const continuation = setup ? null : setupContinuations.current.get(setupKey(project));
    const next = openingFor(project, ++attempt.current, setup ?? continuation?.task);
    if (setup) startSetup(next, setup);
    else if (continuation) {
      if (continuation.result) next.reads.setup = continuation.result;
      else { next.setupPromise = continuation.promise; watchSetup(next, continuation.promise); }
    }
    setOpening(next);
  }

  function reportOpeningRead(result: ProjectOpeningReadResult) {
    setOpening((current) => {
      const actual = current?.identity;
      const incoming = result.identity;
      if (!actual || actual.attempt !== incoming.attempt || actual.projectId !== incoming.projectId
        || actual.sourcePath !== incoming.sourcePath || actual.managementPath !== incoming.managementPath) return current;
      if (projectOpeningReadsReady(current.reads, Boolean(current.setupTask))) return current;
      const previous = current.reads[result.read];
      const next: OpeningResult = { status: result.error === null ? "completed" : "failed", error: result.error, observedAtMs: Date.now() };
      if (previous?.status === next.status && previous.error === next.error) return current;
      return { ...current, reads: { ...current.reads, [result.read]: next } };
    });
  }

  function retryOpeningRead(restartSetup = false) {
    if (!selectedProject?.available) return;
    const next = openingFor(selectedProject, ++attempt.current, opening?.setupTask);
    next.preparationAttempt = opening?.preparationAttempt ?? next.preparationAttempt;
    if (opening?.setupTask) {
      if (opening.reads.setup?.status === "completed" && !restartSetup) next.reads.setup = opening.reads.setup;
      else {
        if (!opening.reads.setup && opening.setupPromise) {
          next.setupPromise = opening.setupPromise;
          watchSetup(next, opening.setupPromise);
        } else startSetup(next, opening.setupTask);
      }
    }
    setOpening(next);
  }

  useEffect(() => {
    const snapshot = preparation.project;
    if (!selectedProject?.available || !snapshot || snapshot.projectSourcePath !== selectedProject.sourcePath
      || snapshot.projectManagementPath !== selectedProject.managementPath) return;
    const previous = observedPreparation.current;
    observedPreparation.current = { projectId: selectedProject.id, requestId: snapshot.requestId };
    if (previous?.projectId === selectedProject.id && previous.requestId !== snapshot.requestId) retryOpeningRead(true);
  }, [selectedProject?.id, selectedProject?.sourcePath, selectedProject?.managementPath, preparation.project?.requestId]);
  const usesMacOSOverlayTitleBar = isDesktopShellAvailable() && navigator.userAgent.includes("Macintosh");
  const exitSubmitting = exitRequest !== null && exitSubmittingRequestId === exitRequest.requestId;
  const confirmForceExit = exitRequest !== null && confirmForceExitRequestId === exitRequest.requestId;
  const exitError = exitRequest !== null && exitErrorState?.requestId === exitRequest.requestId ? exitErrorState.error : null;
  const exitInProgress = exitRequest !== null && ["waitingForPreparation", "stoppingWork", "disconnectingAgents", "finishing", "forcing"].includes(exitRequest.phase);
  const exitAwaitingDecision = exitRequest?.phase === "awaitingDecision";
  const exitFailed = exitRequest?.phase === "failed";
  const exitProgressText = exitRequest?.phase === "waitingForPreparation" ? t.appExitWaitingForPreparation
    : exitRequest?.phase === "disconnectingAgents" ? t.appExitDisconnectingAgents
    : exitRequest?.phase === "finishing" ? t.appExitFinishing
    : exitRequest?.phase === "forcing" ? t.appExitForcing
    : exitRequest?.phase === "stoppingWork" ? t.appExitStopping : t.appExitCleaning;
  const updateCloseRecoverable = updateClose !== null && (updateClose.phase === "failed" || updateClose.phase === "awaitingDecision");
  const updateReturnVisible = Boolean(updateReturn?.failed && updateReturn.generation === returnGeneration.current) || updateCloseRecoverable;
  const updateProgressVisible = !exitRequest && (updateClose !== null || updateReturnVisible);
  const updateCloseStageText = updateClose?.closeStage === "quiescing" ? t.appExitStopping
    : updateClose?.closeStage === "closing" ? t.appExitCleaning
    : updateClose?.closeStage === "terminated" ? t.appExitFinishing : t.appExitCleaning;
  const updateCloseTitle = updateClose?.phase === "awaitingDecision" ? t.appExitPendingTitle
    : updateClose?.phase === "failed" || updateReturnVisible ? t.appExitCleanupFailedTitle : t.appExitProgressTitle;
  const updateCloseDetail = updateClose ? [...updateClose.notices, ...updateClose.failures].join("\n") || undefined : undefined;

  function setExitCommandError(requestId: string, error: string | ApplicationCommandError | null) {
    if (exitRequestRef.current?.requestId === requestId) {
      setExitErrorState(error === null ? null : { requestId, error });
    }
  }

  function acceptExitRequest(request: AppExitRequest, preserveLocalErrorFor?: string): boolean {
    if (request.closeIntent === "update") {
      const sequence = BigInt(request.requestId);
      if (retiredUpdateCloseSequenceRef.current !== null && sequence <= retiredUpdateCloseSequenceRef.current) return false;
      const current = applicationStore.getState().updateClose;
      if (current && current.requestId === request.requestId && current.revision > request.revision) return false;
      applicationStore.setState({ updateClose: request.closeStage === "terminated" ? null : request });
      return false;
    }
    applicationStore.setState({ updateClose: null });
    const sequence = BigInt(request.requestId);
    const latestSequence = latestExitRequestSequenceRef.current;
    const retiredSequence = retiredExitRequestSequenceRef.current;
    if ((retiredSequence !== null && sequence <= retiredSequence) || (latestSequence !== null && sequence < latestSequence)) return false;
    const current = exitRequestRef.current;
    if (current?.requestId === request.requestId && current.revision > request.revision) return false;
    if (current?.requestId !== request.requestId) { returnGeneration.current++; preparation.cancelReturnRecovery(); }
    if (current && current.requestId !== request.requestId) {
      const currentSequence = BigInt(current.requestId);
      retiredExitRequestSequenceRef.current = retiredSequence === null || currentSequence > retiredSequence ? currentSequence : retiredSequence;
    }
    if (latestSequence === null || sequence > latestSequence) latestExitRequestSequenceRef.current = sequence;
    setProjectionExitPaused(true);
    applicationStore.setState(current => ({ exit: {
      request,
      submittingRequestId: current.exit.submittingRequestId === request.requestId ? null : current.exit.submittingRequestId,
      error: preserveLocalErrorFor === request.requestId && current.exit.error?.requestId === request.requestId
        ? current.exit.error
        : request.diagnostics?.length ? null : request.failures.length ? { requestId: request.requestId, error: request.failures.join("; ") } : null,
    } }));
    setConfirmForceExitRequestId(currentId => currentId === request.requestId ? currentId : null);
    return true;
  }

  function clearExitRequest(requestId: string): boolean {
    if (exitRequestRef.current?.requestId !== requestId) return false;
    const sequence = BigInt(requestId);
    const retiredSequence = retiredExitRequestSequenceRef.current;
    retiredExitRequestSequenceRef.current = retiredSequence === null || sequence > retiredSequence ? sequence : retiredSequence;
    setProjectionExitPaused(false);
    applicationStore.setState(current => ({ exit: {
      request: null,
      submittingRequestId: current.exit.submittingRequestId === requestId ? null : current.exit.submittingRequestId,
      error: current.exit.error?.requestId === requestId ? null : current.exit.error,
    } }));
    setConfirmForceExitRequestId(currentId => currentId === requestId ? null : currentId);
    return true;
  }

  useEffect(() => {
    if (!isDesktopShellAvailable()) return;
    let disposed = false;
    let eventCount = 0;
    let unlisten: Array<() => void> = [];
    const requested = listen<AppExitRequest>("sdable-app-exit-requested", (event) => {
      eventCount += 1;
      acceptExitRequest(event.payload);
    });
    void Promise.allSettled([requested]).then((listeners) => {
      const cleanup = listeners.flatMap((result) => result.status === "fulfilled" ? [result.value] : []);
      if (listeners.some((result) => result.status === "rejected")) {
        cleanup.forEach((stop) => stop());
        console.error("Sdable app-exit listeners failed", listeners);
        return;
      }
      if (disposed) { cleanup.forEach((stop) => stop()); return; }
      unlisten = cleanup;
      const beforeLookup = eventCount;
      void getAppExitRequest().then((request) => {
        if (disposed) return;
        if (request) acceptExitRequest(request);
        else {
          applicationStore.setState({ updateClose: null });
          if (beforeLookup === eventCount && exitRequestRef.current) clearExitRequest(exitRequestRef.current.requestId);
        }
      }).catch((reason: unknown) => {
        console.error("Sdable pending app-exit request lookup failed", reason);
      });
    });
    return () => { disposed = true; unlisten.forEach((stop) => stop()); };
  }, []);

  function recoverCurrentProject(project: Project, generation: number) {
    const isCurrent = () => {
      const current = applicationStore.getState();
      const registered = current.projects.find(item => item.id === project.id);
      return generation === returnGeneration.current && !current.exit.request
        && workspace.store.getState().selectedProjectId === project.id && registered?.available === true
        && registered.sourcePath === project.sourcePath && registered.managementPath === project.managementPath
        && current.preparation.application?.lifecyclePhase === "Running" && current.preparation.application.status !== "blocked";
    };
    preparation.recoverAfterReturn(isCurrent, () => setOpening(openingFor(project, ++attempt.current)));
  }

  async function returnFromUpdate() {
    const intent = updateReturn?.failed && updateReturn.generation === returnGeneration.current ? updateReturn : null;
    const close = applicationStore.getState().updateClose;
    const recoverable = close !== null && (close.phase === "failed" || close.phase === "awaitingDecision");
    if (!intent && !recoverable) return;
    const generation = intent?.generation ?? returnGeneration.current;
    try {
      await returnFromAppUpdate();
    } catch (reason: unknown) {
      reportError(toAppResponseError(reason, t.unknownError));
      return;
    }
    if (generation !== returnGeneration.current) return;
    if (close) retiredUpdateCloseSequenceRef.current = BigInt(close.requestId);
    applicationStore.setState({ updateClose: null });
    setUpdateReturn(null);
    const project = intent?.project ?? (selectedProject?.available ? selectedProject : null);
    if (project) recoverCurrentProject(project, generation);
  }

  async function cancelExit(requestId: string) {
    if (exitRequestRef.current?.requestId !== requestId) return;
    const project = selectedProject?.available ? selectedProject : null;
    const generation = returnGeneration.current;
    setExitSubmittingRequestId(requestId);
    try {
      await resolveAppExit(requestId, false);
      if (!clearExitRequest(requestId) || !project) return;
      recoverCurrentProject(project, generation);
    } catch (reason: unknown) {
      setExitCommandError(requestId, toAppResponseError(reason, t.unknownError));
      if (exitRequestRef.current?.requestId === requestId) {
        void getAppExitRequest().then((request) => { if (request) acceptExitRequest(request, requestId); })
          .catch((lookupError: unknown) => console.error("Sdable app-exit state lookup failed", lookupError));
      }
    } finally {
      setExitSubmittingRequestId((currentId) => currentId === requestId ? null : currentId);
    }
  }

  async function confirmExit(requestId: string) {
    if (exitRequestRef.current?.requestId !== requestId) return;
    setExitSubmittingRequestId(requestId);
    setExitCommandError(requestId, null);
    try {
      const result = await resolveAppExit(requestId, true);
      if (exitRequestRef.current?.requestId === requestId && result && (result.failures.length > 0 || result.notices.length > 0)) {
        const request = await getAppExitRequest();
        if (request) acceptExitRequest(request);
      }
    } catch (reason: unknown) {
      setExitCommandError(requestId, toAppResponseError(reason, t.unknownError));
      void getAppExitRequest().then((request) => { if (request) acceptExitRequest(request, requestId); })
        .catch((lookupError: unknown) => console.error("Sdable app-exit state lookup failed", lookupError));
    } finally {
      setExitSubmittingRequestId((currentId) => currentId === requestId ? null : currentId);
    }
  }

  async function forceQuit(requestId: string) {
    if (exitRequestRef.current?.requestId !== requestId || !["awaitingDecision", "failed"].includes(exitRequestRef.current.phase)) return;
    setExitSubmittingRequestId(requestId);
    try {
      await forceQuitApp(requestId);
      if (exitRequestRef.current?.requestId === requestId) {
        const failure = new Error(t.appExitForceDidNotClose);
        reportError(failure);
        throw failure;
      }
    } catch (reason: unknown) {
      setExitCommandError(requestId, toAppResponseError(reason, t.unknownError));
    } finally {
      setExitSubmittingRequestId((currentId) => currentId === requestId ? null : currentId);
    }
  }

  return (
    <ProjectWindowLayoutProvider projectKey={visibleProject ? setupKey(visibleProject) : null}><div className={`app-shell${visibleProject ? " app-shell--workspace" : " app-shell--library"}${usesMacOSOverlayTitleBar ? " app-shell--macos-titlebar" : ""}`}>
      {applicationReady && <ProjectEntry
        selectedProject={visibleProject} onProjectSelected={selectProject} onReturnProject={projectReturn.beginProjectReturn} openingIdentity={visibleProject && openingMatches ? opening?.identity : null}
        onOpeningRead={reportOpeningRead} />}
      </div>
      {desktop && applicationReady && <IncidentObserver locale={locale} />}
      {updateProgressVisible && <ProgressDialog title={updateCloseTitle} busy={!updateReturnVisible}
        closeLabel={t.close} dismissible={false} onClose={() => {}}
        actions={updateReturnVisible && <ActionButton purpose="assist" onClick={() => void returnFromUpdate()}>{t.appExitCancel}</ActionButton>}>
        {updateClose && <ProgressSteps identity={updateClose.requestId} label={t.appExitProgressTitle} locale={locale} items={[{
          id: "update-close", title: updateCloseStageText, status: updateCloseRecoverable ? "failed" : "running",
          statusLabel: updateCloseRecoverable ? updateCloseTitle : t.statusCheckRunning, detail: updateCloseDetail,
        }]} />}
        <ErrorProjectionList errors={[...(updateClose?.diagnostics ?? []), ...(updateReturn?.failed && updateReturn.error != null ? [updateReturn.error] : [])]} compact locale={locale} />
      </ProgressDialog>}
      {progressVisible && !updateProgressVisible && !exitRequest && <ProgressDialog
        title={blocked
          ? !applicationReady ? t.storagePreparationBlocked : selectedProject?.available ? t.projectOpeningFailedTitle : t.storagePreparationBlocked
          : selectedProject?.available ? t.projectOpeningTitle : t.storagePreparationTitle(preparingScope)}
        context={selectedProject?.available ? selectedProject.name : undefined}
        startedAtMs={openingVisible ? opening!.startedAtMs : activePreparation?.startedAtMs ?? appOpeningStartedAtMs}
        finishedAtMs={hostBlocked ? activePreparation?.finishedAtMs ?? undefined : openingFailures.length ? Math.min(...openingFailures.map(({ result }) => result.observedAtMs)) : undefined}
        busy={!blocked}
        focusTitleOnOpen={!applicationReady}
        status={!blocked ? (locale === "zh-CN" ? "进行中…" : "In progress…") : undefined}
        closeLabel={t.close}
        dismissible={false}
        onClose={() => {}}
        actions={<ActionGroup secondary={<>
          {blocked && <ActionButton purpose="assist" onClick={() => setMaintenanceOpen(true)}>{t.details}</ActionButton>}
          {applicationReady ? <ActionButton purpose="manage" onClick={() => selectProject(null)}>{t.storagePreparationBackToProjects}</ActionButton>
            : <ActionButton purpose="manage" onClick={() => {
              setPreparationExitError(null);
              void invoke("request_preparation_exit").catch((reason: unknown) => setPreparationExitError(toAppResponseError(reason, t.unknownError)));
            }}>{t.storagePreparationQuit}</ActionButton>}
        </>} primary={(hostBlocked || preparationFailure)
          ? <ActionButton purpose="manage" onClick={() => void (!applicationReady ? preparation.retryApplication() : preparation.retryProject(selectedProject!.id))}>{t.retry}</ActionButton>
          : !hostBlocked && !preparationFailure && openingFailure ? <ActionButton purpose="manage" disabled={canCorrectOpeningRuntime && nodeSelectionBusy} onClick={() => retryOpeningRead()}>{t.retry}</ActionButton> : null} />}
      >
        {(!applicationReady || !projectReady) && (() => {
          const phaseLabel = projectClosingLabel(activePreparation, locale) ?? projectOpeningRemovalLabel(activePreparation, locale) ?? (activePreparation?.lifecyclePhase === "Activating" ? (hostBlocked
              ? locale === "zh-CN" ? "启用业务失败" : "Activation failed"
              : locale === "zh-CN" ? "正在启用业务" : "Activating")
            : hostBlocked ? t.storagePreparationBlocked
              : activePreparation ? t.storagePreparationPhase(activePreparation.phase) : t.storagePreparationConnecting);
          if (!applicationReady && !selectedProject?.available && !openingPreparation?.objects?.length) return <div role="status"><ProgressSteps
            identity={activePreparation?.requestId ?? "application-preparation"} locale={locale} label={t.storagePreparationTitle(preparingScope)}
            items={[{ id: "application:preparation", title: phaseLabel, statusLabel: phaseLabel, relations: "known", dependsOn: [],
              status: hostBlocked ? activePreparation?.error ? "failed" : "blocked" : activePreparation ? "running" : "pending" }]} />
          </div>;
          return <p role="status">{phaseLabel}</p>;
        })()}
        {selectedProject?.available && openingMatches ? <ProgressSteps
          identity={projectOpeningProgressIdentity(opening!.identity)} locale={locale} label={t.projectOpeningTitle}
          items={projectOpeningNodes({ preparation: openingPreparation, dataReady: applicationReady && projectReady,
            hasSetup: Boolean(opening?.setupTask), reads: openingReads, locale, t })} />
          : Boolean(openingPreparation?.objects?.length) && <StorageUpgradeSteps snapshot={openingPreparation!} t={t} locale={locale} />}
        {canCorrectOpeningRuntime && <OpeningNodeSettings key={opening?.identity.attempt} t={t} />}
        {activePreparation?.error && <ErrorProjection error={activePreparation.error} />}
        {openingFailures[0] && <ErrorProjection error={openingFailures[0].result.error} />}
        {openingFailures.length > 0 && selectedProject?.available && projectReady && <ResourceRecovery key={selectedProject.id} projectId={selectedProject.id} locale={locale} />}
        {openingFailures.length > 1 && <details className="project-opening-more-errors"><DisclosureSummary>{t.projectOpeningMoreErrors(openingFailures.length - 1)}</DisclosureSummary>
          {openingFailures.slice(1).map(({ read, result }) => <ErrorProjection key={read} error={result.error} />)}
        </details>}
        {preparation.readError !== null && preparation.readError !== undefined && <ErrorProjection error={preparation.readError} locale={locale} fallback={locale === "zh-CN" ? "无法确认数据准备状态，请重试读取。" : "Could not confirm data preparation. Try reading its status again."} />}
        {preparationExitError && <ErrorProjection error={preparationExitError} />}
      </ProgressDialog>}
      {maintenanceOpen && <StorageMaintenance t={t} locale={locale} onClose={() => setMaintenanceOpen(false)} />}
      <ProjectReturnDialog request={projectReturn.request} snapshot={projectReturn.snapshot}
        failed={projectReturn.failed} errors={projectReturn.errors} locale={locale} t={t}
        onRetry={projectReturn.retryProjectReturn} onReadAgain={projectReturn.readProjectReturn} />
      {exitRequest && <ProgressDialog title={t.appExitProgressTitle} closeLabel={t.close}
        dismissible={false} busy={exitInProgress || exitSubmitting} onClose={() => {}}
        status={exitInProgress ? (locale === "zh-CN" ? "进行中…" : "In progress…") : undefined}
        actions={confirmForceExit && (exitAwaitingDecision || exitFailed) ? <section className="app-exit-force-confirmation">
          <p className="app-exit-force-warning">{t.appExitForceWarning}</p>
          <ActionGroup secondary={<ActionButton purpose="assist" onClick={() => setConfirmForceExitRequestId(null)} disabled={exitSubmitting}>{t.appExitCancelForceQuit}</ActionButton>}
            primary={<ActionButton purpose="destructive" onClick={() => void forceQuit(exitRequest.requestId)} disabled={exitSubmitting}>{t.appExitConfirmForceQuit}</ActionButton>} />
        </section> : !exitInProgress && <ActionGroup secondary={<>
          <ActionButton purpose="assist" onClick={() => void cancelExit(exitRequest.requestId)} disabled={exitSubmitting}>{t.appExitCancel}</ActionButton>
          {(exitAwaitingDecision || exitFailed) && <ActionButton purpose="destructive" onClick={() => setConfirmForceExitRequestId(exitRequest.requestId)} disabled={exitSubmitting}>{t.appExitForceQuit}</ActionButton>}
        </>} primary={<ActionButton purpose={exitFailed ? "manage" : "destructive"} onClick={() => void confirmExit(exitRequest.requestId)} disabled={exitSubmitting}>{exitFailed ? t.appExitRetry : t.appExitContinue}</ActionButton>} />}>
        {!exitInProgress && <p className="muted">{exitFailed ? t.appExitCleanupPendingDescription
          : t.appExitPendingDescription(exitRequest.agentTurnCount, exitRequest.processCount, exitRequest.projectCount, exitRequest.previewCount)}</p>}
        {!exitInProgress && exitRequest.notices.length > 0 && <ul>{exitRequest.notices.map((notice, index) => <li key={index}>{notice}</li>)}</ul>}
        {!exitInProgress && exitRequest.blockers.length > 0 && <section className="app-exit-blockers" aria-label={t.appExitBlockersTitle}>
          <ul>{exitRequest.blockers.map((blocker, index) => <li key={index}>
            <span className="app-exit-blocker-kind">{t.appExitBlockerKind(blocker.kind)}</span>
            <span className="app-exit-blocker-content"><strong>{blocker.title}</strong>{blocker.context && <small>{blocker.context}</small>}</span>
          </li>)}</ul>
        </section>}
        <ErrorProjectionList errors={[...(exitError ? [typeof exitError === "string" ? t.appExitFailedDescription(exitError) : exitError] : []), ...(exitRequest.diagnostics ?? [])]} locale={locale} />
        {exitInProgress && !exitRequest.steps.length && <ProgressSteps identity={exitRequest.requestId} items={[{
          id: exitRequest.phase, title: exitProgressText, statusLabel: exitProgressText, status: exitRequest.phase === "waitingForPreparation" ? "pending" : "running",
        }]} locale={locale} label={t.appExitProgressTitle} />}
        {exitRequest.steps.length > 0 && <ExecutionSteps executionId={`exit:${exitRequest.requestId}`} steps={exitRequest.steps}
          locale={locale} label={t.appExitProgressTitle} needsInput={exitAwaitingDecision}
          titleForStep={step => exitStepTitle(step.key, locale, applicationStore.getState().projects)} />}
      </ProgressDialog>}
    </ProjectWindowLayoutProvider>
  );
}
