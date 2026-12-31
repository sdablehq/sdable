import type { InputBlock } from "../../types/structuredInput";
import { IconButton } from "../../components/ui/IconButton";
import { ActionButton } from "../../components/ui/ActionButton";
import { CopyIcon } from "../../components/ui/icons";
import { OriginalTextSources } from "./textRangeSource";
import { clearPresentationEventsChanges } from "../projects/chatEventProjection";
import { interactionTitle, interactionWasIgnored } from "./InteractionContent";
import { completeDraftInputRecovery } from "../projects/draftInputHandoff";
import { SessionMessageQueue, SessionMessageFailure, SteeringInputActions, SteeringResendAction } from "./SessionMessageQueue";
import { isQueueInputFailure, useQueueTranscript } from "./useQueueTranscript";
import { agentModelAdmission } from "../../components/agent/agentSendAdmission";
import { useStore } from "zustand";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import {interactionBelongsToSession, useAgentInteractions} from "./useAgentInteractions";
import { copyText } from "../../lib/clipboard";
import "./assistantMessage.scss";
import { InteractionResultContent, AgentInteractionView } from "./AgentInteraction";
import { reviseSessionMessage, type QueuedSessionMessage } from "../../lib/desktop";
import { useProjectScope } from "../../state/project/useProjectStore";
import { completeQueueDraftRecovery } from "../../state/project/sessionQueue";
import {
  AssistantRuntimeProvider,
  ActionBarPrimitive,
  MessagePrimitive,
  SimpleImageAttachmentAdapter,
  ThreadPrimitive,
  type AssistantRuntime,
  useExternalStoreRuntime,
} from "@assistant-ui/react";
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { locales, type Locale } from "../../i18n/locales";
import type { AgentContextPreparation, AgentInternalRetry, AgentModelOption, AgentPermissionMode, AgentTurn, SessionEvent } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import { resolveAgentModelSelection, type AgentModelSelectionValue, type AgentSelectionOption } from "../../components/agent/AgentModelSelection";
import { ActivityTypeIcon } from "./ActivityTypeIcon";
import { InternalRetryNotice } from "./InternalRetryNotice";
import { AssistantComposerArea } from "./AssistantComposerArea";
import { UserMessage } from "./AssistantUserMessage";
import { InteractionMessageDetails } from "./InteractionMessageDetails";
import { AssistantOutputPart } from "./AssistantOutputPart";
import { AssistantProcessParts, processRowId } from "./AssistantProcessParts";
import { AssistantMessages, ReadingAnchor } from "./AssistantMessages";
import { AssistantLongText, EarlierPartsAuto } from "./AssistantLongContent";
import { isInteractionResponseEvent, verifiedPlanPart, type MessageAnchor } from "./interactionTimeline";
import { draftWithImageOffsets, parseComposerDraft } from "./composerInputSequence";
import { InteractionAnchorOwner } from "./presentation/interactionAnchors";
import { TurnErrorCard } from "../projects/TurnErrorCard";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useSessionViewActive } from "./ChatWorkspace";
import { DefinitionPlanAnchor, DefinitionRevisionAnchor, InitiativePlanAnchor, ProjectPlanAnchor } from "./DefinitionPlanAnchor";
import { useDefinitionPlans } from "./DefinitionPlanContext";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { MarkdownReferenceSourceProvider } from "../../components/ui/markdownReferenceSource";
import { advanceSessionPresentation, type SessionPresentationIndex } from "./presentation/sessionIndex";
import { TurnTimeBlock, useRunIndicator } from "./AssistantTurnTime";
import { processRegion } from "./presentation/processRegion";
import { useTurnEntryHeaders } from "./useTurnEntryHeaders";
import { useRenderedTurnOutput } from "./useRenderedTurnOutput";
import { toThreadMessage } from "./presentation/threadMessage";
import { latestProviderPart } from "./presentation/projectEvent";
import { messageHasFinalAnswer } from "../projects/history/projectionIndex";
import { reasoningHasReadableContent, reasoningSummaryTitleOnly } from "./activityParts";
import { chatViewState } from "./presentation/viewState";
import { editableInterruptedUserEventId, useDisplayEpoch, useStableArray, useTurnLookup } from "./presentation/threadState";
import { useMaterializedWindow } from "./presentation/useMaterializedWindow";
import { useIdeaSourceNavigation } from "../ideas/sourceNavigation";
import { useAutoEarlier } from "./presentation/useAutoEarlier";
export { toThreadMessage } from "./presentation/threadMessage";
import { formatTurnCompletion, projectMessageTurnFooter, shouldShowInterruptedTurnNotice } from "./messageTurnPresentation";
import { agentTurnStateLabels, enumLabel } from "../../i18n/enumLabels";
import { coreTurnEntryTiming, hasTurnOutput, showTurnTime, firstProjectedNativeTurn, isTurnRunning, isTurnTimeLive, turnTimeForSegment, settledTurnSeconds, runningTurnStartMs } from "./turnTimePresentation";
import { shouldRestoreComposerDraft, type AgentSubmissionResult, type ComposerSubmissionSnapshot } from "./composerSubmission";

import type { ExecutionFeedback } from "./executionFeedback";

export type ThreadInsertion = { id: string; anchor: MessageAnchor; content: import("react").ReactNode };
const emptyInsertions: readonly ThreadInsertion[] = [];
const emptyActionExecutions: readonly ActionExecution[] = [];
const emptyTurns: readonly AgentTurn[] = [];
const emptyPermissionModes: readonly AgentPermissionMode[] = [];



