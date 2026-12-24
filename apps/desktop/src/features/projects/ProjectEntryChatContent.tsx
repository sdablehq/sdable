import { useMemo, useRef, type ReactNode } from "react";
import { useStore } from "zustand";
import { useFirstUseGuideChat } from "./FirstUseGuideChat";
import { conversationIdentity } from "./conversationIdentity";
import { useProjectScope } from "../../state/project/useProjectStore";
import { AgentModelStatus } from "../../components/agent/AgentModelStatus";
import { agentSendAdmission } from "../../components/agent/agentSendAdmission";
import { resolveAgentModelSelection } from "../../components/agent/resolveAgentModelSelection";
import { SessionViews } from "./SessionViews";
import type { SubagentSessionsPopoverProps } from "./SubagentSessionsPopover";
import { DefinitionCommandAnchor } from "../chat/DefinitionPlanAnchor";
import { definitionSaveObservation } from "../chat/definitionSavePresentation";
import { definitionPlanIdentity, type DefinitionPlan } from "../chat/definitionPlanHistory";
import { DefinitionReviewActions } from "../chat/DefinitionReviewActions";
import { type DefinitionReview as DefinitionReviewData } from "../../lib/definitionReview";
import { DefinitionRevisionPanel } from "./DefinitionRevisionPanel";
import { canOpenAgentInput } from "../../components/agent/agentCatalog";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError, formatActionError } from "../../lib/errors";
import { AssistantThread } from "../chat/AssistantThread";
import { workRoundBlockerInsertions } from "../chat/workRoundBlockerInsertions";
import { projectExecutionFeedback } from "../chat/executionFeedback";
import { AgentHistoryStatus } from "../chat/AgentHistoryStatus";
import { AgentConnectionNotice, ComposerNotice } from "../chat/AgentConnectionNotice";
import { connectionLayersFor } from "../../components/agent/agentConnection";
import { useChatReadyBasis } from "../chat/useChatReadyBasis";
import { useSessionViewActive } from "../chat/ChatWorkspace";
import { ChatTurnCapabilities } from "../chat/ChatTurnCapabilities";
import { selectionForTrigger, type AgentTrigger } from "../../types/agentIntent";
import { abandonDefinitionPlan, confirmInitiative, readInitiativeConfirmationProgress, warmAgentSession } from "../../lib/desktop";
import { useComposer } from "./useComposer";
import { isLegacySession, sessionChangeId } from "../../lib/sessionScope";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import type { useDefinitionRecovery } from "../chat/useDefinitionRecovery";
import type { AgentPermissionMode } from "../../types/session";
import type { Change } from "../../types/change";
import type { ChangeDetailTabId } from "./changeDetailPresentation";
import type { ActionIntent } from "../../actions/dispatcher";

export type ConversationData = Pick<ProjectEntryModel["application"],
  | "agentMetadata"
  | "intentState"
  | "locale"
  | "t"
> & Pick<ProjectEntryModel["project"],
  | "actionExecutions"
  | "agentSessions"
  | "changes"
  | "latestProjectionRevision"
  | "registeredPreviewCaptures"
  | "selectedChange"
  | "selectedProject"
> & Pick<ProjectEntryModel["navigation"],
  | "activeDraftSessionIdRef"
  | "pendingSessionRequest"
  | "setSelectedChangeId"
  | "setWorkspaceView"
