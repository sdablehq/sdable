import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { ERROR_CODES } from "../../lib/errorCatalog";
import { useSessionCompletionReminders } from "./useSessionCompletionReminders";
import { useSessionNavigation } from "./useSessionNavigation";
import { projectEntryChatModel } from "./projectEntryChatModel";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { AcceptanceSummary } from "./AcceptanceSummary";
import type { AcceptDialogTarget } from "./acceptancePresentation";
import { AcceptInteractionProvider } from "./AcceptInteraction";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ChangeDefinitionSection } from "./ChangeDefinitionSection";
import { DraftVisualResultEntry, useDraftVisualResultEditor } from "./DraftVisualResultEntry";
import { ChangeContextNames } from "./ChangeContextNames";
import { LoadingState } from "../../components/ui/LoadingState";

import { ChangeStateMark } from "./ChangeStateMark";
import { ManagedExecutionPreview } from "./ManagedExecutionPreview";
import { DraftOpenSpecCheck } from "./DraftOpenSpecCheck";
import { draftOpenSpecReceipt } from "./startupChecks";
import { ExecutionUnreadyDialog } from "./ExecutionUnreadyDialog";
import { EvidenceOriginalDialog } from "./EvidenceOriginalDialog";

import { resolveAgentPermissionSelection } from "../../components/agent/resolveAgentPermissionSelection";
import { useDefinitionRecovery } from "../chat/useDefinitionRecovery";
import { useProjectEntryModel } from "./useProjectEntryModel";
import { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import { useProjectEntryLifecycleActions } from "./useProjectEntryLifecycleActions";
import { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { useGeneralDiscussionDraftTransport } from "./useGeneralDiscussionDraftTransport";
import { agentSendAdmission } from "../../components/agent/agentSendAdmission";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ActionButton } from "../../components/ui/ActionButton";
import { ObservedChangeDeletionDialog } from "./ObservedChangeDeletionDialog";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { IconButton } from "../../components/ui/IconButton";
import { AddIcon, CreateWithChatIcon, DeleteIcon, EditIcon } from "../../components/ui/icons";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { WorkspaceErrorBoundary } from "../../components/ui/WorkspaceErrorBoundary";
import { blockedAction, toAppResponseError } from "../../lib/errors";
import { BehaviorWorkspace } from "../behavior/BehaviorWorkspace";

import { AgentIntentPreviewContext } from "../../components/agent/AgentIntentPreview";
import { displayTargetForTrigger, selectionForTrigger, type AgentTrigger } from "../../types/agentIntent";
import type { SettingsSection } from "../settings/SettingsWorkspace";
import { ProjectBoard } from "./ProjectBoard";
import { ProjectSessionRail } from "./ProjectSessionRail";
import { usePermissionAttention } from "../chat/permissionAttention";
import { useChangeIdentityColors } from "./useChangeIdentityColors";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { isEvidenceReviewSession } from "./evidenceReviewPresentation";
import { ChangeTimes } from "./ChangeTimes";
import { ChangeDetailStatus } from "./ChangeDetailStatus";
import { ChangeDetailWorkspace, type DetailSection } from "./ChangeDetailWorkspace";
import { WorkRoundHeaderControls } from "./WorkRoundHeaderControls";
import { ChangeStageTrack } from "./ChangeStageTrack";
import { ChangeWorkspaceSurface } from "./ChangeWorkspaceSurface";
import { ChangeVerification } from "./ChangeVerification";
import { useChangeVerification } from "./useChangeVerification";
import { ChangeCodeReviewSummary } from "../evidence/ChangeCodeReviewSummary";
import { EvidenceReviewScope } from "../evidence/EvidenceReviewScope";
import { ChangeRuntimePanel } from "./ChangeRuntimePanel";
import { ExecutionDecisions } from "./ExecutionDecisions";
import { ChangeContextChoices } from "./ChangeContextChoices";
import { ProjectLibrary } from "./ProjectLibrary";
import { CreateChangeDrawer } from "./CreateChangeDrawer";
import { ChangeLifecycleActions } from "./ChangeLifecycleActions";
import { ProjectIntakeDialog } from "./ProjectIntakeDialog";
import { ProjectEntrySettings } from "./ProjectEntrySettings";
import { FirstUseGuide } from "./FirstUseGuide";
import { getChangeNavigationSummary, inspectProjectIntake, presentAttemptPreview, readChangeProjection } from "../../lib/desktop";
import type { Project, ProjectIntakePlan } from "../../types/project";
import type { Change, ChangeSummary } from "../../types/change";
import type { AgentPermissionMode, AgentSession, SessionSpace } from "../../types/session";
import { initialChangeDetailTab, orderChangeDetailSections, type ChangeDetailTabId } from "./changeDetailPresentation";
import { draftApproveAndRunEligible } from "./draftStartEligibility";
import { useEffect, useRef, useState } from "react";
import { createTypedActionDispatcher, type ActionIntent } from "../../actions/dispatcher";
import { ActionExecutionDialog } from "../actions/ActionExecutionDialog";
import { useCardPreparation } from "./useCardPreparation";
import type { CardActionFeedback } from "./cardActionFeedback";
import { CardActionBlockedDialog } from "./CardActionBlockedDialog";
import { ReworkReviewDialog, useReworkReview } from "./ReworkReviewDialog";
import { AcceptRecoveryAction } from "./AcceptRecoveryAction";
import { AcceptScopeBoundary } from "./AcceptScopeBoundary";
import { clearActionPresentation } from "../actions/actionPresentation";
import { resolveApproveAndRun } from "../../actions/resolveApproveAndRun";
import { DiagnosticsDialog } from "../actions/DiagnosticsDialog";
import { sessionChangeId } from "../../lib/sessionScope";
import { useStartupDiagnostics } from "./useStartupDiagnostics";
import type { ProjectOpeningIdentity, ProjectOpeningReadResult } from "./projectOpeningRead";
import { ChangeWorkspaceTabs, WorkspaceBack } from "./WorkspaceNavigation";

import { capabilityIsAllowed, changeLifecycleOperationFor } from "./changeLifecycle";
import { emptyChangeCreationDraft, updateChangeCreationDraft, type ChangeCreationDraft } from "./changeCreationDraft";

type ProjectEntryProps = {
  selectedProject: Project | null;
  onProjectSelected: (project: Project | null, setup?: () => Promise<void>) => void;
  openingIdentity?: ProjectOpeningIdentity | null | undefined;
  onOpeningRead?: (result: ProjectOpeningReadResult) => void;
};
export function ProjectEntry({ selectedProject, onProjectSelected, openingIdentity, onOpeningRead }: ProjectEntryProps) {
  const previousProjectIdRef = useRef(selectedProject?.id ?? null);
  const workspaceOwner = useWorkspaceOwner();
  const workspaceProjectId = selectedProject?.id ?? "";
  const changeCreationDraft = useWorkspaceValue(workspaceProjectId, state => state.changeCreationDraft);
  const setChangeCreationDraft = (value: import("react").SetStateAction<ChangeCreationDraft>) => workspaceOwner.editCreationDraft(workspaceProjectId, value);
  const patchChangeCreationDraft = (patch: Partial<ChangeCreationDraft>) => {
    setChangeCreationDraft((current) => updateChangeCreationDraft(current, patch));
  };
  const resetChangeCreationDraft = () => setChangeCreationDraft(emptyChangeCreationDraft());
  const replaceChangeCreationDraft = (draft: ChangeCreationDraft) => setChangeCreationDraft(updateChangeCreationDraft(emptyChangeCreationDraft(), draft));
  const [previewAgentBlockOpen, setPreviewAgentBlockOpen] = useState(false);
  const [presentingTauriPreview, setPresentingTauriPreview] = useState(false);
  const model = useProjectEntryModel({ selectedProject, onProjectSelected, openingIdentity, onOpeningRead });
  const { previewEnabled } = model;
  const cardPreparation = useCardPreparation(model.project.projectScope, JSON.stringify([selectedProject?.id, model.navigation.workspaceView, model.navigation.selectedChangeId, model.navigation.activeSessionSpace]));
  const reworkReview = useReworkReview(JSON.stringify([selectedProject?.id, model.navigation.workspaceView, model.navigation.selectedChangeId, model.navigation.activeSessionSpace]));
  useEffect(() => { clearActionPresentation(); }, [selectedProject?.id, model.navigation.selectedChangeId, model.navigation.activeSessionSpace]);
  const [acceptInspection, setAcceptInspection] = useState<AcceptDialogTarget | null>(null);
  useEffect(() => setAcceptInspection(null), [selectedProject?.id, model.navigation.selectedChangeId]);
  const permissionAttention = usePermissionAttention();
  const permissionCounts = Object.fromEntries([...new Set(permissionAttention.filter((item) => item.projectId === selectedProject?.id).map((item) => item.parentSessionId))].map((id) => [id, permissionAttention.filter((item) => item.projectId === selectedProject?.id && item.parentSessionId === id).length]));
  const identityColors = useChangeIdentityColors(selectedProject?.id ?? null);
  const [linkedChangeId, setLinkedChangeId] = useState<string | null>(null);
  const [blockerTarget, setBlockerTarget] = useState<{ projectId: string; changeId: string; blockerId: string } | null>(null);
  const definitionRecovery = useDefinitionRecovery(model.application.locale, async (sessionId) => {
    if (model.navigation.selectedChatSessionIdRef.current === sessionId) return model.conversation.refreshDefinitionMaterials();
    return null;
  }, model.project.projectScope);
  useEffect(() => {
    const projectId = selectedProject?.id ?? null;
    if (previousProjectIdRef.current !== projectId) {
      setLinkedChangeId(null);
      resetChangeCreationDraft();
    }
    previousProjectIdRef.current = projectId;
  }, [selectedProject?.id]);
  const startupDiagnostics = useStartupDiagnostics(model.application.desktop, model.application.t.startupDiagnosticsUnavailable);
  const detailViewStates = useWorkspaceValue(workspaceProjectId, state => state.detailViewStates);
  const setDetailViewStates = (value: import("react").SetStateAction<typeof detailViewStates>) => workspaceOwner.rememberDetailView(workspaceProjectId, value);
  const [reviewRequirementTarget, setReviewRequirementTarget] = useState<{ projectId: string; changeId: string; requirementKey: string } | null>(null);
  const setChatComposerDrafts = (value: import("react").SetStateAction<Record<string, string>>) => workspaceOwner.editComposerDrafts(workspaceProjectId, value);
  const viewedSubagentId = useWorkspaceValue(workspaceProjectId, state => state.viewedSubagentId);
  const setViewedSubagentId = (value: import("react").SetStateAction<typeof viewedSubagentId>) => workspaceOwner.selectSubagent(workspaceProjectId, value);
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [diagnosticsExecutionId, setDiagnosticsExecutionId] = useState<string | null>(null);
  const [pendingIntakePlan, setPendingIntakePlan] = useState<ProjectIntakePlan | null>(null);
  const composerScopeId = model.navigation.selectedChatSessionId ?? `draft:${model.navigation.pendingSessionRequest?.instanceId ?? "pending"}`;
  const preferredAgentPermissionMode = useWorkspaceValue(workspaceProjectId, state => state.composerPermissions[composerScopeId])
    ?? workspaceOwner.readComposerPermission(workspaceProjectId, composerScopeId);
  const setPreferredAgentPermissionMode = (mode: AgentPermissionMode) => workspaceOwner.editComposerPermission(workspaceProjectId, composerScopeId, mode);
  const agentPermissionMode = resolveAgentPermissionSelection(model.application.agentMetadata.permissionModes?.[model.conversation.activeAdapterId] ?? [], preferredAgentPermissionMode);
  const getAgentPermissionMode = (identity: string, adapter: string) => resolveAgentPermissionSelection(
    model.application.agentMetadata.permissionModes?.[adapter] ?? [], workspaceOwner.readComposerPermission(workspaceProjectId, identity));
  const [editingContextChangeId, setEditingContextChangeId] = useState<string | null>(null);
  const [editingContextIds, setEditingContextIds] = useState<string[]>([]);
  const contextEdit = useRef({ projectId: workspaceProjectId, changeId: editingContextChangeId, ids: editingContextIds });
  contextEdit.current = { projectId: workspaceProjectId, changeId: editingContextChangeId, ids: editingContextIds };
  const agentActions = useProjectEntryAgentActions({ desktop: model.application.desktop, settingsOpen: model.navigation.settingsOpen, t: model.application.t,
    setChatSurface: model.navigation.setChatSurface });
  const lifecycleActions = useProjectEntryLifecycleActions({
    projectScope: model.project.projectScope,
    selectedProject: model.project.selectedProject,
    selectedChange: model.project.selectedChange,
    selectedAttempt: model.project.selectedAttempt,
    selectedAttemptService: model.project.selectedAttemptService,
    changeRuntimeById: model.project.changeRuntimeById,
    acceptProgress: model.acceptance.acceptProgress,
    locale: model.application.locale,
    t: model.application.t,
    activeSessionSpace: model.navigation.activeSessionSpace,
    selectedProjectIdRef: model.project.selectedProjectIdRef,
    selectedChatSessionIdRef: model.navigation.selectedChatSessionIdRef,
    setSelectedChangeId: model.navigation.setSelectedChangeId,
    setSessionActivationError: model.conversation.setSessionActivationError,
    setChatSurface: model.navigation.setChatSurface,
    setWorkspaceView: model.navigation.setWorkspaceView,
    setError: model.project.setError,
    navigatePage: model.navigation.navigatePage,
  });
  const projectActions = useProjectEntryProjectActions({
    continueReadyChange: change => lifecycleActions.resumeChangeFor(change, "rework"),
    desktop: model.application.desktop,
    projectScope: model.project.projectScope,
    selectedProject: model.project.selectedProject,
    selectedProjectIdRef: model.project.selectedProjectIdRef,
    selectedChange: model.project.selectedChange,
    selectedAttempt: model.project.selectedAttempt,
    locale: model.application.locale,
    t: model.application.t,
    onProjectSelected: model.project.onProjectSelected,
    setSelectedChangeId: model.navigation.setSelectedChangeId,
    setWorkspaceView: model.navigation.setWorkspaceView,
    setChatSurface: model.navigation.setChatSurface,
    navigatePage: model.navigation.navigatePage,
    pendingPath: model.editors.pendingPath,
    setPendingPath: model.editors.setPendingPath,
    pendingRebindProjectId: model.editors.pendingRebindProjectId,
    setPendingRebindProjectId: model.editors.setPendingRebindProjectId,
    removalProject: model.editors.removalProject,
    setRemovalProject: model.editors.setRemovalProject,
    setConfirmingOpenSpecRemoval: model.editors.setConfirmingOpenSpecRemoval,
    setChangeDeleteConfirmation: model.editors.setChangeDeleteConfirmation,
    changeDeleteConfirmation: model.editors.changeDeleteConfirmation,
    principles: model.project.principles,
    targetRef: model.editors.targetRef,
    principleEditorKey: model.editors.principleEditorKey,
    setPrincipleEditorKey: model.editors.setPrincipleEditorKey,
    principleEditField: model.editors.principleEditField,
    setPrincipleEditField: model.editors.setPrincipleEditField,
    principleTitleDraft: model.editors.principleTitleDraft,
    setPrincipleTitleDraft: model.editors.setPrincipleTitleDraft,
    principleContentDraft: model.editors.principleContentDraft,
    setPrincipleContentDraft: model.editors.setPrincipleContentDraft,
    principleScopeTab: model.editors.principleScopeTab,
    principleApplicationDraft: model.editors.principleApplicationDraft,
    setPrincipleApplicationDraft: model.editors.setPrincipleApplicationDraft,
    setDeletingPrincipleKey: model.editors.setDeletingPrincipleKey,
    newChangeTitle: model.editors.newChangeTitle,
    setNewChangeTitle: model.editors.setNewChangeTitle,
    newChangeDescription: model.editors.newChangeDescription,
    setNewChangeDescription: model.editors.setNewChangeDescription,
    newChangeDestinationRef: model.editors.newChangeDestinationRef,
    setNewChangeDestinationRef: model.editors.setNewChangeDestinationRef,
    newChangeSpecKeys: model.editors.newChangeSpecKeys,
    setNewChangeSpecKeys: model.editors.setNewChangeSpecKeys,
    newChangePrincipleKeys: model.editors.newChangePrincipleKeys,
    setNewChangePrincipleKeys: model.editors.setNewChangePrincipleKeys,
    draftEditSection: model.editors.draftEditSection,
    setDraftEditSection: model.editors.setDraftEditSection,
    changeRuntimeById: model.project.changeRuntimeById,
    runtimeRequestRevision: model.application.runtimeRequestRevision,
    changeCreationDraft,
    resetChangeCreationDraft,
    replaceChangeCreationDraft,
    refreshExecutionReadiness: lifecycleActions.refreshExecutionReadiness,
    selectExecutionSession: lifecycleActions.selectExecutionSession,
    setExecutionUnreadyComponents: lifecycleActions.setExecutionUnreadyComponents,
  });
  const draftVisualResultEditor = useDraftVisualResultEditor(projectActions.addDraftVisualResult);
  const generalDiscussionAdapter = selectionForTrigger(model.application.intentState.projection, "changesNewSession")?.agent;
  const takeGeneralDiscussionDraftId = useGeneralDiscussionDraftTransport(
    selectedProject?.id,
    agentSendAdmission(model.application.agentMetadata, generalDiscussionAdapter) ? generalDiscussionAdapter : undefined,
    generalDiscussionAdapter ? getAgentPermissionMode("draft:pending", generalDiscussionAdapter) : null,
    model.navigation.pendingSessionRequest?.instanceId,
  );
  const sessionActions = useProjectEntrySessionActions({
    takeGeneralDiscussionDraftId,
    t: model.application.t,
    locale: model.application.locale,
    projectScope: model.project.projectScope,
    selectedProject: model.project.selectedProject,
    selectedProjectIdRef: model.project.selectedProjectIdRef,
    setSelectedChangeId: model.navigation.setSelectedChangeId,
    getSelectedChangeId: () => workspaceOwner.read(model.project.projectScope.projectId).selectedChangeId,
    setChatSurface: model.navigation.setChatSurface,
    chatRailChangeOrder: model.navigation.chatRailChangeOrder,
    setChatRailChangeOrder: model.navigation.setChatRailChangeOrder,
    chatRailSessionOrder: model.navigation.chatRailSessionOrder,
    setChatRailSessionOrder: model.navigation.setChatRailSessionOrder,
    setNewSessionDragLine: model.navigation.setNewSessionDragLine,
    workspaceView: model.navigation.workspaceView,
    setWorkspaceView: model.navigation.setWorkspaceView,
    principles: model.project.principles,
    beginAgentTurn: model.conversation.beginAgentTurn,
    finishAgentTurn: model.conversation.finishAgentTurn,
    sessionHasActiveTurn: model.conversation.sessionHasActiveTurn,
    openSpec: model.project.openSpec,
    setChatStartError: model.conversation.setChatStartError,
    setSessionActivationError: model.conversation.setSessionActivationError,
    behaviorPanel: model.navigation.behaviorPanel,
    chatRailDrag: model.navigation.chatRailDrag,
    newSessionPointer: model.navigation.newSessionPointer,
    newSessionDragTarget: model.navigation.newSessionDragTarget,
    suppressNewSessionClick: model.navigation.suppressNewSessionClick,
    pendingSessionRequest: model.navigation.pendingSessionRequest,
    selectedChatSessionIdRef: model.navigation.selectedChatSessionIdRef,
    activeDraftSessionIdRef: model.navigation.activeDraftSessionIdRef,
    initializedAgentSessions: model.conversation.initializedAgentSessions,
    selectedChatSession: model.conversation.selectedChatSession,
    agentMetadata: model.application.agentMetadata,
    agentSessions: model.project.agentSessions,
    applyAcceptProgress: model.acceptance.applyAcceptProgress,
    captureAcceptRequest: model.acceptance.captureAcceptRequest,
    evidenceReviewBySessionId: model.project.evidenceReviewBySessionId,
    intentState: model.application.intentState,
    observePendingAccept: model.acceptance.observePendingAccept,
    refreshAgentCatalog: model.application.refreshAgentCatalog,
    refreshAgentConfiguration: model.application.refreshAgentConfiguration,
    refreshDefinitionMaterials: model.conversation.refreshDefinitionMaterials,
    sessionEventCounts: model.project.sessionEventCounts,
    getAgentPermissionMode,
  });
  const { locale, t, projects, changeRuntimeById, agentSessions, actionExecutions, chatEvents, selectedChangeId, setSelectedChangeId, chatSurface, setChatSurface, chatRailChangeOrder, chatRailSessionOrder, expandedChatRailChanges, setExpandedChatRailChanges, collapsedChatRailChanges, setCollapsedChatRailChanges, newSessionDragLine, workspaceView: requestedWorkspaceView, setWorkspaceView, loadingChanges, openSpec, principles, evidenceDialog, setEvidenceDialog, targetRef, previewActivityKnown, previewTakeoverPending, capturingPreview, pendingPath, setPendingPath, pendingRebindProjectId, setPendingRebindProjectId, loading, aboutOpen, setAboutOpen, activeSessionSpace, navigatePage, settingsOpen, settingsSection: requestedSettingsSection, setSettingsSection, agentMetadata, sendingAgentMessage, activeAgentTurn, sessionHasActiveTurn, setSessionActivationError, behaviorPanel, principleEditorKey, principleEditField, principleTitleDraft, setPrincipleTitleDraft, principleContentDraft, setPrincipleContentDraft, principleScopeTab, setPrincipleScopeTab, principleApplicationDraft, setPrincipleApplicationDraft, savingPrinciple, deletingPrincipleKey, setDeletingPrincipleKey, registering, removing, revealingWorktree, removalProject, setRemovalProject, deletingChangeId, changeDeleteConfirmation, setChangeDeleteConfirmation, newChangeTitle, setNewChangeTitle, newChangeDescription, setNewChangeDescription, newChangeDestinationRef, setNewChangeDestinationRef, draftEditSection, savingChange, pendingChangeOperations, archivingSessionId, error, changeViewError, setError, chatRailDrag, selectedChatSessionId, desktop, selectedChange, selectedAttempt, setSelectedPreviewServiceId, selectedAttemptServices, selectedAttemptService, initializedAgentSessions, behaviorSessions, selectedChatSession, selectedRequirements, targetRefOptions, changeStageLabel, evidenceKindLabel, refreshSelectedAttemptService, captureCurrentPreview, removePreviewCapture, resumeChangeFor, approveAndRunChange, chooseFolder, confirmManagement, resetChangeEditor, openNewChangeEditor, openChangeProposal, openDraftSectionEditor, closeDraftSectionEditor, saveDraftSection, deleteSelectedChange, saveChange, reworkChangeFor, confirmRemoveManagement, openAttemptWorktree, selectProject, openBehaviorPanel, editPrincipleField, cancelPrincipleEdit, savePrinciple, reclassifyPrinciple, removePrinciple, archiveSelectedAgentSession, openChangeSession, selectBehaviorSession, executeAcceptFor, openChangeChatWorkspace, selectRailChange, selectRailSession, startChatRailDrag, moveRailChange, dropRailChange, moveRailSession, dropRailSession, startNewSessionPointer, moveNewSessionPointer, finishNewSessionPointer, cancelNewSessionPointer, stopCurrentAgentTurn } = { ...model.application, ...model.project, ...model.navigation, ...model.conversation, ...model.editors, ...model.acceptance, ...agentActions, ...lifecycleActions, ...projectActions, ...sessionActions };
  const workspaceView = !previewEnabled && requestedWorkspaceView === "preview" ? "detail" : requestedWorkspaceView;
  const settingsSection = !previewEnabled && requestedSettingsSection === "preview" ? "general" : requestedSettingsSection;
  const openPreview = previewEnabled ? () => setWorkspaceView("preview") : undefined;
  const registryError = projectActions.projectRegistryError ? toAppResponseError(projectActions.projectRegistryError, model.application.t.unknownError) : null;
  const projectActionError = projectActions.projectActionError ? toAppResponseError(projectActions.projectActionError, model.application.t.unknownError) : null;
  const detailReadFeedback = model.project.detailError ? <div>
    <ErrorProjection error={model.project.detailError} fallback={t.unknownError} />
    <ActionButton purpose="assist" onClick={model.project.retryDetail}>{t.retry}</ActionButton>
  </div> : null;
  const { executionUnreadyComponents, setExecutionUnreadyComponents } = lifecycleActions;
  const reviews = model.project.evidenceReviewBySessionId;
  const sessionHasActiveWork = (id: string) => sessionHasActiveTurn(id) || agentSessions.some((session) => session.parentSessionId === id && sessionHasActiveTurn(session.id));
  const listedSubagent = agentSessions.find((session) => session.id === viewedSubagentId);
  const subagentNavigation = useSessionNavigation(model.project.projectScope, listedSubagent ? null : viewedSubagentId);
  const subagent = listedSubagent ?? subagentNavigation.value?.session;
  const viewedSubagent = subagent && subagent.parentSessionId === selectedChatSessionId && !isEvidenceReviewSession(subagent, reviews) ? subagent : null;
  const openSubagent = (session: AgentSession, railParent?: Pick<AgentSession, "id" | "subject">) => {
    if (isEvidenceReviewSession(session, reviews)) return;
    const parent = railParent ?? agentSessions.find((candidate) => candidate.id === session.parentSessionId);
    if (!parent) return;
    if (parent.subject?.kind === "change") selectRailSession(parent.subject.changeId, parent.id);
    else { setSelectedChangeId(null); setChatSurface({ kind: "established", sessionId: parent.id }); setWorkspaceView("chat"); }
    setViewedSubagentId(session.id);
  };
  const { openPrincipleEditor, closePrincipleEditor } = projectActions;
  const connectedSessionId = workspaceView === "chat" ? selectedChatSessionId : null;
  const completionReminders = useSessionCompletionReminders(desktop,
    selectedProject && !viewedSubagent ? connectedSessionId : null);
  const conversationAgentAvailable = Object.values(model.application.intentState.projection?.resolutions ?? {}).some(value => value.selection !== null);
  const agentConfigurationAvailable = conversationAgentAvailable || Object.values(agentMetadata.initializationStates ?? {}).some(state => state !== "unconfigured");
  const draftAvailable = (trigger: AgentTrigger) => {
    const target = displayTargetForTrigger(model.application.intentState.projection, trigger);
    return Boolean(target && agentMetadata.initializationStates?.[target.agent] !== "unconfigured");
  };

  const [agentSettingsTarget, setAgentSettingsTarget] = useState<string | undefined>();
  function openAgentSettings(adapter?: string) {
    setAgentSettingsTarget(adapter);
    navigatePage({ space: "settings", section: "agents" });
  }

  const intentAvailable = (trigger: AgentTrigger) => Boolean(selectionForTrigger(model.application.intentState.projection, trigger));
  const completedToolRevision = (toolName: string) => chatEvents.reduce((count, event) => count + event.parts.filter((part) => part.kind === "toolCall" && part.toolName === toolName && part.status === "complete").length, 0);
  const serviceAssistantRevision = [
    "sdable_create_project_service",
    "sdable_update_project_service",
    "sdable_delete_project_service",
  ].reduce((count, toolName) => count + completedToolRevision(toolName), 0);




  useEffect(() => {
    if (!pendingPath || pendingRebindProjectId) {
      setPendingIntakePlan(null);
      return;
    }
    let active = true;
    void inspectProjectIntake(pendingPath)
      .then((plan) => { if (active) setPendingIntakePlan(plan); })
      .catch((reason: unknown) => { if (active) setError(toAppResponseError(reason, t.unknownError)); });
    return () => { active = false; };
  }, [pendingPath, pendingRebindProjectId, setError, t.unknownError]);

  async function resolveApproveAndRunIntent(target: Pick<ChangeSummary, "projectId" | "id" | "revision">, feedback?: CardActionFeedback) {
    const resolution = resolveApproveAndRun({
      executionIntentReady: intentAvailable("approveAndRun"),
    });
    if (resolution.kind === "agentIntake") {
      openAgentSettings();
      return;
    }
    await approveAndRunChange(target, feedback);
  }

  const dispatchAction = createTypedActionDispatcher({
    actionExecutionNext: async ({ execution }) => {
      if (execution.nextAction?.key !== "approveAndRun" || !execution.changeId || execution.projectId !== selectedProject?.id) {
        throw new Error("ActionExecution has no applicable startup action in this Project");
      }
      await resolveApproveAndRunIntent({ projectId: execution.projectId, id: execution.changeId, revision: 0 });
    },
    approveAndRun: ({ change }, feedback) => resolveApproveAndRunIntent(change, feedback),
    acceptChange: ({ change, preflight, preparationId }) => executeAcceptFor(change, preflight, preparationId),
    previewCapture: () => captureCurrentPreview(),
  });

  function publishAction(intent: ActionIntent) {
    void dispatchAction(intent).catch(() => undefined);
  }

  function returnFromWorkspace(sessionSpace?: SessionSpace) {
    clearActionPresentation();
    if (sessionSpace) navigatePage({ space: sessionSpace });
    else { setSelectedChangeId(null); setWorkspaceView("board"); }
  }

  function openChangeBlocker(changeId: string, blockerId: string) {
    if (!selectedProject) return;
    setBlockerTarget({ projectId: selectedProject.id, changeId, blockerId });
    openDetailSection({ id: changeId, stage: "Running" }, "runtime");
  }

  function openRailSession(changeId: string, sessionId: string) {
    setViewedSubagentId(null);
    selectRailSession(changeId, sessionId);
  }

  function renderChatConversation(embedded = false) {
    return <ProjectChatWorkspace projectId={selectedProject?.id} active={workspaceView === "chat"} embedded={embedded} chatSurface={chatSurface} selectedSession={selectedChatSession} viewedSubagent={viewedSubagent} evidenceReviewBySessionId={reviews} reviewRevision={model.project.latestProjectionRevision.current} onReturnFromSubagent={() => setViewedSubagentId(null)} changes={selectedChange ? [selectedChange] : model.project.changes} t={t} locale={locale} sending={sendingAgentMessage} archivingSessionId={archivingSessionId} content={<ProjectEntryChatContent onOpenBlocker={openChangeBlocker} subsessions={{ session: selectedChatSession, sessions: agentSessions, events: chatEvents, governanceEvents: model.conversation.chatGovernanceEvents, locale, permissionAttention, onOpenSubagent: openSubagent, active: !viewedSubagent }} conversation={projectEntryChatModel(model)} commands={{
        changePendingSessionAgent: agentActions.changePendingSessionAgent,
        connectAgent: agentActions.connectAgent,
        editInterruptedMessage: sessionActions.editInterruptedMessage,
        openAgentLogin: agentActions.openAgentLogin,
        openNewSession: sessionActions.openNewSession,
        retryAgentModels: agentActions.retryAgentModels,
        stopCurrentAgentTurn: sessionActions.stopCurrentAgentTurn,
        submitAgentMessage: sessionActions.submitAgentMessage,
        submitPendingAgentMessage: sessionActions.submitPendingAgentMessage,
        submitPlanConfirmation: sessionActions.submitPlanConfirmation,
      }} definitionRecovery={definitionRecovery} agentPermissionMode={agentPermissionMode} setPreferredAgentPermissionMode={setPreferredAgentPermissionMode} sessionHasActiveWork={sessionHasActiveWork} openAgentSettings={openAgentSettings} openDetailSection={openDetailSection} publishAction={publishAction} />} onBack={returnFromWorkspace} onOpenDiscussion={() => { if (selectedChange) void openChangeChatWorkspace(selectedChange); }} onOpenDetail={() => setWorkspaceView("detail")} onOpenPreview={openPreview} onOpenSession={openRailSession} onArchive={(session) => { void archiveSelectedAgentSession(session).then((closed) => { if (closed) returnFromWorkspace(session.sessionSpace ?? undefined); }); }} />;
  }

  function renderChatRail() {
    return <ProjectSessionRail
      projectId={selectedProject!.id} activeSpace={activeSessionSpace} behaviorSpace={behaviorPanel} sessions={agentSessions} evidenceReviewBySessionId={reviews} initializedSessions={initializedAgentSessions} behaviorSessions={behaviorSessions}
      selectedChangeId={selectedChangeId} connectedSessionId={connectedSessionId} viewedSubagentId={viewedSubagent?.id} selectSubagent={openSubagent} completionReminders={completionReminders} permissionCounts={permissionCounts} changeOrder={chatRailChangeOrder} sessionOrder={chatRailSessionOrder} collapsedChanges={collapsedChatRailChanges} expandedChanges={expandedChatRailChanges} t={t}
      identityColors={identityColors} linkedChangeId={linkedChangeId} onLinkChange={setLinkedChangeId}
      intentReady={(scene) => draftAvailable(scene)}
      agentConfigurationRequired={!agentConfigurationAvailable} onConfigureAgent={() => openAgentSettings()}
      openPendingOverallSession={(space) => { sessionActions.openPendingSession({ sessionSpace: space, subject: null, trigger: space === "settings" ? "settingsNewSession" : "guideNewSession" }); }}
      openPendingBehaviorSession={sessionActions.openNewSessionFromClick}
      openNewSession={sessionActions.openNewSessionFromClick} selectBehaviorSession={(session) => { setViewedSubagentId(null); selectBehaviorSession(session); }}
      selectOverallSession={(_space, sessionId) => { setViewedSubagentId(null); setSelectedChangeId(null); setSessionActivationError(null); model.conversation.setChatStartError(null); setChatSurface({ kind: "established", sessionId }); setWorkspaceView("chat"); }}
      selectProjectSession={(sessionId, legacy) => { setViewedSubagentId(null); const session = initializedAgentSessions.find((item) => item.id === sessionId); if (legacy && session) { selectBehaviorSession(session); return; } setSessionActivationError(null); model.conversation.setChatStartError(null); setChatSurface({ kind: "established", sessionId }); setSelectedChangeId(null); setWorkspaceView("chat"); }}
      selectRailChange={selectRailChange} selectRailSession={openRailSession} onOpenBlocker={openChangeBlocker} toggleCollapsed={(changeId, collapsed) => setCollapsedChatRailChanges((current) => ({ ...current, [changeId]: !collapsed }))} toggleExpanded={(changeId, expanded) => setExpandedChatRailChanges((current) => ({ ...current, [changeId]: !expanded }))}
      startChangeDrag={(event, changeId) => startChatRailDrag(event, { kind: "change", id: changeId })} startSessionDrag={(event, changeId, sessionId) => { event.stopPropagation(); startChatRailDrag(event, { kind: "session", id: sessionId, changeId }); }} enterChangeDrag={moveRailChange} enterSessionDrag={moveRailSession} dropChange={dropRailChange} dropSession={dropRailSession} endDrag={() => { chatRailDrag.current = null; }}
      startNewSessionPointer={startNewSessionPointer} moveNewSessionPointer={moveNewSessionPointer} finishNewSessionPointer={finishNewSessionPointer} cancelNewSessionPointer={cancelNewSessionPointer}
    />;
  }

  function renderProjectEntryGate() {
    return <ProjectIntakeDialog key={pendingPath ?? "none"} pendingPath={pendingPath} pendingRebindProjectId={pendingRebindProjectId}
      registering={registering} pendingIntakePlan={pendingIntakePlan} error={registryError ?? error} t={t}
      onCancel={() => { setPendingPath(null); setPendingRebindProjectId(null); }}
      onConfirm={schema => { void confirmManagement(schema); }} />;
  }

  function renderBehaviorContent() {
    if (!behaviorPanel) return null;
    return <BehaviorWorkspace
      panel={behaviorPanel} specs={openSpec?.entries ?? null} principles={principles} principleEditorKey={principleEditorKey}
      readState={behaviorPanel === "principles" ? model.project.principlesRead : model.project.openSpecRead}
      documents={model.project.openSpecDocuments}
      onReadDocument={model.project.readOpenSpecDocument}
      onRetryDocument={model.project.retryOpenSpecDocument}
      principleEditField={principleEditField} principleTitleDraft={principleTitleDraft}
      principleContentDraft={principleContentDraft} principleScope={principleScopeTab}
      principleApplicationDraft={principleApplicationDraft} savingPrinciple={savingPrinciple}
      deletingPrincipleKey={deletingPrincipleKey} onProposeChange={openNewChangeProposal}
      onOpenPrinciple={openPrincipleEditor} onClosePrinciple={closePrincipleEditor}
      onEditPrincipleField={editPrincipleField} onCancelPrincipleEdit={cancelPrincipleEdit}
      onSavePrinciple={savePrinciple} onReclassifyPrinciple={reclassifyPrinciple}
      onRemovePrinciple={removePrinciple}
      onPrincipleScopeChange={setPrincipleScopeTab} onPrincipleTitleChange={setPrincipleTitleDraft}
      onPrincipleContentChange={setPrincipleContentDraft} onPrincipleApplicationChange={setPrincipleApplicationDraft}
      onDeletingPrincipleChange={setDeletingPrincipleKey} t={t}
    />;
  }

  function openNewChangeProposal(title: string, specKeys: string[] = [], principleKeys: string[] = []) {
    navigatePage({ space: "changes" });
    openChangeProposal(title, specKeys, principleKeys);
  }

  function renderBehaviorHeaderActions() {
    if (behaviorPanel === "specs") return <ActionButton purpose="entry" onClick={() => openNewChangeProposal(t.proposeNewSpec)}>{t.proposeNewSpec}</ActionButton>;
    if (behaviorPanel === "principles") return <><IconButton purpose="assist" label={t.createPrincipleWithChat} onClick={() => sessionActions.openPendingBehaviorSession(null, "createPrinciple")} disabled={!draftAvailable("principlesNewSession")}><CreateWithChatIcon size={16} aria-hidden="true" /></IconButton><ActionButton purpose="entry" onClick={() => openPrincipleEditor(null)} disabled={principleEditorKey === "new"}><AddIcon size={15} aria-hidden="true" />{t.addPrinciple}</ActionButton></>;
    return null;
  }

  function renderInlineSaveActions() {
    return <EditDecisionGroup className="draft-inline-actions edit-decision-group--inline" confirmLabel={savingChange ? t.savingDraft : t.saveDraft} cancelLabel={t.cancel} onConfirm={() => void saveDraftSection()} onCancel={closeDraftSectionEditor} confirmDisabled={draftEditSection === "title" && !newChangeTitle.trim()} busy={savingChange} />;
  }

  function canEditDraft(change: Change) {
    return capabilityIsAllowed(changeRuntimeById[change.id]?.capabilities.editDraft ?? { status: "notApplicable" });
  }

  function renderDraftEditButton(change: Change, section: NonNullable<typeof draftEditSection>) {
    if (!canEditDraft(change)) return null;
    if (draftEditSection === section) return renderInlineSaveActions();
    return <IconButton purpose="assist" label={t.editSection} onClick={() => openDraftSectionEditor(change, section)}><EditIcon size={14} aria-hidden="true" /></IconButton>;
  }

  function renderRequirements(change: Change) {
    return <section className="detail-section detail-section--requirements">
      {canEditDraft(change) && <DraftVisualResultEntry change={change} editor={draftVisualResultEditor} busy={savingChange} t={t} />}
      {selectedRequirements.length > 0 && <ol className="requirement-proof-list">{selectedRequirements.map((requirement, index) => <li className="requirement-proof" key={requirement.id}>
        <details>
          <DisclosureSummary>
            <span className="requirement-proof__index">{String(index + 1).padStart(2, "0")}</span>
            <div className="requirement-proof__copy"><MarkdownView preserveSource className="requirement-proof__content" content={requirement.content} /></div>
            {canEditDraft(change) && requirement.kind === "visualResult" && <IconButton purpose="destructive" label={t.removeRequirement} onClick={(event) => { event.preventDefault(); void projectActions.removeDraftRequirement(change, requirement.id); }}><DeleteIcon size={13} /></IconButton>}
          </DisclosureSummary>
          <div className="requirement-proof__body">
            {requirement.scenarios.map((scenario, scenarioIndex) => <MarkdownView preserveSource className="requirement-proof__scenario" content={scenario} key={`${requirement.id}:scenario:${scenarioIndex}`} />)}
          </div>
        </details>
      </li>)}</ol>}
    </section>;
  }

  function renderContextChangeActions(change: Change) {
    if (!canEditDraft(change)) return null;
    const save = () => {
      const submitted = contextEdit.current;
      void projectActions.saveContextChanges(change, submitted.ids).then(() => {
        const current = contextEdit.current;
        if (current.projectId === submitted.projectId && current.changeId === submitted.changeId && current.ids === submitted.ids)
          setEditingContextChangeId(null);
      }).catch(() => undefined);
    };
    return editingContextChangeId === change.id
      ? <EditDecisionGroup className="edit-decision-group--inline" confirmLabel={savingChange ? t.savingDraft : t.save} cancelLabel={t.cancel} onConfirm={save} onCancel={() => setEditingContextChangeId(null)} busy={savingChange} />
      : <IconButton purpose="assist" label={t.edit} onClick={() => { setEditingContextChangeId(change.id); setEditingContextIds([...change.contextChangeIds]); }}><EditIcon size={14} aria-hidden="true" /></IconButton>;
  }

  function renderContextChanges(change: Change) {
    const editing = editingContextChangeId === change.id;
    return editing ? <ChangeContextChoices projectId={change.projectId} t={t} ownerId={change.id} selectedIds={editingContextIds} emptyLabel={t.contextChangesEmpty} onChange={setEditingContextIds} /> : <ChangeContextNames projectId={change.projectId} ids={change.contextChangeIds} t={t} />;
  }

  function renderDefinition(change: Change) {
    const latestStartup = change.stage === "Draft" ? actionExecutions
      .filter(action => action.changeId === change.id && action.kind === "approveAndRun")
      .sort((a, b) => b.startedAtMs - a.startedAtMs)[0] : undefined;
    const previousCheck = draftOpenSpecReceipt(latestStartup?.resultSummary);
    return <>{previousCheck && <DraftOpenSpecCheck check={previousCheck} t={t} historical />}<ChangeDefinitionSection change={change} locale={locale} t={t} editable={canEditDraft(change)} readOnly={!model.project.selectedDetail}
      operations={actionExecutions}
      previewEnabled={previewEnabled}
      runtimeSelectionEditable={capabilityIsAllowed(changeRuntimeById[change.id]?.capabilities.editRuntimeSelection ?? { status: "notApplicable" })}
      description={{ editing: draftEditSection === "description", value: newChangeDescription, onChange: setNewChangeDescription, actions: renderDraftEditButton(change, "description") }}
      target={{ editing: draftEditSection === "targetRef", value: newChangeDestinationRef || targetRef, onChange: setNewChangeDestinationRef,
        actions: renderDraftEditButton(change, "targetRef"), defaultRef: targetRef, options: targetRefOptions }}
      principles={{ items: principles, read: change.stage === "Draft" ? model.project.principlesRead : undefined, saving: savingChange, onChange: (keys) => { void projectActions.saveDraftPrincipleKeys(change, keys); } }}
      context={{ actions: renderContextChangeActions(change), content: renderContextChanges(change) }}
      refine={{ disabled: !intentAvailable("refinePlan") || !model.project.selectedDetail,
        onRequest: (direction) => { void sessionActions.refineChangePlan(change, (key, content) => setChatComposerDrafts((current) => ({ ...current, [key]: content })), direction); } }}
      servicesRevision={serviceAssistantRevision} onServicesChanged={() => { void lifecycleActions.refreshExecutionReadiness(); }} /></>;
  }

  function renderDetailActions(change: Change) {
    const runtime = changeRuntimeById[change.id] ?? null;
    const cleanup = change.stage === "Cancelled" ? model.project.selectedDetail?.cleanupProgress : null;
    const remainingWorkspaceFailure = cleanup?.workspaceCleanup?.remainingFailure;
    return <>{remainingWorkspaceFailure && cleanup && <ActionButton purpose="assist" onClick={() => setChangeDeleteConfirmation({
      change, status: "deleted", remainingWorkspaceFailure,
      originalCleanup: { expectedRevision: cleanup.expectedRevision, kind: cleanup.kind },
    })}>{locale === "en-US" ? "Resume cleanup" : "继续回收"}</ActionButton>}<ChangeLifecycleActions
      change={change}
      runtime={runtime}
      locale={locale}
      t={t}
      draftRunnable={draftApproveAndRunEligible(change)}
      deleting={deletingChangeId === change.id}
      pendingOperation={changeLifecycleOperationFor(pendingChangeOperations, change.id)}
      onDelete={() => void deleteSelectedChange(change)}
      creatingDraft={projectActions.creatingDraftFromPlan}
      {...(model.project.selectedDetail && (!model.project.selectedDetail.cleanupProgress || Boolean(remainingWorkspaceFailure)) && !changeDeleteConfirmation
        ? { onCreateDraft: () => void projectActions.createDraftFromPlan(change, draft => {
          const current = workspaceOwner.read(change.projectId);
          if (current.route.view === "detail" && current.selectedChangeId === change.id) openDetailSection(draft);
        }) } : {})}
      onStart={() => publishAction({ key: "approveAndRun", change })}
      onRecoverStartup={() => void lifecycleActions.recoverStartupFor(change)}
      {...(draftAvailable("changeNewSession") ? { onNewSession: () => openChangeSession(change) } : {})}
      onRework={() => openReworkDialog(change)}
      runningControls={change.stage === "Running" && <WorkRoundHeaderControls locale={locale} t={t}
        onPlay={commandId => lifecycleActions.playRunningChangeFor(change, runtime, true, commandId)} />}
    /></>;
  }

  function selectSettingsSection(section: SettingsSection) {
    setSettingsSection(section);
  }

  function renderPreviewDetail() {
    if (!selectedAttempt) return null;
    return <ManagedExecutionPreview visible={workspaceView === "preview"} projectId={selectedProject!.id} changeId={selectedChange!.id} services={selectedAttemptServices} selected={selectedAttemptService}
      locale={locale} t={t} captures={model.project.selectedAttemptCaptures} previewActivityKnown={previewActivityKnown} previewTakeoverPending={previewTakeoverPending}
      busy={capturingPreview} presenting={presentingTauriPreview}
      onService={setSelectedPreviewServiceId} onRefresh={() => { void refreshSelectedAttemptService(); }}
      onCapture={() => publishAction({ key: "previewCapture" })}
      onOpenPreviewSettings={() => navigatePage({ space: "settings", section: "preview" })}
      onPresent={() => { if (!selectedAttemptService) return; setPresentingTauriPreview(true); void presentAttemptPreview(selectedAttemptService.projectId, selectedAttemptService.attemptId, selectedAttemptService.serviceId).catch(() => undefined).finally(() => setPresentingTauriPreview(false)); }}
      onDeleteCapture={(id) => void removePreviewCapture(id)} />;
  }

  const verificationChange = selectedChange;
  const verificationOpen = workspaceView === "detail" && verificationChange?.attemptId != null;
  const verificationVisible = verificationOpen && model.project.selectedDetail !== null && verificationChange !== null && verificationChange.stage !== "Draft"
    && (detailViewStates[verificationChange.id]?.activeTab ?? initialChangeDetailTab(verificationChange.stage)) === "requirements";
  const verificationRead = useChangeVerification(verificationChange, verificationOpen, verificationVisible);

  function renderWorkspaceContent() {
    if (workspaceView === "chat" && !selectedChange) return renderChatConversation();
    if (workspaceView === "creation" && activeSessionSpace === "changes") return <CreateChangeDrawer projectId={selectedProject!.id}
      draft={changeCreationDraft}
      actions={{
        setTitle: (value) => patchChangeCreationDraft({ title: value }),
        setDescription: (value) => patchChangeCreationDraft({ description: value }),
        setDestinationRef: (value) => patchChangeCreationDraft({ destinationRef: value }),
        setPrincipleKeys: (value) => patchChangeCreationDraft({ principleKeys: value }),
        setSelectedServiceIds: (value) => patchChangeCreationDraft({ selectedServiceIds: value }),
        setContextChangeIds: (value) => patchChangeCreationDraft({ contextChangeIds: value }),
      }}
      principles={principles} principlesRead={model.project.principlesRead} targetRefs={targetRefOptions} defaultTargetRef={targetRef} saving={savingChange} t={t}
      onCancel={resetChangeEditor} onCreate={() => void saveChange()} />;
    if (!selectedChange) return selectedChangeId && (workspaceView === "detail" || workspaceView === "preview") ? <div className="detail-workspace">
      <header className="detail-workspace__header workspace-page-header"><WorkspaceBack t={t} onBack={() => returnFromWorkspace()} /><h2>{t.loading}</h2></header>
      {model.project.unsupportedContentFormat ? <p className="muted" role="status">{locale === "zh-CN" ? "不支持的内容格式" : "Unsupported content format"}</p> : detailReadFeedback ?? <LoadingState label={t.loading} />}
    </div> : null;
    const canOpenChat = initializedAgentSessions.some((session) => sessionChangeId(session) === selectedChange.id && session.status !== "archived") || draftAvailable("changeNewSession");
    const workspaceTabs = (active: "detail" | "chat" | "preview") => <ChangeWorkspaceTabs
      active={active}
      change={selectedChange}
      canOpenChat={canOpenChat}
      t={t}
      onOpenDetail={() => setWorkspaceView("detail")}
      onOpenChat={() => openChangeChatWorkspace(selectedChange)}
      onOpenPreview={openPreview}
    />;
    if (!["detail", "preview", "chat"].includes(workspaceView)) return null;
    const proof = verificationRead.value;
    const verificationFailure = verificationRead.error
      ? <><ErrorProjection compact error={verificationRead.error} fallback={t.unknownError} /><ActionButton purpose="assist" onClick={verificationRead.retry}>{t.retry}</ActionButton></>
      : null;
    const verification = selectedChange.stage !== "Draft" && selectedAttempt && model.project.selectedDetail
      ? proof
        ? <>
          {verificationFailure}
          {verificationRead.diagnostic != null && <ErrorProjection compact error={verificationRead.diagnostic} fallback={t.unknownError} />}
          <ChangeVerification
            locale={locale} change={selectedChange} t={t}
            bindingStates={proof.bindings} requirementEvidence={proof.requirementEvidence}
            recordedReview={proof.recordedReview === true}
            requirements={selectedRequirements} evidence={proof.evidence} evidenceBindings={proof.evidenceBindings}
            requestedRequirement={reviewRequirementTarget && selectedProject && reviewRequirementTarget.projectId === selectedProject.id && reviewRequirementTarget.changeId === selectedChange.id ? reviewRequirementTarget : null}
            evidenceKindLabel={evidenceKindLabel} onViewEvidence={setEvidenceDialog}
            onReworkReview={reworkChangeFor} />
        </>
        : verificationFailure ?? <LoadingState label={t.loading} />
      : renderRequirements(selectedChange);
    const detailViewKey = selectedChange.id;
    const detailViewState = detailViewStates[detailViewKey] ?? { activeTab: initialChangeDetailTab(selectedChange.stage), scrollTop: 0 };
    const runtimePanel = <ChangeRuntimePanel change={selectedChange} runtime={model.project.selectedDetail}
      active={workspaceView === "detail" && detailViewState.activeTab === "runtime"}
      blockerTarget={blockerTarget?.projectId === selectedChange.projectId && blockerTarget.changeId === selectedChange.id ? blockerTarget : null}
      services={previewEnabled ? selectedAttemptServices : []} workspacePath={changeRuntimeById[selectedChange.id]?.workspacePath ?? null}
      revealingWorkspace={revealingWorktree} onOpenWorkspace={() => void openAttemptWorktree()} t={t} locale={locale} />;
    return <ChangeWorkspaceSurface key={selectedChange.id} view={workspaceView as "detail" | "chat" | "preview"} workRound={{ projectId: selectedChange.projectId, changeId: selectedChange.id, revision: selectedChange.revision, stage: selectedChange.stage }} header={
      <header className="detail-workspace__header workspace-page-header"><WorkspaceBack t={t} onBack={() => returnFromWorkspace()} /><div className="detail-workspace__heading">{selectedChange.stage === "Draft" && draftEditSection === "title" ? <div className="detail-title-editor"><input autoFocus value={newChangeTitle} onChange={(event) => setNewChangeTitle(event.target.value)} onKeyDown={(event) => { if (event.nativeEvent.isComposing) return; if (event.key === "Enter") { event.preventDefault(); void saveDraftSection(); } else if (event.key === "Escape") { event.preventDefault(); closeDraftSectionEditor(); } }} aria-label={t.changeTitle} />{renderDraftEditButton(selectedChange, "title")}</div> : <div className="detail-title-row">{workspaceView !== "detail" && model.project.selectedDetail && <ChangeStateMark state={model.project.selectedDetail.state} label={selectedChange.stage} attentionLabel={t.changeNeedsAttention} />}<h2 className="workspace-entity-title" title={selectedChange.title}>{selectedChange.title}</h2>{renderDraftEditButton(selectedChange, "title")}</div>}</div><div className="detail-workspace__header-actions">{renderDetailActions(selectedChange)}</div>{workspaceTabs(workspaceView as "detail" | "chat" | "preview")}</header>} stages={
      <ChangeStageTrack stage={selectedChange.stage} stageLabel={changeStageLabel} stageTime={(stage) => <ChangeTimes change={selectedChange} stage={stage} mode="detail" />} />} detail={<ChangeDetailWorkspace
          key={selectedChange.id}
          changeId={selectedChange.id}
          stage={selectedChange.stage}
          summary={<ChangeDetailStatus change={selectedChange} proof={proof} runtime={model.project.selectedDetail} locale={locale} onNavigate={(tab) => openDetailSection(selectedChange, tab)} />}
          sections={orderChangeDetailSections<DetailSection>(selectedChange.stage, [
            { id: "definition", label: locale === "zh-CN" ? "定义" : "Definition", content: renderDefinition(selectedChange) },
            { id: "requirements", label: t.requirements, content: <><AcceptanceSummary runtime={model.project.selectedDetail} actions={actionExecutions} pending={Object.values(model.acceptance.pendingAcceptCommands).filter(command => command.changeId === selectedChange.id)} t={t} onViewDetails={setAcceptInspection} /><ChangeCodeReviewSummary change={selectedChange} />{verification}</> },
            { id: "runtime", label: t.environmentTitle, content: runtimePanel },
            { id: "history", label: locale === "zh-CN" ? "记录" : "History", content: <ExecutionDecisions change={selectedChange} locale={locale} onOpenSession={sessionId => { setChatSurface({ kind: "established", sessionId }); setWorkspaceView("chat"); }} active={workspaceView === "detail" && detailViewState.activeTab === "history"} onInspectAction={executionId => setAcceptInspection({ projectId: selectedChange.projectId, changeId: selectedChange.id, commandId: "", executionId })} /> },
          ] satisfies DetailSection[])}
          tabLabels={{ definition: locale === "zh-CN" ? "定义" : "Definition", requirements: locale === "zh-CN" ? "需求与验收" : "Requirements & review", runtime: locale === "zh-CN" ? "运行" : "Runtime", history: locale === "zh-CN" ? "记录" : "History" }}
          labels={{ stageBook: t.detailStageBook, sections: t.detailSections }}
          viewState={detailViewState}
          onViewStateChange={(state) => setDetailViewStates((current) => ({ ...current, [detailViewKey]: state }))}
        />} discussion={renderChatConversation(true)} preview={previewEnabled && <div className="change-preview-workspace">

          <main className="change-preview-workspace__body">{renderPreviewDetail() ?? <p className="muted">{locale === "zh-CN" ? "当前尚无可展示的预览。运行与验收信息可在详情中查看。" : "No preview is available. Runtime and review information is in Details."}</p>}</main>
        </div>} />;
  }

  function openDetailSection(change: { id: string; stage?: Change["stage"] }, activeTab?: ChangeDetailTabId) {
    setSelectedChangeId(change.id);
    setDetailViewStates((current) => ({ ...current, [change.id]: { activeTab: activeTab ?? initialChangeDetailTab(change.stage ?? "Draft", current[change.id]?.activeTab), scrollTop: 0 } }));
    setWorkspaceView("detail");
  }

  const openReworkDialog = reworkReview.open;

  function renderBoardOverlays() {
    if (!selectedProject) return null;
    return <>
      {previewAgentBlockOpen && <Dialog className="preview-agent-block-dialog"><div className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="preview-agent-block-title"><h2 id="preview-agent-block-title">{t.previewAgentOperating}</h2><p className="muted">{t.previewAgentControlBlocked}</p><ActionGroup className="confirmation-actions" secondary={<ActionButton purpose="assist" onClick={() => setPreviewAgentBlockOpen(false)}>{t.close}</ActionButton>} primary={activeAgentTurn && <ActionButton purpose="destructive" onClick={() => { setPreviewAgentBlockOpen(false); void stopCurrentAgentTurn(); }}>{t.stopChange}</ActionButton>} /></div></Dialog>}
      {cardPreparation.block && <CardActionBlockedDialog block={cardPreparation.block} t={t} locale={locale} onClose={cardPreparation.dismissBlock}
        onOpenDefinition={() => { if (cardPreparation.block) openDetailSection(cardPreparation.block.change, "definition"); cardPreparation.dismissBlock(); }}
        onOpenSettings={() => { cardPreparation.dismissBlock(); navigatePage({ space: "settings", section: "preview" }); }} />}
      {newSessionDragLine && <svg className="new-session-drag-line" aria-hidden="true"><line x1={newSessionDragLine.startX} y1={newSessionDragLine.startY} x2={newSessionDragLine.endX} y2={newSessionDragLine.endY} /><circle cx={newSessionDragLine.startX} cy={newSessionDragLine.startY} r="3" /><circle className={newSessionDragLine.targetChangeId ? "new-session-drag-line__target" : ""} cx={newSessionDragLine.endX} cy={newSessionDragLine.endY} r={newSessionDragLine.targetChangeId ? "5" : "3"} /></svg>}
      {evidenceDialog && <EvidenceOriginalDialog key={evidenceDialog.id} record={evidenceDialog} t={t} onClose={() => setEvidenceDialog(null)} />}
    </>;
  }

  const settingsWorkspace = <ProjectEntrySettings open={settingsOpen} section={settingsSection}
    previewEnabled={previewEnabled} model={model} agentActions={agentActions}
    lifecycleActions={lifecycleActions} projectActions={projectActions}
    agentSettingsTarget={agentSettingsTarget} serviceAssistantRevision={serviceAssistantRevision}
    onSectionChange={selectSettingsSection} />;

  return (
    <AgentIntentPreviewContext.Provider value={{ projection: model.application.intentState.projection, locale, metadata: model.application.agentMetadata }}>
    <AcceptInteractionProvider t={t} desktop={desktop} projectId={selectedProject?.id ?? null}
      operations={pendingChangeOperations}
      executionFor={target => { const execution = changeRuntimeById[target.id]?.acceptExecution; return execution?.projectId === target.projectId && execution.changeId === target.id ? execution : null; }}
      observationPhaseFor={target => {
        if (Object.values(model.acceptance.pendingAcceptCommands).some(command => command.projectId === target.projectId && command.changeId === target.id)) return "commandPending";
        const scope = model.project.projectScope;
        const read = scope.projectId === target.projectId ? scope.store.getState().details[target.id] : undefined;
        const revision = read?.requiredRevision ?? read?.value?.change.revision;
        if (revision != null && revision !== target.revision) return "otherBasis";
        const runtime = changeRuntimeById[target.id];
        if (runtime?.acceptExecution) return `execution:${runtime.acceptExecution.executionId}`;
        if (runtime?.state.stage === "done" || runtime?.state.stage === "cancelled") return runtime.state.stage;
        const progress = model.project.projectScope.store.getState().details[target.id]?.value?.acceptProgress;
        if (progress?.done) return `done:${progress.commandId}`;
        return "qualification";
      }}
      begin={lifecycleActions.beginChangeOperation} finish={lifecycleActions.finishChangeOperation}
      canRework={(target, preflight) => target.projectId === selectedProject?.id
        && preflight.operation === "accept" && preflight.candidateBasis !== null
        && preflight.revision === target.revision}
      rework={target => {
        const origin = workspaceOwner.read(target.projectId).route;
        const isCurrent = () => model.project.selectedProjectIdRef.current === target.projectId && workspaceOwner.read(target.projectId).route === origin;
        void readChangeProjection(target.projectId, target.id).then(result => {
          if (!isCurrent()) return;
          if (!("unsupportedContentFormat" in result) && result.change.revision === target.revision
            && capabilityIsAllowed(result.capabilities.rework)) openReworkDialog(result.change);
          else setError(blockedAction(ERROR_CODES.changeStaleRevision, t.unknownError));
        }).catch(reason => { if (isCurrent()) setError(toAppResponseError(reason, t.unknownError)); });
      }}
      dispatch={(change, preflight, preparationId) => dispatchAction({ key: "acceptChange", change, preflight, ...(preparationId ? { preparationId } : {}) })}>
    <AcceptScopeBoundary scope={JSON.stringify([selectedProject?.id, workspaceView, selectedChangeId, activeSessionSpace])} />
    <div className={`projects-shell${selectedProject ? " projects-shell--workspace" : " projects-shell--library"}`}>
      {executionUnreadyComponents && <ExecutionUnreadyDialog components={executionUnreadyComponents.components} checks={executionUnreadyComponents.checks} failure={executionUnreadyComponents.failure} t={t}
        onOpenDefinition={() => { setExecutionUnreadyComponents(null); if (selectedChange) openDetailSection(selectedChange, "definition"); }}
        onClose={() => setExecutionUnreadyComponents(null)} onOpenSettings={() => { setExecutionUnreadyComponents(null); navigatePage({ space: "settings", section: "preview" }); }} />}
      {aboutOpen && <Dialog className="about-dialog">
        <div className="about-dialog__card" role="dialog" aria-modal="true" aria-labelledby="about-title">
          <DialogCloseButton label={t.close} onClick={() => setAboutOpen(false)} />
          <p className="eyebrow">{t.about}</p>
          <h2 id="about-title">{t.aboutTitle}</h2>
          <p className="muted">{t.aboutDescription}</p>
        </div>
      </Dialog>}
      {removalProject && (removing ? <ProgressDialog title={t.removeManagement} closeLabel={t.close} dismissible={false}
        busy status={t.removing} onClose={() => {}}><code className="project-management-dialog__path">{removalProject.sourcePath}</code></ProgressDialog>
        : <Dialog className="project-remove-dialog"><div className="confirmation-card project-management-dialog__card" role="dialog" aria-modal="true" aria-labelledby="project-remove-title"><h2 id="project-remove-title">{t.removeManagement}</h2><code className="project-management-dialog__path">{removalProject.sourcePath}</code><p className="project-management-dialog__description">{t.removeManagementDescription}</p><ErrorProjection error={registryError ?? error} fallback={t.unknownError} title={t.errorTitle} /><ActionGroup className="confirmation-actions" secondary={<ActionButton purpose="assist" onClick={() => { setRemovalProject(null); setError(null); }} disabled={removing}>{t.cancel}</ActionButton>} primary={<ActionButton purpose="destructive" onClick={() => void confirmRemoveManagement()} disabled={removing}>{removing ? t.removing : t.confirmRemoveManagement}</ActionButton>} /></div></Dialog>)}
      {projectActions.branchConfirmation && <Dialog className="branch-confirm-dialog"><div className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="branch-confirm-title"><h2 id="branch-confirm-title">{t.confirmBranchChange}</h2><p>{projectActions.branchConfirmation.from ?? "HEAD"} → {projectActions.branchConfirmation.to ?? "HEAD"}</p><p className="muted">{t.branchChangeImpact}</p><ActionGroup className="confirmation-actions" secondary={<ActionButton autoFocus purpose="assist" onClick={projectActions.cancelBranchConfirmation} disabled={savingChange}>{t.cancel}</ActionButton>} primary={<ActionButton purpose="destructive" onClick={() => void saveDraftSection(true)} disabled={savingChange}>{savingChange ? t.savingDraft : t.confirmBranchChange}</ActionButton>} /></div></Dialog>}
      {lifecycleActions.approveAndRunDialog}
      {changeDeleteConfirmation && <ObservedChangeDeletionDialog state={changeDeleteConfirmation} t={t} english={locale === "en-US"} onClose={() => setChangeDeleteConfirmation(null)} onConfirm={() => void deleteSelectedChange(changeDeleteConfirmation.change, true, changeDeleteConfirmation.originalCleanup)} />}
      <ActionExecutionDialog projectId={selectedProject?.id ?? null} executions={actionExecutions} locale={locale}
        inspection={acceptInspection?.projectId === selectedProject?.id && acceptInspection?.changeId === selectedChangeId ? acceptInspection : null}
        onCloseInspection={() => setAcceptInspection(null)}
        acceptObservations={model.acceptance.acceptObservations}
        onForceAccept={async observation => {
          const { projectId, changeId } = observation.progress;
          const summary = await getChangeNavigationSummary(projectId, changeId);
          if (model.project.selectedProjectIdRef.current !== projectId) return;
          if (summary.id !== changeId || summary.projectId !== projectId) throw blockedAction(ERROR_CODES.changeStaleRevision, t.acceptBasisChanged);
          await model.acceptance.forceAcceptRemaining(observation, summary, t.acceptBasisChanged);
        }}
        pendingAcceptCommands={Object.values(model.acceptance.pendingAcceptCommands).filter(command => command.projectId === selectedProject?.id)}
        onRefreshAccept={model.acceptance.refreshPendingAccept}
        acceptRequestFor={commandId => model.acceptance.acceptedRequestByCommand[commandId]}
        acceptExecutionFor={commandId => Object.values(changeRuntimeById).map(runtime => runtime.acceptExecution).find(execution => execution?.commandId === commandId) ?? null}
        renderAcceptRecovery={(projectId, changeId, executionId, commandId) => <AcceptRecoveryAction projectId={projectId} changeId={changeId} executionId={executionId} commandId={commandId} t={t} />}
        onOpenChange={(changeId) => openDetailSection({ id: changeId }, "definition")}
        onOpenDiagnostics={(executionId) => { setDiagnosticsExecutionId(executionId); setDiagnosticsOpen(true); }} />
      {reworkReview.target && <ReworkReviewDialog target={reworkReview.target} t={t} onClose={reworkReview.close} onRework={async change => {
        const target = reworkReview.target;
        if (!target || !reworkReview.isCurrent(target)) return;
        if (workspaceView === "board") await resumeChangeFor(change, "rework", problem => {
          if (reworkReview.isCurrent(target)) cardPreparation.showBlock(change, "rework", problem);
        });
        else await reworkChangeFor(change);
      }} />}
      <DiagnosticsDialog open={diagnosticsOpen} onClose={() => { setDiagnosticsOpen(false); setDiagnosticsExecutionId(null); }} locale={locale} error={diagnosticsExecutionId ? null : changeViewError ?? error} project={selectedProject} executions={actionExecutions} executionId={diagnosticsExecutionId} />
      {renderProjectEntryGate()}

      {!selectedProject ? <ProjectLibrary projects={projects} loading={loading} addDisabled={!desktop || registering} t={t} startupDiagnostics={startupDiagnostics} permissionAttention={permissionAttention} desktopMissing={!desktop} registryError={pendingPath || removalProject ? null : registryError ?? error} onAddProject={chooseFolder} onSelectProject={(project) => { void selectProject(project); }} onRemoveProject={(project) => { setError(null); setRemovalProject(project); }} /> : <WorkspaceErrorBoundary key={selectedProject.id} title={t.workspaceErrorTitle} description={t.workspaceErrorDescription} retryLabel={t.retry}><EvidenceReviewScope projectId={selectedProject.id} changeId={selectedChangeId} revision={model.project.latestProjectionRevision.current} locale={locale} canNavigateRequirement={(changeId, requirementKey) => selectedChange?.projectId === selectedProject.id && selectedChange.id === changeId && selectedRequirements.some(requirement => requirement.id === requirementKey)} onNavigateRequirement={(changeId, requirementKey) => { if (selectedChange?.projectId === selectedProject.id && selectedChange.id === changeId) { setReviewRequirementTarget({ projectId: selectedProject.id, changeId, requirementKey }); openDetailSection(selectedChange, "requirements"); } }}><ProjectBoard
        locale={locale}
        key={`${selectedProject.id}:${openingIdentity?.attempt ?? 0}`}
        project={selectedProject}
        loadingChanges={loadingChanges}
        selectedChangeId={selectedChangeId}
        identityColors={identityColors}
        linkedChangeId={linkedChangeId}
        onLinkChange={setLinkedChangeId}
        changeStageLabel={changeStageLabel}
        onSelectChange={setSelectedChangeId}
        pendingChangeOperations={{ ...pendingChangeOperations, ...cardPreparation.pending }}
        isDraftRunnable={draftApproveAndRunEligible}
        onAdvanceDraft={(change) => { void cardPreparation.prepare(change, "approveAndRun", (value, stillNeeded, feedback) =>
          lifecycleActions.startBoardDraft(value, stillNeeded, feedback, resolveApproveAndRunIntent)); }}
        onWorkRoundPlayback={(item, playing, commandId) => lifecycleActions.playBoardChange(item.change, playing, commandId,
          problem => cardPreparation.showBlock(item.change, "resume", problem))}
        onPrepareAccept={(change, run) => { void cardPreparation.prepare(change, "accept", run); }}
        onOpenChange={(change) => openDetailSection(change)}
        onOpenBlocker={(changeId, blocker) => openChangeBlocker(changeId, blocker.firstId)}
        sessionDropChangeId={newSessionDragLine?.targetChangeId ?? null}
        onCreateChange={openNewChangeEditor}
        onOpenSettings={() => { resetChangeEditor(); navigatePage({ space: "settings" }); }}
        activeSessionSpace={activeSessionSpace}
        onOpenBehavior={(panel) => { resetChangeEditor(); openBehaviorPanel(panel); }}
        onCloseBehavior={() => navigatePage({ space: "changes" })}
        behaviorPanel={behaviorPanel}
        behaviorCount={behaviorPanel === "specs" ? openSpec?.entries.length ?? null : principles?.length ?? null}
        behaviorLoading={behaviorPanel === "specs"
          ? model.project.openSpecRead.pending || (!openSpec && !model.project.openSpecRead.error)
          : model.project.principlesRead.pending || (!principles && !model.project.principlesRead.error)}
        behaviorHeaderActions={renderBehaviorHeaderActions()}
        behaviorContent={renderBehaviorContent()}
        workspaceContent={renderWorkspaceContent()}
        chatRail={renderChatRail()}
        settingsOpen={settingsOpen}
        settingsContent={settingsOpen ? settingsWorkspace : undefined}
        onInitialBoardPage={openingIdentity && selectedProject ? (stage, error) => onOpeningRead?.({ identity: openingIdentity, read: stage, error }) : undefined}
        overlays={renderBoardOverlays()}
        error={error}
        workspaceError={projectActionError ?? changeViewError ?? (!selectedChange ? error : null)}
        workspaceFeedback={selectedChange ? detailReadFeedback : null}
        t={t}
      /></EvidenceReviewScope></WorkspaceErrorBoundary>}
    </div>
    {selectedProject?.available && <FirstUseGuide project={selectedProject} model={model} agentActions={agentActions} projectActions={projectActions} />}
    </AcceptInteractionProvider>
    </AgentIntentPreviewContext.Provider>
  );
}
