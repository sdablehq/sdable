import { createStore } from "zustand/vanilla";
import { initialProjectPageRoute, navigateProjectPage, projectPageWithView, type ProjectPageDestination } from "../../features/projects/projectPageRoute";
import { emptyChangeCreationDraft, type ChangeCreationDraft } from "../../features/projects/changeCreationDraft";
import type { ChatDraft } from "../../features/projects/useAgentSessionRuntime";
import type { ChangeDetailTabId } from "../../features/projects/changeDetailPresentation";
import type { SettingsSection } from "../../features/settings/SettingsWorkspace";
import type { ProjectWorkspaceView } from "../../types/project";
import type { SessionSpace } from "../../types/session";
import type { AgentPermissionMode } from "../../types/session";
import type { AgentModelSelectionValue } from "../../components/agent/AgentModelSelection";
import { boardTimePreset, type BoardTimeSelection, type boardTimeRange } from "../../features/projects/boardTimeRange";
import { createDefinitionState, type DefinitionState } from "./definitionState";
import type { WorkRoundReading } from "../../features/projects/useWorkRoundReading";

export type ChatSurfaceState =
  | { kind: "closed" }
  | { kind: "draft"; draft: ChatDraft }
  | { kind: "established"; sessionId: string };

export type WorkspaceProjectState = {
  route: typeof initialProjectPageRoute;
  selectedChangeId: string | null;
  chatSurface: ChatSurfaceState;
  composerDrafts: Record<string, string>;
  reviewerInputs: Record<string, { text: string; version: number; pending: boolean; uncertainTurn: { id: string; version: number } | null; error: unknown | null }>;
  detailViewStates: Record<string, { activeTab: ChangeDetailTabId; scrollTop: number }>;
  changeCreationDraft: ChangeCreationDraft;
  viewedSubagentId: string | null;
  chatRailChangeOrder: string[];
  chatRailSessionOrder: Record<string, string[]>;
  expandedChatRailChanges: Record<string, boolean>;
  collapsedChatRailChanges: Record<string, boolean>;
  reviewedDraftRevisions: Record<string, number>;
  previewServiceIds: Record<string, string | null>;
  identityColors: Record<string, number>;
  composerSelections: Record<string, AgentModelSelectionValue>;
  composerPermissions: Record<string, AgentPermissionMode>;
  board: { view: "current" | "cancelled"; time: BoardTimeSelection };
  boardScroll: { identity: string; left: number; top: number } | null;
  queryPositions: Record<string, QueryPosition>;
  changeList: { search: string; page: number; pageSize: number | null };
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
    composerDrafts: {},
    reviewerInputs: {},
    detailViewStates: {},
    changeCreationDraft: emptyChangeCreationDraft(),
    viewedSubagentId: null,
    chatRailChangeOrder: [],
    chatRailSessionOrder: {},
    expandedChatRailChanges: {},
    collapsedChatRailChanges: {},
    reviewedDraftRevisions: {},
    previewServiceIds: {},
    identityColors: {},
    composerSelections: {},
    composerPermissions: {},
    board: { view: "current", time: boardTimePreset("7") },
    boardScroll: null,
    queryPositions: {},
    changeList: { search: "", page: 1, pageSize: null },
  };
}

const emptyProject = createWorkspaceProjectState();
type Update<T> = T | ((current: T) => T);
const resolve = <T>(value: Update<T>, current: T): T => typeof value === "function" ? (value as (current: T) => T)(current) : value;

export function createWorkspaceStore() {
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
    readComposerPermission,
    selectProject(projectId: string | null) { store.setState({ selectedProjectId: projectId }); },
    navigate(projectId: string, destination: ProjectPageDestination) {
      update(projectId, current => ({
        ...current, route: navigateProjectPage(current.route, destination),
        selectedChangeId: null, chatSurface: { kind: "closed" },
      }));
    },
    selectView(projectId: string, view: Update<ProjectWorkspaceView>, space?: SessionSpace | null) {
      update(projectId, current => ({ ...current, route: projectPageWithView(current.route, resolve(view, current.route.view), space) }));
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
    rememberDetailView(projectId: string, views: Update<WorkspaceProjectState["detailViewStates"]>) {
      update(projectId, current => ({ ...current, detailViewStates: resolve(views, current.detailViewStates) }));
    },
    selectSubagent(projectId: string, sessionId: Update<string | null>) {
      update(projectId, current => ({ ...current, viewedSubagentId: resolve(sessionId, current.viewedSubagentId) }));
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
    chooseBoardView(projectId: string, view: WorkspaceProjectState["board"]["view"]) {
      update(projectId, current => ({ ...current, board: { ...current.board, view } }));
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
    filterChangeList(projectId: string, patch: Partial<WorkspaceProjectState["changeList"]>) {
      update(projectId, current => ({ ...current, changeList: { ...current.changeList, ...patch } }));
    },
  };
}

export type WorkspaceStore = ReturnType<typeof createWorkspaceStore>;
export const workspaceStore = createWorkspaceStore();
export function workspaceProject(data: WorkspaceData, projectId: string) { return data.projects[projectId] ?? emptyProject; }
