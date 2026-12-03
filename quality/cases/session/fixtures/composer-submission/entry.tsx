import type { AgentSubmissionResult } from "@desktop/features/chat/composerSubmission";
import type {
  AgentInitializationState,
  AgentPermissionMode,
  SessionEvent,
} from "@desktop/types/session";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { useState } from "react";
import { render } from "vitest-browser-react/pure";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
type View = {
  summary: boolean;
  pending: boolean;
  model: string;
  fail: boolean;
  bound: boolean;
  connectionRequired: boolean;
  initializationState: AgentInitializationState;
  permissionModes: AgentPermissionMode[];
};
declare const window: Window & {
  setMessages: (messages: SessionEvent[]) => void;
  setView: (patch: Partial<View>) => void;
  switchComposer: () => void;
  stopped: boolean;
  calls: { text: string; images: string[]; imageOffsets?: number[] }[];
  finishSubmission: (
    kind: AgentSubmissionResult["kind"],
    keepRunning?: boolean,
  ) => void;
};
export function mountFixture(container: HTMLElement) {
  window.calls = [];
  window.stopped = false;
  localStorage.setItem("sdable.locale", "en-US");

  mockIPC(
    (command) => {
      if (command === "read_session_realtime_snapshot")
        return sessionRealtimeSnapshot({ epoch: "fixture", sessionId: "s", interactions: [] });
      if (command === "get_agent_interaction") return [];
      if (command === "list_session_messages")
        return { messages: [], paused: false, error: null };
      throw new Error(command);
    },
    { shouldMockEvents: true },
  );
  function Harness() {
    const [messages, setMessages] = useState<SessionEvent[]>([]);
    window.setMessages = setMessages;
    const [running, setRunning] = useState(false);
    const [view, setView] = useState<View>({
      summary: false,
      pending: false,
      model: "test",
      fail: false,
      bound: false,
      connectionRequired: false,
      initializationState: "ready",
      permissionModes: ["requestApproval", "approveForMe", "fullAccess"],
    });
    window.setView = (patch) => setView((prev) => ({ ...prev, ...patch }));
    const [identity, setIdentity] = useState("session:a");
    window.switchComposer = () => {
      setIdentity("session:b");
    };
    const labels = {
      emptyLabel: "emptyLabel",
      inputPlaceholder: "inputPlaceholder",
      sendLabel: "sendLabel",
      runningLabel: "runningLabel",
      thinkingLabel: "thinkingLabel",
      planLabel: "planLabel",
      toolRunningLabel: "toolRunningLabel",
      toolCompleteLabel: "toolCompleteLabel",
      toolStoppedLabel: "toolStoppedLabel",
      stopLabel: "stopLabel",
      editLabel: "editLabel",
      editCancelLabel: "editCancelLabel",
      agentLabel: "agentLabel",
      modelLabel: "modelLabel",
      reasoningEffortLabel: "reasoningEffortLabel",
      speedLabel: "speedLabel",
      standardSpeedLabel: "standardSpeedLabel",
      fastSpeedLabel: "fastSpeedLabel",
      permissionModeLabel: "permissionModeLabel",
      requestApprovalLabel: "requestApprovalLabel",
      approveForMeLabel: "approveForMeLabel",
      fullAccessLabel: "fullAccessLabel",
      attachmentLabel: "attachmentLabel",
      removeAttachmentLabel: "removeAttachmentLabel",
      copyLabel: "copyLabel",
      commandLabel: "commandLabel",
    };
    return (
      <AssistantThread
        permissionModes={view.permissionModes}
        initializationState={view.initializationState}
        connectionRequired={view.connectionRequired}
        {...labels}
        key={identity}
        composerIdentity={identity}
        events={messages}
        locale="en-US"
        sessionId={view.bound ? identity : undefined}
        composerKey="fixture-input"
        agents={[]}
        agent="test"
        onAgentChange={() => {}}
        permissionMode="approveForMe"
        onPermissionModeChange={() => {}}
        models={[
          {
            id: "test",
            name: "Test",
            inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null },
            description: null,
            isDefault: true,
            defaultReasoningEffort: null,
            supportedReasoningEfforts: [],
            defaultServiceTier: null,
            supportedServiceTiers: [],
          },
        ]}
        model={view.model}
        modelSelectionEnabled={true}
        onCancel={async () => {
          window.stopped = true;
          setRunning(false);
        }}
        submissionPending={view.pending}
        isRunning={running}
        onSend={(text, images, _selection, imageOffsets) => {
          window.calls = [...(window.calls ?? []), { text, images, ...(imageOffsets.length ? { imageOffsets } : {}) }];
          if (view.fail)
            return Promise.reject(new Error("Summary request failed"));
          setRunning(true);
          return new Promise<AgentSubmissionResult>((resolve) => {
            window.finishSubmission = (kind, keepRunning = false) => {
              setRunning(keepRunning);
              if (keepRunning)
                setView((current) => ({ ...current, bound: true }));
              resolve({ kind });
            };
          });
        }}
      />
    );
  }
  return render(<Harness />, { container });
}