> & Pick<ProjectEntryModel["conversation"],
  | "activeAdapterId"
  | "activeAgentModel"
  | "activeAgentModels"
  | "activeAgentTurn"
  | "activeModelMissing"
  | "activeReasoningEffort"
  | "activeServiceTier"
  | "chatAgentOptions"
  | "chatContextPreparation"
  | "chatInternalRetry"
  | "chatEvents"
  | "chatGovernanceEvents"
  | "chatHistory"
  | "chatPresentationScope"
  | "chatHistoryError"
  | "chatHistoryHasMore"
  | "earlierChatError"
  | "chatStartError"
  | "chatVisibleGovernanceEvents"
  | "definitionPlans"
  | "initiativeMaterials"
  | "definitionSaveCommands"
  | "definitionMaterialRead"
  | "retainDefinitionMaterials"
  | "retryDefinitionMaterials"
  | "definitionSaveResults"
  | "latestAgentTurn"
  | "latestAgentTurnError"
  | "loadEarlierChatEvents"
  | "loadMessageParts"
  | "copyMessageText"
  | "loadingEarlierChatEvents"
  | "preparingSessionId"
  | "preparingSessionVisible"
  | "recordInteractionResponse"
  | "requestedActiveAgentModel"
  | "retryChatHistory"
  | "selectedChatSession"
  | "sendingAgentMessage"
  | "sessionActivationError"
  | "sessionAgentTurns"
  | "sessionHasActiveTurn"
  | "setPreparingSessionId"
  | "setSessionActivationError"
> & Partial<Pick<ProjectEntryModel["conversation"], "refreshDefinitionMaterials" | "preparationTurnId">>;
export type ConversationActions = Pick<ReturnType<typeof useProjectEntryAgentActions> & ReturnType<typeof useProjectEntrySessionActions>,
  | "changePendingSessionAgent"
  | "connectAgent"
  | "editInterruptedMessage"
  | "openAgentLogin"
  | "openNewSession"
  | "retryAgentModels"
  | "stopCurrentAgentTurn"
  | "submitAgentMessage"
  | "submitPendingAgentMessage"
  | "submitPlanConfirmation"
>;
type Props = {
  subsessions?: SubagentSessionsPopoverProps;
  onOpenBlocker?: (changeId: string, blockerId: string) => void;
  conversation: ConversationData;
  commands: ConversationActions;
  definitionRecovery: ReturnType<typeof useDefinitionRecovery>;
  agentPermissionMode: AgentPermissionMode | null;
  setPreferredAgentPermissionMode: (mode: AgentPermissionMode) => void;
  sessionHasActiveWork: (id: string) => boolean;
  openAgentSettings: (adapter?: string) => void;
  openDetailSection: (change: { id: string; stage?: Change["stage"] }, tab?: ChangeDetailTabId) => void;
  publishAction: (intent: ActionIntent) => void;
};

