import { windowGeometry } from "../../../../fixtures/tauri/window-geometry";
import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc";
import { isRecord } from "../../../../contracts/value";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { SessionEvent, AgentSession } from "@desktop/types/session";
import type { AgentInteractionRequest, PermissionAttention } from "@desktop/types/agentInteraction";
import {
  agentSessionFixture,
  agentModelFixture,
  agentConfigurationFixture,
  agentMetadataEntryFixture,
  agentProbeFixture,
} from "../../../../fixtures/data/domain-data";
declare const window: Window &
  typeof globalThis & {
    __TAURI_INTERNALS__: {
      invoke: <T>(cmd: string, args?: InvokeArgs) => Promise<T>;
    };
    calls: Record<string, unknown>[];
    requests: { command: string; args: Record<string, unknown> }[];
    approvalActive: boolean;
    failAttention: boolean;
    attentionReads: number;
    inputAnswered: boolean;
    failPlan: boolean;
  };

import { createRoot } from "react-dom/client";
import App from "@desktop/App";
import { intentFixture } from "../../../../fixtures/data/intent";
import { installScenarioStubIfRequested } from "@desktop/lib/scenarioPreview";
installScenarioStubIfRequested();
const internals = window.__TAURI_INTERNALS__;
const invoke = internals.invoke;
const model = agentModelFixture({
  id: "model",
  name: "Model",
  isDefault: true,
  inputModalities: ["text"], imageInput: { accepted: false, reason: null },
  supportedReasoningEfforts: ["low", "high"],
  defaultReasoningEffort: "low",
  supportedServiceTiers: ["fast"],
  defaultServiceTier: null,
});
const configuration = agentConfigurationFixture({
  runtimeSelections: {},
  authenticationSelections: {},
  customAgents: [],
});
const intents = intentFixture({
  agent: "codex",
  model: "model",
  reasoningEffort: "high",
  serviceTier: "fast",
  managedExecutionPermission: "requestApproval",
});
window.calls = [];
let revision = 1;
const baseSession: Omit<AgentSession, "id" | "title" | "sessionSpace"> = {
  projectId: "project:evidence-long",
  subject: null,
  contextChangeIds: [],
  createdStage: null,
  attemptId: null,
  adapter: "codex",
  model: "model",
  reasoningEffort: "high",
  serviceTier: "fast",
  status: "connected",
  revision: 1,
  lastError: null,
  providerSessionId: "fixture",
  providerWorkspace: null,
  lastReadSequence: null,
};
const sessions: AgentSession[] = [
  agentSessionFixture({
    ...baseSession,
    id: "settings-session",
    title: "Settings conversation",
    sessionSpace: "settings",
    trigger: "settingsNewSession",
  }),
  agentSessionFixture({
    ...baseSession,
    id: "changes-session",
    title: "Creation conversation",
    sessionSpace: "changes",
    trigger: "changesNewSession",
  }),
];
const attention = new URLSearchParams(location.search).has("attention");
if (attention)
  sessions.push(
    agentSessionFixture({
      ...baseSession,
      id: "child-session",
      title: "Source child",
      sessionSpace: "changes",
      trigger: "changesNewSession",
      parentSessionId: "changes-session",
      delegatedOrder: 1,
    }),
  );
window.approvalActive =
  attention && sessionStorage.getItem("fixture.approvalResolved") !== "1";
window.failAttention = false;
window.attentionReads = 0;
window.requests = [];
let recordedAnswer: SessionEvent | null = null;
const approvalAttention: PermissionAttention = {
  requestId: "approval:child", projectId: "project:evidence-long", parentSessionId: "changes-session",
  sessionId: "child-session", turnId: "turn:child", title: "Read source",
  parentTitle: "Creation conversation", sessionTitle: "Source child",
};
const approvalRequest: AgentInteractionRequest = {
  requestId: approvalAttention.requestId, projectId: approvalAttention.projectId,
  parentSessionId: approvalAttention.parentSessionId, sessionId: approvalAttention.sessionId,
  turnId: approvalAttention.turnId, sourceTitle: approvalAttention.sessionTitle,
  processed: false, revision: 1, presentation: "blocker",
  payload: { kind: "permission", arguments: {
    toolCall: { toolCallId: "tool:child", title: approvalAttention.title, rawInput: { command: "cat source.txt", cwd: "/project" } },
    _meta: { sdablePermissionPresentation: {
      source: "Codex", body: [approvalAttention.title], sections: [["command", "cat source.txt"], ["cwd", "/project"]],
    } },
    options: [
      { optionId: "allow:child", name: "Allow this turn", kind: "allow_once" },
      { optionId: "deny:child", name: "Deny", kind: "reject_once" },
    ],
  } },
};

