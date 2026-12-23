import { render } from "vitest-browser-react/pure";
import { useProjectScope } from "@desktop/state/project/useProjectStore";
import { useState } from "react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { ProjectEntryChatContent, type ConversationData, type ConversationActions } from "@desktop/features/projects/ProjectEntryChatContent";
import { useAgentHistory } from "@desktop/features/projects/useAgentHistory";
import { locales } from "@desktop/i18n/locales";
import type { AgentInteractionRequest } from "@desktop/types/agentInteraction";
import type { AgentEventPage, AgentHistoryState, AgentSession, SessionEvent } from "@desktop/types/session";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import { agentSessionFixture, agentTurnFixture, messagePartFixture, sessionEventFixture } from "../../../../fixtures/data/domain-data";
import { intentFixture } from "../../../../fixtures/data/intent";
import { projectEntryModelFixture } from "../../../application/fixtures/project-entry-model";
import {
  projectEntryAgentActionsFixture, projectEntrySessionActionsFixture,
} from "../../../application/fixtures/project-entry-actions";
type FixtureWindow = Window & {
  historyCalls: number;
  __sessionRecoveryMode?: "establishing" | "failure" | "resumeOnly" | "loaded";
  releaseHistory: (() => void) | null;
  rejectHistory: (() => void) | null;
};
declare const window: FixtureWindow;
export function mountFixture(container: HTMLElement, mode: NonNullable<FixtureWindow["__sessionRecoveryMode"]>) {

window.__sessionRecoveryMode = mode;
const noop = () => {};
const session: AgentSession = agentSessionFixture({
  id: "session-recovery", projectId: "project-recovery", adapter: "codex", status: "connected",
  title: "历史恢复会话", providerSessionId: "provider-recovery", providerWorkspace: "/controlled-workspace",
});
const historicalDecision = sessionEventFixture({ eventId: "historical-decision", sequence: 5, kind: "humanCommand",
  source: "sdable", content: "Historical decision should wait for the first settled page." });
const createdPart = messagePartFixture({ id: "created-change-result", kind: "toolCall", status: "complete",
  toolName: "sdable_create_change", toolData: { name: "sdable_create_change", kind: "other" },
  result: JSON.stringify({ id: "change-created-earlier", projectId: session.projectId, title: "Earlier Change",
    description: "Earlier Change introduction", stage: "Draft" }) });
const savedAssistantMessage = sessionEventFixture({ eventId: "saved-assistant-message", sequence: 1,
  kind: "assistantMessage", content: "Previously saved assistant text", parts: [createdPart] });
const bodyMessage = sessionEventFixture({ eventId: "provider-body", sequence: 2, kind: "assistantMessage",
  content: "Recovered Provider body remains readable." });
const currentPermissionAnswer: SessionEvent = sessionEventFixture({ eventId: "user-input:permission-current",
  sequence: 6, kind: "systemNotice", source: "sdable", content: "Human selected native option: Deny once." });
let permissionProcessed = false;
let readMode: "establishing" | "failure" | "resumeOnly" | "loaded" = window.__sessionRecoveryMode ?? "loaded";
let readCount = 0;
let holdNextRead = false;
window.historyCalls = 0;
window.releaseHistory = null;
window.rejectHistory = null;
function page(history: AgentHistoryState): AgentEventPage {
  return {
    messages: [savedAssistantMessage, bodyMessage], messageRevisions: {}, beforeCursor: null, hasMore: false,
    historySnapshotGeneration: 1, history, governanceEvents: permissionProcessed ? [historicalDecision, currentPermissionAnswer] : [historicalDecision], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [],
  };
}
const currentPermission: AgentInteractionRequest = {
  requestId: "permission-current", sessionId: session.id, turnId: "turn-current", revision: 1,
  processed: false, presentation: "modal",
  payload: { kind: "permission", arguments: { toolCall: { toolCallId: "tool-current", title: "Current approval remains visible" },
    options: [{ optionId: "deny-once", name: "Deny once", kind: "reject_once" }] } },
};
mockIPC(async (command, payload) => {
  const args = ipcArguments(payload);
  if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture",sessionId:"s",interactions: permissionProcessed ? [] : [currentPermission]});
  if (command === "get_agent_interaction") return permissionProcessed ? [] : [currentPermission];
  if (command === "get_agent_permission_attention") return [];
  if (command === "respond_agent_interaction") {
    permissionProcessed = true;
    return currentPermissionAnswer;
  }
  if (command === "list_agent_events") {
    if (stringArgument(args, "sessionId") !== session.id) throw new Error("History read crossed Session identity");
    window.historyCalls++;
    readCount++;
    if (holdNextRead) {
      holdNextRead = false;
      return await new Promise<AgentEventPage>((resolve, reject) => {
        window.releaseHistory = () => resolve(page({ kind: "loaded" }));
        window.rejectHistory = () => reject(new Error("Controlled retry failure"));
      });
    }
    if (readMode === "failure" && readCount === 1) throw new Error("Controlled first history read failure");
    if (readMode === "failure" && readCount === 2) return page({ kind: "resumeOnly" });
    if (readMode === "establishing" && readCount === 1) return page({ kind: "establishing" });
    if (readMode === "resumeOnly" && readCount === 1) return page({ kind: "resumeOnly" });
    return page({ kind: "loaded" });
  }
  throw new Error(`Unexpected Tauri command: ${command}`);
}, { shouldMockEvents: true });
function App() {
  const [refreshKey] = useState("stable-route");
  const projectScope = useProjectScope(session.projectId);
  const history = useAgentHistory({ projectScope, session, enabled: true, refreshKey, visibleSessionId: () => session.id,
    onGovernanceRead: async () => {} });
  const t = locales["en-US"];
  const model = projectEntryModelFixture({
    projectScope,
    locale: "en-US", t, workspaceView: "chat", selectedChatSession: session, agentSessions: [session],
    activeAdapterId: "codex", agentMetadata: { configurationRevision: "fixture", definitions: [], entries: {}, conversationAvailable: { codex: true } },
    intentState: { projection: intentFixture(), error: null, readError: null, saveError: null, saving: false, save: async () => null, refresh: async () => {} },
    chatEvents: history.events,
    chatGovernanceEvents: history.governanceEvents,
    chatVisibleGovernanceEvents: history.visibleGovernanceEvents,
    chatShowHistoricalMaterials: history.showHistoricalMaterials,
    chatHistory: history.history, chatHistoryError: history.readError,
    chatPresentationScope: history.presentationScope,
    definitionSaveCommands: history.definitionSaveCommands, definitionSaveResults: history.definitionSaveResults,
    chatHistoryHasMore: history.hasMore, earlierChatError: history.earlierError, loadingEarlierChatEvents: history.loadingEarlier,
    loadEarlierChatEvents: history.loadEarlier,
    loadMessageParts: history.loadMessageParts,
    copyMessageText: history.copyMessageText,
    retryChatHistory: history.retry,
    recordInteractionResponse: (sessionId, event) => history.recordGovernanceEvent(sessionId, event),
    sessionHasActiveTurn: () => false,
    latestAgentTurn: agentTurnFixture({ id: "previous-turn", sessionId: session.id,
      eventId: bodyMessage.eventId, status: "failed", phase: "terminal" }),
    latestAgentTurnError: "Current execution failed before history settled.",
  });
  const actions = projectEntrySessionActionsFixture({ stopCurrentAgentTurn: async () => {} });
  const agentActions = projectEntryAgentActionsFixture();
  const conversation: ConversationData = {
    actionExecutions: model.actionExecutions,
    activeAdapterId: model.activeAdapterId,
    activeAgentModel: model.activeAgentModel,
    activeAgentModels: model.activeAgentModels,
    activeAgentTurn: model.activeAgentTurn,
    activeDraftSessionIdRef: model.activeDraftSessionIdRef,
    activeModelMissing: model.activeModelMissing,
    activeReasoningEffort: model.activeReasoningEffort,
    chatInternalRetry: model.chatInternalRetry,
    activeServiceTier: model.activeServiceTier,
    agentMetadata: model.agentMetadata,
    agentSessions: model.agentSessions,
    changes: model.changes,
    chatAgentOptions: model.chatAgentOptions,
    chatContextPreparation: model.chatContextPreparation,
    chatEvents: model.chatEvents,
    chatHistory: model.chatHistory,
    chatPresentationScope: model.chatPresentationScope,
    chatHistoryError: model.chatHistoryError,
    chatHistoryHasMore: model.chatHistoryHasMore,
    earlierChatError: model.earlierChatError,
    chatStartError: model.chatStartError,
    chatVisibleGovernanceEvents: model.chatVisibleGovernanceEvents,
    chatGovernanceEvents: model.chatGovernanceEvents,

    definitionPlans: model.definitionPlans,
    initiativeMaterials: model.initiativeMaterials,
    definitionSaveCommands: model.definitionSaveCommands,
    definitionMaterialRead: history.materialRead,
    retainDefinitionMaterials: history.retainMaterials,
    retryDefinitionMaterials: history.retryMaterials,
    definitionSaveResults: model.definitionSaveResults,
    intentState: model.intentState,
    latestAgentTurn: model.latestAgentTurn,
    latestAgentTurnError: model.latestAgentTurnError,
    latestProjectionRevision: model.latestProjectionRevision,
    loadEarlierChatEvents: model.loadEarlierChatEvents,
    loadMessageParts: model.loadMessageParts,
    copyMessageText: model.copyMessageText,
    loadingEarlierChatEvents: model.loadingEarlierChatEvents,
    locale: model.locale,
    pendingSessionRequest: model.pendingSessionRequest,
    preparingSessionId: model.preparingSessionId,
    preparingSessionVisible: model.preparingSessionVisible,
    recordInteractionResponse: model.recordInteractionResponse,
    registeredPreviewCaptures: model.registeredPreviewCaptures,
    requestedActiveAgentModel: model.requestedActiveAgentModel,
    retryChatHistory: model.retryChatHistory,
    selectedChange: model.selectedChange,
    selectedChatSession: model.selectedChatSession,
    selectedProject: model.selectedProject,
    sendingAgentMessage: model.sendingAgentMessage,
    sessionActivationError: model.sessionActivationError,
    sessionAgentTurns: model.sessionAgentTurns,
    sessionHasActiveTurn: model.sessionHasActiveTurn,
    setPreparingSessionId: model.setPreparingSessionId,
    setSelectedChangeId: model.setSelectedChangeId,
    setSessionActivationError: model.setSessionActivationError,
    setWorkspaceView: model.setWorkspaceView,
    t: model.t,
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
    <button type="button" onClick={() => {
      readMode = "loaded";
      history.retry();
    }}>Retry history (fixture control)</button>
    <button type="button" onClick={() => {
      holdNextRead = true;
      history.retry();
    }}>Hold next history retry</button>
    <button type="button" onClick={() => window.releaseHistory?.()}>Release history retry</button>
    <button type="button" onClick={() => window.rejectHistory?.()}>Fail history retry</button>
    <output data-testid="history-state">{history.history?.kind ?? "loading"}</output>
    <output data-testid="historical-materials-visible">{String(history.showHistoricalMaterials)}</output>
    <ProjectEntryChatContent
      conversation={conversation} commands={commands}
      definitionRecovery={{ feedback: null, resume: async () => {} }}
      agentPermissionMode="requestApproval" setPreferredAgentPermissionMode={noop}
      sessionHasActiveWork={() => true} openAgentSettings={noop} openDetailSection={noop} publishAction={noop}
    />
  </main>;
}
return render(<App />, { container });
}
