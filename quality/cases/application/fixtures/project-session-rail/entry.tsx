import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import { agentSessionFixture, agentTurnFixture } from "../../../../fixtures/data/domain-data";
import { isRecord } from "../../../../contracts/value";

import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc";
import { useSessionCompletionReminders } from "@desktop/features/projects/useSessionCompletionReminders";
import { useWorkspaceSessionNavigation } from "@desktop/features/projects/useWorkspaceSessionNavigation";
import type { SessionSpace } from "@desktop/types/session";
import { createProjectStore, publishEstablishedSession } from "@desktop/state/project/projectStore";
import { createWorkspaceStore } from "@desktop/state/workspace/workspaceStore";
import { subscribeProjectDiscussionRailOrder } from "@desktop/features/projects/projectDiscussionRailOrder";
import { restoreChatRailLayout } from "@desktop/features/projects/sessionRailPresentation";
import type { WorkRoundListSummary } from "@desktop/types/projection";
import { emit } from "@tauri-apps/api/event";
declare const window: Window &
  typeof globalThis & {
    queryCompleted: boolean;
    selectedProjectSession: string | null;
    selectedRailChange: string | null;
    selectedRailSession: string | null;
    changeDragStarts: string[];
    sessionDragStarts: { changeId: string; sessionId: string }[];
    openNewSessionCalls: number;
    setRailSpace: (space: SessionSpace) => void;
    setRailRunning: (running: boolean) => void;
    selectFixtureSession: (sessionId: string | null) => void;
    publishTurnOutcome: (sessionId: string, turnId: string, outcome?: "completed" | "failed" | "interrupted") => void;
    establish: () => void;
    startSession: (id: string, startedAtMs: number) => void;
    finishSession: (id: string) => void;
    holdPageRead: () => void;
    releasePageRead: () => void;
    publishForeignActivity: (sessionId: string) => void;
    lastSnapshotSessionIds: string[];
  };
import { useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { ProjectSessionRail } from "@desktop/features/projects/ProjectSessionRail";
import { ChangeBoard } from "@desktop/features/projects/ChangeBoard";
import { locales } from "@desktop/i18n/locales";
const locale =
  new URLSearchParams(location.search).get("locale") === "en-US"
    ? "en-US"
    : "zh-CN";
let projectionRevision = 0;
const activeSessionIds = new Set([
  "change-session", "guide-session", "settings-session", "specs-session", "principles-session",
]);

function invalidateSession(sessionId: string) {
  void emit("sdable-projection-invalidated", {
    revision: ++projectionRevision,
    domain: "session",
    projectId: "project-1",
    resourceId: sessionId,
  });
}

let holdPageRead = false;
let pendingPageRead: (() => void) | null = null;
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);
    const search = new URLSearchParams(location.search);
    if (
      search.has("query-pending") &&
      (command === "query_changes" || command === "get_session_rail_changes")
    )
      return new Promise(() => {});
    const empty = search.has("empty-changes");
    const identity = search.has("identity");
    window.queryCompleted = true;
    if (search.has("query-error")) throw new Error("Fixture query failed");
    const capabilities = {
      editDraft: { status: "notApplicable" },
      editRuntimeSelection: { status: "notApplicable" },
      materializeDefinition: { status: "notApplicable" },
      approveAndRun: { status: "notApplicable" },
      stop: { status: "notApplicable" },
      resume: { status: "notApplicable" },
      remove: { status: "notApplicable" },
      rework: { status: "notApplicable" },
      accept: { status: "notApplicable" },
      recoverAccept: { status: "notApplicable" },
      completeAccept: { status: "notApplicable" },
      delete: { status: "notApplicable" },
      beginImplementation: { status: "notApplicable" },
      requestReady: { status: "notApplicable" },
      reportBlocker: { status: "notApplicable" },
    } as const;
    const runningWorkRound: WorkRoundListSummary = {
      playing: true,
      pauseReason: null,
      working: true,
      awaitingHuman: false,
      round: { roundId: "round:change-1", ordinal: 1, role: "worker", expectedOutcome: "readyOrBlockerCommand", outcome: null },
      workerSessionId: "worker:change-1",
      latestSessionId: "worker:change-1",
      boundSessionIds: ["worker:change-1"],
    };
    const repeatedWorkRound: WorkRoundListSummary = {
      ...runningWorkRound,
      round: { roundId: "round:change-2", ordinal: 0, role: "worker", expectedOutcome: "readyOrBlockerCommand", outcome: null },
      workerSessionId: "worker:change-2",
      latestSessionId: "worker:change-2",
      boundSessionIds: [],
    };
    const reviewingWorkRound: WorkRoundListSummary = {
      ...runningWorkRound,
      round: { roundId: "round:review", ordinal: 1, role: "reviewer", expectedOutcome: "formalReview", outcome: null },
      latestReview: { roundId: "round:review", submissionOrdinal: 1, approved: null },
      workerSessionId: "worker:review",
      latestSessionId: "reviewer:review",
      boundSessionIds: [],
    };
    const blockingWorkRound: WorkRoundListSummary = {
      ...runningWorkRound,
      playing: false,
      working: false,
      awaitingHuman: true,
      pauseReason: "humanBlocker",
      workerSessionId: "worker:blocking",
      latestSessionId: "worker:blocking",
      boundSessionIds: [],
    };
    const pausedWorkRound: WorkRoundListSummary = {
      ...runningWorkRound,
      playing: false,
      working: false,
      pauseReason: "humanPaused",
      workerSessionId: "worker:paused",
      latestSessionId: "worker:paused",
      boundSessionIds: [],
    };
    const settledWorkRound: WorkRoundListSummary = {
      ...runningWorkRound,
      working: false,
      round: { roundId: "round:settled", ordinal: 2, role: "closed", expectedOutcome: "readyOrBlockerCommand", outcome: "ready" },
      latestReview: { roundId: "round:settled", submissionOrdinal: 1, approved: true },
      workerSessionId: "worker:settled",
      latestSessionId: "worker:settled",
      boundSessionIds: [],
    };
    const running = {
      change: { id: "change-1", title: "Change group", stage: "Running" },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
      workRound: runningWorkRound,
    };
    const repeated = {
      change: {
        id: "change-2",
        title: "Change group similarly",
        stage: "Running",
      },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
      workRound: repeatedWorkRound,
    };
    const done = {
      change: { id: "done-1", title: "Done group", stage: "Done" },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
    };
    const draft = {
      change: { id: "draft-1", title: "Draft group", stage: "Draft" },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
    };
    const ready = {
      change: { id: "ready-1", title: "Ready group", stage: "Ready" },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
    };
    const workRoundStates = [
      { change: { id: "working-1", title: "Working change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities, workRound: runningWorkRound },
      { change: { id: "reviewing-1", title: "Reviewing change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities, workRound: reviewingWorkRound },
      { change: { id: "blocking-1", title: "Blocking change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities, workRound: blockingWorkRound },
      { change: { id: "paused-1", title: "Paused change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities, workRound: pausedWorkRound },
      { change: { id: "settled-1", title: "Settled change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities, workRound: settledWorkRound },
      { change: { id: "roundless-1", title: "Roundless change", stage: "Running" }, integrity: { status: "unavailable" }, state: { stage: "done" }, capabilities },
    ];
    const manyRunning = Array.from({ length: 12 }, (_, index) => ({
      change: {
        id: `many-${index}`,
        title: `Running group ${index}`,
        stage: "Running",
      },
      integrity: { status: "unavailable" },
      state: { stage: "done" },
      capabilities,
      workRound: { ...runningWorkRound, round: { ...runningWorkRound.round!, roundId: `round:many-${index}` }, workerSessionId: `worker:many-${index}`, latestSessionId: `worker:many-${index}`, boundSessionIds: [] },
    }));
    const page = (query: unknown) => {
      const stage = isRecord(query) ? query.stage : undefined;
      const items = empty
        ? []
        : search.has("many-running")
          ? manyRunning
          : search.has("work-round-states")
            ? stage && stage !== "Running"
              ? []
              : workRoundStates
            : search.has("mixed")
              ? [running, repeated, draft, ready]
              : search.has("no-running")
                ? [draft, ready]
                : stage === "Done"
                  ? identity
                    ? [done]
                    : []
                  : !stage || stage === "Running"
                    ? identity
                      ? [running, repeated]
                      : [running]
                    : [];
      return {
        items,
        nextCursor: search.has("paged") ? "cursor-1" : null,
        matchedCount: items.length,
        totalCount: items.length,
        version: "fixture:1",
      };
    };
    if (command === "query_change_counts") {
      const queries = Array.isArray(args.queries) ? args.queries : [];
      return queries.map(query => {
        const { matchedCount, totalCount } = page(query);
        return { matchedCount, totalCount, hasStoppableChanges: false };
      });
    }
    if (command === "get_session_rail_changes") {
      const window = page({ activeOnly: true, cursor: args.cursor, limit: 10 });
      const items = search.has("rail-boundaries")
        ? [{ ...running, workRound: { ...blockingWorkRound, pendingBlockers: {
          count: 2, firstId: "question-1", firstTitle: "确认范围", workerSessionId: "worker:blocking",
        } } }, draft]
        : window.items;
      const sessions = [changeSession, workerChangeSession, ...manyChangeSessions, ...(search.has("completion-reminder") ? [childSession] : [])];
      return { ...window, items, sessions: sessions.map(sessionProjection) };
    }
    if (command === "get_projection_invalidation_revision") return projectionRevision;
    if (command === "read_session_realtime_snapshot") {
      const requested = Array.isArray(args.sessionIds)
        ? new Set(args.sessionIds.filter((id): id is string => typeof id === "string"))
        : null;
      window.lastSnapshotSessionIds = [...(requested ?? [])];
      return {
        epoch: "fixture",
        sequence: 0,
        sessionId: null,
        changeId: null,
        queues: [],
        interactions: [],
        permissionAttention: [],
        connectionStates: {},
        definition: { sessionRevision: 0, changeRevision: 0 },
        activity: [...activeSessionIds].filter(sessionId => requested === null || requested.has(sessionId)).map(sessionId => ({ sessionId, active: true })),
      };
    }
    if (command === "get_project_related_projection") {
      return { sessions: [...overallSessions, ...behaviorSessions]
        .filter(session => session.sessionSpace === args.sessionSpace).map(sessionProjection) };
    }
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "get_orchestration") {
      return {
        snapshot: {
          configuration: {
            projectId: "project-1",
            revision: 1,
            paused: false,
            pauseReason: "",
            workLimit: 1,
            blockedLimit: 1,
            authorization: null,
          },
          tasks: [],
          requests: [],
          markers: [],
          backpressure: false,
        },
        failure: null,
        merged: [],
      };
    }
    if (command === "get_project_session_page") {
      const rows = search.has("empty-sessions") ? [] : projectPageSessions();
      const cursor = isRecord(args.cursor) ? args.cursor.sessionId : undefined;
      const start = typeof cursor === "string" ? Number(cursor) : 0;
      const sessions = rows.slice(start, start + 10);
      const result = {
        sessions: sessions.map(session => ({ session })),
        activeSessionIds: sessions.filter(session => activeSessionIds.has(session.id)).map(session => session.id),
        nextCursor:
          start + 10 < rows.length
            ? { sessionId: String(start + 10), startedAtMs: 0 }
            : null,
      };
      if (holdPageRead) return new Promise(resolve => { pendingPageRead = () => resolve(result); });
      return result;
    }
    return page(args.query);
  },
  { shouldMockEvents: true },
);
function sessionProjection(session: ReturnType<typeof agentSessionFixture>) {
  return { session, sessionViews: [], activeTurn: activeSessionIds.has(session.id), eventCount: 1, unreadCount: 0 };
}
const noop = () => {};
const projectSessions = Array.from({ length: 22 }, (_, index) =>
  agentSessionFixture({
    adapter: "codex",
    id: "project-session-" + (index + 1),
    projectId: "project-1",
    sessionSpace: "changes",
    subject: null,
    status: "connected",
    title: "Project session " + (index + 1),
  }),
);
const legacySessions = [
  agentSessionFixture({
    adapter: "codex",
    id: "legacy-session",
    projectId: "project-1",
    sessionSpace: null,
    subject: null,
    status: "connected",
    title: "Legacy session",
  }),
];
const freshSession = agentSessionFixture({
  adapter: "codex",
  id: "fresh-session",
  projectId: "project-1",
  sessionSpace: "changes",
  subject: null,
  status: "connected",
  title: "Fresh running session",
});
const changeSession = agentSessionFixture({
  adapter: "codex",
  id: "change-session",
  projectId: "project-1",
  sessionSpace: "changes",
  subject: { kind: "change", changeId: "change-1" },
  status: "connected",
  title:
    "A long Change Session title that extends underneath the right status icon",
  lastError: "Needs attention",
});
const childSession = {
  ...changeSession, id: "child-session", title: "Child session", parentSessionId: changeSession.id,
  delegatedFromTurnId: "parent-turn", delegatedTask: "Child session", delegatedOrder: 1,
};
const workerChangeSession = agentSessionFixture({
  adapter: "codex",
  id: "worker:change-1",
  projectId: "project-1",
  sessionSpace: "changes",
  subject: { kind: "change", changeId: "change-1" },
  status: "connected",
  title: "Worker change session",
});
const manyChangeSessions = Array.from({ length: 7 }, (_, index) =>
  agentSessionFixture({
    adapter: "codex",
    id: `many-session-${index}`,
    projectId: "project-1",
    sessionSpace: "changes",
    subject: { kind: "change", changeId: "many-0" },
    status: "connected",
    title: `Many session ${index + 1}`,
  }),
);
const overallSessions = (["guide", "settings"] as const).map((space) =>
  agentSessionFixture({
    adapter: "codex",
    id: space + "-session",
    projectId: "project-1",
    sessionSpace: space,
    subject: null,
    status: "connected",
    title: space + " Session",
  }),
);
const behaviorSessions = (["specs", "principles"] as const).map((space) =>
  agentSessionFixture({
    adapter: "codex",
    id: space + "-session",
    projectId: "project-1",
    sessionSpace: space,
    subject: null,
    status: "connected",
    title: space + " Session",
  }),
);
let freshEstablished = false;
function projectPageSessions() {
  const layout = JSON.parse(localStorage.getItem("sdable:chat-rail:project-1") ?? "null") as { sessions?: { project?: string[] } } | null;
  const order = layout?.sessions?.project ?? [];
  const rows = [...(freshEstablished || order.includes(freshSession.id) ? [freshSession] : []), ...projectSessions, ...legacySessions];
  const priority = (id: string) => order.includes(id) ? order.indexOf(id) : Number.MAX_SAFE_INTEGER;
  return rows.sort((left, right) => priority(left.id) - priority(right.id));
}
window.selectedProjectSession = null;
window.selectedRailChange = null;
window.selectedRailSession = null;
window.changeDragStarts = [];
window.sessionDragStarts = [];
window.openNewSessionCalls = 0;
window.lastSnapshotSessionIds = [];
const project = createProjectStore("project-1");
const workspace = createWorkspaceStore();
for (const session of [...projectSessions, ...legacySessions, changeSession, workerChangeSession, ...overallSessions, ...behaviorSessions]) {
  publishEstablishedSession(project, session, 1);
}
restoreChatRailLayout(workspace, "project-1");
if (workspace.read("project-1").chatRailSessionOrder.project?.includes(freshSession.id)) publishEstablishedSession(project, freshSession, 1);
subscribeProjectDiscussionRailOrder(workspace, error => { throw error; });
function Harness() {
  const { sessions: allSessions } = useSyncExternalStore(project.store.subscribe, project.store.getState).facts;
  const sessions = allSessions.filter(session => session.id.startsWith("project-session-") || session.id === freshSession.id);
  const order = useSyncExternalStore(workspace.store.subscribe, workspace.store.getState).projects["project-1"]!.chatRailSessionOrder;
  const [selected, setSelected] = useState<string | null>(null);
  const [space, setSpace] = useState<SessionSpace>("changes");
  useWorkspaceSessionNavigation(project, space, true);
  const completionReminders = useSessionCompletionReminders(true, selected);
  const [linked, setLinked] = useState<string | null>(null);
  const [expandedChanges, setExpandedChanges] = useState<Record<string, boolean>>({});
  const [collapsedChanges, setCollapsedChanges] = useState<Record<string, boolean>>({});
  const search = new URLSearchParams(location.search);
  const identity = search.has("identity");
  const identityColors: Record<string, number> | undefined = search.has("rail-boundaries")
    ? { "change-1": 0, "draft-1": 1 }
    : identity ? { "change-1": 0, "change-2": 0 } : undefined;
  window.setRailSpace = setSpace;
  window.setRailRunning = running => {
    if (running) activeSessionIds.add(changeSession.id);
    else activeSessionIds.delete(changeSession.id);
    invalidateSession(changeSession.id);
  };
  window.selectFixtureSession = setSelected;
  window.publishTurnOutcome = (sessionId, turnId, outcome = "completed") => {
    emit("sdable-agent-turn-updated", agentTurnFixture({
      id: turnId, sessionId, eventId: "assistant:" + turnId, status: outcome, phase: "terminal", outcome,
    }));
  };
  window.establish = () => {
    freshEstablished = true;
    publishEstablishedSession(project, freshSession, 1);
    window.startSession(freshSession.id, 100);
  };
  window.startSession = (id, startedAtMs) => {
    const session = id === freshSession.id ? freshSession : allSessions.find(item => item.id === id);
    if (!session) throw new Error(`Unknown fixture Session ${id}`);
    activeSessionIds.add(id);
    emit("sdable-agent-turn-started", { sessionId: id, streamSessionId: id, startedAtMs, session });
    invalidateSession(id);
  };
  window.finishSession = id => {
    activeSessionIds.delete(id);
    emit("sdable-agent-turn-finished", { sessionId: id, streamSessionId: id });
    invalidateSession(id);
  };
  window.holdPageRead = () => {
    holdPageRead = true;
  };
  window.releasePageRead = () => {
    holdPageRead = false;
    const release = pendingPageRead;
    pendingPageRead = null;
    release?.();
  };
  window.publishForeignActivity = sessionId => {
    void emit("sdable-session-realtime", {
      epoch: "fixture",
      sequence: 99,
      kind: "activity",
      projectId: "other-project",
      sessionId: null,
      changeId: null,
      entityId: null,
      payload: [{ sessionId, active: false }],
    });
  };
  return (
    <div
      className="board-shell"
      style={{
        display: "flex",
        width: identity ? "900px" : "300px",
        height: "360px",
      }}
    >
      {identity && (
        <div style={{ width: "550px", overflow: "auto" }}>
          <ChangeBoard
            view="current"
            projectId="project-1"
            range={{ start: "2026-01-01T00:00", end: "2026-01-02T00:00" }}
            selectedChangeId={null}
            onSelectChange={noop}
            pendingChangeOperations={{}}
            refreshRevision={0}
            isDraftRunnable={() => false}
            onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}}
            onPrepareAccept={noop}
            onOpenChange={noop}
            onOpenChangeById={noop}
            changeStageLabel={(stage) => stage}
            t={locales[locale]}
            {...(identityColors ? { identityColors } : {})}
            linkedChangeId={linked}
            onLinkChange={setLinked}
          />
        </div>
      )}
      <ProjectSessionRail
        projectId="project-1"
        activeSpace={space}
        behaviorSpace={
          space === "specs" || space === "principles" ? space : null
        }
        sessions={allSessions}
        initializedSessions={[
          ...sessions,
          changeSession,
          workerChangeSession,
          ...overallSessions,
          ...manyChangeSessions,
        ]}
        behaviorSessions={behaviorSessions.filter(
          (session) => session.sessionSpace === space,
        )}
        selectedChangeId={null}
        {...(identityColors ? { identityColors } : {})}
        linkedChangeId={linked}
        onLinkChange={setLinked}
        connectedSessionId={selected}
        completionReminders={completionReminders}
        changeOrder={[]}
        sessionOrder={order}
        collapsedChanges={collapsedChanges}
        expandedChanges={expandedChanges}
        t={locales[locale]}
        intentReady={() => false}
        agentConfigurationRequired={true}
        onConfigureAgent={noop}
        openPendingOverallSession={noop}
        openPendingBehaviorSession={noop}
        openNewSession={() => {
          window.openNewSessionCalls += 1;
        }}
        selectBehaviorSession={noop}
        selectOverallSession={noop}
        selectProjectSession={(sessionId) => {
          window.selectedProjectSession = sessionId;
          setSelected(sessionId);
        }}
        selectRailChange={(changeId) => {
          window.selectedRailChange = changeId;
        }}
        selectRailSession={(changeId, sessionId) => {
          window.selectedRailChange = changeId;
          window.selectedRailSession = sessionId;
          setSelected(sessionId);
        }}
        toggleCollapsed={(changeId, collapsed) =>
          setCollapsedChanges((current) => ({
            ...current,
            [changeId]: !collapsed,
          }))
        }
        toggleExpanded={(changeId, expanded) =>
          setExpandedChanges((current) => ({
            ...current,
            [changeId]: !expanded,
          }))
        }
        startChangeDrag={(_event, changeId) => {
          window.changeDragStarts = [...window.changeDragStarts, changeId];
        }}
        startSessionDrag={(_event, changeId, sessionId) => {
          window.sessionDragStarts = [
            ...window.sessionDragStarts,
            { changeId, sessionId },
          ];
        }}
        enterChangeDrag={noop}
        enterSessionDrag={noop}
        dropChange={noop}
        dropSession={noop}
        endDrag={noop}
        startNewSessionPointer={noop}
        moveNewSessionPointer={noop}
        finishNewSessionPointer={noop}
        cancelNewSessionPointer={noop}
      />
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<Harness />);
