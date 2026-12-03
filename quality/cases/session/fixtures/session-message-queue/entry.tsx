import { render } from "vitest-browser-react/pure";
import { useEffect } from "react";
import { messageInput, readMessageInput } from "./input";
import type { SessionMessageQueue } from "@desktop/lib/desktop";
import type { AgentInteractionRequest } from "@desktop/types/agentInteraction";
import type { AgentTurn } from "@desktop/types/session";
import { agentModelFixture, agentTurnFixture, sessionEventFixture } from "../../../../fixtures/data/domain-data";
import { assistantThreadFixtureProps } from "../../../../fixtures/data/assistant-thread";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { QueueFixtureState } from "./state";
import { agentSessionFixture } from "../../../../fixtures/data/domain-data";
import { projectEntryModelFixture } from "../../../application/fixtures/project-entry-model";
import {
  projectEntryLifecycleActionsFixture,
  projectEntryProjectActionsFixture,
} from "../../../application/fixtures/project-entry-actions";
import { useProjectEntrySessionActions } from "@desktop/features/projects/useProjectEntrySessionActions";
import { locales } from "@desktop/i18n/locales";
import { useProjectScope } from "@desktop/state/project/useProjectStore";
import { useMemo, useState } from "react";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { installApplicationErrorReporting } from "@desktop/lib/applicationErrorReporting";
declare const window: Window & typeof globalThis & QueueFixtureState;
export function mountFixture(container: HTMLElement, search: string) {

window.calls = [];
window.reject = false;
window.hold = false;
window.steering = { supported: false, available: false };
window.steerResult = "injected";
window.loseReceipt = false;
window.running = true;
window.deliveries = [];
window.queueEventHandler = (event) => {
  void emit("sdable-session-queue-error", event.payload);
};
window.inputs = [
  {
    turnId: "turn:1",
    revision: 0,
    input: messageInput("first"),
    state: "pending",
  },
  {
    turnId: "turn:2",
    revision: 0,
    input: messageInput("second"),
    state: "pending",
  },
];
window.paused = false;
window.pauseReason = null;
window.queueError = null;
let realtimeSequence = 0;
const transcriptInputs = () => window.inputs.filter(item => item.transcriptSequence != null || item.state === "dispatched");
const queueSnapshot = (): SessionMessageQueue => ({
  messages: structuredClone(window.inputs),
  paused: window.paused,
  error: window.queueError ?? null,
  steering: structuredClone(window.steering),
  pauseReason: window.pauseReason ?? null,
});
const publishQueue = () => emit("sdable-session-realtime", {
  epoch: "fixture", sequence: ++realtimeSequence, kind: "queue", projectId: "project",
  sessionId: "session", changeId: null, entityId: "session", payload: queueSnapshot(),
});
let rerenderTranscript: () => void;
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ command, args });

    if (command === "list_agent_turns") {
      if (stringArgument(args, "sessionId") !== "session")
        throw Error("Unexpected fixture Session");
      return [agentTurnFixture({
        id: "turn:active", sessionId: "session", eventId: "input:active",
        status: window.running ? "running" : "completed",
        phase: window.running ? "streaming" : "terminal",
        finishedAtMs: window.running ? null : 2,
        revision: window.running ? 1 : 2,
      })] satisfies AgentTurn[];
    }
    if (command === "read_session_realtime_snapshot")
      return sessionRealtimeSnapshot({ epoch: "fixture",
        sessionId: "session",
        queue: queueSnapshot(),
        sequence: realtimeSequence,
      });
    if (command === "list_session_messages") return queueSnapshot();
    if (command === "enqueue_session_message") {
      if (window.hold)
        await new Promise<void>((resolve) => (window.release = resolve));
      if (
        window.reject ||
        window.inputs.some((item) =>
          item.state === "uncertain",
        )
      )
        throw { code: 90001, message: "Operation failed", data: { technicalDetail: "Admission refused" } };
      const turnId = stringArgument(args, "turnId");
      const input = readMessageInput(args.input);
      const item: QueueFixtureState["inputs"][number] = { turnId, revision: 0, input, state: "pending" };
      window.inputs.push(item);
      const steered = window.running && window.steering.supported && window.steering.available
        && !window.inputs.some(queued => queued !== item && ["pending", "dispatching", "steering"].includes(queued.state));
      if (!steered) {
        if (window.loseReceipt) throw Error("Accepted receipt lost");
        await publishQueue();
        return { outcome: "queued" };
      }
      window.deliveries.push({ turnId, input: structuredClone(input) });
      item.state = "steering";
      item.revision++;
      await publishQueue();
      if (window.hold)
        await new Promise<void>((resolve) => (window.release = resolve));
      if (window.steerResult === "unknown") {
        item.state = "uncertain";
        window.paused = true;
        window.pauseReason = "uncertain";
        window.steering.available = false;
        window.queueError = "Delivery unknown";
        await publishQueue();
        return { outcome: "uncertain", diagnostic: "Delivery unknown" };
      }
      if (window.steerResult === "idle") {
        item.state = "pending";
        item.revision++;
        window.steering.available = false;
        await publishQueue();
        return { outcome: "queued" };
      }
      item.state = "dispatched";
      item.transcriptSequence = window.inputs.length + 10;
      await publishQueue();
      rerenderTranscript();
      return { outcome: "steered" };
    }
    if (command === "cancel_agent_turn") return null;
    if (command === "get_startup_diagnostics") return [];
    if (command === "get_app_update") return { phase: "idle", error: null };
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "get_agent_interaction")
      return [] satisfies AgentInteractionRequest[];
    if (command === "resume_session_messages") {
      if (
        window.inputs.some((item) =>
          ["uncertain", "steering"].includes(item.state),
        )
      )
        throw Error("Unresolved delivery");
      window.inputs.forEach((item) => {
        if (item.state === "suspended") item.state = "pending";
      });
      window.paused = false;
      window.queueError = null;
      await publishQueue();
      return null;
    }
    if (command === "revise_session_message") {
      if (window.hold)
        await new Promise<void>((resolve) => (window.release = resolve));
      const item = window.inputs.find(
        (i) => i.turnId === stringArgument(args, "turnId"),
      );
      if (!item) throw Error("Missing fixture queue item");
      if (
        window.reject ||
        !["pending", "suspended", "uncertain"].includes(item.state)
      )
        throw {
          code: 90001,
          message: "Operation failed",
          data: { technicalDetail: "Message dispatch already started" },
        };
      if (args.content === null) {
        item.state = "removed";
        item.revision += 1;
      } else {
        item.input.content = stringArgument(args, "content");
        item.revision += 1;
      }
      await publishQueue();
      return null;
    }
    throw new Error(command);
  },
  { shouldMockEvents: true },
);
function App() {
  useEffect(() => installApplicationErrorReporting(), []);

  const projectScope = useProjectScope("project");
  const runningIds = window.running ? ["session"] : [];
  if (JSON.stringify(projectScope.store.getState().facts.activeSessionIds) !== JSON.stringify(runningIds)) {
    projectScope.store.setState(current => ({ ...current, facts: { ...current.facts, activeSessionIds: runningIds } }));
  }
  const [, setRevision] = useState(0);
  rerenderTranscript = () => setRevision((v) => v + 1);
  window.refresh = () => {
    void publishQueue();
    rerenderTranscript();
  };
  const locale = search.includes("locale=zh") ? "zh-CN" : "en-US";
  const session = agentSessionFixture({
    id: "session",
    projectId: "project",
    adapter: "codex",
    status: "connected",
  });
  const transcript = JSON.stringify(transcriptInputs());
  const events = useMemo(() => transcriptInputs().map((item, index) => sessionEventFixture({
    eventId: `user:${item.turnId}`, kind: "userMessage", sequence: item.transcriptSequence ?? index + 1,
    content: item.input.content, images: item.input.images, parts: [],
  })), [transcript]);
  const noop = () => {};
  const actions = useProjectEntrySessionActions({
    ...projectEntryModelFixture({
      projectScope,
      locale,
      t: locales[locale],
      agentMetadata: { configurationRevision: "fixture", entries: {}, definitions: [], conversationAvailable: { codex: true } },
      selectedChatSession: session,
      selectedChatSessionIdRef: { current: session.id },
      setChatStartError: noop,
      sessionHasActiveTurn: () => window.running,
    }),
    ...projectEntryLifecycleActionsFixture(),
    ...projectEntryProjectActionsFixture(),
    getAgentPermissionMode: () => "requestApproval",
  });
  return (
    <AssistantThread
      {...assistantThreadFixtureProps()}
      projectId="project"
      permissionModes={["requestApproval", "approveForMe", "fullAccess"]}
      events={events}
      locale={search.includes("locale=zh") ? "zh-CN" : "en-US"}
      composerIdentity="session"
      composerKey="fixture-input"
      isRunning={window.running}
      sessionId="session"
      modelSelectionEnabled={true}
      onSend={(content, images, selection) =>
        actions.submitAgentMessage(content, images, selection)
      }
      onCancel={() => actions.stopCurrentAgentTurn()}
      onAgentChange={() => {}}
      onPermissionModeChange={() => {}}
      agents={[]}
      agent="codex"
      models={[
        agentModelFixture({
          id: "m",
          name: "Model",
          supportedReasoningEfforts: [],
          inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null },
        }),
      ]}
      model="m"
      permissionMode="requestApproval"
      agentLabel="Agent"
      modelLabel="Model"
      reasoningEffortLabel="Reasoning"
      speedLabel="Speed"
      standardSpeedLabel="Standard"
      fastSpeedLabel="Fast"
      permissionModeLabel="Permissions"
      requestApprovalLabel="Ask"
      approveForMeLabel="Approve"
      fullAccessLabel="Full"
      sendLabel="Send"
      stopLabel="Stop"
      inputPlaceholder="Input"
      emptyLabel="Empty"
      planLabel="Plan"
      toolRunningLabel="Running"
      toolCompleteLabel="Complete"
      editLabel="Edit"
      editCancelLabel="Cancel"
      attachmentLabel="Attach"
      removeAttachmentLabel="Remove"
      copyLabel="Copy"
    />
  );
}
return render(<ErrorNotifications>
    <App />
  </ErrorNotifications>, { container });
}
