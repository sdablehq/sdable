import { createProjectStore } from "@desktop/state/project/projectStore";
import { groupProjectEntryModelFixture, projectEntryModelFixture } from "../../../application/fixtures/project-entry-model";
import { agentSessionFixture } from "../../../../fixtures/data/domain-data";
import type { AgentHistoryState, SessionEvent } from "@desktop/types/session";
import type { ProjectWorkspaceView } from "@desktop/types/project";
export type SubagentModelState = {
  sessionId: string;
  childCount: number;
  subagent?: ReturnType<typeof session> | undefined;
  childTitle?: string;
  events: SessionEvent[];
  governance: SessionEvent[];
  history: AgentHistoryState | null;
  revision: number;
  workspaceView: ProjectWorkspaceView;
};
declare const window: Window &
  typeof globalThis & { patchModel: (patch: Partial<SubagentModelState>) => void };

import { useState, type SetStateAction } from "react";
import type { ChatSurfaceState } from "@desktop/state/workspace/workspaceStore";
import { locales } from "@desktop/i18n/locales";
const empty: [] = [];
const noop = () => {};
export const session = (id: string, parentSessionId: string | null = null) =>
  agentSessionFixture({
    id,
    projectId: "project-a",
    subject: { kind: "change", changeId: "change-a" },
    sessionSpace: "changes",
    trigger: "run",
    adapter: "codex",
    title: id === "child-a" ? "Research child" : "Worker",
    status: "disconnected",
    revision: 1,
    parentSessionId,
    contextChangeIds: [],
    createdStage: "Running",
    attemptId: "attempt",
    model: "test-model",
    reasoningEffort: null,
    serviceTier: null,
    lastError: null,
    providerSessionId: null,
    providerWorkspace: null,
    lastReadSequence: null,
  });
const metadata = {configurationRevision:"fixture",
  entries: {},
  definitions: [],
  connectionLayers: [],
  conversationAvailable: {},
  modelDiscovery: {},
  permissionModes: {},
};
export function useProjectEntryModel() {
  const [projectScope] = useState(() => createProjectStore("project-a"));
  const [state, setState] = useState<SubagentModelState>({
    governance: [],
    childCount: 1,
    sessionId: "worker-a",
    events: [],
    history: { kind: "loaded" },
    revision: 1,
    workspaceView: "chat",
  });
  window.patchModel = (patch) => setState((value) => ({ ...value, ...patch }));
  const sessions = [session("worker-a"), ...Array.from({ length: state.childCount }, (_, index) => ({
    ...session(index === 0 ? "child-a" : `child-${index + 1}`, "worker-a"),
    delegatedOrder: index + 1, title: index === 0 ? state.childTitle ?? "Research child" : `Child ${index + 1}`,
  })), session("other-worker")];
  const selectedChatSession =
    sessions.find((session) => session.id === state.sessionId) ?? null;
  const chatSurface = { kind: "established" as const, sessionId: state.sessionId, ...(state.subagent && { subagent: state.subagent }) };
  return groupProjectEntryModelFixture(projectEntryModelFixture({
    projectScope,
    locale: "en-US",
    t: locales["en-US"],
    desktop: false,
    agentMetadata: metadata,
    selectedChangeId: "change-a",
    selectedChange: null,
    selectedDetail: null,
    changeViewError: null,
    selectedChatSession,
    selectedChatSessionId: state.sessionId,
    chatSurface,
    setChatSurface: Object.assign((update: SetStateAction<ChatSurfaceState>) => {
      const next = typeof update === "function" ? update(chatSurface) : update;
      if (next.kind === "established") window.patchModel({ sessionId: next.sessionId, subagent: next.subagent });
    }, { current: () => chatSurface }),
    workspaceView: state.workspaceView,
    latestProjectionRevision: { current: state.revision },
    agentSessions: sessions,
    initializedAgentSessions: sessions,
    behaviorSessions: empty,
    evidenceReviewBySessionId: {},
    changes: empty,
    actionExecutions: empty,
    chatEvents: state.events,
    chatGovernanceEvents: state.governance ?? empty,
    sessionAgentTurns: empty,
    definitionSaveCommands: empty, definitionSaveResults: empty,
    chatHistory: state.history,
    chatAgentOptions: empty,
    activeAgentModels: empty,
    activeAdapterId: "codex",
    activeSessionSpace: "changes",
    sessionHasActiveTurn: () => false,
    activeDraftSessionIdRef: { current: null },
    pendingSessionRequest: null,
    selectedAttempt: null,
    setWorkspaceView: (workspaceView) =>
      setState((value) => ({
        ...value,
        workspaceView:
          typeof workspaceView === "function"
            ? workspaceView(value.workspaceView)
            : workspaceView,
      })),
    setSelectedChangeId: noop,
    setError: noop,
    retryChatHistory: noop,
    navigatePage: noop,
  }));
}
