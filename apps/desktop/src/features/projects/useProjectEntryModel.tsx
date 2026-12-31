import type { ChangeProjection, ChangeSummaryProjection } from "../../types/projection";
import { currentChangeDetail } from "../../actions/changeDetailReads";
import { createProjectionRead } from "../../state/projectionRead";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import type { BoardChange } from "../../types/change";
import { useApplicationConfiguration } from "../settings/useApplicationConfiguration";
import { useProjectApplicationState } from "./useProjectApplicationState";
import { useProjectEditors } from "./useProjectEditors";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { ChatSurfaceState } from "../../state/workspace/workspaceStore";
import { useAcceptObservations } from "./useAcceptObservations";
import { useSessionActionExecutions } from "./useSessionActionExecutions";
import { observeActionSignal } from "../actions/actionPresentation";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { changeQueries } from "../../state/project/changeQueries";
import { publishEstablishedSession, publishExecutionProgress } from "../../state/project/projectStore";
import { projectPageSurfaces, type ProjectPageDestination } from "./projectPageRoute";
import { useProjectGit } from "./useProjectGit";
import { projectGitRefOptions } from "../../actions/projectGitCollection";
import { useChangeProjection } from "./useChangeProjection";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import type { ProjectWorkspaceView } from "../../types/project";
import { useEffect, useMemo, useRef, useState, type SetStateAction } from "react";
import { listen } from "../../lib/events";
import type { SettingsSection } from "../settings/SettingsWorkspace";
import { getChangeNavigationSummary, markAgentSessionRead } from "../../lib/desktop";
import { readSessionNavigation, refreshSessionFamily } from "./sessionNavigationRead";
import type { Project } from "../../types/project";
import type { AgentSessionEstablished, AgentTurnFinished, AgentTurnStarted } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import { getScenarioInitialChangeId } from "../../lib/scenarioPreview";
import { isNotAdmitted, toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { useProjectEntryErrors } from "./useProjectEntryErrors";
import { sessionChangeId } from "../../lib/sessionScope";
import { useExecutionReadinessResults } from "./useExecutionReadinessResults";
import { chatSurfaceOwnsSessionResult, visibleChatEventSessionId } from "./chatEventProjection";
import { publishDraftSubmission } from "../../state/project/sessionState";
import { adoptEstablishedSessionPage } from "./history/historyReader";
import { useAgentHistory } from "./useAgentHistory";
import { sameProjectOpeningIdentity, type ProjectOpeningIdentity, type ProjectOpeningReadResult } from "./projectOpeningRead";
import { useSelectedAttemptRuntime } from "./useSelectedAttemptRuntime";
import { useAgentSessionRuntime } from "./useAgentSessionRuntime";
import { promoteRailSessionOrder, restoreChatRailLayout, saveChatRailLayout } from "./sessionRailPresentation";
import { principleCatalogSurface, useOpenSpecCatalogRead, usePrinciplesListRead } from "./usePrinciplesListRead";
import { useWorkspaceSessionNavigation } from "./useWorkspaceSessionNavigation";
import { useOpenSpecDocumentReads } from "./useOpenSpecDocumentRead";

type ChatRailDrag =
  | { kind: "change"; id: string }
  | { kind: "session"; id: string; changeId: string };

type NewSessionDragLine = {
  startX: number;
  startY: number;
  endX: number;
  endY: number;
  targetChangeId: string | null;
};

type ProjectEntryProps = {
  selectedProject: Project | null;
  onProjectSelected: (project: Project | null, setup?: () => Promise<void>) => void;
  openingIdentity?: ProjectOpeningIdentity | null | undefined;
  onOpeningRead?: ((result: ProjectOpeningReadResult) => void) | undefined;
};

export function useProjectEntryModel({ selectedProject, onProjectSelected, openingIdentity, onOpeningRead }: ProjectEntryProps) {
  const application = useProjectApplicationState();
  const { desktop, locale, t, agentConfiguration, agentMetadata, agentModels, intentState } = application;
  const { configuration } = useApplicationConfiguration(t.unknownError, desktop);
  const previewEnabled = configuration?.previewEnabled === true;
  const editors = useProjectEditors();
  const openingReadRef = useRef(onOpeningRead);
  openingReadRef.current = onOpeningRead;
  const openingIdentityRef = useRef(openingIdentity);
  openingIdentityRef.current = openingIdentity;
  const projectScope = useProjectScope(selectedProject?.available ? selectedProject.id : null);
  useEffect(() => () => changeQueries.releaseProject(projectScope.projectId), [projectScope]);
  const retainedDetails = useStore(projectScope.store, data => data.details);
  const agentSessions = useStore(projectScope.store, data => data.facts.sessions);
  const evidenceReviewBySessionId = useStore(projectScope.store, data => data.facts.evidenceReviews);
  const actionExecutions = useStore(projectScope.store, data => data.facts.executions);
  const [interactionTranscriptRevision, setInteractionTranscriptRevision] = useState(0);
  const sessionEventCounts = useStore(projectScope.store, data => data.facts.eventCounts);
  const sessionUnreadCounts = useStore(projectScope.store, data => data.facts.unreadCounts);
  const projectedActiveSessionIds = useStore(projectScope.store, data => data.facts.activeSessionIds);
  const candidateGate = useStore(projectScope.store, data => data.facts.candidateGate);
  const workspaceOwner = useWorkspaceOwner();
  const workspaceProjectId = selectedProject?.id ?? "";
  const selectedChangeId = useWorkspaceValue(workspaceProjectId, state => state.selectedChangeId);
  const setSelectedChangeId = (value: SetStateAction<string | null>) => workspaceOwner.selectChange(workspaceProjectId, value);
  const chatSurface = useWorkspaceValue(workspaceProjectId, state => state.chatSurface);
  const chatSurfaceRef = useRef<ChatSurfaceState>(chatSurface);
  chatSurfaceRef.current = chatSurface;
  const setChatSurface = Object.assign((next: SetStateAction<ChatSurfaceState>) => {
    const previous = workspaceOwner.read(workspaceProjectId).chatSurface;
    const resolved = typeof next === "function" ? next(previous) : next;
    if (selectedProjectIdRef.current === workspaceProjectId) {
      chatSurfaceRef.current = resolved;
    }
    workspaceOwner.selectChat(workspaceProjectId, resolved);
  }, { current: () => workspaceOwner.read(workspaceProjectId).chatSurface });
  const chatRailChangeOrder = useWorkspaceValue(workspaceProjectId, state => state.chatRailChangeOrder);
  const setChatRailChangeOrder = (value: SetStateAction<string[]>) => workspaceOwner.orderRailChanges(workspaceProjectId, value);
  const chatRailSessionOrder = useWorkspaceValue(workspaceProjectId, state => state.chatRailSessionOrder);
  const setChatRailSessionOrder = (value: SetStateAction<Record<string, string[]>>) => workspaceOwner.orderRailSessions(workspaceProjectId, value);
  const expandedChatRailChanges = useWorkspaceValue(workspaceProjectId, state => state.expandedChatRailChanges);
  const setExpandedChatRailChanges = (value: SetStateAction<Record<string, boolean>>) => workspaceOwner.expandRailChanges(workspaceProjectId, value);
  const collapsedChatRailChanges = useWorkspaceValue(workspaceProjectId, state => state.collapsedChatRailChanges);
  const setCollapsedChatRailChanges = (value: SetStateAction<Record<string, boolean>>) => workspaceOwner.collapseRailChanges(workspaceProjectId, value);
  const [newSessionDragLine, setNewSessionDragLine] = useState<NewSessionDragLine | null>(null);
  const reviewedDraftRevisions = useWorkspaceValue(workspaceProjectId, state => state.reviewedDraftRevisions);
  const setReviewedDraftRevisions = (value: SetStateAction<Record<string, number>>) => workspaceOwner.rememberReviewedDrafts(workspaceProjectId, value);
  const pageRoute = useWorkspaceValue(workspaceProjectId, state => state.route);
  const layer = useWorkspaceValue(workspaceProjectId, state => state.conversation);
  const { workspaceView: baseView, activeSessionSpace, settingsOpen, behaviorPanel, settingsSection } = projectPageSurfaces(pageRoute);
  const workspaceView = layer ? "chat" : baseView;
  const chatChangeId = layer ? layer.changeId : selectedChangeId;
  function navigatePage(destination: ProjectPageDestination) {
    setChatSurface({ kind: "closed" });
    setSelectedChangeId(null);
    setSessionActivationError(null);
    setChatStartError(null);
    workspaceOwner.navigate(workspaceProjectId, destination);
  }
  function setWorkspaceView(next: SetStateAction<ProjectWorkspaceView>, changeId = selectedChangeId) {
    if (next === "chat") {
      // Retain the embedded preview selection under the full conversation, across session switches.
      workspaceOwner.showConversation(workspaceProjectId, changeId, chatSurface);
    } else {
      workspaceOwner.selectView(workspaceProjectId, next);
      chatSurfaceRef.current = workspaceOwner.read(workspaceProjectId).chatSurface;
    }
  }
  function setSettingsSection(next: SetStateAction<SettingsSection>) {
    workspaceOwner.selectSettingsSection(workspaceProjectId, next);
  }
  const [loadingChanges, setLoadingChanges] = useState(false);
  const openSpec = useStore(projectScope.store, data => data.openSpec);
  const principles = useStore(projectScope.store, data => data.principles);
  const [chatStartError, setChatStartError] = useState<string | ApplicationCommandError | null>(null);
  const [deferredOpeningNavigation, setDeferredOpeningNavigation] = useState<
    { projectId: string; attempt: number | null; kind: "detail"; changeId: string }
    | null
  >(null);
  const latestProjectionRevision = useRef(-1);
  const latestProjectionInvalidation = useRef(0);
  const chatRailDrag = useRef<ChatRailDrag | null>(null);
  const newSessionPointer = useRef<{ pointerId: number; startX: number; startY: number; anchorX: number; anchorY: number; dragging: boolean } | null>(null);
  const newSessionDragTarget = useRef<string | null>(null);
  const suppressNewSessionClick = useRef(false);
  const selectedProjectIdRef = useRef<string | null>(selectedProject?.id ?? null);
  const pendingSessionRequest = chatSurface.kind === "draft" ? chatSurface.draft : null;
  const selectedChatSessionId = chatSurface.kind === "established" ? chatSurface.sessionId : null;
  useSessionActionExecutions(projectScope, workspaceView === "chat" ? selectedChatSessionId : null);
  const selectedChatSessionIdRef = useRef<string | null>(selectedChatSessionId);
  const activeDraftSessionIdRef = useRef<string | null>(null);
  selectedProjectIdRef.current = selectedProject?.available ? selectedProject.id : null;
  selectedChatSessionIdRef.current = selectedChatSessionId;
  const errorCopy = useRef(t.unknownError);
  errorCopy.current = t.unknownError;
  const { captureAcceptRequest, acceptObservations, pendingAcceptCommands, observePendingAccept, refreshPendingAccept, acceptedRequestByCommand, acceptedResults, applyAcceptProgress, applyAcceptObservation, forceAcceptRemaining } = useAcceptObservations(selectedProject?.available ? selectedProject.id : null, desktop);
  const { executionReadinessByChangeId } = useExecutionReadinessResults(selectedProject?.available ? selectedProject.id : null);
  const [chatSummary, setChatSummary] = useState<Pick<BoardChange, "projectId" | "id" | "title" | "stage" | "revision"> | null>(null);
  const currentChatSummary = chatSummary?.projectId === selectedProject?.id && chatSummary?.id === chatChangeId ? chatSummary : null;
  const changes = useMemo(() => currentChatSummary ? [currentChatSummary] : [], [currentChatSummary]);
  const [projectionObservation, setProjectionObservation] = useState(0);
  latestProjectionRevision.current = projectionObservation;
  useEffect(() => {
    if (!desktop || !projectScope.projectId || !chatChangeId && !selectedChatSessionId) return;
    let active = true;
    const needed = () => active;
    const reader = createProjectionRead(
      () => getChangeNavigationSummary(projectScope.projectId, chatChangeId!),
      setChatSummary,
      () => {  },
      () => projectScope.holdRequest(),
      () => !ordinaryProjectionReadsPaused(),
      isNotAdmitted,
    );
    const readChatSummary = workspaceView === "chat" && chatChangeId !== null;
    const stop = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectScope.projectId ||
        signal.coordinatorOnly) return;
      const change = signal.domain === "change" && (!signal.resourceId || signal.resourceId === chatChangeId);
      const session = signal.domain === "session" && signal.resourceId === selectedChatSessionId;
      if (!signal.domain || change || session) setProjectionObservation(signal.sequence);
      if (readChatSummary && (!signal.domain || change)) void reader.refresh(needed);
    }, () => { if (readChatSummary) void reader.refresh(needed); });
    const stopAdmission = subscribeReadAdmission(() => { if (readChatSummary) void reader.resume(needed); });
    return () => { active = false; reader.supersede(); stop(); stopAdmission(); };
  }, [desktop, projectScope, chatChangeId, selectedChatSessionId, workspaceView]);
  const { detail: observedDetail, currentDetail, error: detailError, unsupportedContentFormat, retry: retryDetail } = useChangeProjection(selectedProject?.id ?? null, selectedChangeId, null, 0, baseView === "detail" || baseView === "preview");
  useEffect(() => { if (observedDetail?.acceptObservation) applyAcceptObservation(observedDetail.acceptObservation); }, [observedDetail?.acceptObservation, applyAcceptObservation]);
  const selectedDetail = useMemo(() => {
    if (!currentDetail) return currentDetail;
    const result = acceptedResults[`${currentDetail.change.projectId}:${currentDetail.change.id}`];
    if (!result?.done || currentDetail.acceptExecution && currentDetail.acceptExecution.commandId !== result.commandId) return currentDetail;
    return { ...currentDetail, acceptProgress: result };
  }, [currentDetail, acceptedResults]);
  const selectedChange = observedDetail?.change ?? null;
  const projectCatalogAvailable = desktop && Boolean(selectedProject?.available);
  const openSpecVisible = projectCatalogAvailable && baseView === "board" && behaviorPanel === "specs";
  const principlesSurface = principleCatalogSurface(
    projectCatalogAvailable && baseView === "board" && behaviorPanel === "principles",
    projectCatalogAvailable && (baseView === "creation" || (baseView === "detail" && selectedChange?.stage === "Draft")),
  );
  const openSpecRead = useOpenSpecCatalogRead(projectScope, openSpecVisible);
  const openSpecDocuments = useOpenSpecDocumentReads(projectScope.projectId);
  const principlesRead = usePrinciplesListRead(projectScope, principlesSurface);
  const changeRuntimeById = useMemo(() => {
    const values: Record<string, Omit<ChangeSummaryProjection, "change"> & Partial<Pick<ChangeProjection, "acceptProgress">>> = Object.fromEntries(Object.entries(retainedDetails).flatMap(([id, read]) => {
      const value = currentChangeDetail(read);
      return value ? [[id, value]] : [];
    }));
    if (selectedDetail) values[selectedDetail.change.id] = selectedDetail;
    if (observedDetail && !currentDetail) delete values[observedDetail.change.id];
    for (const [id, runtime] of Object.entries(values)) {
      const result = selectedProject && acceptedResults[`${selectedProject.id}:${id}`];
      if (result?.done && (!runtime.acceptExecution || runtime.acceptExecution.commandId === result.commandId)) values[id] = { ...runtime, acceptProgress: result };
    }
    return values;
  }, [retainedDetails, selectedDetail, observedDetail, currentDetail, acceptedResults, selectedProject]);
  const { error, changeViewError, setError } = useProjectEntryErrors({
    changeId: selectedChangeId,
    workspaceView,
  });
  const {
    attemptServices,
    selectedPreviewServiceId,
    setSelectedPreviewServiceId,
    previewRefreshing,
    capturingPreview,
    previewActivityKnown,
    previewTakeoverPending,
    registeredPreviewCaptures,
    selectedAttemptCaptures,
    selectedAttempt,
    selectedAttemptServices,
    selectedAttemptService,
  } = useSelectedAttemptRuntime({
    desktop,
    projectId: selectedProject?.available ? selectedProject.id : null,
    selectedAttempt: selectedChange ? selectedDetail?.attempt ?? null : null,
    visible: previewEnabled && workspaceView === "preview",
    previewEnabled,
    historyChangeId: workspaceView === "chat" ? chatChangeId : null,
  });
  const {
    activeAgentTurns,
    observeAgentTurnStarted,
    bindEstablishedSession,
    beginAgentTurn,
    finishAgentTurn,
    preparingSessionId,
    preparationTurnId,
    setPreparingSessionId,
    preparingSessionVisible,
    sessionActivationError,
    setSessionActivationError,
    sessionAgentTurns,
    latestAgentTurn,
    latestAgentTurnError,
    initializedAgentSessions,
    selectedSessions,
    behaviorSessions,
    chatSessionPool,
    selectedChatSession,
    sessionHasActiveTurn,
    activeAgentTurn,
    sendingAgentMessage,
    creatingSession,
    pendingAdapter,
    activeAdapterId,
    activeAgentModels,
    requestedActiveAgentModel,
    activeAgentModel,
    activeReasoningEffort,
    activeServiceTier,
    activeModelOption,
    activeModelMissing,
    chatAgentOptions,
  } = useAgentSessionRuntime({
    projectScope,
    desktop,
    locale,
    errorCopy,
    agentSessions,
    evidenceReviewBySessionId,
    selectedChange,
    behaviorPanel,
    selectedChatSessionId,
    selectedChatSessionIdRef,
    pendingSessionRequest,
    projectedActiveSessionIds,
    activeDraftSessionIdRef,
    agentConfiguration,
    intentProjection: intentState.projection,
    agentMetadata,
    agentModels,
  });
  const historyRefreshKey = `${selectedChatSession?.revision ?? ""}:${selectedChange?.revision ?? ""}:${sessionEventCounts[selectedChatSession?.id ?? ""] ?? 0}:${sessionUnreadCounts[selectedChatSession?.id ?? ""] ?? 0}:${interactionTranscriptRevision}`;
  const {
    presentationScope: chatPresentationScope,
    events: chatEvents, governanceEvents: chatGovernanceEvents, contextPreparation: chatContextPreparation,
    internalRetry: chatInternalRetry,
    visibleGovernanceEvents: chatVisibleGovernanceEvents, showHistoricalMaterials: chatShowHistoricalMaterials,
    history: chatHistory, readError: chatHistoryError, hasMore: chatHistoryHasMore, loadingEarlier: loadingEarlierChatEvents,
    earlierError: earlierChatError,
    definitionPlans, definitionSaveCommands, definitionSaveResults,
    initiativeMaterials,
    materialRead: definitionMaterialRead, retainMaterials: retainDefinitionMaterials, retryMaterials: retryDefinitionMaterials, refreshMaterials: refreshDefinitionMaterials,
    retry: retryChatHistory, loadEarlier: loadEarlierChatEvents,
    loadMessageParts: loadChatMessageParts, copyMessageText: copyChatMessageText,
    recordGovernanceEvent,
  } = useAgentHistory({
    projectScope,
    draftId: pendingSessionRequest?.instanceId,
    session: selectedChatSession,
    enabled: desktop && !(chatSurface.kind === "established" && chatSurface.subagent),
    refreshKey: historyRefreshKey,
    visibleSessionId: () => visibleChatEventSessionId(chatSurfaceRef.current, activeDraftSessionIdRef.current),
    onGovernanceRead: async (session, sequence) => {
      if ((sessionUnreadCounts[session.id] ?? 0) === 0) return;
      try {
        const read = await markAgentSessionRead(session.id, session.revision, sequence);
        publishEstablishedSession(projectScope, read, sessionEventCounts[session.id] ?? 0);
        await readSessionNavigation(projectScope, session.id);
        const observed = projectScope.store.getState().sessions.navigation[session.id]?.value;
        if (observed) projectScope.store.setState(state => ({ facts: { ...state.facts,
          unreadCounts: { ...state.facts.unreadCounts, [session.id]: observed.unreadCount },
        } }));
      } catch {
      }
    },
  });

  useEffect(() => {
    if (!selectedProject) {
      setChatRailChangeOrder([]);
      setChatRailSessionOrder({});
      return;
    }
    restoreChatRailLayout(workspaceOwner, selectedProject.id);
    setExpandedChatRailChanges({});
    setCollapsedChatRailChanges({});
  }, [selectedProject?.id]);

  useEffect(() => {
    editors.setDraftEditSection(null);
  }, [selectedChangeId]);

  const hasLiveAgentSessions = agentSessions.some((session) => session.status === "connected" || session.status === "connecting");
  const queuedAgentSessions = agentSessions.filter((session) => session.status !== "archived");
  const selectedRequirements = selectedChange?.requirements ?? [];
  const selectedChangeRuntime = selectedDetail;
  const acceptProgress = selectedChangeRuntime?.acceptProgress ?? null;
  const acceptRecoveryPending = selectedChangeRuntime?.state.stage === "ready"
    && selectedChangeRuntime.state.acceptance.kind === "recoverable";
  const needsGitRefs = baseView === "creation"
    || (baseView === "detail" && editors.draftEditSection === "targetRef")
    || settingsSection === "workspace";
  const projectGit = useProjectGit(desktop && selectedProject?.available && needsGitRefs ? selectedProject.id : null);
  const targetRefOptions = projectGitRefOptions(projectGit.value, editors.targetRef);
  const gitReadError = projectGit.error ? toAppResponseError(projectGit.error, errorCopy.current) : null;

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<{ path: string | null }>("sdable-project-drop", (event) => {
      if (!active) return;
      if (event.payload.path) {
        setError(null);
        editors.setPendingRebindProjectId(null);
        editors.setPendingPath(event.payload.path);
      } else {
        setError(t.invalidProjectDrop);
      }
    }).then((dispose) => {
      if (active) unlisten = dispose;
      else dispose();
    }).catch((reason: unknown) => {
      if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [desktop, t.invalidProjectDrop, t.unknownError]);

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<AgentTurnStarted>("sdable-agent-turn-started", (event) => {
      if (!active) return;
      observeAgentTurnStarted(event.payload);
    }).then((dispose) => {
      if (active) unlisten = dispose;
      else dispose();
    }).catch((reason: unknown) => {
      if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [desktop, projectScope, t.unknownError]);

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<AgentTurnFinished>("sdable-agent-turn-finished", (event) => {
      if (!active) return;
      const { streamSessionId, sessionId } = event.payload;
      finishAgentTurn(streamSessionId, sessionId);
    }).then((dispose) => {
      if (active) unlisten = dispose;
      else dispose();
    }).catch((reason: unknown) => {
      if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [desktop, projectScope, t.unknownError]);

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    let unlisten: (() => void)[] = [];
    const refreshSubagentProjection = (event: { payload: { parentSessionId: string; sessionId: string } }) => {
      const parent = event.payload.parentSessionId;
      if (!active || selectedProjectIdRef.current !== projectScope.projectId ||
        selectedChatSessionIdRef.current !== parent && !projectScope.store.getState().facts.sessions.some(session => session.id === parent)) return;
      void refreshSessionFamily(projectScope, parent).catch((reason: unknown) => {
        if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
      });
    };
    for (const eventName of ["sdable-subagent-created", "sdable-subagent-updated"] as const) {
      void listen<{ parentSessionId: string; sessionId: string }>(eventName, refreshSubagentProjection)
        .then((dispose) => { if (active) unlisten.push(dispose); else dispose(); })
        .catch((reason: unknown) => { if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError)); });
    }
    return () => { active = false; unlisten.forEach((dispose) => dispose()); };
  }, [desktop, projectScope, t.unknownError]);

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    const subscriptions: Array<() => void> = [];
    const install = (listener: Promise<() => void>) => {
      void listener.then(dispose => { if (active) subscriptions.push(dispose); else dispose(); })
        .catch((reason: unknown) => {
          if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
        });
    };
    install(listen<AgentSessionEstablished>("sdable-agent-session-established", (event) => {
      const { streamSessionId, session, page, eventCount } = event.payload;
      if (!active || session.projectId !== selectedProjectIdRef.current) return;
      const surface = chatSurfaceRef.current;
      const ownsSession = chatSurfaceOwnsSessionResult(surface, activeDraftSessionIdRef.current, streamSessionId, session.id);
      adoptEstablishedSessionPage(projectScope, session, page, ownsSession && surface.kind === "draft"
        ? { id: surface.draft.instanceId, streamId: streamSessionId } : undefined);
      if (ownsSession && surface.kind === "draft") {
        const request = projectScope.store.getState().sessions.draftSubmissions[surface.draft.instanceId];
        if (request?.turnId === streamSessionId) {
          publishDraftSubmission(projectScope, { ...request, session });
        }
      }
      publishEstablishedSession(projectScope, session, eventCount);
      const changeId = sessionChangeId(session);
      if (session.sessionSpace === "changes" && changeId) {
        setChatRailSessionOrder((current) => {
          const next = promoteRailSessionOrder(current, changeId, session.id);
          saveChatRailLayout(session.projectId, { changes: workspaceOwner.read(session.projectId).chatRailChangeOrder, sessions: next });
          return next;
        });
      }
      bindEstablishedSession(streamSessionId, session);
      if (ownsSession && surface.kind === "draft") {
        setChatSurface({ kind: "established", sessionId: session.id });
        selectedChatSessionIdRef.current = session.id;
      }
      if (changeId) {
        setCollapsedChatRailChanges((current) => ({ ...current, [changeId]: false }));
        setExpandedChatRailChanges((current) => ({ ...current, [changeId]: true }));
      }
    }));
    return () => {
      active = false;
      subscriptions.forEach(dispose => dispose());
    };
  }, [desktop, projectScope, t.unknownError]);

  useEffect(() => {
    if (!desktop || !selectedProject) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<ActionExecution>("sdable-action-execution-progress", (event) => {
      if (!active || event.payload.projectId !== selectedProject.id) return;
      publishExecutionProgress(projectScope, event.payload);
      observeActionSignal(event.payload.projectId, event.payload);
    }).then((dispose) => {
      if (!active) { dispose(); return; }
      unlisten = dispose;
    }).catch((reason: unknown) => {
      if (active && !isNotAdmitted(reason)) setError(toAppResponseError(reason, t.unknownError));
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [desktop, selectedProject?.id, t.unknownError]);

  useEffect(() => {
    if (!desktop || !selectedProject || !selectedProject.available) {
      setDeferredOpeningNavigation(null);
      latestProjectionRevision.current = -1;

      setSelectedChangeId(null);
      setChatSurface({ kind: "closed" });
      setWorkspaceView("board");
      activeDraftSessionIdRef.current = null;
      editors.setEvidenceDialog(null);
      navigatePage({ space: "changes" });
      editors.setDraftEditSection(null);
      setLoadingChanges(false);
      return;
    }
    latestProjectionRevision.current = -1;
    setDeferredOpeningNavigation(null);
    const previous = workspaceOwner.read(selectedProject.id);
    const restoreTarget = previous.route.view === "detail" && previous.selectedChangeId !== null
      || (previous.conversation || previous.route.view === "chat") && previous.chatSurface.kind === "established";
    if (!restoreTarget) navigatePage({ space: "changes" });
    activeDraftSessionIdRef.current = null;
    setError(null);
    editors.setDraftEditSection(null);
    editors.setEvidenceDialog(null);
    const scenarioChange = getScenarioInitialChangeId(selectedProject.id);
    if (!restoreTarget && !scenarioChange) setWorkspaceView("exploration");
    if (!restoreTarget && scenarioChange) {
      setDeferredOpeningNavigation({
        projectId: selectedProject.id, attempt: openingIdentity?.attempt ?? null, kind: "detail", changeId: scenarioChange,
      });
    }
    setLoadingChanges(false);
    if (openingIdentity?.projectId === selectedProject.id && sameProjectOpeningIdentity(openingIdentityRef.current, openingIdentity)) {
      openingReadRef.current?.({ identity: openingIdentity, read: "workspace", error: null });
    }
  }, [desktop, selectedProject?.id, selectedProject?.available, openingIdentity?.attempt]);

  useEffect(() => {
    const navigation = deferredOpeningNavigation;
    if (!navigation || navigation.projectId !== selectedProject?.id
      || navigation.attempt !== (openingIdentity?.attempt ?? null)) return;
    setDeferredOpeningNavigation(null);
    setSelectedChangeId(navigation.changeId);
    setWorkspaceView(navigation.kind);
  }, [deferredOpeningNavigation, openingIdentity?.attempt, selectedProject?.id]);

  useWorkspaceSessionNavigation(projectScope, activeSessionSpace, desktop && Boolean(selectedProject?.available));

  useEffect(() => {
    if (!desktop || !selectedProject) return;
    const stopSignals = subscribeProjectionSignals(() => {});
    return stopSignals;
  }, [desktop, selectedProject?.id]);

  useEffect(() => {
    if (!selectedChangeId) return;
    editors.setTargetRef(selectedChange?.destinationRef ?? "HEAD");
  }, [selectedChangeId, selectedChange?.destinationRef]);

  function recordInteractionResponse(sessionId: string, event: import("../../types/session").SessionEvent) {
    if (chatSurfaceRef.current.kind !== "established" || chatSurfaceRef.current.sessionId !== sessionId) return;
    recordGovernanceEvent(sessionId, event);
    setInteractionTranscriptRevision((revision) => revision + 1);
  }

  return {
    application,
    previewEnabled,
    project: {
      projectScope,
      selectedProject,
      onProjectSelected,
      changes,
      changeRuntimeById,
      agentSessions,
      actionExecutions,
      evidenceReviewBySessionId,
      sessionEventCounts,
      projectedActiveSessionIds,
      candidateGate,
      selectedDetail,
      detailError,
      unsupportedContentFormat,
      retryDetail,
      loadingChanges,
      setLoadingChanges,
      openSpec,
      principles,
      openSpecRead,
      openSpecDocuments: openSpecDocuments.documents,
      readOpenSpecDocument: openSpecDocuments.read,
      retryOpenSpecDocument: openSpecDocuments.retry,
      principlesRead,
      executionReadinessByChangeId,
      attemptServices,
      previewRefreshing,
      capturingPreview,
      previewActivityKnown,
      previewTakeoverPending,
      registeredPreviewCaptures,
      selectedAttemptCaptures,
      error: error ?? gitReadError,
      changeViewError: changeViewError ?? gitReadError,
      setError,
      latestProjectionRevision,
      latestProjectionInvalidation,
      selectedProjectIdRef,
      selectedChange,
      selectedAttempt,
      selectedAttemptServices,
      selectedAttemptService,
      hasLiveAgentSessions,
      queuedAgentSessions,
      selectedRequirements,
      targetRefOptions,
    },
    navigation: {
      selectedChangeId,
      setSelectedChangeId,
      chatSurface,
      setChatSurface,
      chatRailChangeOrder,
      setChatRailChangeOrder,
      chatRailSessionOrder,
      setChatRailSessionOrder,
      expandedChatRailChanges,
      setExpandedChatRailChanges,
      collapsedChatRailChanges,
      setCollapsedChatRailChanges,
      newSessionDragLine,
      setNewSessionDragLine,
      reviewedDraftRevisions,
      setReviewedDraftRevisions,
      workspaceView,
      setWorkspaceView,
      pageRoute,
      navigatePage,
      activeSessionSpace,
      settingsOpen,
      settingsSection,
      setSettingsSection,
      behaviorPanel,
      chatRailDrag,
      newSessionPointer,
      newSessionDragTarget,
      suppressNewSessionClick,
      pendingSessionRequest,
      selectedChatSessionId,
      selectedChatSessionIdRef,
      activeDraftSessionIdRef,
      selectedPreviewServiceId,
      setSelectedPreviewServiceId,
    },
    conversation: {
      chatPresentationScope,
      sessionAgentTurns,
      chatHistory,
      chatHistoryError,
      chatGovernanceEvents,
      chatVisibleGovernanceEvents,
      chatShowHistoricalMaterials,
      definitionPlans,
      initiativeMaterials,
      definitionSaveCommands,
      definitionMaterialRead,
      retainDefinitionMaterials,
      retryDefinitionMaterials,
      refreshDefinitionMaterials,
      definitionSaveResults,
      retryChatHistory,
      chatHistoryHasMore,
      earlierChatError,
      loadingEarlierChatEvents,
      loadEarlierChatEvents,
      loadMessageParts: loadChatMessageParts,
      copyMessageText: copyChatMessageText,
      recordInteractionResponse,
      latestAgentTurn,
      latestAgentTurnError,
      chatEvents,
      chatContextPreparation,
      chatInternalRetry,
      creatingSession,
      chatStartError,
      setChatStartError,
      sendingAgentMessage,
      activeAgentTurn,
      activeAgentTurns,
      beginAgentTurn,
      finishAgentTurn,
      sessionHasActiveTurn,
      preparingSessionId,
      preparationTurnId,
      setPreparingSessionId,
      preparingSessionVisible,
      sessionActivationError,
      setSessionActivationError,
      errorCopy,
      initializedAgentSessions,
      selectedSessions,
      behaviorSessions,
      chatSessionPool,
      selectedChatSession,
      pendingAdapter,
      activeAdapterId,
      activeAgentModels,
      requestedActiveAgentModel,
      activeAgentModel,
      activeReasoningEffort,
      activeServiceTier,
      activeModelOption,
      activeModelMissing,
      chatAgentOptions,
    },
    editors,
    acceptance: {
      captureAcceptRequest,
      acceptObservations,
      forceAcceptRemaining,
      pendingAcceptCommands,
      observePendingAccept,
      refreshPendingAccept,
      acceptedRequestByCommand,
      acceptedResults,
      applyAcceptProgress,
      acceptProgress,
      acceptRecoveryPending,
    },
  };
}

export type ProjectEntryModel = ReturnType<typeof useProjectEntryModel>;
