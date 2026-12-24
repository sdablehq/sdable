import { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import { useProjectEntryLifecycleActions } from "./useProjectEntryLifecycleActions";
import { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { resolveAgentPermissionSelection } from "../../components/agent/resolveAgentPermissionSelection";
import { emptyChangeCreationDraft, updateChangeCreationDraft, type ChangeCreationDraft } from "./changeCreationDraft";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { AgentPermissionMode } from "../../types/session";
import { useDraftVisualResultEditor } from "./DraftVisualResultEntry";

export function useProjectEntryActions(model: ProjectEntryModel, workspaceProjectId: string) {
  const workspaceOwner = useWorkspaceOwner();
  const changeCreationDraft = useWorkspaceValue(workspaceProjectId, state => state.changeCreationDraft);
  const setChangeCreationDraft = (value: import("react").SetStateAction<ChangeCreationDraft>) => workspaceOwner.editCreationDraft(workspaceProjectId, value);
  const patchChangeCreationDraft = (patch: Partial<ChangeCreationDraft>) => {
    setChangeCreationDraft((current) => updateChangeCreationDraft(current, patch));
  };
  const resetChangeCreationDraft = () => setChangeCreationDraft(emptyChangeCreationDraft());
  const replaceChangeCreationDraft = (draft: ChangeCreationDraft) => setChangeCreationDraft(updateChangeCreationDraft(emptyChangeCreationDraft(), draft));

  const composerScopeId = model.navigation.selectedChatSessionId ?? `draft:${model.navigation.pendingSessionRequest?.instanceId ?? "pending"}`;
  const preferredAgentPermissionMode = useWorkspaceValue(workspaceProjectId, state => state.composerPermissions[composerScopeId])
    ?? workspaceOwner.readComposerPermission(workspaceProjectId, composerScopeId);
  const setPreferredAgentPermissionMode = (mode: AgentPermissionMode) => workspaceOwner.editComposerPermission(workspaceProjectId, composerScopeId, mode);
  const agentPermissionMode = resolveAgentPermissionSelection(model.application.agentMetadata.permissionModes?.[model.conversation.activeAdapterId] ?? [], preferredAgentPermissionMode);
  const getAgentPermissionMode = (identity: string, adapter: string) => resolveAgentPermissionSelection(
    model.application.agentMetadata.permissionModes?.[adapter] ?? [], workspaceOwner.readComposerPermission(workspaceProjectId, identity));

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
    principleScopeDraft: model.editors.principleScopeDraft,
    setPrincipleScopeDraft: model.editors.setPrincipleScopeDraft,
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
  const sessionActions = useProjectEntrySessionActions({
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

  return {
    changeCreationDraft, patchChangeCreationDraft, resetChangeCreationDraft,
    agentPermissionMode, setPreferredAgentPermissionMode, draftVisualResultEditor,
    agentActions, lifecycleActions, projectActions, sessionActions,
  };
}
