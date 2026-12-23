import { agentSessionFixture, agentTurnFixture } from "../../../../fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { EvidenceReviewDetail as EvidenceReview } from "@desktop/types/evidenceReview";
import type { SessionEvent } from "@desktop/types/session";
import { useState } from "react";
import { ProjectChatWorkspace } from "@desktop/features/projects/ProjectChatWorkspace";
import { locales } from "@desktop/i18n/locales";
import { ChangeWorkspaceSurface } from "@desktop/features/projects/ChangeWorkspaceSurface";
import { EvidenceReviewScope } from "@desktop/features/evidence/EvidenceReviewScope";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & {
    reviewStatus: EvidenceReview["status"];
    calls: Call[];
    failHistory: boolean;
    reviewPages: { older: SessionEvent[]; newer: SessionEvent[] } | null;
    reviewEvents: SessionEvent[] | null;
    continuationOverride?: EvidenceReview["continuation"];
    sendOutcome?: "success" | "completed";
    setReviewStatus: (value: EvidenceReview["status"]) => void;
    switchChild: () => void;
  };
export function createFixture() {

const parent = agentSessionFixture({
  id: "parent",
  projectId: "project",
  sessionSpace: "changes",
  subject: { kind: "change", changeId: "change" },
  status: "connected",
  title: "Parent",
  adapter: "codex",
  model: "parent-model",
});
const child = {
  ...parent,
  id: "child",
  parentSessionId: "parent",
  delegatedTask: "Inspect the fixtures",
  title: "Inspect fixtures",
  model: "child-model",
};
const otherChild = {
  ...child,
  id: "other-child",
  delegatedTask: "Inspect another fixture",
  title: "Other fixtures",
  model: "other-model",
};
const review = {
  ...parent,
  id: "review",
  trigger: null,
  title: "Do not infer from title",
  model: "review-model",
};
const reviewResult = (id: string) => ({
  projectId: "project",
  changeId: "change",
  reviewSessionId: id,
  executionId: "ready-request",
  createdAtMs: 123,
  status: window.reviewStatus,
  applicability: { state: "current" as const, reason: null },
  requirementKeys: ["req"],
  approvedCount: window.reviewStatus === "approved" ? 1 : 0,
  requirementCount: 1,
  policyDigest: "policy",
  materialBasis: "basis",
  requirements: [
    {
      id: "req",
      changeId: "change",
      kind: "openSpec" as const,
      spec: "proof",
      operation: "added" as const,
      content: "Frozen worker promise",
      scenarios: ["Observed scenario"],
      contentFingerprint: "frozen",
    },
  ],
  evidence: [],
  bindings: [],
  verdicts: ["approved", "changesRequested"].includes(window.reviewStatus)
    ? [
        {
          requirementKey: "req",
          approved: window.reviewStatus === "approved",
          reason: "Persisted result for " + id,
        },
      ]
    : null,
  previewContext: null,
  failure: window.reviewStatus === "failed" ? "Delivery failed" : null,
  failureDiagnostic: null,
  continuation: id === "review" && window.continuationOverride ? window.continuationOverride : { canContinue: false, reason: "This fixture has no proven continuation source", active: false, stopRequested: false, recoveryAvailable: false },
});
const formalReview = (id: string): EvidenceReview => {
  const record = reviewResult(id);
  return {
    ...record,
    status: record.status,
    codebase: ["approved", "changesRequested"].includes(record.status)
      ? {
          approved: record.status === "approved",
          summary: null,
          reason: "Saved codebase reason for " + id,
        }
      : null,
    verdicts:
      record.verdicts?.map((item) => ({
        ...item,
        summary: null,
        evidenceFeedback: [],
      })) ?? null,
    historicalBindingVerdicts: null,
  };
};
window.reviewStatus ??= "changesRequested";
window.calls = [];
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);
    window.calls.push({ command, args });
    if (command === "read_project_plan_entry") return {
      epoch: "fixture", sessionRevision: 1, available: false, complete: false, anchors: [], initiativeEntries: [],
    };
    if (command === "list_agent_events") {
      if (window.failHistory) throw Error("History unavailable");
      return {
        messages:
          stringArgument(args, "sessionId") === "review" && window.reviewPages
            ? args.beforeCursor
              ? window.reviewPages.older
              : window.reviewPages.newer
            : stringArgument(args, "sessionId") === "review" &&
                window.reviewEvents
              ? window.reviewEvents
              : [
                  {
                    eventId: "task",
                    sequence: 1,
                    kind: "systemNotice",
                    source: "delegated",
                    content: "Inspect the fixtures",
                    parts: [],
                  },
                ],
        messageRevisions: {},
        hasMore: Boolean(
          stringArgument(args, "sessionId") === "review" &&
          window.reviewPages &&
          !args.beforeCursor,
        ),
        beforeCursor:
          stringArgument(args, "sessionId") === "review" &&
          window.reviewPages &&
          !args.beforeCursor
            ? "older"
            : null,
        historySnapshotGeneration: 1,
        history: { kind: "loaded" },
        governanceEvents: [],
        governanceReadThroughSequence: null,

        definitionSaveCommands: [], definitionSaveResults: [],
      };
    }
    if (command === "list_agent_turns") return [];
    if (command === "get_session_navigation_projection") {
      const session = [parent, child, otherChild, review].find((item) => item.id === args.sessionId);
      return session ? { session, sessionViews: [], activeTurn: false, eventCount: 1, unreadCount: 0,
        workRound: session === parent || session === review ? { historical: false, commandsIntercepted: false } : null } : null;
    }
    if (command === "read_session_realtime_snapshot") {
      return sessionRealtimeSnapshot({ epoch: "fixture", sessionId: typeof args.sessionId === "string" ? args.sessionId : null,
        changeId: typeof args.changeId === "string" ? args.changeId : null });
    }
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_work_round_control") return { changeId: args.changeId, playing: true, updatedAtMs: 1 };
    if (command === "get_work_round_projection") {
      const round = { roundId: "round-1", ordinal: 0, role: "reviewer", expectedOutcome: "formalReview",
        workerSessionId: "parent", reviewSessionId: "review", submissionId: "submission", submissionStatus: "working",
        outcome: null, createdAtMs: 1, closedAtMs: null };
      return { round, history: [round] };
    }
    if (command === "list_evidence_reviews")
      return {
        revision: 1,
        reviews: [formalReview("review")],
        nextCursor: null,
      };
    if (command === "get_evidence_review")
      return formalReview(stringArgument(args, "reviewSessionId"));
    if (command === "send_agent_message") {
      if (window.sendOutcome === "completed") {
        window.reviewStatus = "changesRequested";
        window.continuationOverride = { canContinue: false, reason: "Formal review is complete", active: false, stopRequested: false, recoveryAvailable: false };
        return { code: 40001, message: "Formal review is complete", data: null };
      }
      return { session: review, turn: agentTurnFixture({ id: stringArgument(args, "turnId"), sessionId: "review", eventId: "review-input", status: "completed", phase: "terminal" }), transcript: { messages: [] }, eventCount: 1 };
    }
    if (command === "cancel_agent_turn") {
      window.continuationOverride = { canContinue: false, reason: "Stopping reviewer", active: true, stopRequested: true, recoveryAvailable: false };
      return;
    }
    throw Error("Unexpected " + command);
  },
  { shouldMockEvents: true },
);
function App() {
  const [viewed, setViewed] = useState<string | null>(null);
  const [selected, setSelected] = useState(parent);
  const [status, setStatus] =
    useState<EvidenceReview["status"]>("changesRequested");
  const [revision, setRevision] = useState(1);
  window.setReviewStatus = (next) => {
    window.reviewStatus = next;
    setStatus(next);
    setRevision((value) => value + 1);
  };
  window.switchChild = () => setViewed("other-child");
  return (
    <div style={{ height: 700 }}>
      <button onClick={() => setViewed("child")}>Open child</button>
      <button onClick={() => { setViewed(null); setSelected(review); }}>Open review</button>
      <button onClick={() => setSelected(parent)}>Back to worker</button>
      <EvidenceReviewScope projectId="project" changeId={selected.id === review.id ? "change" : null} revision={revision} locale="en-US">
      <ChangeWorkspaceSurface view="chat" header={<header className="workspace-page-header"><h2>Shared Change</h2></header>}
        stages={null} detail={null} preview={null} workRound={{ projectId: "project", changeId: "change", revision, stage: "Running" }}
        discussion={<ProjectChatWorkspace embedded
        chatSurface={{ kind: "established", sessionId: selected.id }}
        selectedSession={selected}
        viewedSubagent={viewed === "child" ? child : viewed === "other-child" ? otherChild : null}
        evidenceReviewBySessionId={{
          review: {
            requesterSessionId: "parent",
            readyRequestId: "ready-request",
            order: 2,
            status,
          },
        }}
        reviewRevision={revision}
        onReturnFromSubagent={() => setViewed(null)}
        changes={[]}
        t={locales["en-US"]}
        locale="en-US"
        sending={false}
        archivingSessionId={null}
        content={
          <div>
            <textarea
              aria-label="Parent draft"
              defaultValue="Keep this draft"
            />
            <input type="file" aria-label="Parent attachment" />
            <div
              className="assistant-thread__viewport"
              style={{ height: 100, overflow: "auto" }}
            >
              {Array.from({ length: 30 }, (_, index) => (
                <p key={index}>Parent line {index}</p>
              ))}
            </div>
          </div>
        }
        onBack={() => setSelected(parent)}
        onOpenDiscussion={() => {}}
        onOpenDetail={() => {}}
        onOpenPreview={() => {}}
        onArchive={() => {}}
      />} />
      </EvidenceReviewScope>
    </div>
  );
}
return <App />;
}