mockIPC(
  async (command, payload) => {
    if (command.startsWith("plugin:window|")) return windowGeometry(command, payload);
    const args = ipcArguments(payload);
    if (command === "get_agent_permission_attention") {
      window.attentionReads++;
      if (window.failAttention) throw Error("Attention snapshot unavailable");
      return window.approvalActive ? [approvalAttention] : [];
    }
    if (
      command === "list_project_services" ||
      command === "get_project_service_readiness"
    )
      return [];
    if (command === "get_change_runtime_selection") return null;
    if (command === "get_agent_configuration")
      return structuredClone(configuration);
    if (command === "get_agent_intents") return structuredClone(intents);
    if (command === "get_agent_authentication_statuses") return [];
    if (command === "read_session_realtime_snapshot") {
      const sessionId = typeof args.sessionId === "string" ? args.sessionId : null;
      const changeId = typeof args.changeId === "string" ? args.changeId : null;
      const settingsInteraction: AgentInteractionRequest | null = new URLSearchParams(location.search).has("input") &&
            args.sessionId === "settings-session" &&
            !window.inputAnswered
          ? {
              requestId: "input:settings", revision: 1, processed: false, presentation: "modal",
              sessionId: "settings-session",
              turnId: "turn:settings",
              payload: {
                kind: "questions",
                arguments: {
                  questions: [
                    {
                      id: "theme",
                      header: "Appearance",
                      question: "Which theme do you prefer?",
                      options: [
                        {
                          label: "Light",
                          description: "Use the light appearance",
                        },
                        {
                          label: "Dark",
                          description: "Use the dark appearance",
                        },
                      ],
                    },
                  ],
                },
              },
            }
          : null;
      return sessionRealtimeSnapshot({ epoch: "fixture",
          sessionId, changeId, sequence: window.approvalActive ? 1 : 2,
          interactions: settingsInteraction ? [settingsInteraction] : window.approvalActive && sessionId === approvalAttention.parentSessionId ? [approvalRequest] : [],
        permissionAttention: window.approvalActive ? [approvalAttention] : [],
      });
    }
    if (command === "process_session_interaction" && args.requestId === approvalAttention.requestId) {
      window.requests.push({ command, args });
      window.approvalActive = false;
      sessionStorage.setItem("fixture.approvalResolved", "1");
      return { processed: true, sourceSessionId: approvalAttention.sessionId, event: null, continuation: null };
    }
    if (command === "respond_agent_interaction") {
      window.requests.push({ command, args });
      window.inputAnswered = true;
      const response = args.response;
      if (!isRecord(response)) throw Error("Fixture response missing");
      recordedAnswer = {
        eventId: "user-input:" + args.requestId,
        sequence: 2,
        kind: "systemNotice",
        source: "sdable",
        content: "问题回答",
        parts: [
          {
            id: "answer",
            kind: "text",
            text: response.cancelled
              ? "User cancelled the question; no answer or approval was given."
              : "Which theme do you prefer?\nDark",
            status: "complete",
            toolName: null,
            arguments: response.cancelled
              ? null
              : JSON.stringify({
                  assistantEventId: "event-settings-session",
                  afterPartId: "request",
                  questionAnswers: [
                    { question: "Which theme do you prefer?", answer: "Dark" },
                  ],
                }),
            argumentsTruncated: false,
            result: null,
            resultTruncated: false,
            actionExecutionId: null,
          },
        ],
      };
      return structuredClone(recordedAnswer);
    }
    if (command === "get_agent_catalog")
      return {
        entries: {
          codex: agentMetadataEntryFixture({
            adapter: "codex",
            runtimeFingerprint:
              intents.resolutions.discuss.selection!.runtimeFingerprint,
            models: [model],
            probe: agentProbeFixture({
              id: "codex",
              name: "Codex",
              state: "ready",
              chatCapable: true,
            }),
          }),
        },
        definitions: [],
        permissionModes: {
          codex: ["requestApproval", "approveForMe", "fullAccess"],
        },
        initializationStates: { codex: "ready" },
        modelDiscovery: { codex: { state: "ready", detail: null } },
        conversationAvailable: { codex: true },
        connectionStates: { codex: "connected" },
        connectionDetails: {},
      };
    if (command === "start_and_send_agent_message") {
      window.calls.push(structuredClone(args));
      return new Promise(() => {});
    }
    window.requests.push({ command, args });
    if (command === "send_agent_message") {
      if (window.failPlan) throw new Error("Plan admission failed");
      return {
        session: sessions.find((session) => session.id === args.sessionId),
        transcript: {
          events: [
            {
              eventId: "user:" + args.turnId,
              sequence: 2,
              kind: "userMessage",
              content: args.content,
              parts: [],
            },
          ],
        },
      };
    }
    if (command === "get_project_related_projection") {
      return { revision, sessions: sessions.map((session) => ({
        session,
        sessionViews: session.id === "settings-session" ? [] : session.id === "changes-session" && attention ? ["definition-plan", "subsessions"] : ["definition-plan"],
        eventCount: 1,
        unreadCount: 0,
        activeTurn:
          (new URLSearchParams(location.search).has("input") &&
            session.id === "settings-session") ||
          (attention && session.id === "child-session"),
      })) };
    }
    if (command === "list_agent_turns")
      return new URLSearchParams(location.search).has("input") &&
        args.sessionId === "settings-session"
        ? [
            {
              id: "turn:settings",
              sessionId: "settings-session",
              eventId: "event-settings-session",
              model: "model",
              reasoningEffort: "high",
              serviceTier: null,
              actionExecutionId: null,
              permissionMode: "requestApproval",
              inputFingerprint: null,
              status: "running",
              phase: "streaming",
              outcome: null,
              providerTurnId: null,
              startedAtMs: Date.now(),
              finishedAtMs: null,
              error: null,
              revision: 1,
            },
          ]
        : [];
    if (command === "get_project_session_page") {
      return { sessions: sessions.filter(session => session.sessionSpace === "changes" && !session.parentSessionId).map(session => ({ session })), nextCursor: null };
    }
    if (command === "get_session_navigation_projection") {
      const session = sessions.find(item => item.id === args.sessionId);
      if (session) return { session, sessionViews: session.id === "changes-session" && attention ? ["definition-plan", "subsessions"] : [], eventCount: 1, activeTurn: false, unreadCount: 0 };
    }
    if (command === "list_agent_sessions") return sessions;
    if (command === "mark_agent_session_read")
      return sessions.find((session) => session.id === args.sessionId);
    if (command === "archive_agent_session") {
      const session = sessions.find((session) => session.id === args.sessionId);
      session!.status = "archived";
      revision++;
      return session;
    }
    if (command === "list_agent_events") {
      const created = args.sessionId === "changes-session";
      const governanceAnswer =
        recordedAnswer && args.sessionId === "settings-session"
          ? structuredClone(recordedAnswer)
          : null;
      return {
        hasMore: false,
        beforeCursor: null,
        historySnapshotGeneration: 1,
        history: { kind: "loaded" },
        governanceReadThroughSequence: null,

        definitionSaveCommands: [], definitionSaveResults: [],
        messages: [
          {
            eventId: "event-" + args.sessionId,
            sequence: 1,
            kind: "assistantMessage",
            content: "Complete",
            parts: created
              ? [
                  {
                    id: "before-create",
                    kind: "text",
                    text: "Before creating the Change",
                    status: "complete",
                    toolName: null,
                    arguments: null,
                    result: null,
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                  },
                  {
                    id: "tool",
                    kind: "toolCall",
                    toolName: "sdable_create_change",
                    toolData: { name: "sdable_create_change", kind: "other" },
                    status: "complete",
                    text: "",
                    arguments: null,
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                    result: JSON.stringify({
                      error: null,
                      result: {
                        isError: false,
                        structuredContent: {
                          id: "change:evidence-long",
                          projectId: baseSession.projectId,
                          title: "Evidence relationship audit",
                          stage: "Draft",
                          description:
                            "A compact description of the new Change.",
                        },
                        content: [],
                      },
                    }),
                  },
                  {
                    id: "after-create",
                    kind: "text",
                    text: "After creating the Change",
                    status: "complete",
                    toolName: null,
                    arguments: null,
                    result: null,
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                  },
                ]
              : [
                  {
                    id: "text",
                    kind: "text",
                    text: "Settings discussion",
                    status: "complete",
                    toolName: null,
                    arguments: null,
                    result: null,
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                  },
                  {
                    id: "request",
                    kind: "toolCall",
                    toolName: "sdable_request_user_input",
                    status: "complete",
                    text: "",
                    arguments: "{}",
                    result: "{}",
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                  },
                  {
                    id: "after",
                    kind: "text",
                    text: "After the answer",
                    status: "complete",
                    toolName: null,
                    arguments: null,
                    result: null,
                    argumentsTruncated: false,
                    resultTruncated: false,
                    actionExecutionId: null,
                  },
                ],
          },
        ],
        governanceEvents: governanceAnswer ? [governanceAnswer] : [],
      };
    }
    return invoke(command, args);
  },
  { shouldMockEvents: true },
);
const initialUrl = new URL(location.href);
if (initialUrl.searchParams.has("projects")) {
  initialUrl.searchParams.delete("scenario");
  history.replaceState(null, "", initialUrl);
}
createRoot(document.getElementById("root")!).render(<App />);
