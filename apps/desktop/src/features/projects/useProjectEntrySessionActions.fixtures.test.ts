import { afterEach, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";

import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { resolveAgentPermissionSelection } from "../../components/agent/resolveAgentPermissionSelection";
import { updateSessionData } from "../../state/project/sessionState";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { agentSessionFixture, agentTurnFixture, agentModelFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { Project } from "../../types/project";
import type { IntentProjection } from "../../types/agentIntent";
import type { AgentEventPage, AgentTurnResult } from "../../types/session";

export const transcript: AgentEventPage = { messages: [], governanceEvents: [], messageRevisions: {}, historySnapshotGeneration: 1,
  beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [] };
export const selection = { agent: "codex", model: "draft-model", reasoningEffort: "high", serviceTier: null };
export const intent = { triggerIntents: { refinePlan: "draft", changeNewSession: "draft", changesNewSession: "draft" },
  resolutions: { draft: { selection } } } as unknown as IntentProjection;
export function response(changeId: string): AgentTurnResult {
  return { session: agentSessionFixture({ id: `session:${changeId}`, projectId: "project", adapter: "codex", status: "connected",
    sessionSpace: "changes", subject: { kind: "change", changeId } }), transcript, eventCount: 1,
    turn: agentTurnFixture({ id: `turn:${changeId}`, sessionId: `session:${changeId}`, eventId: `event:${changeId}`, status: "completed", phase: "terminal" }) };
}
afterEach(async () => { await cleanup(); clearMocks(); vi.unstubAllGlobals(); });
export function harness() {
  const projectScope = createProjectStore("project");
  const workspace = createWorkspaceStore();
  workspace.selectProject("project");
  const currentProject = { current: "project" as string | null };
  const selectedSession = { current: null as string | null };
  const activeDraft = { current: null as string | null };
  const errors: unknown[] = [];
  const updates: unknown[] = [];
  localStorage.setItem("sdable.locale", "zh-CN");
  const model = Object.assign(projectEntryModelFixture({
    projectScope, selectedProject: { id: "project", available: true } as Project,
    selectedProjectIdRef: currentProject, selectedChatSessionIdRef: selectedSession, activeDraftSessionIdRef: activeDraft,
    intentState: { projection: intent, error: null, readError: null, saveError: null, saving: false, save: vi.fn(), refresh: vi.fn() },
    agentMetadata: { configurationRevision: "config", definitions: [], entries: {}, conversationAvailable: { codex: true, cursor: true },
      permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"], cursor: ["requestApproval", "fullAccess"] } },
    agentModels: { codex: [agentModelFixture({ id: "draft-model", name: "Draft" })] },
    setSelectedChangeId: value => workspace.selectChange("project", value),
    setWorkspaceView: value => workspace.selectView("project", value),
    setChatSurface: Object.assign((value: Parameters<typeof workspace.selectChat>[1]) => workspace.selectChat("project", value), { current: () => workspace.read("project").chatSurface }),
    setChatStartError: value => { errors.push(value); }, setSessionActivationError: () => {},
    setChatRailSessionOrder: value => workspace.orderRailSessions("project", value),
    beginAgentTurn: value => updateSessionData(projectScope, state => ({ ...state, activeTurns: { ...state.activeTurns, [value.streamSessionId]: value } })),
    finishAgentTurn: streamId => updateSessionData(projectScope, state => {
      const activeTurns = { ...state.activeTurns }; delete activeTurns[streamId]; return { ...state, activeTurns };
    }),
    sessionHasActiveTurn: id => Boolean(projectScope.store.getState().sessions.activeTurns[id]),
  }), { setChatEvents: (value: unknown) => { updates.push(value); } });
  const useActions = () => useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(),
    getSelectedChangeId: () => workspace.read("project").selectedChangeId,
    getAgentPermissionMode: (identity, adapter) => resolveAgentPermissionSelection(model.agentMetadata.permissionModes?.[adapter] ?? [],
      workspace.readComposerPermission("project", identity)) });
  let view: RenderHookResult<ReturnType<typeof useActions>, unknown> | undefined;
  async function render() {
    if (view) await view.rerender();
    else view = await renderHook(useActions);
    return view.result.current;
  }
  return { projectScope, workspace, model, currentProject, selectedSession, activeDraft, errors, updates, render, act(callback: () => unknown) { return view!.act(callback); } };
}
