import { useStore } from "zustand";
import type { ProjectStore } from "../../state/project/projectStore";
import { observedSessionTurnActive, updateSessionData, setSessionPreparation, setSessionFeedbackError, publishSessionTurn, readSessionTurns, retainSessionTurnRead, runSessionRequest, settleSessionRequest } from "../../state/project/sessionState";
import { selectableAgents, sessionStatusText } from "../../components/agent/agentCatalog";
import { useEffect, useRef, useState, type RefObject } from "react";
import { resolveAgentModelSelection } from "../../components/agent/AgentModelSelection";
import { locales, type Locale } from "../../i18n/locales";
import { listAgentTurns, warmAgentSession } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { reportError } from "../../lib/errorReporting";
import { listen } from "../../lib/events";
import type { Change } from "../../types/change";
import type {
  AgentConfiguration,
  AgentMetadataCache,
  AgentModelOption,
  AgentSession,
  AgentTurn,
  AgentTurnStarted,
  SessionSpace,
  SessionSubject,
} from "../../types/session";

import { sessionIsActive } from "./sessionRailPresentation";
import { useSessionNavigation } from "./useSessionNavigation";
import { sessionChangeId } from "../../lib/sessionScope";
import { latestAgentTurnError } from "./agentTurnPresentation";
import { displayTargetForTrigger, type AgentTrigger, type IntentProjection, type IntentSelection } from "../../types/agentIntent";
import { isEvidenceReviewSession, type EvidenceReviewBySessionId } from "./evidenceReviewPresentation";

type TurnListeners = { listeners: Set<(turn: AgentTurn) => void>; stop: (() => void) | null };
let turnListeners: TurnListeners | undefined;
export function subscribeSessionTurns(observer: (turn: AgentTurn) => void) {
  let entry = turnListeners;
  if (!entry) {
    entry = { listeners: new Set(), stop: null };
    turnListeners = entry;
    const created = entry;
    void listen<AgentTurn>("sdable-agent-turn-updated", ({ payload }) => created.listeners.forEach(listener => listener(payload)))
      .then(stop => { if (!created.listeners.size) stop(); else created.stop = stop; })
      .catch(reportError);
  }
  entry.listeners.add(observer);
  return () => {
    entry.listeners.delete(observer);
    if (!entry.listeners.size) { entry.stop?.(); turnListeners = undefined; }
  };
}

export type ChatDraft = {
  instanceId: string;
  transportReserved?: boolean;
  sessionSpace: SessionSpace;
  subject: SessionSubject | null;
  contextChangeIds?: string[];
  trigger: AgentTrigger;
  emptyPrompt?: "createPrinciple" | undefined;
  displayTarget?: IntentSelection | null;
  adapter?: string;
  model?: string;
  reasoningEffort?: string | null;
  serviceTier?: string | null;
};

type AgentSessionRuntimeInput = {
  projectScope: ProjectStore;
  desktop: boolean;
  locale: Locale;
  errorCopy: RefObject<string>;
  agentSessions: AgentSession[];
  evidenceReviewBySessionId: EvidenceReviewBySessionId;
  selectedChange: Change | null;
  behaviorPanel: "specs" | "principles" | null;
  selectedChatSessionId: string | null;
  selectedChatSessionIdRef: RefObject<string | null>;
  pendingSessionRequest: ChatDraft | null;
  projectedActiveSessionIds: string[];
  activeDraftSessionIdRef: RefObject<string | null>;
  agentConfiguration: AgentConfiguration | null;
  intentProjection: IntentProjection | null;
  agentMetadata: AgentMetadataCache;
  agentModels: Record<string, AgentModelOption[]>;
};

