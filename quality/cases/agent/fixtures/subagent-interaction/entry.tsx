import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc";
import type { AgentInteractionRequest } from "@desktop/types/agentInteraction";
import { AgentInteraction } from "@desktop/features/chat/AgentInteraction";
declare const window: Window &
  typeof globalThis & {
    requests: AgentInteractionRequest[];
    responses: Record<string, unknown>[];
    fail: boolean;
  };
export function mountFixture(container: HTMLElement) {

window.requests = ["child-1", "child-2"].map((sessionId, index) => ({
  processed: false, revision: 0, presentation: "modal" as const, parentSessionId: "parent",
  requestId: "request-" + (index + 1),
  sessionId,
  turnId: "turn-" + (index + 1),
  payload: {
    kind: "permission",
    arguments: {
      toolCall: {
        toolCallId: "tool-" + (index + 1),
        title: "Read file " + (index + 1),
        rawInput: {
          command: "cat /tmp/test-" + (index + 1),
          cwd: "/tmp",
          url: "https://example.test",
          permissions: { read: ["/tmp/test-1"], write: ["/tmp/output-1"] },
          environmentId: "env-1",
        },
        locations: [{ path: "/tmp/test-" + (index + 1) }],
      },
      _meta: {
        permission: {
          version: 1,
          title: "Read source",
          description: "Inspect the source",
        },
      },
      options: [
        {
          optionId: "allow-turn-" + (index + 1),
          name: "Allow for this turn",
          kind: "allow_once",
        },
        {
          optionId: "allow-session-" + (index + 1),
          name: "Allow for this session",
          kind: "allow_once",
        },
        { optionId: "deny-" + (index + 1), name: "Deny", kind: "reject_once" },
      ],
    },
  },
}));
window.responses = [];
window.fail = false;
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_agent_permission_attention") return [];
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture",sessionId:"parent",interactions:structuredClone(window.requests)});
    if (command === "get_agent_interaction") return window.requests;
    if (command === "respond_agent_interaction") {
      window.responses.push(args);
      if (window.fail) throw Error("Answer was not saved");
      window.requests.shift();
      return {
        eventId: "answer",
        sequence: 1,
        kind: "systemNotice",
        content: "recorded",
        parts: [],
      };
    }
    throw Error(command);
  },
  { shouldMockEvents: true },
);
return render(<AgentInteraction
    projectId="project"
    sessionId="parent"
    locale="en-US"
    active
    subagentTitles={{ "child-1": "Inspect source", "child-2": "Check tests" }}
  >
    <textarea aria-label="Parent composer" />
  </AgentInteraction>, { container });
}
