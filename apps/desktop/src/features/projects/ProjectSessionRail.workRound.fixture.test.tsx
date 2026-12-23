import { expect, test as base, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { getProjectionSignal } from "../../actions/subscriptions";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { render, cleanup } from "vitest-browser-react/pure";
import {
  agentSessionFixture,
  changeFixture,
  changeRuntimeFixture,
} from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { changeQueries } from "../../state/project/changeQueries";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import type { Change, ChangeSummary } from "../../types/change";
import type {
  ChangeSummaryProjection,
  SessionProjection,
  WorkRoundListSummary,
} from "../../types/projection";
import { ProjectSessionRail } from "./ProjectSessionRail";
import { WorkRoundProgress } from "./WorkRoundProgress";
import { useWorkRoundHistory } from "./useWorkRoundHistory";

export const blockerTitle = "请确认下一轮执行时应如何处理旧配置与新配置之间的兼容性，以及默认值应当采用哪个版本";
export const t = locales["zh-CN"];
const noop = () => {};
export function workRound(
  overrides: Partial<WorkRoundListSummary> = {},
): WorkRoundListSummary {
  return {
    playing: true,
    pauseReason: null,
    working: true,
    awaitingHuman: false,
    round: {
      roundId: "round:2",
      ordinal: 1,
      role: "worker",
      expectedOutcome: "readyOrBlockerCommand",
      outcome: null,
    },
    workerSessionId: "worker:working",
    latestSessionId: "worker:working",
    boundSessionIds: ["worker:working"],
    ...overrides,
  };
}

export function projectionItem(
  change: Change,
  workRoundSummary: WorkRoundListSummary | undefined,
): ChangeSummaryProjection {
  const {
    description: _description,
    requirements: _requirements,
    specImpacts: _impacts,
    ...summary
  } = change;
  const {
    attempt: _attempt,
    actionExecutions: _actions,
    actionApplicability: _applicability,
    acceptProgress: _accept,
    ...runtime
  } = changeRuntimeFixture({
    state: {
      stage: "running",
      activity: { kind: "idle" },
      attention: null,
      notices: [],
    },
  });
  return {
    ...runtime,
    change: { ...summary, hasDescription: true },
    ...(workRoundSummary ? { workRound: workRoundSummary } : {}),
  };
}

export function session(
  project: string,
  changeId: string,
  id: string,
  title: string,
): SessionProjection {
  return {
    session: agentSessionFixture({
      id,
      projectId: project,
      adapter: "codex",
      status: "connected",
      title,
      subject: { kind: "change", changeId },
    }),
    sessionViews: [],
    activeTurn: false,
    eventCount: 1,
    unreadCount: 0,
  };
}

export const test = base
  .extend("showProgress", false)
  .extend("rail", async ({ showProgress }, { onCleanup }) => {
    const projectId = `rail-work-round:${crypto.randomUUID()}`;
    onCleanup(async () => {
      await cleanup();
      changeQueries.releaseProject(projectId);
      clearMocks();
    });
    const workspace = createWorkspaceStore();
    workspace.selectProject(projectId);
    const change = (id: string, title: string, stage: ChangeSummary["stage"]) =>
      changeFixture({ id, projectId, stage, title });
    const items: ChangeSummaryProjection[] = [
      projectionItem(
        change("working", "Working change", "Running"),
        workRound({ executorWait: "waiting" }),
      ),
      projectionItem(
        change("reviewing", "Reviewing change", "Running"),
        workRound({
          round: {
            roundId: "round:14",
            ordinal: 13,
            role: "reviewer",
            expectedOutcome: "formalReview",
            outcome: null,
          },
          latestReview: { roundId: "round:14", submissionOrdinal: 1, approved: null },
          workerSessionId: "worker:reviewing",
          latestSessionId: "reviewer:reviewing",
          boundSessionIds: ["worker:reviewing", "reviewer:reviewing"],
        }),
      ),
      projectionItem(
        change("blocking", "Blocking change", "Running"),
        workRound({
          playing: false,
          working: false,
          awaitingHuman: true,
          pauseReason: "humanBlocker",
          pendingBlockers: {
            count: 2,
            firstId: "blocker:first",
            firstTitle: blockerTitle,
            workerSessionId: "worker:blocking",
          },
          workerSessionId: "worker:blocking",
          latestSessionId: "worker:blocking",
          boundSessionIds: ["worker:blocking"],
        }),
      ),
      projectionItem(
        change("paused", "Paused change", "Running"),
        workRound({
          playing: false,
          working: false,
          pauseReason: "humanPaused",
          workerSessionId: "worker:paused",
          latestSessionId: "worker:paused",
          boundSessionIds: ["worker:paused"],
        }),
      ),
      projectionItem(
        change("settled", "Settled change", "Ready"),
        workRound({
          working: false,
          round: {
            roundId: "round:s",
            ordinal: 1,
            role: "closed",
            expectedOutcome: "readyOrBlockerCommand",
            outcome: "ready",
          },
          latestReview: { roundId: "round:s", submissionOrdinal: 1, approved: true },
          workerSessionId: "worker:settled",
          lastActiveSessionId: "reviewer:settled",
          latestSessionId: "reviewer:settled",
          boundSessionIds: ["worker:settled", "reviewer:settled"],
        }),
      ),
      projectionItem(
        change("stopped", "Stopped change", "Running"),
        workRound({
          playing: false,
          working: false,
          pauseReason: "humanStopped",
          round: {
            roundId: "round:stopped",
            ordinal: 1,
            role: "closed",
            expectedOutcome: "readyOrBlockerCommand",
            outcome: "stopped",
          },
          workerSessionId: null,
          latestSessionId: null,
          boundSessionIds: [],
        }),
      ),
      projectionItem(
        change("failed", "Failed change", "Running"),
        workRound({
          working: false,
          round: {
            roundId: "round:failed",
            ordinal: 1,
            role: "closed",
            expectedOutcome: "readyOrBlockerCommand",
            outcome: "failed",
          },
          workerSessionId: null,
          latestSessionId: null,
          boundSessionIds: [],
        }),
      ),
      projectionItem(
        change("no-round", "No round change", "Running"),
        undefined,
      ),
      projectionItem(
        change("waiting", "Waiting change", "Running"),
        workRound({
          working: false,
          round: {
            roundId: "round:waiting",
            ordinal: 1,
            role: "worker",
            expectedOutcome: "readyOrBlockerCommand",
            outcome: null,
          },
          executorWait: "waiting",
          workerSessionId: "worker:waiting",
          latestSessionId: "worker:waiting",
          boundSessionIds: ["worker:waiting"],
        }),
      ),
      projectionItem(
        change("needs-action", "Executor action change", "Running"),
        workRound({
          working: false,
          round: {
            roundId: "round:needs-action",
            ordinal: 1,
            role: "worker",
            expectedOutcome: "readyOrBlockerCommand",
            outcome: null,
          },
          executorWait: "needsAction",
          workerSessionId: "worker:needs-action",
          latestSessionId: "worker:needs-action",
          boundSessionIds: ["worker:needs-action"],
        }),
      ),
    ];
    const sessions: SessionProjection[] = [
      session(projectId, "working", "worker:working", "Worker working"),
      session(
        projectId,
        "working",
        "independent:working",
        "Independent working",
      ),
      session(projectId, "reviewing", "worker:reviewing", "Worker reviewing"),
      session(
        projectId,
        "reviewing",
        "reviewer:reviewing",
        "Reviewer reviewing",
      ),
      session(projectId, "blocking", "worker:blocking", "Worker blocking"),
      session(
        projectId,
        "blocking",
        "independent:blocking",
        "Independent blocking",
      ),
      session(projectId, "paused", "worker:paused", "Worker paused"),
      session(projectId, "settled", "worker:settled", "Worker settled"),
      session(projectId, "settled", "reviewer:settled", "Reviewer settled"),
    ];
    const selectedChanges: string[] = [];
    const selectedSessions: string[] = [];
    const selectedBlockers: string[] = [];
    const configuredExecutors: string[] = [];
    let railReads = 0;
    const historyReads: unknown[] = [];
    const commands: string[] = [];
    let setProgressVisible: (visible: boolean) => void = noop;
    const round14 = {
      roundId: "round:14",
      ordinal: 13,
      role: "reviewer",
      expectedOutcome: "formalReview",
      workerSessionId: "worker:reviewing",
      reviewSessionId: "reviewer:reviewing",
      submissionId: "submission:14",
      submissionStatus: "completed",
      outcome: null,
      createdAtMs: 1,
      closedAtMs: null,
    };
    const round15 = {
      ...round14,
      roundId: "round:15",
      ordinal: 14,
      role: "worker",
      expectedOutcome: "readyOrBlockerCommand",
      workerSessionId: "worker:15",
      reviewSessionId: null,
      submissionId: null,
      submissionStatus: null,
      createdAtMs: 3,
    };
    const host: {
      currentRound: typeof round14 | typeof round15 | null;
      historyRows: object[];
      holdRead: boolean;
      pendingRead?: () => void;
    } = { currentRound: round14, historyRows: [round14], holdRead: false };
    let setPublishedSessions: (rows: SessionProjection[]) => void = noop;
    mockIPC(
      (command, payload) => {
        commands.push(command);
        if (command === "get_projection_invalidation_revision") return 1;
        if (command === "get_session_rail_changes") {
          railReads++;
          const snapshot = () => ({ items, nextCursor: null, sessions });
          if (host.holdRead)
            return new Promise((resolve) => {
              host.pendingRead = () => resolve(snapshot());
            });
          return snapshot();
        }
        if (command === "get_project_session_page")
          return { sessions: [], nextCursor: null };
        if (command === "get_work_round_projection") {
          historyReads.push(payload);
          return { round: host.currentRound, history: host.historyRows };
        }
        if (command === "read_session_realtime_snapshot") {
          return { epoch: "fixture", sequence: 0, sessionId: null, changeId: null, queues: [], interactions: [],
            permissionAttention: [], connectionStates: {}, definition: { sessionRevision: 0, changeRevision: 0 },
            activity: sessions.filter(row => row.activeTurn).map(row => ({ sessionId: row.session.id, active: true })) };
        }
        if (command === "get_session_navigation_projection")
          return sessions.find(
            (row) =>
              row.session.id === (payload as { sessionId: string }).sessionId,
          );
        throw new Error(`Unexpected Host IPC: ${command}`);
      },
      { shouldMockEvents: true },
    );

    function Progress() {
      const history = useWorkRoundHistory(projectId, "reviewing");
      return <WorkRoundProgress t={t} history={history} control={null} onOpenSession={() => {}} />;
    }

    function Harness() {
      const [collapsedChanges, setCollapsedChanges] = useState<
        Record<string, boolean>
      >({});
      const [published, setPublished] = useState(sessions);
      setPublishedSessions = setPublished;
      const [progressVisible, setVisible] = useState(showProgress);
      setProgressVisible = setVisible;

      return (
        <>
          {progressVisible && <Progress />}
          <ProjectSessionRail
            projectId={projectId}
            activeSpace="changes"
            behaviorSpace={null}
            sessions={published.map((row) => row.session)}
            initializedSessions={published.map((row) => row.session)}
            behaviorSessions={[]}
            selectedChangeId={null}
            connectedSessionId={null}
            changeOrder={[]}
            sessionOrder={{}}
            collapsedChanges={collapsedChanges}
            expandedChanges={{}}
            t={t}
            intentReady={() => true}
            agentConfigurationRequired={false}
            onConfigureAgent={() => {
              configuredExecutors.push("executor");
            }}
            openPendingOverallSession={noop}
            openPendingBehaviorSession={noop}
            openNewSession={noop}
            selectBehaviorSession={noop}
            selectOverallSession={noop}
            selectProjectSession={noop}
            selectRailChange={(changeId) => {
              selectedChanges.push(changeId);
            }}
            selectRailSession={(changeId, sessionId) => {
              selectedChanges.push(changeId);
              selectedSessions.push(sessionId);
            }}
            onOpenBlocker={(changeId, blockerId) => {
              selectedChanges.push(changeId);
              selectedBlockers.push(blockerId);
            }}
            toggleCollapsed={(changeId, collapsed) =>
              setCollapsedChanges((current) => ({
                ...current,
                [changeId]: !collapsed,
              }))
            }
            toggleExpanded={noop}
            startChangeDrag={noop}
            startSessionDrag={noop}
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
        </>
      );
    }

    const { container } = await render(
      <WorkspaceStoreContext.Provider value={workspace}>
        <Harness />
      </WorkspaceStoreContext.Provider>,
    );

    const pinned = () => container!.querySelector(".chat-change-running")!;
    const scroll = () => container!.querySelector(".chat-session-scroll")!;
    const group = (within: Element, title: string) =>
      [...within.querySelectorAll<HTMLElement>(".chat-change-group")].find(
        (node) =>
          node
            .querySelector(".chat-change-group__title")
            ?.textContent?.includes(title),
      )!;
    const summary = (within: Element, title: string) =>
      group(within, title).querySelector<HTMLButtonElement>(
        ".chat-change-group__work-round",
      )!;
    const row = (within: Element, title: string) =>
      [...within.querySelectorAll<HTMLButtonElement>(".global-work-item")].find(
        (node) => node.textContent?.includes(title),
      );

    const currentProgress = () =>
      container!.querySelector(".work-round-progress [aria-current='step']");
    if (showProgress) {
      await vi.waitFor(() =>
        expect(currentProgress()?.textContent).toContain(t.workRoundSubmissionNumber(1)),
      );
    }
    const publishRotation = async (update: object) =>
      emit("sdable-projection-invalidated", {
        revision: getProjectionSignal().revision + 1,
        domain: "change",
        projectId,
        resourceId: "reviewing",
        coordinatorOnly: true,
        ...update,
      });
    const activity = (
      roundId: string,
      sessionId: string,
      working: boolean,
    ) => ({
      workRoundSummary: {
        scope: { roundId, sessionId },
        status: {
          playing: true,
          working,
          awaitingHuman: false,
          pendingBlockers: null,
        },
      },
    });
    await vi.waitFor(() =>
      expect(group(pinned(), "Working change")).toBeDefined(),
    );
    return {
      projectId,
      container,
      items,
      sessions,
      selectedChanges,
      selectedSessions,
      selectedBlockers,
      configuredExecutors,
      historyReads,
      commands,
      railReads: () => railReads,
      host,
      round14,
      round15,
      change,
      pinned,
      scroll,
      group,
      summary,
      row,
      currentProgress,
      publishRotation,
      activity,
      setProgressVisible,
      setPublishedSessions,
    };
  });
export const progressTest = test.extend("showProgress", true);
