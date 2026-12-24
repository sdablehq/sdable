import { inputFields, type AnnotationBlock, type InputBlock } from "../../types/structuredInput";
import type { EditRoute } from "../exploration/ExplorationPage";
import { readSessionNavigation } from "./sessionNavigationRead";
import { submitSessionQueue } from "../../state/project/sessionQueue";
import { completeDraftInputRecovery, handoffDraftInput } from "./draftInputHandoff";
import { clearSessionHistories } from "../../state/project/historyRetention";
import { agentSendAdmission } from "../../components/agent/agentSendAdmission";
import { useStore } from "zustand";
import { withSessionTranscript } from "./history/historyReader";
import { historyIdentity, updateSessionData, publishHistory, publishDraftSubmission, runSessionRequest, settleSessionRequest, type DraftSubmission } from "../../state/project/sessionState";
import { publishEstablishedSession, type ProjectStore } from "../../state/project/projectStore";
import { sendDefinitionPlanRequest, submitDefinitionPlanAdjustment } from "./definitionPlanAdjustment";
import { definitionSaveCommandId, retainDefinitionSaveResult, submitDefinitionSave } from "./definitionSaveSubmission";
import { executeQualifiedAccept, type AcceptPendingCommand, type CaptureAcceptRequest } from "./acceptExecution";
import { confirmDefinitionReview, getDefinitionSaveCommand, getSessionNavigationProjection, getChangeSummary, invoke } from "../../lib/desktop";
import { displayTargetForTrigger, selectionForTrigger, type AgentTrigger, type IntentProjection } from "../../types/agentIntent";
import { planActionTitle } from "./planActionTitle";
import { predefinedMessageFields, type PredefinedHumanInput } from "../../lib/predefinedMessage";
import { useRef, type DragEvent, type MouseEvent, type PointerEvent, type RefObject, type SetStateAction } from "react";
import { archiveAgentSession, cancelAgentTurn, deleteAgentSession, editInterruptedAgentMessage, listAgentSessions, listAgentTurns, listSessionMessages, sendAgentMessage, startAndSendAgentMessage } from "../../lib/desktop";
import { clearTurnErrorPreferences } from "../../state/workspace/turnErrorPreferences";
import type { AcceptPreflight, ChangeSummary as Change } from "../../types/change";
import type { AgentMetadataCache, AgentPermissionMode, AgentSession, AgentTurnStarted, SessionEvent, SessionMessageSource, SessionSubject } from "../../types/session";
import { AppResponseError, retainHandlingError, commandOutcomeIsUnknown, formatActionError, toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { Project, ProjectWorkspaceView } from "../../types/project";
import type { OpenSpecSpecDirectory, PrincipleRecord } from "../../types/semantics";
import type { AcceptObservation } from "../../types/acceptObservation";
import { locales, type Locale, type Translation } from "../../i18n/locales";
import type { ChatSurfaceState } from "../../state/workspace/workspaceStore";
import type { SessionProjection } from "../../types/projection";
import type { EvidenceReviewBySessionId } from "./evidenceReviewPresentation";
import { newSessionTriggerForSpace } from "./agentIntents";
import { isHandoverDraft } from "./draftHandover";
import { preferredDiscussionSession, promoteRailSessionOrder, saveChatRailLayout } from "./sessionRailPresentation";
import { canExplore, sessionChangeId } from "../../lib/sessionScope";
import { classifyDurableAgentSubmission, classifyLifecycleSubmission, type AgentSubmissionResult, type AgentSubmissionFailure } from "../chat/composerSubmission";
import type { AgentModelSelectionValue } from "../../components/agent/AgentModelSelection";
import type { ChatDraft } from "./useAgentSessionRuntime";

type NewChatDraft = Omit<ChatDraft, "instanceId">;

type ChatRailDrag =
  | { kind: "change"; id: string }
  | { kind: "session"; id: string; changeId: string };






function moveToTarget(order: string[], sourceId: string, targetId: string, availableIds: string[]) {
  const normalized = [...order.filter((id) => availableIds.includes(id)), ...availableIds.filter((id) => !order.includes(id))];
  if (sourceId === targetId) return normalized;
  const targetIndex = normalized.indexOf(targetId);
  const next = normalized.filter((id) => id !== sourceId);
  next.splice(targetIndex < 0 ? next.length : targetIndex, 0, sourceId);
  return next;
}



export type SessionActionScope = {
  locale: Locale; t: Translation; projectScope: ProjectStore; selectedProject: Project | null;
  selectedProjectIdRef: RefObject<string | null>;
  setSelectedChangeId: (value: string | null) => void;
  getSelectedChangeId?: () => string | null;
  setChatSurface: ((value: ChatSurfaceState) => void) & { current: () => ChatSurfaceState };
  chatRailChangeOrder: string[]; setChatRailChangeOrder: (value: SetStateAction<string[]>) => void;
  chatRailSessionOrder: Record<string, string[]>; setChatRailSessionOrder: (value: SetStateAction<Record<string, string[]>>) => void;
  setNewSessionDragLine: (value: { startX: number; startY: number; endX: number; endY: number; targetChangeId: string | null } | null) => void;
  workspaceView: ProjectWorkspaceView; setWorkspaceView: (value: ProjectWorkspaceView) => void;
  openSpec: OpenSpecSpecDirectory | null;
  principles: PrincipleRecord[] | null;
  beginAgentTurn: (turn: AgentTurnStarted & { requestedTurnId?: string }) => void;
  finishAgentTurn: (streamId: string, sessionId?: string, requestedTurnId?: string) => void;
  sessionHasActiveTurn: (sessionId: string) => boolean;
  setChatStartError: (error: string | ApplicationCommandError | null) => void;
  setSessionActivationError: (error: string | ApplicationCommandError | null) => void;
  behaviorPanel: "specs" | "principles" | null; chatRailDrag: RefObject<ChatRailDrag | null>;
  newSessionPointer: RefObject<{ pointerId: number; startX: number; startY: number; anchorX: number; anchorY: number; dragging: boolean } | null>;
  newSessionDragTarget: RefObject<string | null>; suppressNewSessionClick: RefObject<boolean>;
  pendingSessionRequest: ChatDraft | null; selectedChatSessionIdRef: RefObject<string | null>;
  activeDraftSessionIdRef: RefObject<string | null>; initializedAgentSessions: AgentSession[];
  selectedChatSession: AgentSession | null;
  agentMetadata: AgentMetadataCache; agentSessions: AgentSession[];
  applyAcceptProgress: (observation: AcceptObservation, commandId: string) => void;
  captureAcceptRequest: CaptureAcceptRequest;
  observePendingAccept: (command: AcceptPendingCommand) => void;
  evidenceReviewBySessionId: EvidenceReviewBySessionId; intentState: { projection: IntentProjection | null };
  refreshAgentCatalog: () => Promise<void>; refreshAgentConfiguration: () => Promise<void>;
  sessionEventCounts: Record<string, number>;
  refreshDefinitionMaterials?: () => Promise<ApplicationCommandError | null | void>;
  getAgentPermissionMode: (identity: string, adapter: string) => AgentPermissionMode | null;
};

export function useProjectEntrySessionActions(scope: SessionActionScope) {
  const { locale } = scope;
  const discussionRead = useRef(0);
  const workspaceViewRef = useRef(scope.workspaceView);
  workspaceViewRef.current = scope.workspaceView;

  const { selectedProject, t, setSelectedChangeId, setChatSurface, chatRailChangeOrder, setChatRailChangeOrder, chatRailSessionOrder, setChatRailSessionOrder, setNewSessionDragLine, setWorkspaceView, openSpec, principles, beginAgentTurn, finishAgentTurn, sessionHasActiveTurn, setChatStartError, setSessionActivationError, behaviorPanel,  chatRailDrag, newSessionPointer, newSessionDragTarget, suppressNewSessionClick, pendingSessionRequest, selectedChatSessionIdRef, activeDraftSessionIdRef, selectedChatSession } = scope;
  const sessionOperations = useStore(scope.projectScope.store, data => data.sessions.sessionOperations);
  const selectedOperations = selectedChatSession ? sessionOperations[selectedChatSession.id] : undefined;
  const archivingSessionId = selectedOperations?.archiving ? selectedChatSession!.id
    : Object.keys(sessionOperations).find(id => sessionOperations[id]?.archiving) ?? null;
  const deletingSessionId = selectedOperations?.deleting ? selectedChatSession!.id
    : Object.keys(sessionOperations).find(id => sessionOperations[id]?.deleting) ?? null;
  function publishSessionOperation(sessionId: string, patch: Partial<{ archiving: boolean; deleting: boolean; error: unknown }>) {
    updateSessionData(scope.projectScope, current => ({ ...current, sessionOperations: { ...current.sessionOperations,
      [sessionId]: { ...(current.sessionOperations[sessionId] ?? { archiving: false, deleting: false, error: null }), ...patch },
    } }));
  }
  function agentAvailable(adapter: string | null | undefined) {
    return agentSendAdmission(scope.agentMetadata, adapter);
  }

  function agentAdmissionFailure(adapter: string): Extract<AgentSubmissionFailure, { kind: "admission-failed" }> | null {
    if (agentAvailable(adapter)) return null;
    const initialization = scope.agentMetadata.initializationStates?.[adapter];
    return { kind: "admission-failed",
      error: scope.agentMetadata.modelDiscoveryDiagnostics?.[adapter] ?? scope.agentMetadata.modelDiscovery?.[adapter]?.diagnostic,
      reason: initialization === "initializing" ? t.agentInitializing(scope.agentMetadata.definitions.find(definition => definition.adapter === adapter)?.name ?? adapter)
        : initialization === "failed" ? t.agentInitializationFailed : t.noAvailableAgent,
    };
  }

  function durableCorrectionAvailable(adapter: string | null | undefined) {
    return Boolean(adapter && scope.agentMetadata.durableCorrection?.[adapter]);
  }

  async function classifyAgentSubmissionFailure(sessionId: string, turnId: string): Promise<AgentSubmissionFailure> {
    try {
      const turns = await listAgentTurns(sessionId);
      return classifyDurableAgentSubmission(turnId, turns, sessionId);
    } catch {
      return { kind: "execution-failed", sessionId };
    }
  }

  async function readDraftSubmissionOutcome(projectId: string, turnId: string): Promise<{ result: AgentSubmissionResult; session: AgentSession | null }> {
    try {
      const sessions = await listAgentSessions(projectId);
      const facts = await Promise.all(sessions.map(async session => ({
        session,
        reads: await Promise.allSettled([listAgentTurns(session.id), listSessionMessages(session.id)] as const),
      })));
      for (const { session, reads: [turns] } of facts) {
        if (turns.status === "fulfilled" && turns.value.some(turn => turn.id === turnId)) {
          return { result: classifyDurableAgentSubmission(turnId, turns.value, session.id), session };
        }
      }
      for (const { session, reads: [, queue] } of facts) {
        if (queue.status === "fulfilled" && queue.value.messages.some(message => message.turnId === turnId)) {
          return { result: { kind: "accepted" }, session };
        }
      }
      return { result: { kind: facts.some(fact => fact.reads.some(read => read.status === "rejected"))
        ? "execution-failed" : "admission-failed" }, session: null };
    } catch {
      return { result: { kind: "execution-failed" }, session: null };
    }
  }

  function intentAdapter(trigger: AgentTrigger) {
    return selectionForTrigger(scope.intentState.projection, trigger)?.agent;
  }

  async function archiveSelectedAgentSession(session: AgentSession) {
    if (!selectedProject || session.status === "archived" || sessionHasActiveTurn(session.id) || scope.projectScope.store.getState().sessions.sessionOperations[session.id]?.archiving) return false;
    publishSessionOperation(session.id, { archiving: true, error: null });

    try {
      const archived = await archiveAgentSession(session.id, session.revision);
      clearSessionHistories(scope.projectScope, session.id);
      publishEstablishedSession(scope.projectScope, archived, scope.sessionEventCounts[session.id] ?? 0);
      if (scope.selectedProjectIdRef.current !== selectedProject.id) return false;
      const current = setChatSurface.current();
      if (workspaceViewRef.current !== "chat" || current.kind !== "established" || current.sessionId !== session.id) return false;
      setChatSurface({ kind: "closed" });
      selectedChatSessionIdRef.current = null;
      return true;
    } catch (error) { publishSessionOperation(session.id, { error }); return false; } finally {
      publishSessionOperation(session.id, { archiving: false });
    }
  }

  function activateDraftTurn(streamId: string, content: string, images: string[], imageOffsets: number[], source: SessionMessageSource, title: string | undefined, draftId: string, humanInput?: PredefinedHumanInput) {
    const optimistic: SessionEvent = {
      source,
      eventId: `user:${streamId}`,
      images,
      imageOffsets,
      sequence: 0,
      kind: "userMessage",
      content,
      parts: [],
    };
    if (title) Object.assign(optimistic, predefinedMessageFields({ title, content }, optimistic.eventId, humanInput));
    publishHistory(scope.projectScope, `draft:${draftId}`, current => ({ ...current, events: [optimistic], contextPreparation: null, internalRetry: null }));
  }

  function openNewSession() {
    if (behaviorPanel) {
      openPendingBehaviorSession();
      return;
    }
    openChangesDraft();
  }

  function openNewSessionFromClick(event: MouseEvent<HTMLButtonElement>) {
    if (event.detail > 0 && suppressNewSessionClick.current) return;
    openNewSession();
  }

  function openChangesDraft() {
    setSelectedChangeId(null);
    openPendingSession({
      sessionSpace: "changes",
      subject: null,
      contextChangeIds: [],
      trigger: "changesNewSession",
    });
  }

  function openPendingSessionForChange(change: Change, contextChangeIds: string[] = change.contextChangeIds, preserveWorkspace = false) {
    setSelectedChangeId(change.id);
    return openPendingSession({
      sessionSpace: "changes",
      subject: { kind: "change", changeId: change.id },
      contextChangeIds,
      trigger: "changeNewSession",
    }, preserveWorkspace);
  }

  async function refineChangePlan(change: Change, updateDraft: (key: string, content: string) => void, direction = "") {
    if (!selectedProject || change.projectId !== scope.projectScope.projectId) return;
    const state = scope.projectScope.store.getState().sessions;
    const previousDraft = state.refineDrafts[change.id];
    const previous = previousDraft ? state.draftSubmissions[previousDraft] : undefined;
    const completed = previous?.phase === "settled" && previous.result?.kind === "accepted";
    if (previous && !completed && previous.result?.kind !== "admission-failed") {
      if (previous.phase === "unknown") await reconcileDraftSubmission(previous);
      return;
    }
    const trigger: AgentTrigger = "refinePlan";
    const resolved = selectionForTrigger(scope.intentState.projection, trigger);
    if (!resolved) return;
    const selection = { model: resolved.model, reasoningEffort: resolved.reasoningEffort, serviceTier: resolved.serviceTier };
    setSelectedChangeId(change.id);
    const draft = openPendingSession({ sessionSpace: "changes", subject: { kind: "change", changeId: change.id }, contextChangeIds: change.contextChangeIds, trigger });
    if (!draft) return;
    updateSessionData(scope.projectScope, current => ({ ...current, refineDrafts: { ...current.refineDrafts, [change.id]: draft.instanceId } }));
    const focus = direction.trim();
    const content = focus ? `${t.refinePlanInitialMessage}\n\n${t.refinePlanDirectionMessage(focus)}` : t.refinePlanInitialMessage;
    const humanInput = focus ? { text: focus, taskBytes: new TextEncoder().encode(t.refinePlanInitialMessage).length } : undefined;
    const result = await submitPendingAgentMessage(content, [], selection, draft, "sdable", planActionTitle(change, t), humanInput);
    if (result.kind === "admission-failed") {
      updateDraft(`draft:${draft.instanceId}`, content);
      if (result.draftSubmission) completeDraftInputRecovery(scope.projectScope, result.draftSubmission.draftId, result.draftSubmission.turnId);
    }
  }

  function openChangeSession(change: Change) {
    openPendingSessionForChange(change);
  }

  function openPendingBehaviorSession(subject: SessionSubject | null = null, emptyPrompt?: ChatDraft["emptyPrompt"]) {
    if (!behaviorPanel) return;
    setSelectedChangeId(null);
    openPendingSession({
      sessionSpace: behaviorPanel,
      subject,
      trigger: newSessionTriggerForSpace(behaviorPanel),
      emptyPrompt,
    });
  }

  async function reconcileEstablishedSessionAfterTurnFailure(sessionId: string) {
    const sourceSession = scope.agentSessions.find((session) => session.id === sessionId);
    await Promise.allSettled([
      sourceSession && selectedChatSessionIdRef.current === sessionId
        ? scope.refreshDefinitionMaterials?.() : Promise.resolve(),
      readSessionNavigation(scope.projectScope, sessionId),
    ]);
  }

  function selectBehaviorSession(session: AgentSession) {
    setChatStartError(null);
    setSessionActivationError(null);
    setChatSurface({ kind: "established", sessionId: session.id });
    setSelectedChangeId(null);
    setWorkspaceView("chat");
  }

  function openPendingSession(request: NewChatDraft, preserveWorkspace = false) {
    if (!(request.adapter ?? displayTargetForTrigger(scope.intentState.projection, request.trigger)?.agent)) {
      setChatStartError(t.noAvailableAgent);
      return;
    }
    const displayTarget = request.displayTarget ?? displayTargetForTrigger(scope.intentState.projection, request.trigger);
    const draft = { ...request, displayTarget, instanceId: crypto.randomUUID() };
    setChatSurface({ kind: "draft", draft });
    selectedChatSessionIdRef.current = null;
    activeDraftSessionIdRef.current = null;
    setChatStartError(null);
    setSessionActivationError(null);
    if (!preserveWorkspace) setWorkspaceView("chat");
    return draft;
  }

  async function deleteSelectedAgentSession(session: AgentSession) {
    if (!selectedProject || scope.projectScope.store.getState().sessions.sessionOperations[session.id]?.deleting) return;
    publishSessionOperation(session.id, { deleting: true, error: null });
    try {
      await deleteAgentSession(session.id, session.revision);
      clearSessionHistories(scope.projectScope, session.id);
      try { clearTurnErrorPreferences(selectedProject.id, session.id); } catch {  }
      const surface = setChatSurface.current();
      if (surface.kind === "established" && surface.sessionId === session.id) {
        setChatSurface({ kind: "closed" });
      }
      scope.projectScope.store.setState(state => ({ facts: {
        ...state.facts,
        sessions: state.facts.sessions.filter(item => item.id !== session.id && item.parentSessionId !== session.id),
      } }));
    } catch (reason: unknown) {
      publishSessionOperation(session.id, { error: reason });
      if (scope.selectedProjectIdRef.current === selectedProject.id && setChatSurface.current().kind === "established" && selectedChatSessionIdRef.current === session.id) setChatStartError(toAppResponseError(reason, t.unknownError));
    } finally {
      publishSessionOperation(session.id, { deleting: false });
    }
  }

  async function executeAcceptFor(change: Pick<Change, "projectId" | "id" | "revision">, preflight: AcceptPreflight, preparationId?: string) {
    await executeQualifiedAccept(change, preflight, t.acceptBasisChanged, preparationId,
      scope.applyAcceptProgress, scope.observePendingAccept, undefined, scope.captureAcceptRequest);
  }

  function beginDiscussionRead(projectId: string) {
    const request = ++discussionRead.current;
    const origin = workspaceViewRef.current;
    const surface = setChatSurface.current();
    const selected = scope.getSelectedChangeId?.();
    return () => request === discussionRead.current && scope.selectedProjectIdRef.current === projectId
      && workspaceViewRef.current === origin && setChatSurface.current() === surface
      && scope.getSelectedChangeId?.() === selected;
  }

  async function openPreviewSession(sessionId: string, current: () => boolean) {
    const projectId = scope.projectScope.projectId;
    const ownsRead = beginDiscussionRead(projectId);
    const row = await getSessionNavigationProjection(projectId, sessionId);
    if (!current() || !ownsRead() || row.session.id !== sessionId || !canExplore(row.session, projectId)) return false;
    publishEstablishedSession(scope.projectScope, row.session, row.eventCount);
    selectRailSession(null, sessionId, undefined, true);
    return true;
  }

  async function openChangeChatWorkspace(change: Change, inPreview?: () => boolean) {
    setSelectedChangeId(change.id);
    const isCurrent = beginDiscussionRead(change.projectId);
    setChatStartError(null);
    setSessionActivationError(null);
    if (pendingSessionRequest?.subject?.kind === "change" && pendingSessionRequest.subject.changeId === change.id) {
      if (!inPreview) setWorkspaceView("chat");
      return true;
    }
    try {
      const { sessions } = await invoke<{ sessions: SessionProjection[] }>("get_project_related_projection", {
        projectId: change.projectId, domain: "session", sessionChangeId: change.id,
      });
      if (!isCurrent() || (inPreview && !inPreview())) return false;
      const roots = sessions.filter(row => row.session.projectId === change.projectId && !row.session.parentSessionId);
      const reviews = Object.fromEntries(roots.flatMap(row => row.evidenceReview ? [[row.session.id, row.evidenceReview]] : []));
      const existing = preferredDiscussionSession(roots.map(row => row.session), selectedChatSession?.id ?? null,
        chatRailSessionOrder[change.id] ?? [], change.id, reviews);
      if (existing) {
        if (inPreview) publishEstablishedSession(scope.projectScope, existing, roots.find(row => row.session === existing)!.eventCount);
        selectRailSession(change.id, existing.id, undefined, !!inPreview);
        return true;
      }
      return !!openPendingSessionForChange(change, change.contextChangeIds, !!inPreview);
    } catch (reason) {
      if (isCurrent() && (!inPreview || inPreview())) setChatStartError(toAppResponseError(reason, t.unknownError));
      return false;
    }
  }

  function persistChatRailLayout(changeOrder: string[], sessionOrder: Record<string, string[]>) {
    if (!selectedProject) return;
    saveChatRailLayout(selectedProject.id, { changes: changeOrder, sessions: sessionOrder });
  }

  function selectRailChange(changeId: string) {
    setSelectedChangeId(changeId);
    setWorkspaceView("detail");
  }

  function selectRailSession(changeId: string | null, sessionId: string, subagent?: AgentSession, preserveWorkspace = false) {
    setChatStartError(null);
    setSessionActivationError(null);
    setChatSurface({ kind: "established", sessionId, ...(subagent && { subagent }) });
    selectedChatSessionIdRef.current = sessionId;
    setSelectedChangeId(changeId);
    if (!preserveWorkspace) setWorkspaceView("chat");
  }

  function startChatRailDrag(event: DragEvent<HTMLElement>, drag: ChatRailDrag) {
    chatRailDrag.current = drag;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", drag.id);
  }

  function moveRailChange(targetId: string) {
    const drag = chatRailDrag.current;
    if (drag?.kind !== "change") return;
    const next = moveToTarget(chatRailChangeOrder, drag.id, targetId, [...new Set([...chatRailChangeOrder, drag.id, targetId])]);
    setChatRailChangeOrder(next);
    persistChatRailLayout(next, chatRailSessionOrder);
  }

  function dropRailChange(event: DragEvent<HTMLElement>) {
    event.preventDefault();
    chatRailDrag.current = null;
  }

  function moveRailSession(event: DragEvent<HTMLElement>, changeId: string, targetId: string, sessionIds: string[]) {
    event.stopPropagation();
    const drag = chatRailDrag.current;
    if (drag?.kind !== "session" || drag.changeId !== changeId) return;
    const nextForChange = moveToTarget(chatRailSessionOrder[changeId] ?? [], drag.id, targetId, sessionIds);
    const next = { ...chatRailSessionOrder, [changeId]: nextForChange };
    setChatRailSessionOrder(next);
    persistChatRailLayout(chatRailChangeOrder, next);
  }

  function dropRailSession(event: DragEvent<HTMLElement>) {
    event.preventDefault();
    event.stopPropagation();
    chatRailDrag.current = null;
  }

  function findNewSessionDropTarget(clientX: number, clientY: number) {
    const element = document.elementFromPoint(clientX, clientY);
    const behavior = element?.closest<HTMLElement>("[data-session-drop-behavior-kind][data-session-drop-behavior-key]");
    if (behavior?.dataset.sessionDropBehaviorKind && behavior.dataset.sessionDropBehaviorKey) {
      return `${behavior.dataset.sessionDropBehaviorKind}:${behavior.dataset.sessionDropBehaviorKey}`;
    }
    return element?.closest<HTMLElement>("[data-session-drop-change-id]")?.dataset.sessionDropChangeId ?? null;
  }

  function startNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    if (event.button !== 0) return;
    suppressNewSessionClick.current = false;
    const bounds = event.currentTarget.getBoundingClientRect();
    event.currentTarget.setPointerCapture(event.pointerId);
    newSessionPointer.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      anchorX: bounds.left + 17,
      anchorY: bounds.top + bounds.height / 2,
      dragging: false,
    };
  }

  function moveNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    const pointer = newSessionPointer.current;
    if (!pointer || pointer.pointerId !== event.pointerId) return;
    const distance = Math.hypot(event.clientX - pointer.startX, event.clientY - pointer.startY);
    if (!pointer.dragging && distance < 5) return;
    pointer.dragging = true;
    suppressNewSessionClick.current = true;
    const targetChangeId = findNewSessionDropTarget(event.clientX, event.clientY);
    newSessionDragTarget.current = targetChangeId;
    setNewSessionDragLine({ startX: pointer.anchorX, startY: pointer.anchorY, endX: event.clientX, endY: event.clientY, targetChangeId });
  }

  function finishNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    const pointer = newSessionPointer.current;
    if (!pointer || pointer.pointerId !== event.pointerId) return;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    const wasDragging = pointer.dragging;
    const targetChangeId = newSessionDragTarget.current;
    newSessionPointer.current = null;
    newSessionDragTarget.current = null;
    setNewSessionDragLine(null);
    if (!wasDragging) return;
    if (behaviorPanel && targetChangeId) {
      const separator = targetChangeId.indexOf(":");
      const kind = targetChangeId.slice(0, separator);
      const key = targetChangeId.slice(separator + 1);
      if (kind === "principle") {
        const principle = principles?.find((item) => item.key === key);
        if (principle) openPendingBehaviorSession({ kind: "principle", key });
      } else if (kind === "spec") {
        const spec = openSpec?.entries.find((item) => item.key === key);
        if (spec) openPendingBehaviorSession({ kind: "spec", key });
      }
      return;
    }
    const projectId = selectedProject?.id;
    if (!targetChangeId || !projectId) return;
    const isCurrent = beginDiscussionRead(projectId);
    void getChangeSummary(projectId, targetChangeId).then(change => {
      if (isCurrent()) openPendingSessionForChange(change);
    }).catch(reason => {
      if (isCurrent()) setChatStartError(toAppResponseError(reason, t.unknownError));
    });
  }

  function cancelNewSessionPointer() {
    newSessionPointer.current = null;
    newSessionDragTarget.current = null;
    setNewSessionDragLine(null);
  }

  function queueConversation(session: AgentSession, selection: AgentModelSelectionValue, permissionMode: AgentPermissionMode, content: string, images: string[], imageOffsets: number[], origin: "composer" | "inline", blocks?: InputBlock[]) {
    const input = { model: selection.model, reasoningEffort: selection.reasoningEffort, serviceTier: selection.serviceTier, ...inputFields(content, blocks), images, imageOffsets, outputLocale: locale, permissionMode };
    const observed = scope.projectScope.store.getState().sessions.histories[historyIdentity(session)]?.events;
    return submitSessionQueue(scope.projectScope, session.id, input, locale, agentAdmissionFailure(session.adapter), observed, origin);
  }

  async function submitExplorationMessage(sessionId: string, message: string | AnnotationBlock, route: EditRoute) {
    const content = typeof message === "string" ? message : "";
    const blocks = typeof message === "string" ? undefined : [message];
    const projectId = scope.projectScope.projectId;
    const failed = { kind: "admission-failed" } as const;
    if (!sessionId || (!content.trim() && !blocks?.length)) return failed;
    const [session] = await listAgentSessions(projectId, sessionId);
    if (!session || session.id !== sessionId || scope.selectedProjectIdRef.current !== projectId
      || !canExplore(session, projectId)) return failed;
    const permission = scope.getAgentPermissionMode(session.id, session.adapter);
    if (permission === null) return failed;
    const defaults = session.trigger && selectionForTrigger(scope.intentState.projection, session.trigger);
    const model = session.model ? session : defaults && defaults.agent === session.adapter ? defaults : session;
    const selection = { model: model.model ?? "", reasoningEffort: model.reasoningEffort, serviceTier: model.serviceTier };
    if (route.kind === "conversation") {
      const result = await queueConversation(session, selection, permission, content, [], [], "inline", blocks);
      return { ...result, sessionId, turnId: result.queueSubmission?.turnId };
    }
    const blocked = agentAdmissionFailure(session.adapter);
    if (blocked) return blocked;
    const turnId = `turn:${route.request}`;
    const release = scope.projectScope.holdRequest();
    try {
      const response = await startAndSendAgentMessage({
        projectId, sessionSpace: "changes", subject: null, trigger: "changesNewSession",
        adapter: session.adapter, ...selection, permissionMode: permission, outputLocale: locale,
        turnId, ...inputFields(content, blocks), images: [], imageOffsets: [],
        placement: { kind: "exploration", source: session.id, space: route.space, title: route.title },
      });
      const target = response.session;
      if (target.id === sessionId || !canExplore(target, projectId) || target.adapter !== session.adapter) return failed;
      publishEstablishedSession(scope.projectScope, target, response.eventCount);
      return { kind: "accepted" as const, sessionId: target.id, turnId };
    } catch (reason) {
      if (!commandOutcomeIsUnknown(reason)) return { ...failed, reason: formatActionError(reason, t.unknownError) };
      return { kind: "unconfirmed" as const };
    } finally {
      release();
    }
  }

  async function submitAgentMessage(content: string, images: string[], selection: AgentModelSelectionValue, fromDefinitionCard = false, messageTitle?: string, definitionTarget?: { planId: string; proposalEventId: string; fingerprint: string }, requestedTurnId?: string, humanInput?: PredefinedHumanInput, imageOffsets: number[] = [], blocks?: InputBlock[]): Promise<AgentSubmissionResult> {
    if (!selectedChatSession || selectedChatSession.status === "archived") return { kind: "admission-failed" };
    const permissionMode = scope.getAgentPermissionMode(selectedChatSession.id, selectedChatSession.adapter);
    if (permissionMode === null) return { kind: "admission-failed" };
    if (fromDefinitionCard && definitionTarget) {
      const blocked = agentAdmissionFailure(selectedChatSession.adapter);
      if (blocked) return blocked;
      return sendDefinitionPlanRequest(selectedChatSession.id, { turnId: requestedTurnId ?? `turn:${crypto.randomUUID()}`,
        content, selection: { ...selection }, definitionTarget, permissionMode, outputLocale: locale }, messageTitle);
    }
    if (!fromDefinitionCard) {
      return queueConversation(selectedChatSession, selection, permissionMode, content, images, imageOffsets, "composer", blocks);
    }
    if (sessionHasActiveTurn(selectedChatSession.id)) return { kind: "admission-failed" };
    const blocked = agentAdmissionFailure(selectedChatSession.adapter);
    if (blocked) return blocked;
    const sessionId = selectedChatSession.id;
    const turnId = requestedTurnId ?? `turn:${crypto.randomUUID()}`;
    beginAgentTurn({ streamSessionId: sessionId, sessionId, startedAtMs: Date.now(), requestedTurnId: turnId });

    try {
      try {
        await withSessionTranscript(scope.projectScope, selectedChatSession, () =>
          sendAgentMessage(sessionId, turnId, selection.model, selection.reasoningEffort, selection.serviceTier, content, locale, permissionMode, images, imageOffsets, fromDefinitionCard ? "sdable" : undefined, messageTitle, definitionTarget, humanInput));
      } catch (reason: unknown) {
        const refused = classifyLifecycleSubmission(reason, locale);
        if (refused) return refused;
        let failure = await classifyAgentSubmissionFailure(sessionId, turnId);
        if (failure.kind === "admission-failed" && commandOutcomeIsUnknown(reason)) failure = { kind: "execution-failed", sessionId };

        try {
          if (scope.selectedProjectIdRef.current === scope.projectScope.projectId && selectedChatSessionIdRef.current === sessionId) await scope.refreshDefinitionMaterials?.();
          await readSessionNavigation(scope.projectScope, sessionId);
        } catch {
        }
        return failure.kind === "admission-failed"
          ? { ...failure, error: reason, reason: formatActionError(reason, t.unknownError) }
          : { ...failure, error: reason };
      }
      if (selectedProject) {
        try {
          if (selectedChatSession.sessionSpace === "settings") {
            await scope.refreshAgentConfiguration();
            await scope.refreshAgentCatalog();
          }
        } catch {  }
      }
      return { kind: "accepted" };
    } finally {
      finishAgentTurn(sessionId, sessionId, turnId);
    }
  }

  async function submitPlanConfirmation(planId: string, proposalEventId: string, fingerprint: string, content: string, selection: AgentModelSelectionValue, approved: boolean, modificationTargetEventId?: string) {
    const session = selectedChatSession;
    if (!session) throw new Error("The original proposal Session is unavailable");
    const key = `${session.id}:${proposalEventId}`;
    return runSessionRequest(scope.projectScope, `definition:${key}`, async () => {
      const publish = (busy: boolean, error: unknown) => updateSessionData(scope.projectScope, state => ({ ...state,
        definitionOperations: { ...state.definitionOperations, [key]: { busy, error } },
      }));
      publish(true, null);
      try {
        const result = await performPlanConfirmation(planId, proposalEventId, fingerprint, content, selection, approved, modificationTargetEventId);
        publish(false, scope.projectScope.store.getState().sessions.definitionOperations[key]?.error ?? null);
        settleSessionRequest(scope.projectScope, `definition:${key}`);
        return result;
      } catch (error) {
        publish(false, error);
        const state = scope.projectScope.store.getState().sessions;
        if (!state.adjustments[`${session.projectId}:${session.id}:${proposalEventId}`] && !state.definitionSaves[proposalEventId]?.uncertain) settleSessionRequest(scope.projectScope, `definition:${key}`);
        throw error;
      }
    });
  }

  async function performPlanConfirmation(planId: string, proposalEventId: string, fingerprint: string, content: string, selection: AgentModelSelectionValue, approved: boolean, modificationTargetEventId?: string) {
    if (!approved) {
      const session = selectedChatSession;
      if (!session) throw new Error("The original proposal Session is unavailable");
      return submitDefinitionPlanAdjustment({ project: scope.projectScope, session, proposalEventId,
        current: { content, selection, definitionTarget: { planId, proposalEventId: modificationTargetEventId ?? proposalEventId, fingerprint } },
        locale, title: t.definitionAdjustMessageTitle, unknownError: t.unknownError,
        getPermission: () => scope.getAgentPermissionMode(session.id, session.adapter),
        admissionFailure: () => agentAdmissionFailure(session.adapter),
        refresh: async () => {
          if (scope.selectedProjectIdRef.current === scope.projectScope.projectId && selectedChatSessionIdRef.current === session.id) {
            await scope.refreshDefinitionMaterials?.();
          }
        } });
    }

    const session = selectedChatSession;
    if (!session || !proposalEventId) throw new Error("The current complete Definition proposal is unavailable");
    const saveKey = proposalEventId;
    const previous = scope.projectScope.store.getState().sessions.definitionSaves[saveKey];
    if (previous?.uncertain && (previous.fingerprint !== fingerprint || previous.planId !== planId)) throw new Error("The original confirmation outcome must be reconciled before confirming another version");
    const request = previous?.projectId === session.projectId && previous.planId === planId && previous.proposalEventId === proposalEventId && previous.fingerprint === fingerprint
      ? previous : { projectId: session.projectId, planId, proposalEventId, fingerprint,
        commandId: definitionSaveCommandId({ projectId: session.projectId, planId, proposalEventId, fingerprint }), uncertain: false };
    updateSessionData(scope.projectScope, state => ({ ...state, definitionSaves: { ...state.definitionSaves, [saveKey]: request } }));
    let result;
    let failure: unknown;
    const releaseCommandExecutions = scope.projectScope.retainCommandExecutions(request.commandId);
    try {
      result = await submitDefinitionSave(request, {
        read: (projectId, commandId) => getDefinitionSaveCommand(projectId, commandId, locale),
        confirm: (projectId, plan, proposalId, exactFingerprint, commandId) => confirmDefinitionReview(projectId, plan, proposalId, exactFingerprint, commandId, locale),
      });
      if (result.kind === "stateChanged") {
        request.stateChanged = true;
        updateSessionData(scope.projectScope, state => ({ ...state, definitionSaves: { ...state.definitionSaves, [saveKey]: { ...request } } }));
      } else if (result.kind === "accepted") {
        retainDefinitionSaveResult(scope.projectScope, result.save);
      } else {
        updateSessionData(scope.projectScope, state => {
          if (state.definitionSaves[saveKey] !== request) return state;
          const definitionSaves = { ...state.definitionSaves };
          delete definitionSaves[saveKey];
          return { ...state, definitionSaves };
        });
      }
    } catch (error) {
      failure = error;
    }
    let refreshError: ApplicationCommandError | null | void;
    try { refreshError = await refreshDefinitionSave(session); }
    catch (error) { refreshError = toAppResponseError(error, t.unknownError); }
    releaseCommandExecutions();
    if (result?.kind === "accepted" && result.save.error) {
      const primary = toAppResponseError(result.save.error, t.unknownError);
      if (primary instanceof AppResponseError && refreshError instanceof AppResponseError) retainHandlingError(primary, refreshError);
      updateSessionData(scope.projectScope, state => ({ ...state, definitionOperations: { ...state.definitionOperations,
        [`${session.id}:${proposalEventId}`]: { busy: false, error: primary } } }));
    }
    if (failure !== undefined) {
      const primary = toAppResponseError(failure, t.unknownError);
      if (primary instanceof AppResponseError && refreshError instanceof AppResponseError) retainHandlingError(primary, refreshError);
      throw primary;
    }
    return result;
  }

  async function refreshDefinitionSave(session: AgentSession) {
    const materialError = selectedChatSessionIdRef.current === session.id ? await scope.refreshDefinitionMaterials?.() : null;
    if (selectedChatSessionIdRef.current !== session.id) return materialError;
    const failure = await readSessionNavigation(scope.projectScope, session.id);
    if (failure == null) return materialError;
    const navigationError = toAppResponseError(failure, t.unknownError);
    if (materialError instanceof AppResponseError && navigationError instanceof AppResponseError) return retainHandlingError(materialError, navigationError);
    return materialError ?? navigationError;
  }

  async function editInterruptedMessage(eventId: string, content: string, selection: AgentModelSelectionValue) {
    if (!selectedChatSession || !durableCorrectionAvailable(selectedChatSession.adapter) || sessionHasActiveTurn(selectedChatSession.id)) return;
    const permissionMode = scope.getAgentPermissionMode(selectedChatSession.id, selectedChatSession.adapter);
    if (permissionMode === null) return;
    if (!agentAvailable(selectedChatSession.adapter)) {
      setChatStartError(t.noAvailableAgent);
      return;
    }
    const sessionId = selectedChatSession.id;
    const turnId = `turn:${crypto.randomUUID()}`;
    beginAgentTurn({ streamSessionId: sessionId, sessionId, startedAtMs: Date.now(), requestedTurnId: turnId });

    publishHistory(scope.projectScope, historyIdentity(selectedChatSession), current => {
      const user = current.events.at(-2);
      const assistant = current.events.at(-1);
      if (user?.eventId !== eventId || assistant?.kind !== "assistantMessage") return current;
      return { ...current, events: [...current.events.slice(0, -2), { ...user, source: "composer", content, parts: [], replacesEventId: eventId }] };
    });
    try {
      const result = await withSessionTranscript(scope.projectScope, selectedChatSession, () =>
        editInterruptedAgentMessage(sessionId, eventId, turnId, selection.model, selection.reasoningEffort, selection.serviceTier, content, locale, permissionMode));
      publishEstablishedSession(scope.projectScope, result.session, scope.sessionEventCounts[sessionId] ?? 0);

    } catch (reason: unknown) {
      if (scope.selectedProjectIdRef.current === scope.projectScope.projectId && selectedChatSessionIdRef.current === sessionId) {

        await scope.refreshDefinitionMaterials?.();
      }
      throw reason;
    } finally {
      finishAgentTurn(sessionId, sessionId, turnId);
    }
  }

  function ownsDraft(draft: ChatDraft) {
    const current = setChatSurface.current();
    return current.kind === "draft" && current.draft.instanceId === draft.instanceId;
  }

  function ownsSessionResult(request: DraftSubmission, sessionId: string) {
    const current = setChatSurface.current();
    return ownsDraft(request.draft) || current.kind === "established" && !current.subagent && current.sessionId === sessionId;
  }

  async function reconcileDraftSubmission(request: DraftSubmission): Promise<AgentSubmissionResult> {
    return runSessionRequest(scope.projectScope, request.turnId, async () => {
      const outcome = await readDraftSubmissionOutcome(scope.projectScope.projectId, request.turnId);
      let result = outcome.result;
      if (result.kind === "admission-failed" && commandOutcomeIsUnknown(request.error)) result = { kind: "execution-failed" };
      if (result.kind !== "accepted") result = { ...result, error: request.error,
        draftSubmission: { draftId: request.draft.instanceId, turnId: request.turnId } };
      const session = outcome.session ?? request.session;
      if (session) handoffDraftInput(scope.projectScope, request, session, result.kind === "accepted" || result.kind === "execution-failed" && result.admitted ? "accepted" : "unknown");
      if (session) publishEstablishedSession(scope.projectScope, session, scope.projectScope.store.getState().facts.eventCounts[session.id] ?? 1);
      const phase = result.kind === "execution-failed" && !result.admitted ? "unknown" : "settled";
      publishDraftSubmission(scope.projectScope, { ...request, session, result, phase });
      if (session && ownsSessionResult(request, session.id)) {
        setChatSurface({ kind: "established", sessionId: session.id });
        if (scope.selectedProjectIdRef.current === scope.projectScope.projectId) selectedChatSessionIdRef.current = session.id;
        try { await scope.refreshDefinitionMaterials?.(); }
        catch (error) {
          if (scope.selectedProjectIdRef.current === scope.projectScope.projectId && ownsSessionResult(request, session.id)) setChatStartError(toAppResponseError(error, t.unknownError));
        }
      }
      return result;
    });
  }

  async function submitPendingAgentMessage(content: string, images: string[], selection: AgentModelSelectionValue, draftRequest: ChatDraft, messageSource: SessionMessageSource = "composer", messageTitle?: string, humanInput?: PredefinedHumanInput, imageOffsets: number[] = []): Promise<AgentSubmissionResult> {
    const project = scope.projectScope;
    const known = project.store.getState().sessions.draftSubmissions[draftRequest.instanceId];
    if (messageSource === "composer" && draftRequest.trigger === "refinePlan"
      && known?.messageSource === "sdable" && known.messageTitle && known.result?.kind === "admission-failed") {
      messageSource = known.messageSource;
      messageTitle = known.messageTitle;
      if (content === known.content) {
        humanInput = known.humanInput;
      } else {
        const original = locales[known.locale];
        const task = original.refinePlanInitialMessage;
        const prefix = task + "\n\n" + original.refinePlanDirectionMessage("");
        if (content === task) {
          humanInput = undefined;
        } else if (content.startsWith(prefix) && content.slice(prefix.length).trim()) {
          humanInput = { text: content.slice(prefix.length), taskBytes: new TextEncoder().encode(task).length };
        } else if (content.startsWith(prefix)) {
          humanInput = undefined;
        } else if (content.trim()) {
          humanInput = { text: content, taskBytes: 0 };
        }
      }
    }
    if (known && known.result?.kind !== "admission-failed") {
      if (known.phase !== "settled" && (known.content !== content || known.messageTitle !== messageTitle || known.messageSource !== messageSource || JSON.stringify(known.humanInput) !== JSON.stringify(humanInput) || JSON.stringify(known.images) !== JSON.stringify(images) || JSON.stringify(known.imageOffsets ?? []) !== JSON.stringify(imageOffsets) || JSON.stringify(known.selection) !== JSON.stringify(selection))) {
        return { kind: "admission-failed", reason: locale === "zh-CN" ? "原提交结果尚未确认；当前编辑未发送，请先核对原请求。" : "The original submission is unresolved; this edit was not sent. Reconcile the original request first." };
      }
      if (known.phase === "unknown") return reconcileDraftSubmission(known);
      if (known.phase === "settled") return known.result ?? { kind: "execution-failed" };
      return runSessionRequest(project, known.turnId, async () => known.result ?? { kind: "execution-failed" });
    }
    if (!selectedProject || selectedProject.id !== project.projectId) return { kind: "admission-failed" };
    const sameContent = known?.result?.kind === "admission-failed" && known.content === content
      && JSON.stringify(known.images) === JSON.stringify(images) && JSON.stringify(known.imageOffsets ?? []) === JSON.stringify(imageOffsets) && JSON.stringify(known.selection) === JSON.stringify(selection)
      && known.locale === locale && known.messageSource === messageSource && known.messageTitle === messageTitle && JSON.stringify(known.humanInput) === JSON.stringify(humanInput);
    const resolved = selectionForTrigger(scope.intentState.projection, draftRequest.trigger);
    if (!sameContent && !draftRequest.adapter && (!resolved || draftRequest.displayTarget && resolved.agent !== draftRequest.displayTarget.agent)) return { kind: "admission-failed" };
    const adapter = sameContent && known ? known.adapter : draftRequest.adapter ?? intentAdapter(draftRequest.trigger);
    if (!adapter) return { kind: "admission-failed" };
    const blocked = agentAdmissionFailure(adapter);
    if (blocked) return blocked;
    const permissionMode = scope.getAgentPermissionMode(`draft:${draftRequest.instanceId}`, adapter);
    if (permissionMode === null) return { kind: "admission-failed" };
    const sameRetry = sameContent && known?.permissionMode === permissionMode;
    const explicitSelection = sameRetry && known ? known.explicitSelection : Boolean(draftRequest.adapter || draftRequest.model || selection.model !== resolved?.model || selection.reasoningEffort !== resolved?.reasoningEffort || selection.serviceTier !== resolved?.serviceTier);
    const turnId = sameRetry && known ? known.turnId : `turn:${!known && isHandoverDraft(draftRequest) ? draftRequest.instanceId : crypto.randomUUID()}`;
    const request: DraftSubmission = { draft: draftRequest, turnId, content, images: [...images], imageOffsets: [...imageOffsets], selection: { ...selection },
      adapter, explicitSelection, permissionMode, locale, messageSource, messageTitle, humanInput, phase: "submitting", result: null, error: null, session: null };
    publishDraftSubmission(project, request);
    if (ownsDraft(draftRequest)) activateDraftTurn(request.turnId, content, images, imageOffsets, messageSource, messageTitle, draftRequest.instanceId, humanInput);
    return runSessionRequest(project, request.turnId, async () => {
      const explicit = request.explicitSelection;
      const selected = () => scope.selectedProjectIdRef.current === project.projectId;
      if (ownsDraft(draftRequest)) {
        if (selected()) activeDraftSessionIdRef.current = request.turnId;
        if (selected()) setChatStartError(null);
      }
      beginAgentTurn({ streamSessionId: request.turnId, sessionId: request.turnId, startedAtMs: Date.now(), requestedTurnId: request.turnId });
      try {
        let response;
        try {
          response = await withSessionTranscript(project, null, () => startAndSendAgentMessage({
            projectId: project.projectId, sessionSpace: draftRequest.sessionSpace, subject: draftRequest.subject,
            trigger: draftRequest.trigger, adapter: explicit ? adapter : null, model: explicit ? selection.model : null,
            reasoningEffort: explicit ? selection.reasoningEffort : null, serviceTier: explicit ? selection.serviceTier : null,
            content, outputLocale: locale, permissionMode: request.permissionMode, images, imageOffsets,
            turnId: request.turnId, contextChangeIds: draftRequest.contextChangeIds, messageSource, messageTitle, messageHumanInput: humanInput,
          }));
        } catch (reason) {
          const rejected = classifyLifecycleSubmission(reason, locale);
          const outcome = rejected ? { result: rejected, session: null } : await readDraftSubmissionOutcome(project.projectId, request.turnId);
          if (outcome.result.kind === "accepted" && outcome.session) {
            response = { session: outcome.session, eventCount: project.store.getState().facts.eventCounts[outcome.session.id] ?? 1 };
          } else {
            let failure: AgentSubmissionFailure = outcome.result.kind === "accepted" ? { kind: "execution-failed" } : outcome.result;
            if (failure.kind === "admission-failed" && commandOutcomeIsUnknown(reason)) failure = { kind: "execution-failed" };
            failure = { ...failure, error: reason, draftSubmission: { draftId: draftRequest.instanceId, turnId: request.turnId } };
            const diagnostic = toAppResponseError(reason, t.unknownError);
            const phase = failure.kind === "execution-failed" && !failure.admitted ? "unknown" : "settled";
            publishDraftSubmission(project, { ...request, phase, result: failure, error: diagnostic, session: outcome.session });
            if (ownsDraft(draftRequest)) {
              if (selected()) setChatStartError(diagnostic);
              if (failure.kind === "execution-failed" && failure.sessionId) {
                setChatSurface({ kind: "established", sessionId: failure.sessionId });
                await reconcileEstablishedSessionAfterTurnFailure(failure.sessionId);
              } else {
                setChatSurface({ kind: "draft", draft: draftRequest });
              }
            }
            return failure;
          }
        }
        const session = response.session;
        handoffDraftInput(project, request, session);
        publishEstablishedSession(project, session, response.eventCount);
        publishDraftSubmission(project, { ...request, phase: "settled", result: { kind: "accepted" }, session });
        const scopeKey = sessionChangeId(session);
        if (session.sessionSpace === "changes" && scopeKey) {
          setChatRailSessionOrder(current => {
            const next = promoteRailSessionOrder(current, scopeKey, session.id);
            saveChatRailLayout(project.projectId, { changes: chatRailChangeOrder, sessions: next });
            return next;
          });
        }
        if (ownsSessionResult(request, session.id)) {
          setChatSurface({ kind: "established", sessionId: session.id });
          if (selected()) selectedChatSessionIdRef.current = session.id;
        }
        void (async () => { try {
          if (draftRequest.sessionSpace === "settings") { await scope.refreshAgentConfiguration(); await scope.refreshAgentCatalog(); }
        } catch {  } })();
        return { kind: "accepted" };
      } finally {
        if (selected() && activeDraftSessionIdRef.current === request.turnId) activeDraftSessionIdRef.current = null;
        const active = project.store.getState().sessions.activeTurns[request.turnId];
        if (!active || active.sessionId === request.turnId) finishAgentTurn(request.turnId);
      }
    });
  }

  async function stopCurrentAgentTurn() {
    const sessionId = selectedChatSession?.id ?? activeDraftSessionIdRef.current;
    if (!sessionId || (!sessionHasActiveTurn(sessionId) && !scope.agentSessions.some((session) => session.parentSessionId === sessionId && sessionHasActiveTurn(session.id)))) return;
    try {
      await cancelAgentTurn(sessionId);
    } catch {  }
  }


  return { archivingSessionId, deletingSessionId, archiveSelectedAgentSession, refineChangePlan, openChangeSession, activateDraftTurn, openNewSession, openNewSessionFromClick, openChangesDraft, openPendingSessionForChange, openPendingBehaviorSession, reconcileEstablishedSessionAfterTurnFailure, selectBehaviorSession, openPendingSession, deleteSelectedAgentSession, executeAcceptFor, openChangeChatWorkspace, openPreviewSession, persistChatRailLayout, selectRailChange, selectRailSession, startChatRailDrag, moveRailChange, dropRailChange, moveRailSession, dropRailSession, startNewSessionPointer, moveNewSessionPointer, finishNewSessionPointer, cancelNewSessionPointer, submitPlanConfirmation, submitAgentMessage, submitExplorationMessage, editInterruptedMessage, submitPendingAgentMessage, stopCurrentAgentTurn };
}
