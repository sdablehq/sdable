import { render } from "vitest-browser-react/pure";
import { useEffect } from "react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit as emitEvent } from "@tauri-apps/api/event";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { useProjectEntryModel } from "@desktop/features/projects/useProjectEntryModel";
import { useProjectEntrySessionActions } from "@desktop/features/projects/useProjectEntrySessionActions";
import { ProjectEntryChatContent, type ConversationData, type ConversationActions } from "@desktop/features/projects/ProjectEntryChatContent";
import type { Project } from "@desktop/types/project";
import type { ProjectProjection } from "@desktop/types/projection";
import type { OpenSpecSpecDirectory } from "@desktop/types/semantics";
import type {
  AgentEventPage, AgentMessageUpdate, AgentMetadataCache, AgentSession,
  AgentSessionEstablished, AgentTurn, AgentTurnResult, AgentTurnStartedPayload, SessionEvent,
} from "@desktop/types/session";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import { intentFixture } from "../../../../fixtures/data/intent";
import {
  agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture,
  agentProbeFixture, agentSessionFixture, agentTurnFixture, messagePartFixture,
  sessionEventFixture,
} from "../../../../fixtures/data/domain-data";
import {
  projectEntryAgentActionsFixture,
} from "../../../application/fixtures/project-entry-actions";
type Notification =
  | { event: "sdable-agent-turn-started"; payload: AgentTurnStartedPayload }
  | { event: "sdable-agent-session-established"; payload: AgentSessionEstablished }
  | { event: "sdable-agent-message-updated"; payload: AgentMessageUpdate };