export function useAgentSessionRuntime({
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
  intentProjection,
  agentMetadata,
  agentModels,
}: AgentSessionRuntimeInput) {
  const activeAgentTurns = useStore(projectScope.store, state => state.sessions.activeTurns);
  const selectedFeedbackId = selectedChatSessionId ?? pendingSessionRequest?.instanceId ?? "";
  const feedback = useStore(projectScope.store, state => state.sessions.feedback[selectedFeedbackId]);
  const preparingSessionId = feedback?.preparing ? selectedFeedbackId : null;
  const preparationTurnId = feedback?.preparationTurnId ?? null;
  const setPreparingSessionId = (id: string | null) => setSessionPreparation(projectScope, id ?? selectedFeedbackId, id !== null);
  const sessionActivationError = feedback?.error ?? null;
  const setSessionActivationError = (error: string | import("../../lib/errors").ApplicationCommandError | null) => setSessionFeedbackError(projectScope, selectedFeedbackId, error);
  const [preparingSessionVisible, setPreparingSessionVisible] = useState(false);
  const turnReadRequestRef = useRef(0);

  const initializedAgentSessions = agentSessions.filter((session) => session.status !== "archived");
  const rootSessions = initializedAgentSessions.filter((session) => !session.parentSessionId && !isEvidenceReviewSession(session, evidenceReviewBySessionId));
  const selectedSessions = selectedChange
    ? rootSessions.filter((session) => sessionChangeId(session) === selectedChange.id)
    : [];
  const behaviorSessions = behaviorPanel
    ? rootSessions.filter((session) => session.sessionSpace === behaviorPanel)
    : [];
  const chatSessionPool = behaviorPanel
    ? behaviorSessions
    : selectedChange
      ? selectedSessions
      : rootSessions.filter((session) => session.sessionSpace === "changes");
  const navigation = useSessionNavigation(projectScope, selectedChatSessionId, desktop);
  const selectedChatSession = selectedChatSessionId
    ? navigation.value?.session ?? agentSessions.find((session) => session.id === selectedChatSessionId) ?? null
    : null;
  const activeIds = Object.values(activeAgentTurns).map((turn) => turn.sessionId);
  const activeAgentTurn = Object.values(activeAgentTurns).find((turn) => selectedChatSession
    ? turn.sessionId === selectedChatSession.id
    : turn.streamSessionId === activeDraftSessionIdRef.current) ?? null;
  const creatingSession = Boolean(activeAgentTurn && activeAgentTurn.streamSessionId !== activeAgentTurn.sessionId);
  const durableTurnSessionId = selectedChatSession?.id
    ?? (activeAgentTurn && activeAgentTurn.sessionId !== activeAgentTurn.streamSessionId ? activeAgentTurn.sessionId : null);
  const visibleTurnSessionRef = useRef<string | null>(durableTurnSessionId);
  visibleTurnSessionRef.current = durableTurnSessionId;
  const requestedTurnIdRef = useRef(activeAgentTurn?.requestedTurnId);
  requestedTurnIdRef.current = activeAgentTurn?.requestedTurnId;

  const turnRead = useStore(projectScope.store, state => durableTurnSessionId ? state.sessions.turns[durableTurnSessionId] : undefined);
  const sessionAgentTurns = turnRead?.turns ?? [];
  const latestAgentTurn = turnRead?.latest ?? null;
  const pageSessionId = selectedChatSessionId ?? activeDraftSessionIdRef.current;
  const sendingAgentMessage = observedSessionTurnActive(
    latestAgentTurn, Boolean(activeAgentTurn), navigation.value?.activeTurn,
  ) ?? false;
  const sessionHasActiveTurn = (sessionId: string) => sessionId === pageSessionId
    ? sendingAgentMessage
    : sessionIsActive(projectedActiveSessionIds, activeIds, sessionId);

  function beginAgentTurn(turn: AgentTurnStarted & { requestedTurnId?: string }) {
    turnReadRequestRef.current += 1;
    if (visibleTurnSessionRef.current === turn.sessionId) requestedTurnIdRef.current = turn.requestedTurnId;
    updateSessionData(projectScope, current => ({ ...current,
      activeTurns: { ...current.activeTurns, [turn.streamSessionId]: turn },
      turns: { ...current.turns, [turn.sessionId]: { ...(current.turns[turn.sessionId] ?? { turns: [], error: null }), latest: null, loading: false } },
    }));
  }

  function finishAgentTurn(streamSessionId: string, sessionId?: string, requestedTurnId?: string) {
    updateSessionData(projectScope, current => ({ ...current, activeTurns: Object.fromEntries(Object.entries(current.activeTurns).filter(([key, turn]) => (
      requestedTurnId && turn.requestedTurnId && turn.requestedTurnId !== requestedTurnId
      || key !== streamSessionId && turn.streamSessionId !== streamSessionId && (!sessionId || turn.sessionId !== sessionId)
    ))) }));
  }

  function observeAgentTurnStarted(turn: AgentTurnStarted) {
    const state = projectScope.store.getState();
    if (!state.sessions.activeTurns[turn.streamSessionId]
      && !state.facts.sessions.some(session => session.id === turn.sessionId)
      && !Object.values(state.sessions.draftSubmissions).some(request => request.turnId === turn.streamSessionId)) return;
    updateSessionData(projectScope, current => ({ ...current, activeTurns: { ...current.activeTurns,
      [turn.streamSessionId]: { ...current.activeTurns[turn.streamSessionId], ...turn },
    } }));
  }

  function bindEstablishedSession(streamSessionId: string, session: AgentSession) {
    if (session.projectId !== projectScope.projectId) return;
    updateSessionData(projectScope, current => {
      const pending = current.activeTurns[streamSessionId];
      return pending ? { ...current, activeTurns: { ...current.activeTurns, [streamSessionId]: { ...pending, sessionId: session.id } } } : current;
    });
  }

  function retryAgentSession(session: AgentSession) {
    if (session.projectId !== projectScope.projectId) return Promise.resolve();
    const identity = `warm:${session.id}`, fallback = errorCopy.current;
    return runSessionRequest(projectScope, identity, async () => {
      setSessionFeedbackError(projectScope, session.id, null);
      setSessionPreparation(projectScope, session.id, true);
      try { await warmAgentSession(session.id, locale); }
      catch (error) { setSessionFeedbackError(projectScope, session.id, toAppResponseError(error, fallback)); }
      finally { setSessionPreparation(projectScope, session.id, false); settleSessionRequest(projectScope, identity); }
    });
  }

  const pendingTarget = pendingSessionRequest?.displayTarget ?? displayTargetForTrigger(intentProjection, pendingSessionRequest?.trigger ?? "changesNewSession");
  const pendingAdapter = pendingSessionRequest?.adapter ?? pendingTarget?.agent;
  const activeAdapterId = selectedChatSession?.adapter ?? pendingAdapter ?? "";
  const activeAgentModels = activeAdapterId ? agentModels[activeAdapterId] : undefined;
  const requestedActiveAgentModel = selectedChatSession?.model
    ?? pendingSessionRequest?.model
    ?? pendingTarget?.model
    ?? "";
  const requestedActiveReasoningEffort = selectedChatSession
    ? selectedChatSession.reasoningEffort
    : pendingSessionRequest?.reasoningEffort !== undefined
      ? pendingSessionRequest.reasoningEffort
      : pendingTarget?.reasoningEffort ?? null;
  const activeServiceTier = selectedChatSession
    ? selectedChatSession.serviceTier
    : pendingSessionRequest?.serviceTier !== undefined
      ? pendingSessionRequest.serviceTier
      : pendingTarget?.serviceTier ?? null;
  const resolvedActiveAgentSelection = resolveAgentModelSelection(
    activeAgentModels,
    requestedActiveAgentModel,
    requestedActiveReasoningEffort,
  );
  const activeAgentModel = requestedActiveAgentModel || resolvedActiveAgentSelection.model;
  const activeReasoningEffort = requestedActiveAgentModel
    ? requestedActiveReasoningEffort ?? ""
    : resolvedActiveAgentSelection.reasoningEffort ?? "";
  const activeModelOption = activeAgentModels?.find((option) => option.id === activeAgentModel);
  const activeModelMissing = Boolean(requestedActiveAgentModel
    && activeAgentModels
    && !activeAgentModels.some((option) => option.id === requestedActiveAgentModel));

  useEffect(() => desktop && durableTurnSessionId ? retainSessionTurnRead(projectScope, durableTurnSessionId) : undefined,
    [desktop, projectScope, durableTurnSessionId]);

  useEffect(() => {
    const requestSessionId = durableTurnSessionId;
    turnReadRequestRef.current += 1;
    if (!desktop || !requestSessionId) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    const accept = (candidate: AgentTurn) => {
      if (!active || candidate.sessionId !== requestSessionId || visibleTurnSessionRef.current !== requestSessionId) return;
      publishSessionTurn(projectScope, candidate);
    };
    const readLatestTurn = async () => {
      const readSequence = ++turnReadRequestRef.current;
      updateSessionData(projectScope, current => {
        const old = current.turns[requestSessionId] ?? { turns: [], latest: null, error: null };
        return { ...current, turns: { ...current.turns, [requestSessionId]: { ...old, loading: true } } };
      });
      try {
        const turns = await readSessionTurns(projectScope, requestSessionId, () => listAgentTurns(requestSessionId));
        if (!active
          || readSequence !== turnReadRequestRef.current
          || visibleTurnSessionRef.current !== requestSessionId
          || (selectedChatSessionIdRef.current !== null && selectedChatSessionIdRef.current !== requestSessionId)) return;
        updateSessionData(projectScope, current => {
          const old = current.turns[requestSessionId] ?? { turns: [], latest: null, error: null };
          return { ...current, turns: { ...current.turns, [requestSessionId]: { ...old, error: null, loading: false } } };
        });
        const next = turns.reduce<AgentTurn | null>((latest, candidate) =>
          candidate.sessionId === requestSessionId && (!latest || candidate.startedAtMs > latest.startedAtMs) ? candidate : latest, null);
        if (!next || next.sessionId !== requestSessionId) {
          return;
        }
        for (const turn of turns) accept(turn);
      } catch (reason: unknown) {
        if (active && readSequence === turnReadRequestRef.current && visibleTurnSessionRef.current === requestSessionId) updateSessionData(projectScope, current => {
          const old = current.turns[requestSessionId] ?? { turns: [], latest: null, error: null };
          return { ...current, turns: { ...current.turns, [requestSessionId]: { ...old, error: reason, loading: false } } };
        });
      }
    };
    const visible = () => { if (document.visibilityState === "visible") void readLatestTurn(); };
    const focused = () => void readLatestTurn();
    unlisten = subscribeSessionTurns(accept);
    void readLatestTurn();
    window.addEventListener("focus", focused);
    document.addEventListener("visibilitychange", visible);
    return () => {
      active = false;
      unlisten?.();
      window.removeEventListener("focus", focused);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [desktop, projectScope, durableTurnSessionId, selectedChatSession?.status, selectedChatSession?.revision]);

  useEffect(() => {
    if (!preparingSessionId) {
      setPreparingSessionVisible(false);
      return;
    }
    const timer = window.setTimeout(() => setPreparingSessionVisible(true), 300);
    return () => window.clearTimeout(timer);
  }, [preparingSessionId]);

  const chatAgentOptions = selectableAgents(agentMetadata);
  if (activeAdapterId && !chatAgentOptions.some(option => option.id === activeAdapterId)) {
    chatAgentOptions.push({ id: activeAdapterId, name: agentMetadata.definitions.find(value => value.adapter === activeAdapterId)?.name ?? agentMetadata.entries[activeAdapterId]?.probe.name ?? activeAdapterId });
  }


  const visibleLatestAgentTurn = latestAgentTurn?.sessionId === durableTurnSessionId ? latestAgentTurn : null;

  return {
    activeAgentTurns,
    observeAgentTurnStarted,
    bindEstablishedSession,
    retryAgentSession,
    beginAgentTurn,
    finishAgentTurn,
    preparingSessionId,
    preparationTurnId,
    setPreparingSessionId,
    preparingSessionVisible,
    sessionActivationError,
    setSessionActivationError,
    sessionAgentTurns: sessionAgentTurns.filter((candidate) => candidate.sessionId === durableTurnSessionId),
    latestAgentTurn: visibleLatestAgentTurn,
    latestAgentTurnError: visibleLatestAgentTurn ? latestAgentTurnError([visibleLatestAgentTurn]) : null,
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
    chatAgentOptions: selectedChatSession
      ? chatAgentOptions.filter(option => option.id === selectedChatSession.adapter)
        .map(option => ({ ...option, description: sessionStatusText(selectedChatSession.status, locales[locale]) }))
      : chatAgentOptions,
  };
}
