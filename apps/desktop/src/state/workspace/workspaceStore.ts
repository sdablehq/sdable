import type { InputBlock } from "../../types/structuredInput";
import { createStore } from "zustand/vanilla";
import { initialProjectPageRoute, navigateProjectPage, projectPageWithView, type ProjectPageDestination } from "../../features/projects/projectPageRoute";
import { emptyChangeCreationDraft, type ChangeCreationDraft } from "../../features/projects/changeCreationDraft";
import type { ChatDraft } from "../../features/projects/useAgentSessionRuntime";
import type { ChangeDetailTabId } from "../../features/projects/changeDetailPresentation";
import type { SettingsSection } from "../../features/settings/SettingsWorkspace";
import type { ProjectWorkspaceView } from "../../types/project";
import type { AgentPermissionMode, AgentSession, SessionSpace } from "../../types/session";
import type { AgentModelSelectionValue } from "../../components/agent/AgentModelSelection";
import { boardTimePreset, type BoardTimeSelection, type boardTimeRange } from "../../features/projects/boardTimeRange";
import { createDefinitionState, type DefinitionState } from "./definitionState";
import type { WorkRoundReading } from "../../features/projects/useWorkRoundReading";
import { emptyPreview, previewKey, restorePreview, savePreview, type ExperimentPreview, type PreviewStorage } from "./experimentPreview";
export type { PreviewNote } from "./experimentPreview";

export type ChatSurfaceState =
  | { kind: "closed" }
  | { kind: "draft"; draft: ChatDraft }
  | { kind: "established"; sessionId: string; subagent?: AgentSession };

export type WorkspaceProjectState = {
  preview: ExperimentPreview;
  previewSaveFailed: boolean;
  route: typeof initialProjectPageRoute;
  selectedChangeId: string | null;
  chatSurface: ChatSurfaceState;
  conversation: { changeId: string | null; previous: ChatSurfaceState } | null;
  composerDrafts: Record<string, string>;
  composerBlocks: Record<string, InputBlock[]>;
  reviewerInputs: Record<string, { text: string; version: number; pending: boolean; uncertainTurn: { id: string; version: number } | null; error: unknown | null }>;
  detailViewStates: Record<string, { activeTab: ChangeDetailTabId; scrollTop: number }>;
  changeCreationDraft: ChangeCreationDraft;
  unsavedDrafts: Record<string, boolean>;
  chatRailChangeOrder: string[];
  chatRailSessionOrder: Record<string, string[]>;
  expandedChatRailChanges: Record<string, boolean>;
  collapsedChatRailChanges: Record<string, boolean>;
  railSearch: { text: string; initialTop: number } | null;
  railScroll: Partial<Record<SessionSpace | "currentWork", number>>;
  reviewedDraftRevisions: Record<string, number>;
  previewServiceIds: Record<string, string | null>;
  identityColors: Record<string, number>;
  composerSelections: Record<string, AgentModelSelectionValue>;
  composerPermissions: Record<string, AgentPermissionMode>;
  board: { time: BoardTimeSelection };
  boardScroll: { identity: string; left: number; top: number } | null;
  queryPositions: Record<string, QueryPosition>;
  changeList: { stage?: import("../../types/change").ChangeStage | undefined; search: string; page: number; pageSize: number | null };
  changeListPosition: { key: string; top: number; changeId: string | null } | null;
};
export type QueryPosition = {
  key: string; scopeKey: string; cursor: string | null; range: ReturnType<typeof boardTimeRange>;
  cursors?: (string | null)[];
};

export type WorkspaceData = {
  selectedProjectId: string | null;
  projects: Record<string, WorkspaceProjectState>;
  definition: DefinitionState;
};

export function createWorkspaceProjectState(): WorkspaceProjectState {
  return {
    route: initialProjectPageRoute,
    selectedChangeId: null,
    chatSurface: { kind: "closed" },
    conversation: null,
    composerDrafts: {},
    composerBlocks: {},
    preview: emptyPreview(),
    previewSaveFailed: false,
    reviewerInputs: {},
    detailViewStates: {},
    changeCreationDraft: emptyChangeCreationDraft(),
    unsavedDrafts: {},
    chatRailChangeOrder: [],
    chatRailSessionOrder: {},
    expandedChatRailChanges: {},
    collapsedChatRailChanges: {},
    railSearch: null,
    railScroll: {},
    reviewedDraftRevisions: {},
    previewServiceIds: {},
    identityColors: {},
    composerSelections: {},
    composerPermissions: {},
    board: { time: boardTimePreset("7") },
    boardScroll: null,
    queryPositions: {},
    changeList: { search: "", page: 1, pageSize: null },
    changeListPosition: null,
  };
}