export type BoundaryCall = { command: string; args: Record<string, unknown>; providerSessionId: string | null };
type Submission = { projectId: string; content: string; trigger: string; turnId: string };
export interface SessionEstablishmentBrowser {
  calls: BoundaryCall[];
  notifications: Notification[];
  unexpectedCommands: string[];
  submission?: Submission;
  establish: () => void;
  delta: (revision: number, text: string) => void;
  bind: () => void;
}
declare const window: Window & SessionEstablishmentBrowser;
export function mountFixture(container: HTMLElement) {

const fixture = window;
const noop = () => {};
const project: Project = { id: "project-establishment", name: "会话建立测试", available: true,
  sourcePath: "/controlled-workspace", sdablePath: "/controlled-workspace/.sdable",
  managementPath: "/controlled-workspace/.sdable", gitStatus: "existing" };
const target = { agent: "codex", model: "fixture-model", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "requestApproval" as const };
const catalog: AgentMetadataCache = {
  configurationRevision: "fixture",
  definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
  entries: { codex: agentMetadataEntryFixture({ adapter: "codex", probe: agentProbeFixture({ id: "codex", name: "Codex" }),
    models: [agentModelFixture({ id: target.model, name: "测试模型" })] }) },
  initializationStates: { codex: "ready" }, modelDiscovery: { codex: { state: "ready", detail: null } },
  conversationAvailable: { codex: true }, permissionModes: { codex: ["requestApproval"] },
};
const projection = intentFixture(target);
const openSpec: OpenSpecSpecDirectory = { specsRoot: "/controlled-workspace/openspec/specs", entries: [] };
let session: AgentSession | null = null;
let turn: AgentTurn | null = null;
let resolveSubmission: ((value: AgentTurnResult) => void) | undefined;
let messages: SessionEvent[] = [];
let assistantRevision = 0;
let projectRevision = 0;
fixture.calls = [];
fixture.notifications = [];
fixture.unexpectedCommands = [];
function emit(notification: Notification) {
  fixture.notifications.push(notification);
  void emitEvent(notification.event, structuredClone(notification.payload));
}
function transcript(): AgentEventPage {
  return { messages: [...messages], beforeCursor: null, hasMore: false, historySnapshotGeneration: 1,
    messageRevisions: { answer: assistantRevision }, governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [],
    history: { kind: session?.providerSessionId ? "loaded" : "establishing" } };
}
mockIPC(async (command, payload) => {
  const args = ipcArguments(payload);
  fixture.calls.push({ command, args, providerSessionId: session?.providerSessionId ?? null });
  if (command === "get_application_configuration") return { environment: "production", previewEnabled: false, updater: { enabled: false }, connectors: { checkIntervalSeconds: 60 } };
  if (command === "prepare_changes_draft_transport") return null;
  if (command === "get_agent_catalog") return catalog;
  if (command === "get_agent_intents") return projection;
  if (command === "get_project_projection") return {
    projectId: project.id, revision: ++projectRevision, changes: [], attemptServices: [], previewCaptures: [],
    sessions: session ? [{ session, sessionViews: ["definition-plan"], eventCount: messages.length, unreadCount: 0, activeTurn: !session.providerSessionId }] : [],
    matchedCount: 0, totalCount: 0, hasStoppableChanges: false, candidateGate: null,
  } satisfies ProjectProjection;
  if (command === "get_projection_invalidation_revision") return 0;
  if (command === "inspect_project_openspec") return openSpec;
  if (command === "list_project_principles") return [];
  if (command === "inspect_project_git") return new Promise<never>(() => {});
  if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture",sessionId: "s", interactions: []});
  if (command === "get_agent_interaction") return [];
  if (command === "list_action_executions") return [];
  if (command === "read_definition_materials") return transcript();
  if (command === "get_session_navigation_projection") return session ? { session, sessionViews: ["definition-plan"], activeTurn: turn?.status === "running", eventCount: messages.length, unreadCount: 0, workRound: null } : null;
  if (command === "list_agent_turns") return turn ? [turn] : [];
  if (command === "list_session_messages") return { messages: [], paused: false, error: null };
  if (command === "list_agent_events") {
    if (stringArgument(args, "sessionId") !== session?.id) throw new Error("历史读取的 Session 身份错误");
    return transcript();
  }
  if (command === "start_and_send_agent_message") {
    fixture.submission = { projectId: stringArgument(args, "projectId"), content: stringArgument(args, "content"),
      trigger: stringArgument(args, "trigger"), turnId: stringArgument(args, "turnId") };
    return new Promise<AgentTurnResult>(resolve => { resolveSubmission = resolve; });
  }
  fixture.unexpectedCommands.push(command);
  throw new Error(`未配置的宿主命令：${command}`);
}, { shouldMockEvents: true });
fixture.establish = () => {
  const input = fixture.submission;
  if (!input) throw new Error("生产发送入口尚未执行");
  session = agentSessionFixture({ id: "session-establishment", projectId: project.id,
    trigger: "changesNewSession", adapter: "codex", title: "首次会话", status: "connected", model: target.model });
  turn = agentTurnFixture({ id: input.turnId, sessionId: session.id, phase: "dispatching", status: "running",
    model: target.model, permissionMode: "requestApproval", inputFingerprint: "controlled-input", eventId: "answer" });
  messages = [sessionEventFixture({ eventId: `user:${input.turnId}`, sequence: 0, kind: "userMessage",
    content: input.content, source: "composer" })];
  emit({ event: "sdable-agent-turn-started", payload: { streamSessionId: input.turnId, sessionId: session.id, startedAtMs: 1, session } });
  emit({ event: "sdable-agent-session-established", payload: { streamSessionId: input.turnId, session, page: transcript(), eventCount: messages.length } });
};
fixture.delta = (revision, text) => {
  if (!session || !turn || !fixture.submission) throw new Error("首次会话尚未建立");
  const part = messagePartFixture({ id: "answer-text", kind: "text", text, status: "running" });
  emit({ event: "sdable-agent-message-updated", payload: {
    sessionId: session.id, streamSessionId: fixture.submission.turnId,
    eventId: "answer", sequence: 1, historySnapshotGeneration: 1,
    revision, partCount: 1, parts: [{ index: 0, part, appendText: revision > 1 }],
  } });
  const previous = messages[1]?.content ?? "";
  messages[1] = sessionEventFixture({ eventId: "answer", sequence: 1, kind: "assistantMessage", content: previous + text,
    parts: [{ ...part, text: previous + text }] });
  assistantRevision = revision;
};
fixture.bind = () => {
  if (!session || !turn) throw new Error("首次会话尚未建立");
  session = { ...session, revision: 2, providerSessionId: "provider-established", providerWorkspace: "/controlled-workspace" };
  turn = { ...turn, revision: 2, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2 };
  resolveSubmission?.({ session, turn, eventCount: messages.length, transcript: transcript() });
};
const agentActions = projectEntryAgentActionsFixture();
function App() {
  const state = useProjectEntryModel({ selectedProject: project, onProjectSelected: noop });
  const actions = useProjectEntrySessionActions({
    locale: state.application.locale,
    t: state.application.t,
    projectScope: state.project.projectScope,
    selectedProject: state.project.selectedProject,
    selectedProjectIdRef: state.project.selectedProjectIdRef,
    setSelectedChangeId: state.navigation.setSelectedChangeId,
    setChatSurface: state.navigation.setChatSurface,
    chatRailChangeOrder: state.navigation.chatRailChangeOrder,
    setChatRailChangeOrder: state.navigation.setChatRailChangeOrder,
    chatRailSessionOrder: state.navigation.chatRailSessionOrder,
    setChatRailSessionOrder: state.navigation.setChatRailSessionOrder,
    setNewSessionDragLine: state.navigation.setNewSessionDragLine,
    workspaceView: state.navigation.workspaceView,
    setWorkspaceView: state.navigation.setWorkspaceView,
    openSpec: state.project.openSpec,
    principles: state.project.principles,
    beginAgentTurn: state.conversation.beginAgentTurn,
    finishAgentTurn: state.conversation.finishAgentTurn,
    sessionHasActiveTurn: state.conversation.sessionHasActiveTurn,
    setChatStartError: state.conversation.setChatStartError,
    setSessionActivationError: state.conversation.setSessionActivationError,
    behaviorPanel: state.navigation.behaviorPanel,
    chatRailDrag: state.navigation.chatRailDrag,
    newSessionPointer: state.navigation.newSessionPointer,
    newSessionDragTarget: state.navigation.newSessionDragTarget,
    suppressNewSessionClick: state.navigation.suppressNewSessionClick,
    pendingSessionRequest: state.navigation.pendingSessionRequest,
    selectedChatSessionIdRef: state.navigation.selectedChatSessionIdRef,
    activeDraftSessionIdRef: state.navigation.activeDraftSessionIdRef,
    initializedAgentSessions: state.conversation.initializedAgentSessions,
    selectedChatSession: state.conversation.selectedChatSession,
    agentMetadata: state.application.agentMetadata,
    agentSessions: state.project.agentSessions,
    applyAcceptProgress: state.acceptance.applyAcceptProgress,
    captureAcceptRequest: state.acceptance.captureAcceptRequest,
    observePendingAccept: state.acceptance.observePendingAccept,
    evidenceReviewBySessionId: state.project.evidenceReviewBySessionId,
    intentState: state.application.intentState,
    refreshAgentCatalog: state.application.refreshAgentCatalog,
    refreshAgentConfiguration: state.application.refreshAgentConfiguration,
    sessionEventCounts: state.project.sessionEventCounts,
    getAgentPermissionMode: () => "requestApproval",
  });
  useEffect(() => { void state.application.refreshAgentCatalog(); }, []);
  const conversation: ConversationData = {
    actionExecutions: state.project.actionExecutions,
    activeAdapterId: state.conversation.activeAdapterId,
    activeAgentModel: state.conversation.activeAgentModel,
    activeAgentModels: state.conversation.activeAgentModels,
    activeAgentTurn: state.conversation.activeAgentTurn,
    activeDraftSessionIdRef: state.navigation.activeDraftSessionIdRef,
    activeModelMissing: state.conversation.activeModelMissing,
    activeReasoningEffort: state.conversation.activeReasoningEffort,
    chatInternalRetry: state.conversation.chatInternalRetry,
    activeServiceTier: state.conversation.activeServiceTier,
    agentMetadata: state.application.agentMetadata,
    agentSessions: state.project.agentSessions,
    changes: state.project.changes,
    chatAgentOptions: state.conversation.chatAgentOptions,
    chatContextPreparation: state.conversation.chatContextPreparation,
    chatEvents: state.conversation.chatEvents,
    chatHistory: state.conversation.chatHistory,
    chatPresentationScope: state.conversation.chatPresentationScope,
    chatHistoryError: state.conversation.chatHistoryError,
    chatHistoryHasMore: state.conversation.chatHistoryHasMore,
    earlierChatError: state.conversation.earlierChatError,
    chatStartError: state.conversation.chatStartError,
    chatVisibleGovernanceEvents: state.conversation.chatVisibleGovernanceEvents,
    chatGovernanceEvents: state.conversation.chatGovernanceEvents,

    definitionPlans: state.conversation.definitionPlans,
    initiativeMaterials: state.conversation.initiativeMaterials,
    definitionSaveCommands: state.conversation.definitionSaveCommands,
    definitionMaterialRead: state.conversation.definitionMaterialRead,
    retainDefinitionMaterials: state.conversation.retainDefinitionMaterials,
    retryDefinitionMaterials: state.conversation.retryDefinitionMaterials,
    definitionSaveResults: state.conversation.definitionSaveResults,
    intentState: state.application.intentState,
    latestAgentTurn: state.conversation.latestAgentTurn,
    latestAgentTurnError: state.conversation.latestAgentTurnError,
    latestProjectionRevision: state.project.latestProjectionRevision,
    loadEarlierChatEvents: state.conversation.loadEarlierChatEvents,
    loadMessageParts: state.conversation.loadMessageParts,
    copyMessageText: state.conversation.copyMessageText,
    loadingEarlierChatEvents: state.conversation.loadingEarlierChatEvents,
    locale: state.application.locale,
    pendingSessionRequest: state.navigation.pendingSessionRequest,
    preparingSessionId: state.conversation.preparingSessionId,
    preparingSessionVisible: state.conversation.preparingSessionVisible,
    recordInteractionResponse: state.conversation.recordInteractionResponse,
    registeredPreviewCaptures: state.project.registeredPreviewCaptures,
    requestedActiveAgentModel: state.conversation.requestedActiveAgentModel,
    retryChatHistory: state.conversation.retryChatHistory,
    selectedChange: state.project.selectedChange,
    selectedChatSession: state.conversation.selectedChatSession,
    selectedProject: state.project.selectedProject,
    sendingAgentMessage: state.conversation.sendingAgentMessage,
    sessionActivationError: state.conversation.sessionActivationError,
    sessionAgentTurns: state.conversation.sessionAgentTurns,
    sessionHasActiveTurn: state.conversation.sessionHasActiveTurn,
    setPreparingSessionId: state.conversation.setPreparingSessionId,
    setSelectedChangeId: state.navigation.setSelectedChangeId,
    setSessionActivationError: state.conversation.setSessionActivationError,
    setWorkspaceView: state.navigation.setWorkspaceView,
    t: state.application.t,
  };
  const commands: ConversationActions = {
    changePendingSessionAgent: agentActions.changePendingSessionAgent,
    connectAgent: agentActions.connectAgent,
    editInterruptedMessage: actions.editInterruptedMessage,
    openAgentLogin: agentActions.openAgentLogin,
    openNewSession: actions.openNewSession,
    retryAgentModels: agentActions.retryAgentModels,
    stopCurrentAgentTurn: actions.stopCurrentAgentTurn,
    submitAgentMessage: actions.submitAgentMessage,
    submitPendingAgentMessage: actions.submitPendingAgentMessage,
    submitPlanConfirmation: actions.submitPlanConfirmation,
  };
  return <main>
    <button onClick={actions.openNewSession}>打开空白会话</button>
    <output data-testid="session">{state.conversation.selectedChatSession?.id ?? "空白"}</output>
    <output data-testid="history">{state.conversation.chatHistory?.kind ?? "无历史状态"}</output>
    <output data-testid="provider">{state.conversation.selectedChatSession?.providerSessionId ?? "未绑定"}</output>
    <output data-testid="running">{String(state.conversation.sendingAgentMessage)}</output>
    <ProjectEntryChatContent conversation={conversation} commands={commands}
      definitionRecovery={{ feedback: null, resume: async () => { throw new Error("本场景不恢复 Definition"); } }}
      agentPermissionMode="requestApproval" setPreferredAgentPermissionMode={noop}
      sessionHasActiveWork={state.conversation.sessionHasActiveTurn} openAgentSettings={noop}
      openDetailSection={noop} publishAction={noop} />
  </main>;
}
return render(<App />, { container });
}
