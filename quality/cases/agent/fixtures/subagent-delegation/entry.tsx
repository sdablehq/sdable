import { session } from "./useProjectEntryModel";
import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc";
import type { AgentTurn } from "@desktop/types/session";
import type { PermissionAttention as AgentPermissionAttention } from "@desktop/types/agentInteraction";
import { ProjectEntry } from "@desktop/features/projects/ProjectEntry";
import "@desktop/styles/app.scss";
export type Call = { command: string; args: Record<string, unknown> };
export interface SubagentBrowser {
    patchModel: (patch: Partial<import("./useProjectEntryModel").SubagentModelState>) => void;
    emit: (event: string, payload: AgentTurn) => void;
    calls: Call[];
    turnRows: AgentTurn[];
    failReads: number;
    refuseReads: boolean;
    turn: (
      id: string,
      status: AgentTurn["status"],
      outcome: AgentTurn["outcome"],
      revision: number,
      error?: string | null,
    ) => AgentTurn;
    heldRead: boolean;
    resolveRead: (value: AgentTurn[]) => void;
    attentionRows: AgentPermissionAttention[];
  }
declare const window: Window & typeof globalThis & SubagentBrowser;
export function mountFixture(container: HTMLElement) {

window.calls = [];
window.turnRows = [];
window.attentionRows = [];
window.heldRead = false;
window.failReads = 0;
window.refuseReads = false;
window.turn = (id, status, outcome, revision, error = null) => ({
  id,
  sessionId: "child-a",
  eventId: "event-" + id,
  model: "test-model",
  reasoningEffort: null,
  serviceTier: null,
  actionExecutionId: null,
  permissionMode: null,
  inputFingerprint: null,
  status,
  phase: ["completed", "failed", "interrupted"].includes(status)
    ? "terminal"
    : "streaming",
  outcome,
  providerTurnId: null,
  startedAtMs: id === "turn-1" ? 1 : 2,
  finishedAtMs: outcome ? 3 : null,
  error,
  revision,
});
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ command, args });
    if (command === "get_session_navigation_projection") {
      const id = String(args.sessionId);
      return { session: session(id, id.startsWith("child-") ? "worker-a" : null), sessionViews: id === "worker-a" ? ["subsessions"] : [], activeTurn: false, eventCount: 1, unreadCount: 0, workRound: null };
    }
    if (command === "list_agent_turns") {
      if (window.refuseReads)
        throw { kind: "notAdmitted", reason: "applicationClosing" };
      if (window.failReads-- > 0) throw Error("Turn read failed");
      if (window.heldRead)
        return new Promise((resolve) => {
          window.resolveRead = resolve;
        });
      return window.turnRows.filter(turn => turn.sessionId === args.sessionId);
    }
    if (command === "read_project_plan_entry") return {
      epoch: "fixture", sessionRevision: 1, available: false, complete: false, anchors: [], initiativeEntries: [],
    };
    if (command === "list_agent_events")
      return {
        messages: [],
        messageRevisions: {},
        hasMore: false,
        beforeCursor: null,
        historySnapshotGeneration: 1,
        history: { kind: "loaded" },
        governanceEvents: [],
        governanceReadThroughSequence: null,

        definitionSaveCommands: [], definitionSaveResults: [],
      };
    if (command === "list_evidence_reviews")
      return { revision: 1, reviews: [], nextCursor: null };
    if (command === "list_session_messages")
      return { paused: false, error: null, messages: [] };
    if (command === "get_agent_permission_attention")
      return window.attentionRows ?? [];
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture", sessionId: String(args.sessionId), interactions: [], permissionAttention: window.attentionRows });
    if (command === "get_agent_interaction") return [];
    throw Error("Unexpected command: " + command);
  },
  { shouldMockEvents: true },
);
return render(<ProjectEntry
    selectedProject={{
      id: "project-a",
      name: "Project A",
      sourcePath: "/source",
      managementPath: "/managed",
      sdablePath: "/source/.sdable",
      gitStatus: "existing",
      available: true,
    }}
    onProjectSelected={() => {}}
  />, { container });
}