export function ProjectEntryChatContent({ subsessions, onOpenBlocker, conversation, commands, definitionRecovery, agentPermissionMode, setPreferredAgentPermissionMode, sessionHasActiveWork, openAgentSettings, openDetailSection, publishAction }: Props) {
  const project = useProjectScope(conversation.selectedProject?.id ?? null);
  const model = { ...conversation, ...commands };
  const { locale, t, changes, agentSessions, actionExecutions, chatEvents, setSelectedChangeId, setWorkspaceView, chatStartError, agentMetadata, sendingAgentMessage, activeAgentTurn, sessionHasActiveTurn, preparingSessionId, setPreparingSessionId, preparingSessionVisible, sessionActivationError, setSessionActivationError, latestAgentTurnError, pendingSessionRequest, activeDraftSessionIdRef, selectedChange, selectedChatSession, activeAdapterId, activeAgentModels, requestedActiveAgentModel, activeReasoningEffort, activeServiceTier, activeModelMissing, chatAgentOptions, retryAgentModels, connectAgent, openAgentLogin, changePendingSessionAgent, openNewSession, submitAgentMessage, editInterruptedMessage, submitPendingAgentMessage, stopCurrentAgentTurn } = model;
  const activeAgentModel = model.activeAgentModel;
  const latestAgentTurn = model.latestAgentTurn;
  const conversationAgentAvailable = Object.values(model.intentState.projection?.resolutions ?? {}).some(value => value.selection !== null);
  const intentAvailable = (trigger: AgentTrigger) => Boolean(selectionForTrigger(model.intentState.projection, trigger));
  const agentAvailable = (adapter: string | null | undefined) => agentSendAdmission(agentMetadata, adapter);
  const durableCorrectionAvailable = (adapter: string | null | undefined) => Boolean(adapter && agentMetadata.durableCorrection?.[adapter]);

  const chatChangeId = selectedChatSession
    ? sessionChangeId(selectedChatSession)
    : pendingSessionRequest?.subject?.kind === "change" ? pendingSessionRequest.subject.changeId : null;
  const chatChange = selectedChange?.id === chatChangeId ? selectedChange : null;
  const chatSummary = changes.find(change => change.id === chatChangeId);
  const capabilityChange = chatChange && (!chatSummary || chatChange.revision >= chatSummary.revision) ? chatChange : chatSummary;
  const operationError = useStore(project.store, state => selectedChatSession
    ? state.sessions.sessionOperations[selectedChatSession.id]?.error : null);
  const activeView = useSessionViewActive();
  const visibleConversation = activeView && Boolean(selectedChatSession);
  const isTerminalInConversation = (turn: typeof latestAgentTurn) => turn?.phase === "terminal" && turn.sessionId === selectedChatSession?.id;
  const hasTerminalTurn = isTerminalInConversation(latestAgentTurn) || model.sessionAgentTurns.some(isTerminalInConversation);
  const readyBasis = useChatReadyBasis(selectedChatSession?.projectId, chatChangeId,
    visibleConversation && hasTerminalTurn, capabilityChange?.revision);
  const turnChange = readyBasis
    ? { id: readyBasis.changeId, projectId: readyBasis.projectId, stage: "Ready" as const, title: readyBasis.title }
    : capabilityChange ?? null;
  const modelOnDemand = Boolean(activeAdapterId && agentMetadata.definitions
    .some(definition => definition.adapter === activeAdapterId && definition.modelDiscovery === "onDemand"));
  const openBlockerRef = useRef(onOpenBlocker);
  openBlockerRef.current = onOpenBlocker;
  const blockerChangeId = selectedChatSession ? chatChangeId : null;
  const blockerInsertions = useMemo(() => blockerChangeId
    ? workRoundBlockerInsertions(chatEvents, locale, id => openBlockerRef.current?.(blockerChangeId, id))
    : [], [blockerChangeId, chatEvents, locale]);
  const composerKey = conversationIdentity(project, selectedChatSession?.id ?? null, pendingSessionRequest);
  const guide = useFirstUseGuideChat(composerKey);
  const composerIdentity = `${composerKey}:${activeAdapterId}`;
  const { openModelMenu, selectModel } = useComposer({
    projectId: conversation.selectedProject?.id,
    composerIdentity,
    draft: pendingSessionRequest,
    adapter: activeAdapterId,
    permission: agentPermissionMode,
    modelOnDemand,
  });
  if (!selectedChatSession && !pendingSessionRequest) return null;
  const runtimeError = conversationAgentAvailable
    ? [sessionActivationError, selectedChatSession?.lastError, chatStartError]
      .find((candidate) => candidate && candidate !== latestAgentTurnError) ?? null
    : null;
  const activeAgentAvailable = pendingSessionRequest && !pendingSessionRequest.adapter
    ? selectionForTrigger(model.intentState.projection, pendingSessionRequest.trigger)?.agent === activeAdapterId && intentAvailable(pendingSessionRequest.trigger) && agentAvailable(activeAdapterId)
    : agentAvailable(activeAdapterId);
  const initializationState = agentMetadata.initializationStates?.[activeAdapterId];
  const connectionRequired = initializationState === "unconfigured" || (!activeAdapterId && !conversationAgentAvailable);
  const observedDiscovery = agentMetadata.modelDiscovery?.[activeAdapterId];
  const discoveryFailed = initializationState === "failed" || observedDiscovery?.state === "failed";
  const modelDiscovery = discoveryFailed && observedDiscovery ? { state: observedDiscovery.state, detail: null } : observedDiscovery;
  const retryModels = () => {
    if (discoveryFailed) openAgentSettings(activeAdapterId);
    else if (initializationState === "authenticationRequired" || modelDiscovery?.state === "authenticationRequired") void connectAgent(activeAdapterId);
    else if (canOpenAgentInput(agentMetadata, activeAdapterId)) void retryAgentModels(activeAdapterId);
  };
  const retryModelsLabel = discoveryFailed ? t.settings : t.retry;
  const initializing = initializationState === "initializing" || initializationState === "failed";
  const legacySession = Boolean(selectedChatSession && (isLegacySession(selectedChatSession) || !selectedChatSession.trigger));
  const layers = connectionLayersFor(agentMetadata, activeAdapterId);
  // Startup probes release their transport. An admitted send acquires its own connection.
  const connectsOnSend = layers?.nextAction === "connect" && !layers.connectionWarning
    && layers.authentication.state === "ready" && agentAvailable(activeAdapterId)
    && (layers.connection.state === "disconnected" || layers.connection.state === "connecting");
  const composerNotice = legacySession
    ? <ComposerNotice title={locale === "zh-CN" ? "历史会话缺少意图身份，请新建会话继续。" : "This historical conversation has no intent identity. Start a new session to continue."}
        actions={<ActionButton purpose="advance" onClick={openNewSession}>{t.newSession}</ActionButton>} />
    : connectionRequired ? <ComposerNotice title={t.composerAgentUnavailable} />
    : activeAdapterId && !initializing && layers && !connectsOnSend
      ? <AgentConnectionNotice adapter={activeAdapterId} layers={layers} t={t}
          agentName={agentMetadata.definitions.find(definition => definition.adapter === activeAdapterId)?.name ?? activeAdapterId}
          onConnect={connectAgent} onRunLogin={openAgentLogin} onAuthenticate={openAgentSettings} onRecheck={connectAgent} />
      : null;
  const visibleTurnStartedAtMs = activeAgentTurn
    && (activeAgentTurn.sessionId === selectedChatSession?.id
      || activeAgentTurn.streamSessionId === activeDraftSessionIdRef.current)
    ? activeAgentTurn.startedAtMs
    : null;
  const definitionActions = new Map(actionExecutions.map(action => [action.id, action]));
  for (const result of model.definitionSaveResults) {
    const action = result.action;
    if (action && selectedChatSession
      && action.id === result.command.actionExecutionId && action.projectId === selectedChatSession?.projectId
      && (action.sessionId === selectedChatSession?.id || action.sourceCommandId === result.command.commandId)
      && action.revision > (definitionActions.get(action.id)?.revision ?? -1)) definitionActions.set(action.id, action);
  }
  const saveActions = [...definitionActions.values()];
  const renderDefinitionActions = (eventId: string, review: DefinitionReviewData, placement: "positioned" | "readOnly" = "positioned", decision?: ReactNode) => selectedChatSession && <DefinitionReviewActions
    proposalEventId={eventId} review={review} placement={placement} decision={decision}
    projectPlan={model.definitionPlans.find(plan => plan.latestProposalEventId === eventId && plan.review)}
    projectId={selectedChatSession.projectId} sessionId={selectedChatSession.id}
    revisionDisabled={!activeAgentAvailable || !((modelOnDemand && Boolean(activeAgentModel)) || resolveAgentModelSelection(activeAgentModels, activeAgentModel, activeReasoningEffort, activeServiceTier).modelReady) || agentPermissionMode === null}
    revisionNotice={<AgentModelStatus initializationState={initializationState} discovery={modelDiscovery} loadingLabel={initializationState ? t.agentInitializing(agentMetadata.definitions.find(definition => definition.adapter === activeAdapterId)?.name ?? activeAdapterId) : t.agentCatalogLoading} failureLabel={initializationState ? t.agentInitializationFailed : t.agentCatalogFailed} authenticationLabel={t.agentConnectionStateNeedsLogin} retryLabel={retryModelsLabel} onRetry={retryModels} />}
    commands={model.definitionSaveCommands} actions={saveActions} results={model.definitionSaveResults}
    creatingChange onOpenChange={(id) => { setSelectedChangeId(id); setWorkspaceView("detail"); }} locale={locale} recoveryFeedback={definitionRecovery.feedback} onResume={definitionRecovery.resume}
    onSubmit={(planId, proposal, fingerprint, content, approved, modificationTargetEventId) => model.submitPlanConfirmation(planId, proposal, fingerprint, content, { model: activeAgentModel, reasoningEffort: activeReasoningEffort, serviceTier: activeServiceTier }, approved, modificationTargetEventId)} />;
  const definitionCapabilities = (eventId: string) => <>
    {model.definitionSaveCommands.filter(command => command.eventId === eventId).map(command => <DefinitionCommandAnchor key={command.commandId} command={command} locale={locale} />)}
  </>;
  const displayAgentName = agentMetadata.definitions.find(definition => definition.adapter === (selectedChatSession?.adapter ?? activeAdapterId))?.name;
  const executionFeedback = projectExecutionFeedback({
    sessionId: selectedChatSession?.id, turn: latestAgentTurn,
    submissionPending: Boolean(activeAgentTurn), submissionTurnId: activeAgentTurn?.requestedTurnId ?? null,
    isRunning: sendingAgentMessage, history: model.chatHistory,
    preparingSessionId, preparationTurnId: model.preparationTurnId ?? null,
  });
  const saveObservationFor = (plan: DefinitionPlan) => {
    const command = model.definitionSaveCommands.find(item => definitionPlanIdentity(item.proposal.eventId, item.proposal.review) === plan.id);
    return command && selectedChatSession
      ? definitionSaveObservation(selectedChatSession.projectId, selectedChatSession.id, command, saveActions, model.definitionSaveResults, locale)
      : null;
  };
  const content = <>
    <div className="chat-workspace__feedback">
      {activeView && guide?.hint}
      {operationError != null && !chatStartError && <ErrorProjection error={operationError} locale={locale} compact />}
      {!executionFeedback.hidePreparation && preparingSessionVisible && preparingSessionId === selectedChatSession?.id && <div className="session-runtime-status" role="status"><span>{displayAgentName ? t.agentPreparing(displayAgentName) : t.agentPreparingTurn}</span></div>}
      {runtimeError && <div className="session-runtime-error"><ErrorProjection error={runtimeError} locale={locale} compact />{selectedChatSession && <ActionButton purpose="assist" onClick={() => {
        setSessionActivationError(null);
        setPreparingSessionId(selectedChatSession.id);
        void warmAgentSession(selectedChatSession.id, locale)
          .catch((reason: unknown) => setSessionActivationError(toAppResponseError(reason, t.unknownError)))
          .finally(() => setPreparingSessionId(null));
      }}>{t.retry}</ActionButton>}</div>}
    </div>
    {chatChange && <DefinitionRevisionPanel key={chatChange.id} change={chatChange} t={t} mode="confirm" hideProposal={Boolean(selectedChatSession?.sessionSpace === "changes" && !selectedChatSession.parentSessionId)} />}
    <AssistantThread
      projectId={model.selectedProject?.id}
      presentationStateScope={model.chatPresentationScope}

      renderEventCapabilities={definitionCapabilities}
      insertions={blockerInsertions}
      delegatedParentSessionId={selectedChatSession?.parentSessionId}
      interactionActive={Boolean(selectedChatSession)}
      subagentTitles={Object.fromEntries(agentSessions.filter((session) => session.parentSessionId === selectedChatSession?.id).map((session) => [session.id, session.title ?? t.untitledSession]))}
      key={composerIdentity}
      executionFeedback={executionFeedback}
      connecting={preparingSessionVisible}
      agentDisplayName={displayAgentName}
      events={chatEvents}
      contextPreparation={model.chatContextPreparation}
      internalRetry={model.chatInternalRetry}
      governanceEvents={model.chatVisibleGovernanceEvents}
      historyContent={selectedChatSession ? () => <AgentHistoryStatus hideEstablishing={executionFeedback.hideEstablishing || composerKey.startsWith("draft:")} hideLoading={executionFeedback.ownsWaiting || chatEvents.length > 0 || composerKey.startsWith("draft:")} hideNotStarted={executionFeedback.ownsWaiting || chatEvents.length > 0} history={model.chatHistory} readError={model.chatHistoryError} governanceEvents={[]} locale={locale} onRetry={model.retryChatHistory} /> : undefined}
      hideEmptyHistory={Boolean(selectedChatSession && (model.chatHistory?.kind !== "loaded"))}
      threadFooter={<>{selectedChatSession && sessionHasActiveWork(selectedChatSession.id) && !sessionHasActiveTurn(selectedChatSession.id) && <ActionButton purpose="destructive" onClick={() => void stopCurrentAgentTurn()}>{t.agentStop}</ActionButton>}</>}
      composerNotice={composerNotice}
      connectionRequired={connectionRequired}
      configureAgentLabel={t.composerConfigureAgent}
      onConfigureAgent={() => openAgentSettings(activeAdapterId)}
      hasEarlier={model.chatHistoryHasMore}
      loadingEarlier={model.loadingEarlierChatEvents}
      earlierError={model.earlierChatError}
      onLoadEarlier={model.loadEarlierChatEvents}
      onLoadMessageParts={model.loadMessageParts}
      onCopyMessage={model.copyMessageText}
      turnError={latestAgentTurnError && latestAgentTurn && selectedChatSession && latestAgentTurn.sessionId === selectedChatSession.id
        ? { projectId: selectedChatSession.projectId, sessionId: latestAgentTurn.sessionId, turnId: latestAgentTurn.id, error: latestAgentTurnError } : null}
      turn={latestAgentTurn}
      turns={model.sessionAgentTurns}
      submissionPending={Boolean(activeAgentTurn)}
      actionExecutions={actionExecutions}
      renderTurnCapabilities={(turn) => <ChatTurnCapabilities turn={turn} sessionId={selectedChatSession?.id} change={turnChange} readyBasis={readyBasis} captures={model.registeredPreviewCaptures} locale={locale} onOpen={(change) => openDetailSection(change, change.stage === "Ready" ? "requirements" : "runtime")} />}
      locale={locale}
      onActionExecutionNext={(execution) => publishAction({ key: "actionExecutionNext", execution })}
      onInteractionResponseRecorded={model.recordInteractionResponse}
      emptyContent={activeView ? guide?.starter : undefined}
      emptyLabel={pendingSessionRequest?.emptyPrompt === "createPrinciple" ? t.chatEmptyCreatePrinciple : t.chatEmptyPrompt}
      inputPlaceholder={t.agentMessagePlaceholder}
      sendLabel={t.agentSend}
      planLabel={t.agentPlan}
      toolRunningLabel={t.agentToolRunning}
      toolCompleteLabel={t.agentToolComplete}
      stopLabel={t.agentStop}
      composerIdentity={composerIdentity}
      composerKey={composerKey}
      sessionId={selectedChatSession?.id}
      isRunning={sendingAgentMessage}
      runningStartedAtMs={visibleTurnStartedAtMs}
      onSend={legacySession || !activeAgentAvailable ? undefined : selectedChatSession
        ? selectedChatSession.status === "archived" || Boolean(sessionActivationError) ? undefined : (content, images, selection, imageOffsets, blocks) => submitAgentMessage(content, images, selection, false, undefined, undefined, undefined, undefined, imageOffsets, blocks)
        : pendingSessionRequest ? (content, images, selection, imageOffsets) => submitPendingAgentMessage(content, images, selection, pendingSessionRequest, "composer", undefined, undefined, imageOffsets) : undefined}
      onCancel={sendingAgentMessage && (selectedChatSession || activeDraftSessionIdRef.current) ? stopCurrentAgentTurn : undefined}
      onEdit={activeAgentAvailable && durableCorrectionAvailable(selectedChatSession?.adapter) ? editInterruptedMessage : undefined}
      editLabel={t.agentEditMessage}
      editCancelLabel={t.agentEditCancel}
      agents={chatAgentOptions}
      agent={activeAdapterId}
      agentLabel={t.agentPicker}
      agentBound={Boolean(selectedChatSession)}
      onAgentChange={changePendingSessionAgent}
      models={activeAgentModels} initializationState={initializationState} modelDiscovery={modelDiscovery}
      modelOnDemand={modelOnDemand} onModelMenuOpen={openModelMenu} onModelChoose={selectModel}
      modelError={connectionRequired || initializing ? null : activeModelMissing ? t.agentModelUnavailable(requestedActiveAgentModel) : !agentMetadata.entries[activeAdapterId] ? t.agentConnectionRequired : !activeAgentModels ? chatStartError ? formatActionError(chatStartError, t.unknownError, locale) : null : null}
      retryModelsLabel={retryModelsLabel}
      onRetryModels={retryModels}
      model={activeAgentModel}
      modelLabel={t.agentModel}
      modelWarning={activeModelMissing ? t.agentModelUnavailable(requestedActiveAgentModel) : null}
      modelSelectionEnabled={!legacySession}
      reasoningEffort={activeReasoningEffort}
      reasoningEffortLabel={t.agentReasoningEffort}
      serviceTier={activeServiceTier}
      speedLabel={t.agentSpeed}
      standardSpeedLabel={t.agentStandardSpeed}
      fastSpeedLabel={t.agentFastSpeed}
      permissionModes={agentMetadata.permissionModes?.[activeAdapterId] ?? []}
      permissionMode={agentPermissionMode}
      permissionModeLabel={t.agentPermissionMode}
      requestApprovalLabel={t.agentPermissionRequestApproval}
      approveForMeLabel={t.agentPermissionApproveForMe}
      fullAccessLabel={t.agentPermissionFullAccess}
      onPermissionModeChange={setPreferredAgentPermissionMode}
      attachmentLabel={t.chatAttachment}
      removeAttachmentLabel={t.chatRemoveAttachment}
      copyLabel={t.copy}
      emptyChangeTitle={chatChange?.title ?? null}
    />
  </>;
  return <SessionViews key={composerIdentity} subsessions={subsessions} definition={{
      records: model.definitionPlans,
      onAbandon: selectedChatSession ? planId => abandonDefinitionPlan(selectedChatSession.projectId, planId) : undefined, currentRevisionNumber: chatChange?.definitionRevision?.revision,
      revisionSource: selectedChatSession ? { projectId: selectedChatSession.projectId, sessionId: selectedChatSession.id } : null,
      revisionRecovery: chatChange ? <DefinitionRevisionPanel change={chatChange} t={t} mode="confirm" recoveryOnly /> : null,
      revisionEvents: chatEvents,
      revisionTurns: latestAgentTurn && !model.sessionAgentTurns.some(turn => turn.id === latestAgentTurn.id && turn.sessionId === latestAgentTurn.sessionId && turn.eventId === latestAgentTurn.eventId) ? [...model.sessionAgentTurns, latestAgentTurn] : model.sessionAgentTurns,
      identity: composerKey,
      initiativeMaterials: model.initiativeMaterials,
      onOpenInitiativeMember: id => { setSelectedChangeId(id); setWorkspaceView("detail"); },
      onConfirmInitiative: selectedChatSession
        ? input => confirmInitiative(selectedChatSession.projectId, input)
        : undefined,
      onReadInitiativeProgress: selectedChatSession
        ? input => readInitiativeConfirmationProgress(selectedChatSession.projectId, input)
        : undefined,
      materialRead: model.definitionMaterialRead, retainMaterials: model.retainDefinitionMaterials, retryMaterials: model.retryDefinitionMaterials, refreshMaterials: model.refreshDefinitionMaterials,
      locale, renderActions: renderDefinitionActions,
      status: plan => saveObservationFor(plan)?.status ?? null,
      } }>{content}</SessionViews>;
}