const emptyProject = createWorkspaceProjectState();
type Update<T> = T | ((current: T) => T);
const resolve = <T>(value: Update<T>, current: T): T => typeof value === "function" ? (value as (current: T) => T)(current) : value;

export function createWorkspaceStore(storage?: PreviewStorage) {
  const workRoundReadings = new Map<string, WorkRoundReading>();
  const store = createStore<WorkspaceData>(() => ({
    selectedProjectId: null, projects: {}, definition: createDefinitionState(),
  }));
  function read(projectId: string) { return store.getState().projects[projectId] ?? emptyProject; }
  function readComposerPermission(projectId: string, identity: string): AgentPermissionMode {
    return read(projectId).composerPermissions[identity] ?? "approveForMe";
  }
  function update(projectId: string, change: (current: WorkspaceProjectState) => WorkspaceProjectState) {
    store.setState(current => ({ projects: { ...current.projects, [projectId]: change(current.projects[projectId] ?? emptyProject) } }));
  }
  return {
    store,
    workRoundReadings,
    read,
    captureNavigation(projectId: string) {
      const initial = read(projectId);
      return () => {
        const current = read(projectId);
        return current.route === initial.route && current.selectedChangeId === initial.selectedChangeId
          && current.chatSurface === initial.chatSurface;
      };
    },
    readComposerPermission,
    selectProject(projectId: string | null) {
      if (projectId && storage && !store.getState().projects[projectId]) {
        const preview = restorePreview(storage, projectId);
        update(projectId, current => ({ ...current, preview }));
      }
      store.setState({ selectedProjectId: projectId });
    },
    navigate(projectId: string, destination: ProjectPageDestination) {
      update(projectId, current => ({
        ...current, route: navigateProjectPage(current.route, destination),
        selectedChangeId: null, chatSurface: { kind: "closed" }, conversation: null,
      }));
    },
    showConversation(projectId: string, changeId: string | null, previous: ChatSurfaceState) {
      update(projectId, current => ({
        ...current,
        conversation: { changeId, previous: current.conversation?.previous ?? previous },
      }));
    },
    closeConversation(projectId: string) {
      update(projectId, current => current.conversation
        ? { ...current, chatSurface: current.conversation.previous, conversation: null }
        : current);
    },
    selectView(projectId: string, view: Update<ProjectWorkspaceView>, space?: SessionSpace | null) {
      update(projectId, current => ({
        ...current, route: projectPageWithView(current.route, resolve(view, current.route.view), space),
        ...(current.conversation && { conversation: null, chatSurface: { kind: "closed" as const } }),
      }));
    },
    selectSettingsSection(projectId: string, section: Update<SettingsSection>) {
      update(projectId, current => ({ ...current, route: { ...current.route, settingsSection: resolve(section, current.route.settingsSection) } }));
    },
    selectChange(projectId: string, changeId: Update<string | null>) {
      update(projectId, current => ({ ...current, selectedChangeId: resolve(changeId, current.selectedChangeId) }));
    },
    selectChat(projectId: string, surface: Update<ChatSurfaceState>) {
      update(projectId, current => ({ ...current, chatSurface: resolve(surface, current.chatSurface) }));
    },
    updatePreview(projectId: string, edit: (value: ExperimentPreview) => ExperimentPreview) {
      const current = read(projectId).preview;
      const preview = edit(current);
      if (preview === current) return;
      const previewSaveFailed = !!storage && !savePreview(storage, projectId, preview);
      update(projectId, state => ({ ...state, preview, previewSaveFailed }));
    },
    clearPreview(projectId: string) {
      update(projectId, state => ({ ...state, preview: emptyPreview(), previewSaveFailed: false }));
      storage?.().removeItem(previewKey(projectId));
    },
    editComposerBlocks(projectId: string, key: string, edit: (items: InputBlock[]) => InputBlock[]) {
      update(projectId, state => {
        const composerBlocks = { ...state.composerBlocks };
        const next = edit(composerBlocks[key] ?? []);
        if (next.length) composerBlocks[key] = next;
        else delete composerBlocks[key];
        return { ...state, composerBlocks };
      });
    },
    editComposerDrafts(projectId: string, drafts: Update<WorkspaceProjectState["composerDrafts"]>) {
      update(projectId, current => ({ ...current, composerDrafts: resolve(drafts, current.composerDrafts) }));
    },
    editReviewerInput(projectId: string, sessionId: string, change: (current: WorkspaceProjectState["reviewerInputs"][string]) => WorkspaceProjectState["reviewerInputs"][string]) {
      update(projectId, current => ({ ...current, reviewerInputs: { ...current.reviewerInputs,
        [sessionId]: change(current.reviewerInputs[sessionId] ?? { text: "", version: 0, pending: false, uncertainTurn: null, error: null }) } }));
    },
    editCreationDraft(projectId: string, draft: Update<ChangeCreationDraft>) {
      update(projectId, current => ({ ...current, changeCreationDraft: resolve(draft, current.changeCreationDraft) }));
    },
    setUnsavedDraft(projectId: string, key: string, dirty: boolean) {
      store.setState(current => {
        const previous = current.projects[projectId] ?? emptyProject;
        if (Boolean(previous.unsavedDrafts[key]) === dirty) return current;
        const unsavedDrafts = { ...previous.unsavedDrafts };
        if (dirty) unsavedDrafts[key] = true;
        else delete unsavedDrafts[key];
        return { ...current, projects: { ...current.projects, [projectId]: { ...previous, unsavedDrafts } } };
      });
    },
    rememberDetailView(projectId: string, views: Update<WorkspaceProjectState["detailViewStates"]>) {
      update(projectId, current => ({ ...current, detailViewStates: resolve(views, current.detailViewStates) }));
    },
    orderRailChanges(projectId: string, order: Update<string[]>) {
      update(projectId, current => ({ ...current, chatRailChangeOrder: resolve(order, current.chatRailChangeOrder) }));
    },
    orderRailSessions(projectId: string, order: Update<Record<string, string[]>>) {
      update(projectId, current => ({ ...current, chatRailSessionOrder: resolve(order, current.chatRailSessionOrder) }));
    },
    expandRailChanges(projectId: string, expanded: Update<Record<string, boolean>>) {
      update(projectId, current => ({ ...current, expandedChatRailChanges: resolve(expanded, current.expandedChatRailChanges) }));
    },
    collapseRailChanges(projectId: string, collapsed: Update<Record<string, boolean>>) {
      update(projectId, current => ({ ...current, collapsedChatRailChanges: resolve(collapsed, current.collapsedChatRailChanges) }));
    },
    searchRail(projectId: string, railSearch: WorkspaceProjectState["railSearch"]) {
      update(projectId, current => ({ ...current, railSearch }));
    },
    rememberRailScroll(projectId: string, section: SessionSpace | "currentWork", top: number) {
      if ((read(projectId).railScroll[section] ?? 0) === top) return;
      update(projectId, current => ({ ...current, railScroll: { ...current.railScroll, [section]: top } }));
    },
    rememberReviewedDrafts(projectId: string, revisions: Update<Record<string, number>>) {
      update(projectId, current => ({ ...current, reviewedDraftRevisions: resolve(revisions, current.reviewedDraftRevisions) }));
    },
    selectPreviewService(projectId: string, attemptId: string, serviceId: Update<string | null>) {
      update(projectId, current => ({ ...current, previewServiceIds: {
        ...current.previewServiceIds, [attemptId]: resolve(serviceId, current.previewServiceIds[attemptId] ?? null),
      } }));
    },
    publishIdentityColors(projectId: string, identityColors: Record<string, number>) {
      update(projectId, current => ({ ...current, identityColors }));
    },
    editComposerSelection(projectId: string, identity: string, value: AgentModelSelectionValue | null) {
      update(projectId, current => {
        const composerSelections = { ...current.composerSelections };
        if (value === null) delete composerSelections[identity];
        else composerSelections[identity] = value;
        return { ...current, composerSelections };
      });
    },
    editComposerPermission(projectId: string, identity: string, value: Update<AgentPermissionMode>) {
      update(projectId, current => ({ ...current, composerPermissions: {
        ...current.composerPermissions, [identity]: resolve(value, readComposerPermission(projectId, identity)),
      } }));
    },
    filterBoardTime(projectId: string, time: BoardTimeSelection) {
      update(projectId, current => ({ ...current, board: { ...current.board, time } }));
    },
    rememberBoardScroll(projectId: string, position: NonNullable<WorkspaceProjectState["boardScroll"]>) {
      update(projectId, current => ({ ...current, boardScroll: position }));
    },
    moveQueryPage(projectId: string, key: string, position: QueryPosition | null) {
      update(projectId, current => {
        const queryPositions = { ...current.queryPositions };
        if (position) queryPositions[key] = position;
        else delete queryPositions[key];
        return { ...current, queryPositions };
      });
    },
    rememberChangeListPosition(projectId: string, position: WorkspaceProjectState["changeListPosition"]) {
      update(projectId, current => ({ ...current, changeListPosition: position }));
    },
    filterChangeList(projectId: string, patch: Partial<WorkspaceProjectState["changeList"]>) {
      update(projectId, current => ({ ...current, changeList: { ...current.changeList, ...patch } }));
    },
  };
}

export type WorkspaceStore = ReturnType<typeof createWorkspaceStore>;
export const workspaceStore = createWorkspaceStore(() => localStorage);
export function workspaceProject(data: WorkspaceData, projectId: string) { return data.projects[projectId] ?? emptyProject; }