type AssistantThreadProps = {
  events: SessionEvent[];
  executionFeedback?: ExecutionFeedback;
  agentDisplayName?: string | undefined;
  connecting?: boolean;
  contextPreparation?: AgentContextPreparation | null;
  internalRetry?: AgentInternalRetry | null;
  governanceEvents?: SessionEvent[];
  readOnly?: boolean;
  delegatedParentSessionId?: string | null | undefined;
  interactionActive?: boolean;
  subagentTitles?: Record<string, string>;
  threadFooter?: import("react").ReactNode;
  renderEventCapabilities?: (eventId: string) => import("react").ReactNode;
  insertions?: readonly ThreadInsertion[];
  historyContent?: (() => import("react").ReactNode) | undefined;
  hideEmptyHistory?: boolean;
  composerNotice?: import("react").ReactNode;
  connectionRequired?: boolean;
  configureAgentLabel?: string;
  onConfigureAgent?: () => void;
  hasEarlier?: boolean;
  loadingEarlier?: boolean;
  earlierError?: string | null;
  onLoadEarlier?: () => Promise<boolean>;
  onLoadMessageParts?: ((eventId: string) => Promise<boolean>) | undefined;
  onCopyMessage?: ((eventId: string) => Promise<string>) | undefined;
  turnError?: { projectId: string; sessionId: string; turnId: string; error: string } | null;
  turn?: AgentTurn | null | undefined;
  turns?: readonly AgentTurn[];
  emptyContent?: import("react").ReactNode;
  emptyLabel: string;
  inputPlaceholder: string;
  sendLabel: string;
  planLabel: string;
  toolRunningLabel: string;
  toolCompleteLabel: string;
  stopLabel: string;
  presentationStateScope?: object | undefined;
  composerIdentity: string;
  composerKey: string;
  isRunning?: boolean;
  projectId?: string | undefined;
  sessionId?: string | undefined;
  submissionPending?: boolean;
  runningStartedAtMs?: number | null;
  onSend?: ((content: string, images: string[], selection: AgentModelSelectionValue, imageOffsets: number[], blocks?: InputBlock[]) => Promise<AgentSubmissionResult>) | undefined;
  onCancel?: (() => Promise<void>) | undefined;
  onEdit?: ((eventId: string, content: string, selection: AgentModelSelectionValue) => Promise<void>) | undefined;
  editLabel: string;
  editCancelLabel: string;
  agents: AgentSelectionOption[];
  agent: string;
  agentLabel: string;
  agentBound?: boolean;
  onAgentChange: (agent: string) => void;
  models?: AgentModelOption[] | undefined;
  modelError?: string | null;
  initializationState?: import("../../types/session").AgentInitializationState | undefined;
  modelDiscovery?: import("../../types/session").AgentModelDiscovery | undefined;
  modelOnDemand?: boolean | undefined;
  onModelMenuOpen?: (() => void) | undefined;
  onModelChoose?: ((model: string) => void) | undefined;
  retryModelsLabel?: string | undefined;
  onRetryModels?: () => void;
  model?: string;
  modelLabel?: string;
  modelWarning?: string | null;
  modelSelectionEnabled?: boolean;
  reasoningEffort?: string;
  reasoningEffortLabel: string;
  serviceTier?: string | null;
  speedLabel: string;
  standardSpeedLabel: string;
  fastSpeedLabel: string;
  permissionMode: AgentPermissionMode | null;
  permissionModes?: readonly AgentPermissionMode[];
  permissionModeLabel: string;
  requestApprovalLabel: string;
  approveForMeLabel: string;
  fullAccessLabel: string;
  onPermissionModeChange: (mode: AgentPermissionMode) => void;
  onComposerInput?: () => void;
  attachmentLabel: string;
  removeAttachmentLabel: string;
  copyLabel: string;
  actionExecutions?: readonly ActionExecution[];
  locale: Locale;
  onActionExecutionNext?: (execution: ActionExecution) => void;
  onInteractionResponseRecorded?: (sessionId: string, event: SessionEvent) => void;
  renderTurnCapabilities?: (turn: AgentTurn | undefined) => import("react").ReactNode;
  emptyChangeTitle?: string | null;
};

const imageAttachmentAdapter = new SimpleImageAttachmentAdapter();
const emptyGovernanceEvents: SessionEvent[] = [];

type PendingComposerSubmission = ComposerSubmissionSnapshot & { id: string; blocks?: InputBlock[] | undefined };



export function AssistantThread({ events: storedEvents, executionFeedback, agentDisplayName, connecting = false, contextPreparation = null, internalRetry = null, governanceEvents = emptyGovernanceEvents, readOnly = false, delegatedParentSessionId, interactionActive, subagentTitles, threadFooter, renderEventCapabilities, insertions = emptyInsertions, historyContent, hideEmptyHistory = false, composerNotice, connectionRequired = false, configureAgentLabel, onConfigureAgent, hasEarlier = false, loadingEarlier = false, earlierError = null, onLoadEarlier, onLoadMessageParts, onCopyMessage, turnError = null, turn = null, turns = emptyTurns, emptyContent, emptyLabel, inputPlaceholder, sendLabel, planLabel, toolRunningLabel, toolCompleteLabel, stopLabel, presentationStateScope, composerIdentity, composerKey, isRunning = false, projectId, sessionId, submissionPending = false, onSend, onCancel, onEdit, editLabel, editCancelLabel, agents, agent, agentLabel, agentBound = false, onAgentChange, models, modelError, initializationState, modelDiscovery, modelOnDemand, onModelMenuOpen, onModelChoose, retryModelsLabel, onRetryModels, model = "", modelLabel = "", modelWarning = null, modelSelectionEnabled = false, reasoningEffort = "", reasoningEffortLabel, serviceTier = null, speedLabel, standardSpeedLabel, fastSpeedLabel, permissionModes = emptyPermissionModes, permissionMode, permissionModeLabel, requestApprovalLabel, approveForMeLabel, fullAccessLabel, onPermissionModeChange, onComposerInput, attachmentLabel, removeAttachmentLabel, copyLabel, actionExecutions = emptyActionExecutions, locale, onActionExecutionNext, onInteractionResponseRecorded, renderTurnCapabilities, emptyChangeTitle }: AssistantThreadProps) {

  const queueTranscript = useQueueTranscript(projectId, sessionId, storedEvents, locale, composerKey, turns, turn);
  const events = queueTranscript.events;
  const stableGovernanceEvents = useStableArray(governanceEvents);
  const stableTurns = useStableArray(turns);
  const stableActionExecutions = useStableArray(actionExecutions);
  const activityCopy = locales[locale];
  const mountedRef = useRef(true);
  const runtimeRef = useRef<AssistantRuntime | null>(null);
  const activeSubmissionRef = useRef<string | null>(null);
  const pendingSubmissionRef = useRef<PendingComposerSubmission | null>(null);
  const draftRevisionRef = useRef(0);
  const composerRevisionRef = useRef(0);
  const turnByEventId = useTurnLookup(stableTurns, turn);
  const latestEvent = events.at(-1);
  const runningEventId = turn && turn.phase !== "terminal" ? turn.eventId
    : latestEvent?.kind === "assistantMessage" && latestEvent.eventId !== turn?.eventId
      && turnByEventId.get(latestEvent.eventId)?.phase !== "terminal" ? latestEvent.eventId : null;
  const workspaceOwner = useWorkspaceOwner();
  const inputProjectId = projectId ?? "";
  const inputProject = useProjectScope(inputProjectId);
  const sessionViewActive = useSessionViewActive();
  const interactions = useAgentInteractions({projectId: inputProjectId, sessionId, locale, active: sessionViewActive && (interactionActive ?? Boolean(sessionId)), onResponseRecorded: onInteractionResponseRecorded});
  const definitionReader = useDefinitionPlans();
  const pendingInteractions = interactions.requests.filter(request => !request.processed && !definitionReader?.ownsRevision(request)
    && interactionBelongsToSession(request, sessionId, subagentTitles));
  const pendingModal = pendingInteractions.some(request => request.presentation === "modal" && !interactions.draft(request.requestId).collapsed);
  const fallbackPresentationScope = useMemo(() => ({}), [composerIdentity]);
  const viewScope = presentationStateScope ?? fallbackPresentationScope;
  const activityDisclosureScope = chatViewState(viewScope);
  const viewportRef = useRef<HTMLDivElement>(null);
  const initializedViewports = useRef(new WeakSet<HTMLDivElement>());
  const attachViewport = useCallback((element: HTMLDivElement | null) => {
    viewportRef.current = element;
    if (element && !initializedViewports.current.has(element)) {
      initializedViewports.current.add(element);
      if (!activityDisclosureScope.following && activityDisclosureScope.anchor) element.setAttribute("data-restoring-reading", "true");
    }
  }, [activityDisclosureScope]);
  const followOutputRef = useRef<(() => void) | null>(null);
  const baseSelection = resolveAgentModelSelection(models, model, reasoningEffort, serviceTier);
  const [admitting, setAdmitting] = useState(false);
  const [copyState, setCopyState] = useState<{ messageId: string; busy: boolean; error: string | null } | null>(null);
  const [restoringQueue, setRestoringQueue] = useState(false);
  const restoringQueueRef = useRef(false);
  const inputAreaRef = useRef<HTMLDivElement>(null);
  const imageOrderRef = useRef<string[]>([]);
  const inputSelection = useStore(workspaceOwner.store, data => data.projects[inputProjectId]?.composerSelections[composerIdentity] ?? null);
  const setInputSelection = (value: AgentModelSelectionValue) => workspaceOwner.editComposerSelection(inputProjectId, composerIdentity, value);
  const activeInputSelection = inputSelection ?? {
    model: baseSelection.model,
    reasoningEffort: baseSelection.reasoningEffort,
    serviceTier: baseSelection.serviceTier,
  };
  const attachmentsEnabled = Boolean(models?.find((option) => option.id === activeInputSelection.model)?.imageInput.accepted);
  const selectedModelId = inputSelection?.model ?? model;
  const modelReady = (modelOnDemand && Boolean(selectedModelId))
    || (inputSelection
      ? resolveAgentModelSelection(models, inputSelection.model, inputSelection.reasoningEffort, inputSelection.serviceTier).modelReady
      : baseSelection.modelReady);
  const sendReady = modelReady && agentModelAdmission(initializationState, modelDiscovery, modelOnDemand) && !connectionRequired;
  const editableEventId = !isRunning && onEdit ? editableInterruptedUserEventId(events) : null;
  const planInsertions = useMemo(() => {
    const projectAnchors = definitionReader?.projectAnchors;
    const plans = projectAnchors ?? definitionReader?.plans ?? [];
    return plans.flatMap(plan => {
      const anchor = plan.sourceAnchor;
      if (!anchor || !verifiedPlanPart(storedEvents, anchor)) return [];
      return [{
        id: "definition-plan:" + plan.proposalEventId,
        anchor: { ...anchor, isolateProcess: true },
        content: "planId" in plan ? <ProjectPlanAnchor plan={plan} locale={locale} />
          : <DefinitionPlanAnchor plan={plan} locale={locale} />,
      }];
    });
  }, [definitionReader?.projectAnchors, definitionReader?.plans, storedEvents, locale]);
  const initiativeInsertions = useMemo(() => (definitionReader?.initiativeAnchors ?? []).flatMap(anchor => {
    if (!verifiedPlanPart(storedEvents, anchor.sourceAnchor)) return [];
    return [{
      id: `initiative-plan:${anchor.requestId}`,
      anchor: { ...anchor.sourceAnchor, isolateProcess: true },
      content: <InitiativePlanAnchor anchor={anchor} locale={locale} />,
    }];
  }), [definitionReader?.initiativeAnchors, storedEvents, locale]);
  const revisionKey = (definitionReader?.revisions ?? []).map(request => {
    const anchor = definitionReader?.revisionAnchor(request) ?? null;
    return JSON.stringify([request.requestId, request.revision, request.processed, request.definitionProposal?.decision,
      request.payload.kind === "definitionRevision" ? request.payload.arguments.proposalRevision : null,
      request.definitionProposal?.title ?? null, request.definitionProposal?.preparedTitle ?? null,
      anchor?.assistantEventId ?? null, anchor?.afterPartId ?? null]);
  }).join("\n");
  const revisionInsertions = useMemo(() => (definitionReader?.revisions ?? []).flatMap(request => {
    const anchor = definitionReader?.revisionAnchor(request) ?? null;
    return anchor ? [{ id: "definition-revision:" + request.requestId, anchor: { ...anchor, isolateProcess: true }, content: <DefinitionRevisionAnchor request={request} locale={locale} /> }] : [];
  }), [revisionKey, locale]);
  const revisionsWithSources = useMemo(() => interactions.requests.filter(request => request.payload.kind === "definitionRevision"
    && request.sourceAnchor), [interactions.requests]);
  const ownedRevisionIds = JSON.stringify(revisionsWithSources.filter(request => definitionReader?.ownsRevision(request))
    .map(request => request.requestId));
  const pillRequests = useMemo(() => {
    const owned = new Set<string>(JSON.parse(ownedRevisionIds));
    return interactions.requests.filter(request => request.sourceAnchor && !owned.has(request.requestId));
  }, [interactions.requests, ownedRevisionIds]);
  const interactionAnchorOwner = useMemo(() => new InteractionAnchorOwner(), [viewScope]);
  const interactionAnchors = interactionAnchorOwner.update({ sessionId, requests: pillRequests, events: storedEvents, turns: stableTurns, turn });
  if (events !== storedEvents) clearPresentationEventsChanges(storedEvents);
  const interactionInsertions = interactionAnchors.map(({ request, anchor }) => {
    const status = !request.processed ? activityCopy.agentAwaitingHuman
      : interactionWasIgnored(request, interactions.saved(request.requestId)) ? activityCopy.agentInteractionIgnored : activityCopy.agentInteractionHandled;
    const label = <span data-turn-interaction>{interactionTitle(request, locale)} · {status}</span>;
    const detail = request.processed && !["questions", "form", "url"].includes(request.payload.kind);
    return {
      id: "interaction-status:" + request.requestId,
      anchor,
      content: <div className="assistant-interaction-pill" data-interaction-pill={request.requestId} data-turn-output={anchor.assistantEventId}>
        {detail ? <details><summary>{label}</summary><AgentInteractionView reader={interactions} locale={locale} surface="chat" sessionId={sessionId}
          filter={item => item.requestId === request.requestId} /></details> : label}
      </div>,
    };
  });
  const interactionBoundaries = useMemo(() => interactionAnchors.map(({ request, anchor }) => ({
    id: "interaction-status:" + request.requestId, anchor,
  })), [interactionAnchors]);
  const timelineInsertions = useMemo(() => [...insertions, ...planInsertions, ...initiativeInsertions, ...revisionInsertions],
    [insertions, planInsertions, initiativeInsertions, revisionInsertions]);
  const insertionById = useMemo(() => new Map(timelineInsertions.map(item => [item.id, item])), [timelineInsertions]);
  const interactionByInsertionId = new Map(interactionInsertions.map(item => [item.id, item.content]));
  const revisionAnchors = useMemo(() => definitionReader?.revisionSources ?? revisionInsertions.map(item => item.anchor),
    [definitionReader?.revisionSources, revisionInsertions]);
  const boundaries = useMemo(() => [...timelineInsertions.map(item => item.anchor), ...interactionBoundaries.map(item => item.anchor),
    ...revisionAnchors.map(anchor => ({ ...anchor, isolateProcess: true }))],
    [timelineInsertions, interactionBoundaries, revisionAnchors]);
  const sessionInsertions = useMemo(() => [...timelineInsertions.map(({ id, anchor }) => ({ id, anchor })), ...interactionBoundaries], [timelineInsertions, interactionBoundaries]);
  const presentationRef = useRef<SessionPresentationIndex<ReturnType<typeof toThreadMessage>> | null>(null);
  const presentationObjectScope = useRef(viewScope);
  if (presentationObjectScope.current !== viewScope) { presentationRef.current = null; presentationObjectScope.current = viewScope; }
  const presentationScope = composerIdentity;
  const presentation = advanceSessionPresentation(presentationRef.current, toThreadMessage, {
    scope: presentationScope, sessionId, events, governanceEvents: stableGovernanceEvents, turns: stableTurns, turn, adapter: agent,
    runningEventId, requests: interactions.requests,
    boundaries, revisionAnchors, insertions: sessionInsertions, actionExecutions: stableActionExecutions,
  }, true, viewScope);
  presentationRef.current = presentation;
  const placements = presentation.placementMap;
  const ordinaryContinuationIds = presentation.continuationIds;
  const continuationPlacements = useMemo(() => {
    const references = new Map<string, { responseId: string | null }>();
    const byTurn = new Map<string, number>();
    for (const request of interactions.requests) {
      const turnId = request.continuation?.turnId;
      if (request.sessionId === sessionId && turnId) byTurn.set(turnId, (byTurn.get(turnId) ?? 0) + 1);
    }
    const provisional = new Set(queueTranscript.provisionalInputs.filter(event => event.source === "sdable").map(event => event.eventId));
    for (const request of interactions.requests) {
      const turnId = request.continuation?.turnId;
      if (!request.processed || request.sessionId !== sessionId || !turnId || byTurn.get(turnId) !== 1
        || !["questions", "form", "url"].includes(request.payload.kind)
        || interactionWasIgnored(request, interactions.saved(request.requestId))) continue;
      const id = "user:" + turnId;
      if (!ordinaryContinuationIds.has(id) && !provisional.has(id)) continue;
      const placement = placements.get("user-input:" + request.requestId);
      references.set(id, { responseId: placement?.at === "origin" ? placement.response.eventId : null });
    }
    return references;
  }, [placements, ordinaryContinuationIds, interactions.requests, interactions.saved, queueTranscript.provisionalInputs, sessionId]);
  const insertionsByMessage = presentation.insertionsForMessage;
  const presentedEvents = presentation.events;
  const pendingTurnId = queueTranscript.pendingTurnId ?? executionFeedback?.submissionTurnId;
  const activeTurn = pendingTurnId && turn?.id !== pendingTurnId ? null : turn;
  const activeTurnId = activeTurn?.id ?? pendingTurnId ?? null;
  const activeOwner = activeTurn?.eventId ?? (activeTurnId ? `assistant:${activeTurnId}` : null);
  const activeEvent = activeOwner ? presentation.sourceEvent(activeOwner) : undefined;
  const running = activeTurn ? isTurnRunning(activeTurn) : queueTranscript.pendingTurnWaiting ?? Boolean(activeTurnId || submissionPending);
  const firstOutputRendered = useRenderedTurnOutput(viewportRef, running && sessionViewActive ? activeOwner : null, viewScope);
  const waitingForHuman = pendingInteractions.some(request => request.sessionId === sessionId && request.turnId === activeTurnId);
  const latest = activeEvent && latestProviderPart(activeEvent.parts);
  const currentReasoning = sessionViewActive && running && !activeEvent?.interrupted && latest?.status === "running"
    && (reasoningHasReadableContent(latest) || reasoningSummaryTitleOnly(latest)) ? latest : undefined;
  const showWait = useRunIndicator(running && !firstOutputRendered, `${sessionId ?? composerIdentity}\u0000${activeTurnId ?? "local-submission"}`);
  const displayName = agentDisplayName ?? agents.find(option => option.id === agent)?.name;
  const visibleRunLabel = waitingForHuman ? activityCopy.agentAwaitingHuman : !showWait ? null
    : connecting && executionFeedback?.hidePreparation && displayName ? activityCopy.agentConnectingTurn(displayName)
    : !activeTurn || activeTurn.phase === "accepted" || activeTurn.phase === "dispatching" ? activityCopy.agentPreparingTurn
    : currentReasoning ? null : displayName ? activityCopy.agentAwaitingResponse(displayName) : activityCopy.agentSending;
  const eventById = presentation.messageById;
  const presentationOwnerByMessageId = presentation.ownerByMessage;
  const executionByPartId = presentation.executions;
  const { inputFor, activeInput, renderAfter, liveTimeRow, processRevision, setProcessExpanded } = useTurnEntryHeaders({
    sessionId, turns: stableTurns, turn, activeTurn, activeTurnId, activeOwner, activeEvent, visibleRunLabel,
    presentation, activityCopy, activityDisclosureScope,
  });
  const windowed = useMaterializedWindow(presentedEvents, viewScope, activityDisclosureScope, presentationRef,
    activeOwner ?? runningEventId, JSON.stringify([visibleRunLabel, activeInput]));
  const displayEpoch = useDisplayEpoch([
    locale, copyState, revisionKey, interactionAnchors, interactions.requests, processRevision,
    JSON.stringify([...queueTranscript.awaitingTranscript]), JSON.stringify([...queueTranscript.statuses]), queueTranscript.rows, queueTranscript.feedback.handoff, queueTranscript.errors.size, editableEventId, readOnly, sessionId,
    composerIdentity, delegatedParentSessionId, copyLabel, editLabel, editCancelLabel, sendLabel,
    stopLabel, submissionPending, planLabel, toolRunningLabel, toolCompleteLabel,
    activeInputSelection.model, activeInputSelection.reasoningEffort, activeInputSelection.serviceTier,
  ]);
  const renderEventCapabilitiesRef = useRef(renderEventCapabilities);
  renderEventCapabilitiesRef.current = renderEventCapabilities;
  const renderTurnCapabilitiesRef = useRef(renderTurnCapabilities);
  renderTurnCapabilitiesRef.current = renderTurnCapabilities;
  const onEditRef = useRef(onEdit);
  onEditRef.current = onEdit;
  const onActionExecutionNextRef = useRef(onActionExecutionNext);
  onActionExecutionNextRef.current = onActionExecutionNext;
  const onCopyMessageRef = useRef(onCopyMessage);
  onCopyMessageRef.current = onCopyMessage;
  const showInterruptedTurnNotice = shouldShowInterruptedTurnNotice(turn, sessionId, { readOnly, isRunning, submissionPending: submissionPending || admitting });

  const writeComposerDraft = (value: string) => {
    draftRevisionRef.current += 1;
    workspaceOwner.editComposerDrafts(inputProjectId, current => ({ ...current, [composerKey]: value }));
  };

  const followOutput = () => {
    followOutputRef.current?.();
  };

  useIdeaSourceNavigation({
    project: inputProjectId, session: sessionId, active: sessionViewActive, viewport: viewportRef,
    ids: windowed.displayIds, hasEarlier, loadingEarlier, load: onLoadEarlier,
  });
  const { windowReadiness, onWindowReady } = useAutoEarlier({
    viewportRef, storedEvents, presentationScope, sessionViewActive,
    hasEarlier, loadingEarlier, earlierError, onLoadEarlier,
  });

  const copyMessage = async (messageId: string, ownerEventId: string, fallback: string) => {
    if (copyState?.busy) return;
    const copySource = onCopyMessageRef.current;
    if (!copySource) { await copyText(fallback).catch(() => undefined); return; }
    setCopyState({ messageId, busy: true, error: null });
    try {
      const full = await copySource(ownerEventId);
      await copyText(full);
      setCopyState(null);
    } catch (reason) {
      setCopyState({ messageId, busy: false, error: reason instanceof Error ? reason.message : String(reason) });
    }
  };


  const clearSentBlocks = (blocks: InputBlock[]) => {
    workspaceOwner.editComposerBlocks(inputProjectId, composerKey, current => current.filter(block => !blocks.includes(block)));
  };
  const beginComposerSubmission = () => {
    const composer = runtimeRef.current?.thread.composer;
    if (pendingModal || !sendReady || !composer || !onSend || activeSubmissionRef.current || restoringQueueRef.current) return false;
    const blocks = sessionId ? workspaceOwner.read(inputProjectId).composerBlocks[composerKey] : undefined;
    if (blocks?.length && !composer.getState().text.trim() && !composer.getState().attachments.length) {
      activeSubmissionRef.current = crypto.randomUUID();
      setAdmitting(true);
      followOutput();
      void onSend("", [], activeInputSelection, [], blocks).then(result => {
        if (result.kind !== "admission-failed") clearSentBlocks(blocks);
        else if (result.queueSubmission && workspaceOwner.read(inputProjectId).composerBlocks[composerKey] === blocks) {
          completeQueueDraftRecovery(inputProject, result.queueSubmission.sessionId, result.queueSubmission.turnId);
        }
      }).catch(() => {}).finally(() => {
        activeSubmissionRef.current = null;
        if (mountedRef.current) setAdmitting(false);
      });
      return false;
    }
    if (!composer.getState().canSend) return false;
    const submissionId = `composer:${crypto.randomUUID()}`;
    const draftRevision = draftRevisionRef.current;
    pendingSubmissionRef.current = {
      id: submissionId,
      blocks,
      composerIdentity,
      draft: composer.getState().text,
      draftRevision: draftRevision + 1,
      composerRevision: composerRevisionRef.current,
    };
    activeSubmissionRef.current = submissionId;
    setAdmitting(true);
    followOutput();
    writeComposerDraft("");
    return true;
  };

  const runtime = useExternalStoreRuntime<SessionEvent>({
    messages: windowed.messages,
    convertMessage: windowed.convert,
    isRunning,
    isSendDisabled: admitting || permissionMode === null || !permissionModes.includes(permissionMode) || !onSend || (!sessionId && (isRunning || submissionPending)) || !sendReady,
    adapters: attachmentsEnabled ? { attachments: imageAttachmentAdapter } : undefined,
    onCancel,
    onNew: async (message) => {
      const pending = pendingSubmissionRef.current;
      pendingSubmissionRef.current = null;
      const parsed = parseComposerDraft(pending?.draft ?? runtimeRef.current?.thread.composer.getState().text ?? "");
      const content = parsed.content;
      const imageOffsets = parsed.imageOffsets;
      const imageEntries = (message.attachments ?? []).flatMap(attachment =>
        (attachment.content ?? [])
          .filter((part): part is Extract<typeof part, { type: "image" }> => part.type === "image")
          .map(part => ({ id: attachment.id, image: part.image })));
      const order = imageOrderRef.current;
      const images = [
        ...order.flatMap(id => imageEntries.filter(entry => entry.id === id)),
        ...imageEntries.filter(entry => !order.includes(entry.id)),
      ].map(entry => entry.image);
      if ((content || images.length > 0) && onSend) {
        const submission = pending ?? {
          id: `composer:${crypto.randomUUID()}`,
          composerIdentity,
          draft: content,
          draftRevision: draftRevisionRef.current + 1,
          composerRevision: composerRevisionRef.current,
        } satisfies PendingComposerSubmission;
        if (!pending) {
          activeSubmissionRef.current = submission.id;
          setAdmitting(true);
          followOutput();
          writeComposerDraft("");
        }
        let result: AgentSubmissionResult;
        try {
          const blocks = pending?.blocks;
          result = blocks?.length
            ? await onSend(content, images, activeInputSelection, imageOffsets, blocks)
            : await onSend(content, images, activeInputSelection, imageOffsets);
          if (blocks && result.kind !== "admission-failed") clearSentBlocks(blocks);
        } catch {
          activeSubmissionRef.current = null;
          if (mountedRef.current) setAdmitting(false);
          return;
        }
        const composer = runtimeRef.current?.thread.composer;
        const current = composer ? {
          composerIdentity,
          draft: composer.getState().text,
          draftRevision: draftRevisionRef.current,
          composerRevision: composerRevisionRef.current,
          hasAttachments: composer.getState().attachments.length > 0,
        } : null;
        const mayRestore = mountedRef.current
          && activeSubmissionRef.current === submission.id
          && current !== null
          && shouldRestoreComposerDraft(result, submission, current);
        try {
          if (mayRestore && composer) {
            writeComposerDraft(submission.draft);
            composer.setText(submission.draft);
            const restoredAttachments = message.attachments ?? [];
            const order = imageOrderRef.current;
            const orderedAttachments = [
              ...order.flatMap(id => restoredAttachments.filter(attachment => attachment.id === id)),
              ...restoredAttachments.filter(attachment => !order.includes(attachment.id)),
            ];
            for (const attachment of orderedAttachments) {
              await composer.addAttachment({
                id: attachment.id,
                type: attachment.type,
                name: attachment.name,
                ...(attachment.contentType === undefined ? {} : { contentType: attachment.contentType }),
                content: attachment.content ?? [],
              });
            }
            if (result.queueSubmission) completeQueueDraftRecovery(inputProject, result.queueSubmission.sessionId, result.queueSubmission.turnId);
            if (result.draftSubmission) completeDraftInputRecovery(inputProject, result.draftSubmission.draftId, result.draftSubmission.turnId);
          }
        } finally {
          activeSubmissionRef.current = null;
          if (mountedRef.current) setAdmitting(false);
        }
      }
    },
  });
  runtimeRef.current = runtime;

  const editQueueDisabled = admitting || restoringQueue || pendingModal || !modelSelectionEnabled;
  const editQueuedMessage = async (message: QueuedSessionMessage) => {
    if (pendingModal || !sessionId || restoringQueueRef.current || activeSubmissionRef.current) return;
    restoringQueueRef.current = true;
    setRestoringQueue(true);
    try {
      await reviseSessionMessage(sessionId, message.turnId, message.revision, null);
      if (!mountedRef.current) return;
      const composer = runtime.thread.composer;
      await composer.reset();
      if (!mountedRef.current || runtimeRef.current !== runtime) return;
      const blocks = message.input.structured?.blocks;
      if (blocks) workspaceOwner.editComposerBlocks(inputProjectId, composerKey, current => [...current, ...blocks]);
      const restored = draftWithImageOffsets(message.input.structured?.text ?? message.input.content, message.input.imageOffsets ?? []);
      writeComposerDraft(restored);
      composer.setText(restored);
      for (const [index, image] of message.input.images.entries()) {
        await composer.addAttachment({
          id: `${message.turnId}:image:${index}`,
          type: "image",
          name: `image-${index + 1}`,
          contentType: image.match(/^data:([^;,]+)/)?.[1] ?? "image/png",
          content: [{ type: "image", image }],
        });
      }
    } finally {
      restoringQueueRef.current = false;
      if (mountedRef.current) {
        setRestoringQueue(false);
        requestAnimationFrame(() => inputAreaRef.current?.querySelector("textarea")?.focus());
      }
    }
  };

  const composerInput = useRef(onComposerInput);
  composerInput.current = onComposerInput;
  useEffect(() => {
    mountedRef.current = true;
    const composer = runtime.thread.composer;
    let attachmentIds = composer.getState().attachments.map((attachment) => attachment.id).join("\n");
    const unsubscribe = composer.subscribe(() => {
      const nextIds = composer.getState().attachments.map((attachment) => attachment.id).join("\n");
      if (nextIds === attachmentIds) return;
      if (!(pendingSubmissionRef.current && nextIds === "")) composerRevisionRef.current += 1;
      const previousIds = attachmentIds.split("\n");
      attachmentIds = nextIds;
      if (nextIds && nextIds.split("\n").some(id => !previousIds.includes(id))) composerInput.current?.();
    });
    return () => {
      mountedRef.current = false;
      activeSubmissionRef.current = null;
      pendingSubmissionRef.current = null;
      unsubscribe();
    };
  }, [runtime]);

  return (
    <MarkdownReferenceSourceProvider value={sessionId ? { kind: "session", sessionId } : null}>
    <OriginalTextSources sessionId={sessionId}>
    <AssistantRuntimeProvider runtime={runtime}>
      <ThreadPrimitive.Root className="assistant-thread" data-empty={presentedEvents.length === 0 ? "true" : "false"} data-read-only={readOnly}>
        <ThreadPrimitive.ViewportProvider key={presentationScope}>
        {}
        <div ref={attachViewport} className="assistant-thread__viewport" style={{ overflowAnchor: "none" }} role="region" tabIndex={0} aria-label={locale === "zh-CN" ? "会话内容" : "Conversation content"}>
          <ReadingAnchor scope={presentationScope} viewport={viewportRef} viewState={activityDisclosureScope}>
          {earlierError && <div className="assistant-thread__history-control" role="status">
            <span className="assistant-thread__history-error" role="alert">{earlierError}</span>
            <span>{locale === "zh-CN"
              ? "已保留当前内容；继续滚动、窗口重新可见或重新进入会话时会自动重试"
              : "The current content is kept; retrying automatically when you scroll, the window becomes visible, or you re-enter the conversation"}</span>
          </div>}
          {presentedEvents.length === 0 && !hideEmptyHistory && <ThreadPrimitive.Empty>
            {emptyContent ?? <div className="assistant-thread__empty">
              <img className="assistant-thread__empty-icon" src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" aria-hidden="true" />
              <h2>{emptyChangeTitle ? locales[locale].chatEmptyChangePrompt(emptyChangeTitle) : emptyLabel}</h2>
            </div>}
          </ThreadPrimitive.Empty>}
          <AssistantMessages displayIds={windowed.displayIds} viewState={activityDisclosureScope} onWindowChange={windowed.select} readiness={windowReadiness} onWindowReady={onWindowReady} scope={presentationScope} viewport={viewportRef} followOutput={followOutputRef}
            version={presentation.messageRenderVersion + displayEpoch} liveTimeRow={liveTimeRow} renderAfter={renderAfter}>
            {({ message }) => {
              if (!windowed.visible.has(message.id)) return null;
              const event = eventById.get(message.id);
              if (!event) return null;
              const continuationPlacement = continuationPlacements.get(message.id);
              const responsePlacement = placements.get(message.id);
              const inputError = queueTranscript.errors.get(message.id);
              const inputStatus = presentation.isInputPositionUnverified(event)
                ? activityCopy.agentInputPositionUnverified : queueTranscript.statuses.get(message.id);
              const inputId = message.id.startsWith("user:") ? message.id.slice(5) : undefined;
              const inputRow = inputId ? queueTranscript.rows.get(inputId) : undefined;
              const inputPreview = inputId ? queueTranscript.feedback.handoff.get(inputId)
                ?? queueTranscript.feedback.submissions[inputId]?.input : undefined;
              const heldInput = inputRow?.message;
              if (continuationPlacement) return <MessagePrimitive.Root data-reading-message={message.id} className="assistant-message assistant-message--user">
                <ActionButton purpose="assist" type="button" disabled={!continuationPlacement.responseId} onClick={() => viewportRef.current?.dispatchEvent(new CustomEvent("sdable-navigate-message", { detail: continuationPlacement.responseId }))}>
                  {!continuationPlacement.responseId ? (locale === "zh-CN" ? "原交互位置暂不可用" : "Original interaction position unavailable") : (locale === "zh-CN" ? "查看原交互回答" : "View original response")}
                </ActionButton>
                <InteractionMessageDetails key={sessionId} event={event} kind="continuation" locale={locale} sessionId={sessionId}/>
                {inputStatus && <span className="assistant-message__user-status" role="status">{inputStatus}</span>}
                {inputError != null && <ErrorProjection error={inputError} fallback={locale === "zh-CN" ? "未知错误" : "Unknown error"} locale={locale} compact />}
              </MessagePrimitive.Root>;
              if (isInteractionResponseEvent(event)) {
                const requestId = responsePlacement?.requestId;
                const result = requestId
                  ? <AgentInteractionView anchoredResult reader={interactions} locale={locale} surface="chat" sessionId={sessionId} responseEvents={new Map([[requestId, event]])} filter={request => request.requestId === requestId}/>
                  : <InteractionResultContent event={event}/>;
                return <div data-reading-message={message.id}>
                  {result}
                  <InteractionMessageDetails key={sessionId} event={event} kind="result" locale={locale}/>
                </div>;
              }
              const ownerEventId = presentationOwnerByMessageId.get(message.id) ?? message.id;
              const ownerEvent = presentation.sourceEvent(ownerEventId);
              const isTail = event.presentationLastSegment !== false;
              const messageTurn = turnByEventId.get(ownerEventId);
              const siblings = presentation.segmentsForOwner(ownerEventId);
              const timing = turnTimeForSegment(ownerEvent, event, siblings);
              const native = timing.native;
              const promptSeconds = timing.promptSeconds;
              const footer = projectMessageTurnFooter(messageTurn, native);
              const anchoredInput = messageTurn ? inputFor(messageTurn.id) : ownerEventId === activeOwner ? activeInput : null;
              const firstOutput = presentation.firstMessageId(ownerEventId) === message.id;
              const clockOnOutput = !anchoredInput && firstOutput;
              const coreTime = isTail && footer.canCopy || clockOnOutput
                ? coreTurnEntryTiming(sessionId, messageTurn, ownerEvent, siblings) : null;
              const sdableSeconds = clockOnOutput ? coreTime?.durationSeconds : null;
              const finishedAtMs = (timing.last && hasTurnOutput(ownerEvent) ? footer.finishedAtMs : null) ?? (isTail ? coreTime?.finishedAtMs ?? null : null);
              const anchoredProcess = Boolean(anchoredInput && firstOutput);
              const headerOwnsClock = anchoredInput && timing.first && native
                && firstProjectedNativeTurn(ownerEvent, siblings) === native;
              const ownsTiming = showTurnTime(ownerEvent, native, messageTurn) && timing.ownsTime && !headerOwnsClock;
              const nativeOpen = !native || native.completedAtMs === null && native.durationMs === null;
              const runningStartMs = ownsTiming ? runningTurnStartMs(sessionId, messageTurn, ownerEvent, native) : null;
              const liveMessage = Boolean(runningStartMs !== null && messageTurn && isTurnTimeLive(messageTurn)
                && messageTurn.id === turn?.id && nativeOpen && promptSeconds === null);
              const projection = presentation.projection(message.id) ?? { groups: [], processIds: new Set<string>() };
              const processIds = projection.processIds;
              const region = processRegion(event, ownerEventId, siblings, id => presentation.projection(id));
              const processChoiceId = `${messageTurn?.id ?? ""}\u0000${event.presentationRegionId ?? ownerEventId}`;
              const timeBlock = anchoredProcess || liveTimeRow?.beforeId === message.id ? null : <TurnTimeBlock
                startedAtMs={runningStartMs}
                live={ownsTiming && liveMessage}
                settledSeconds={sdableSeconds ?? (ownsTiming ? settledTurnSeconds(native) ?? promptSeconds : null)}
                unknown={Boolean(messageTurn && ownerEvent && messageHasFinalAnswer(ownerEvent.parts))}
                statusLabel={clockOnOutput && ownerEventId === activeOwner ? visibleRunLabel : null}
                runningLabel={activityCopy.agentWorkingFor}
                settledLabel={activityCopy.agentTurnDuration}
                processLabel={region.first && region.ids.size > 0 ? activityCopy.agentActivityProcess : undefined}
                processControl={region.ids.size ? {
                  expanded: activityDisclosureScope.processes.get(processChoiceId) ?? false,
                  controls: [...region.ids].map(id => processRowId(region.id, id)).join(" "),
                  toggle: () => setProcessExpanded(processChoiceId, !activityDisclosureScope.processes.get(processChoiceId)),
                } : undefined}
                showTime={sdableSeconds != null || (ownsTiming && (!anchoredInput || Boolean(native)))} />;
              const partById = new Map(projection.groups.flatMap(group => group.kind === "part"
                ? [[group.part.id, group.part] as const] : []));
              const ownsFooter = isTail || timing.last && !siblings.some(segment => segment.steeringBoundary?.assistantEventId === ownerEventId);
              const showFooter = footer.canCopy && ownsFooter;
              const copyContent = showFooter ? presentation.copyText(ownerEventId) : "";
              const rowRole = message.role === "system" && event.eventId.startsWith("user:") ? "user" : message.role;
              return (<>
              <MessagePrimitive.Root data-reading-message={message.id} data-turn-output={message.role === "assistant" ? ownerEventId : undefined} className={`assistant-message assistant-message--${rowRole}`}>
                {event.presentationFirstSegment !== false && ownerEvent?.partWindow && ownerEvent.partWindow.start > 0
                  && <EarlierPartsAuto sessionId={sessionId} eventId={ownerEvent.eventId} count={ownerEvent.partWindow.start}
                    total={ownerEvent.partWindow.total} locale={locale}
                    onLoad={onLoadMessageParts ?? (async () => false)} />}
                {rowRole === "assistant" ? (
                  <><AssistantProcessParts ids={processIds} ownerId={event.presentationRegionId ?? ownerEventId}
                    expanded={activityDisclosureScope.processes.get(processChoiceId) ?? false}
                    header={timeBlock}>
                    {({ part }) => <AssistantOutputPart part={part} ownerEventId={ownerEventId} ownerEvent={ownerEvent}
                      messageTurn={messageTurn} runningEventId={runningEventId} activeOwner={activeOwner} sessionId={sessionId}
                      locale={locale} composerIdentity={composerIdentity} activityDisclosureScope={activityDisclosureScope}
                      executionByPartId={executionByPartId} partById={partById} processIds={processIds}
                      processExpanded={activityDisclosureScope.processes.get(processChoiceId) ?? false} planLabel={planLabel}
                      toolRunningLabel={toolRunningLabel} toolCompleteLabel={toolCompleteLabel}
                      titlePaused={waitingForHuman}
                      onActionExecutionNext={onActionExecutionNextRef.current} />}
                  </AssistantProcessParts>
                  {isTail && contextPreparation?.eventId === ownerEventId
                    && contextPreparation.eventId === runningEventId && contextPreparation.eventId === turn?.eventId
                    && turn?.phase !== "terminal" && <div className="assistant-activity__item assistant-activity__item--static" role="status">
                      <div className="assistant-activity__item-heading"><ActivityTypeIcon kind="compact" /><strong className="assistant-activity__item-label" data-active="true">{activityCopy.agentActivityCompactionOrganizing}</strong></div>
                    </div>}
                  {isTail && internalRetry?.eventId === ownerEventId && internalRetry.eventId === runningEventId
                    && internalRetry.eventId === turn?.eventId && turn?.phase !== "terminal"
                    && <InternalRetryNotice retry={internalRetry} copy={activityCopy} locale={locale}
                      agentName={agents.find(option => option.id === agent)?.name ?? agent} />}
                  {ownerEvent?.parts.length === 0 && ownerEvent.contentRange && <AssistantLongText sessionId={sessionId} range={ownerEvent.contentRange} prefix={ownerEvent.content} generating={false} locale={locale} />}
                  {insertionsByMessage.get(message.id)?.map(item => interactionByInsertionId.has(item.id)
                    ? <Fragment key={item.id}>{interactionByInsertionId.get(item.id)}</Fragment> : null)}
                  {insertionsByMessage.get(message.id)?.map(item => insertionById.has(item.id)
                    ? <Fragment key={item.id}>{insertionById.get(item.id)?.content}</Fragment> : null)}
                  {isTail && renderEventCapabilitiesRef.current?.(ownerEventId)}
                  {isTail && renderTurnCapabilitiesRef.current?.(messageTurn)}
                  {showFooter && <ActionBarPrimitive.Root autohide="never" className="assistant-message__actions assistant-message__actions--settled">
                    <IconButton purpose="assist" type="button" className="assistant-message__copy" label={copyLabel} busy={copyState?.messageId === message.id && copyState.busy} disabled={copyState?.busy || (!copyContent && !onCopyMessage)} onClick={() => { void copyMessage(message.id, ownerEventId, copyContent); }}><CopyIcon size={14} aria-hidden="true" /></IconButton>
                    {copyState?.messageId === message.id && copyState.error && <span className="assistant-message__copy-error" role="alert">{copyState.error}</span>}
                    {finishedAtMs !== null && <time className="assistant-message__completion" dateTime={new Date(finishedAtMs).toISOString()}>{formatTurnCompletion(finishedAtMs, locale)}</time>}
                  </ActionBarPrimitive.Root>}
                  </>
                ) : rowRole === "system"
                  ? <>
                    <div className="assistant-system-notice"><MarkdownView content={event.content} /></div>
                    {insertionsByMessage.get(message.id)?.map(item => interactionByInsertionId.has(item.id)
                      ? <Fragment key={item.id}>{interactionByInsertionId.get(item.id)}</Fragment>
                      : insertionById.has(item.id)
                        ? <Fragment key={item.id}>{insertionById.get(item.id)?.content}</Fragment> : null)}
                    {isTail && renderEventCapabilitiesRef.current?.(ownerEventId)}
                  </> : <>
                  <UserMessage structured={heldInput?.input.structured ?? inputPreview?.structured ?? inputRow?.input?.structured} event={event} project={inputProject} preview={inputPreview} awaitingTranscript={queueTranscript.awaitingTranscript.has(message.id)} sessionId={sessionId} ordinaryContinuation={ordinaryContinuationIds.has(message.id)} editable={message.id === editableEventId && eventById.has(message.id)} editLabel={editLabel} cancelLabel={editCancelLabel} sendLabel={sendLabel} onEdit={onEditRef.current ? (eventId, content) => { followOutput(); return onEditRef.current!(eventId, content, activeInputSelection); } : undefined} locale={locale} delegatedParentSessionId={delegatedParentSessionId}
                    leadingAction={sessionId && !readOnly && heldInput?.state === "uncertain" && event.source === "composer"
                      ? <SteeringResendAction projectId={inputProjectId} sessionId={sessionId} message={heldInput} locale={locale} />
                      : undefined} />
                  {inputStatus && <span className="assistant-message__user-status" role="status">{inputStatus}</span>}
                  {isQueueInputFailure(inputRow?.state)
                    ? <SessionMessageFailure error={inputError} locale={locale} delivery={inputRow?.message?.promptDelivery} />
                    : inputError != null && <ErrorProjection error={inputError} locale={locale} compact />}
                  {sessionId && !readOnly && (heldInput?.state === "suspended" || heldInput?.state === "uncertain")
                    && <SteeringInputActions projectId={inputProjectId} sessionId={sessionId} message={heldInput}
                      locale={locale} onEdit={editQueuedMessage} editDisabled={editQueueDisabled} />}
                  {!sessionId && queueTranscript.draft?.result?.kind === "admission-failed" && message.id === `user:${queueTranscript.draft.turnId}`
                    && <SessionMessageFailure error={queueTranscript.draft.result.error ?? queueTranscript.draft.result.reason} locale={locale} />}
                  {insertionsByMessage.get(message.id)?.map(item => interactionByInsertionId.has(item.id)
                    ? <Fragment key={item.id}>{interactionByInsertionId.get(item.id)}</Fragment>
                    : insertionById.has(item.id)
                      ? <Fragment key={item.id}>{insertionById.get(item.id)?.content}</Fragment> : null)}
                  {isTail && renderEventCapabilitiesRef.current?.(ownerEventId)}
                </>
                }
              </MessagePrimitive.Root>
            </>);
            }}
          </AssistantMessages>
          {interactions.error != null && <ErrorProjection error={interactions.error} locale={locale}/>}
          {threadFooter}
          {historyContent?.()}
          {turnError && !isRunning && <TurnErrorCard key={JSON.stringify([turnError.projectId, turnError.sessionId, turnError.turnId])} {...turnError} locale={locale} onDismissFocus={() => {
            const input = inputAreaRef.current?.querySelector<HTMLTextAreaElement>("textarea:not(:disabled)");
            if (input && !input.closest("[inert]")) input.focus();
            if (!input || document.activeElement !== input) viewportRef.current?.focus({ preventScroll: true });
          }} />}
          {showInterruptedTurnNotice && <div className="assistant-message assistant-message--assistant assistant-turn-notice" data-turn-status="interrupted" role="status" aria-live="polite">
            <span>{enumLabel(agentTurnStateLabels, "interrupted", locale)}</span>
          </div>}
          </ReadingAnchor>
        </div>
        </ThreadPrimitive.ViewportProvider>
        {!readOnly && <AssistantComposerArea
          runtime={runtime}
          projectId={inputProjectId}
          composerKey={composerKey}
          composerIdentity={composerIdentity}
          sessionId={sessionId}
          locale={locale}
          interactions={interactions}
          subagentTitles={subagentTitles ?? {}}
          pendingModal={pendingModal}
          pendingInteraction={pendingInteractions.length > 0}
          admitting={admitting}
          restoringQueue={restoringQueue}
          modelSelectionEnabled={modelSelectionEnabled}
          modelError={modelError ?? null}
          retryModelsLabel={retryModelsLabel}
          onRetryModels={onRetryModels}
          composerNotice={<>{composerNotice}
            <AgentInteractionView reader={interactions} locale={locale} surface="chat" sessionId={sessionId} statusOnly
              filter={request => request.processed && request.continuation?.error != null
                && placements.get(`user-input:${request.requestId}`)?.at !== "origin"
                && (["questions", "form", "url"].includes(request.payload.kind)
                  || !interactionByInsertionId.has(`interaction-status:${request.requestId}`))}/>
          </>}
          queueSurface={sessionId && !readOnly ? <SessionMessageQueue projectId={inputProjectId} sessionId={sessionId} projection={queueTranscript} locale={locale} onEdit={editQueuedMessage} editDisabled={editQueueDisabled} /> : undefined}
          inputAreaRef={inputAreaRef}
          inputPlaceholder={inputPlaceholder}
          sendLabel={sendLabel}
          stopLabel={stopLabel}
          attachmentLabel={attachmentLabel}
          removeAttachmentLabel={removeAttachmentLabel}
          attachmentsEnabled={attachmentsEnabled} imageOrderRef={imageOrderRef}
          agentLabel={agentLabel}
          agents={agents}
          agent={agent}
          agentBound={agentBound}
          modelLabel={modelLabel}
          modelWarning={modelWarning}
          models={models}
          initializationState={initializationState}
          modelDiscovery={modelDiscovery}
          modelOnDemand={modelOnDemand}
          onModelMenuOpen={onModelMenuOpen}
          onModelChoose={onModelChoose}
          configureAgentLabel={configureAgentLabel}
          onConfigureAgent={onConfigureAgent}
          connectionRequired={connectionRequired}
          activeInputSelection={activeInputSelection}
          modelReadOnly={Boolean(inputSelection?.readOnly)}
          permissionModes={permissionModes}
          permissionMode={permissionMode ?? null}
          permissionModeLabel={permissionModeLabel}
          requestApprovalLabel={requestApprovalLabel}
          approveForMeLabel={approveForMeLabel}
          fullAccessLabel={fullAccessLabel}
          speedLabel={speedLabel}
          standardSpeedLabel={standardSpeedLabel}
          fastSpeedLabel={fastSpeedLabel}
          reasoningEffortLabel={reasoningEffortLabel}
          isRunning={isRunning}
          sendReady={sendReady && !admitting && Boolean(onSend) && modelReady && (Boolean(sessionId) || !submissionPending)}
          onDraftRevision={(value) => {
            draftRevisionRef.current += 1;
            if (value.trim()) onComposerInput?.();
          }}
          onSendSubmit={beginComposerSubmission}
          onStop={() => void onCancel?.()}
          onAgentChange={onAgentChange}
          onSelectionChange={setInputSelection}
          onPermissionModeChange={onPermissionModeChange}
        />}
      </ThreadPrimitive.Root>
    </AssistantRuntimeProvider>
    </OriginalTextSources>
    </MarkdownReferenceSourceProvider>
  );
}
