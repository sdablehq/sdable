import { expect, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { flushSync } from "react-dom";
import { getProjectionSignal } from "../../actions/subscriptions";
import {
  test,
  progressTest,
  blockerTitle,
  t,
  workRound,
  projectionItem,
  session,
} from "./ProjectSessionRail.workRound.fixture.test";

test("Rail 固定工作与 Human blocker，并隐藏轮次内部会话", async ({
  rail: { container, pinned, scroll, group, summary, row },
}) => {
  await vi.waitFor(() =>
    expect(
      pinned().querySelectorAll(".chat-change-list > .chat-change-group"),
    ).toHaveLength(5),
  );
  expect(
    [
      ...pinned().querySelectorAll(
        ".chat-change-running__list .chat-change-group__title-text",
      ),
    ].map((node) => node.textContent),
  ).toEqual([
    "Working change",
    "Reviewing change",
    "Blocking change",
    "Waiting change",
    "Executor action change",
  ]);
  expect(
    scroll().querySelectorAll(".chat-change-list > .chat-change-group"),
  ).toHaveLength(5);

  expect(summary(pinned(), "Working change").textContent).toBe(
    `${t.workRoundActivityImplementing} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(summary(pinned(), "Working change").textContent).not.toContain(
    t.workRoundExecutorWaiting,
  );
  expect(summary(pinned(), "Reviewing change").textContent).toBe(
    `${t.workRoundActivityReviewing} ${t.workRoundReviewNumber(1)}`,
  );
  expect(summary(pinned(), "Blocking change").textContent).toBe(
    `${t.workRoundBlockersPending(2)} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(summary(pinned(), "Waiting change").textContent).toBe(
    `${t.workRoundExecutorWaiting} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(summary(pinned(), "Executor action change").textContent).toBe(
    `${t.workRoundExecutorNeedsAction} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(
    summary(pinned(), "Waiting change").querySelector(
      "[data-work-round-column='activity'] [data-work-round-icon='pause']",
    ),
  ).not.toBeNull();
  expect(summary(pinned(), "Blocking change").getAttribute("title")).toBe(blockerTitle);
  expect(summary(scroll(), "Paused change").textContent).toBe(
    `${t.workRoundPauseHumanPaused} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(summary(scroll(), "Settled change").textContent).toBe(
    `${t.workRoundOutcomeReady} ${t.workRoundReviewApprovedNumber(1)}`,
  );
  expect(summary(pinned(), "Working change").getAttribute("aria-label")).toBe(
    `${t.workRoundActivityImplementing}, ${t.workRoundReviewNotSubmitted}`,
  );
  expect(
    group(scroll(), "No round change").querySelector(
      ".chat-change-group__work-round",
    ),
  ).toBeNull();

  expect(
    summary(pinned(), "Blocking change").getAttribute("aria-label"),
  ).toContain(blockerTitle);

  const stopped = summary(scroll(), "Stopped change");
  const failed = summary(scroll(), "Failed change");
  expect(stopped.textContent).toBe(
    `${t.workRoundOutcomeStopped} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(failed.textContent).toBe(
    `${t.workRoundOutcomeFailed} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(row(container, "Worker working")).toBeUndefined();
  expect(row(container, "Worker reviewing")).toBeUndefined();
  expect(row(container, "Reviewer reviewing")).toBeUndefined();
  expect(row(container, "Worker blocking")).toBeUndefined();
  expect(row(container, "Worker paused")).toBeUndefined();
  expect(row(container, "Worker settled")).toBeUndefined();
  expect(row(pinned(), "Independent working")).toBeDefined();
  expect(row(pinned(), "Independent blocking")).toBeDefined();
});

test("摘要右栏固定显示受审状态，仅左栏推进活动使用动效", async ({
  rail: { pinned, scroll, summary },
}) => {
  const columns = (within: Element, title: string) => [
    ...summary(within, title).querySelectorAll<HTMLElement>(
      "[data-work-round-column]",
    ),
  ];
  const working = columns(pinned(), "Working change");
  expect(working.map((column) => column.dataset.workRoundColumn)).toEqual([
    "activity",
    "review",
  ]);
  expect(
    working[0]!.querySelector(
      "[data-work-round-icon='loading'] .chat-change-group__work-round-spinner",
    ),
  ).not.toBeNull();
  expect(
    working[1]!.querySelector("[data-work-round-icon='notSubmitted']"),
  ).not.toBeNull();
  expect(
    working[1]!.querySelector(".chat-change-group__work-round-spinner"),
  ).toBeNull();

  const reviewing = columns(pinned(), "Reviewing change");
  expect(
    reviewing[1]!.querySelector("[data-work-round-icon='awaitingReview']"),
  ).not.toBeNull();
  expect(
    reviewing[1]!.querySelector(".chat-change-group__work-round-spinner"),
  ).toBeNull();
  expect(reviewing[1]!.textContent).toBe(t.workRoundReviewNumber(1));

  const settled = columns(scroll(), "Settled change");
  expect(
    settled[0]!.querySelector("[data-work-round-icon='pass']"),
  ).not.toBeNull();
  expect(
    settled[1]!.querySelector("[data-work-round-icon='pass']"),
  ).not.toBeNull();
  expect(settled[1]!.textContent).toBe(t.workRoundReviewApprovedNumber(1));
});

test("轮次摘要导航到当前 worker、reviewer、Human blocker 或执行者模块", async ({
  rail: {
    pinned,
    summary,
    selectedChanges,
    selectedSessions,
    selectedBlockers,
    configuredExecutors,
  },
}) => {
  await userEvent.click(summary(pinned(), "Working change"));
  expect(selectedSessions).toEqual(["worker:working"]);
  await userEvent.click(summary(pinned(), "Reviewing change"));
  expect(selectedSessions).toEqual(["worker:working", "reviewer:reviewing"]);
  expect(selectedChanges).toEqual(["working", "reviewing"]);
  await userEvent.click(summary(pinned(), "Blocking change"));
  expect(selectedSessions).toEqual(["worker:working", "reviewer:reviewing"]);
  expect(selectedChanges.at(-1)).toBe("blocking");
  expect(selectedBlockers).toEqual(["blocker:first"]);
  await userEvent.click(summary(pinned(), "Waiting change"));
  expect(configuredExecutors).toEqual(["executor"]);
  expect(selectedChanges.at(-1)).toBe("blocking");
  expect(selectedSessions).toEqual(["worker:working", "reviewer:reviewing"]);
  await userEvent.click(summary(pinned(), "Executor action change"));
  expect(configuredExecutors).toEqual(["executor", "executor"]);
  expect(selectedChanges.at(-1)).toBe("blocking");
  expect(selectedSessions).toEqual(["worker:working", "reviewer:reviewing"]);
});

test("Coordinator 摘要就地更新，不重新读取 Rail", async ({
  rail: { projectId, items, scroll, group, summary, railReads },
}) => {
  const readsBeforeDecision = railReads();
  const patch = {
    ...items.find((item) => item.change.id === "blocking")!.workRound!,
    awaitingHuman: false,
    pendingBlockers: null,
  };
  await emit("sdable-projection-invalidated", {
    revision: getProjectionSignal().revision + 1,
    domain: "change",
    projectId,
    resourceId: "blocking",
    coordinatorOnly: true,
    workRoundSummary: { summary: patch },
  });
  await vi.waitFor(() =>
    expect(group(scroll(), "Blocking change")).toBeDefined(),
  );
  expect(summary(scroll(), "Blocking change").textContent).toBe(
    `${t.workRoundPaused} ${t.workRoundReviewNotSubmitted}`,
  );
  expect(railReads() - readsBeforeDecision).toBe(0);
});

progressTest(
  "非当前角色或轮次的活动不改变当前摘要",
  async ({
    rail: {
      round14,
      round15,
      publishRotation,
      activity,
      pinned,
      summary,
      historyReads,
    },
  }) => {
    await publishRotation(
      activity(round15.roundId, round15.workerSessionId, false),
    );
    await publishRotation(
      activity(round14.roundId, round14.workerSessionId, false),
    );
    expect(summary(pinned(), "Reviewing change").textContent).toBe(
      `${t.workRoundActivityReviewing} ${t.workRoundReviewNumber(1)}`,
    );
    expect(historyReads).toHaveLength(1);
  },
);

progressTest(
  "轮次结算移除当前进度，迟到活动不重开已结算轮次",
  async ({
    rail: {
      round14,
      host,
      publishRotation,
      activity,
      currentProgress,
      scroll,
      summary,
    },
  }) => {
    const settled14 = { ...round14, outcome: "rejected", closedAtMs: 2 };
    const settledSummary = workRound({
      working: false,
      round: {
        roundId: round14.roundId,
        ordinal: round14.ordinal,
        role: "closed",
        expectedOutcome: "formalReview",
        outcome: "rejected",
      },
      latestReview: { roundId: round14.roundId, submissionOrdinal: 1, approved: false },
      workerSessionId: round14.workerSessionId,
      latestSessionId: round14.reviewSessionId,
      boundSessionIds: [round14.workerSessionId, round14.reviewSessionId],
    });
    host.currentRound = null;
    host.historyRows = [settled14];
    await publishRotation({
      workRoundHistory: { roundIds: [round14.roundId] },
    });
    await publishRotation({ workRoundSummary: { summary: settledSummary } });
    await vi.waitFor(() => {
      expect(currentProgress()).toBeNull();
      expect(summary(scroll(), "Reviewing change").textContent).toContain(
        t.workRoundReviewRejectedNumber(1),
      );
    });
    expect(
      summary(scroll(), "Reviewing change").querySelector(
        "[data-work-round-column='review'] [data-work-round-icon='failure']",
      ),
    ).not.toBeNull();
    await publishRotation(
      activity(round14.roundId, round14.reviewSessionId, true),
    );
    expect(summary(scroll(), "Reviewing change").textContent).toContain(
      t.workRoundReviewRejectedNumber(1),
    );
  },
);

progressTest(
  "新轮次更新摘要与历史，隐藏进度后停止读取历史",
  async ({
    rail: {
      projectId,
      round14,
      round15,
      host,
      sessions,
      publishRotation,
      activity,
      pinned,
      scroll,
      group,
      summary,
      currentProgress,
      historyReads,
      railReads,
      selectedSessions,
      setProgressVisible,
    },
  }) => {
    host.currentRound = round15;
    host.historyRows = [round15];
    sessions.push(
      session(projectId, "reviewing", round15.workerSessionId, "New Worker"),
    );
    const nextSummary = workRound({
      round: {
        roundId: round15.roundId,
        ordinal: round15.ordinal,
        role: "worker",
        expectedOutcome: "readyOrBlockerCommand",
        outcome: null,
      },
      latestReview: { roundId: round14.roundId, submissionOrdinal: 1, approved: false },
      workerSessionId: round15.workerSessionId,
      latestSessionId: round15.workerSessionId,
      boundSessionIds: [
        round14.workerSessionId,
        round14.reviewSessionId,
        round15.workerSessionId,
      ],
    });
    await publishRotation({
      workRoundHistory: {
        roundIds: [round15.roundId],
        boundSessionId: round15.workerSessionId,
      },
    });
    await publishRotation({ workRoundSummary: { summary: nextSummary } });
    await vi.waitFor(() => {
      expect(summary(pinned(), "Reviewing change").textContent).toContain(
        t.workRoundActivityRevising,
      );
      expect(currentProgress()?.textContent).toContain(t.workRoundActivityRevising);
    });
    expect(historyReads).toEqual([
      { projectId, changeId: "reviewing" },
      { projectId, changeId: "reviewing", roundIds: [round15.roundId] },
    ]);
    expect(railReads()).toBe(1);
    await userEvent.click(summary(pinned(), "Reviewing change"));
    expect(selectedSessions.at(-1)).toBe(round15.workerSessionId);
    flushSync(() => setProgressVisible(false));
    await publishRotation({
      workRoundHistory: { roundIds: [round15.roundId] },
    });
    await publishRotation(
      activity(round15.roundId, round15.workerSessionId, false),
    );
    await vi.waitFor(() =>
      expect(group(scroll(), "Reviewing change")).toBeDefined(),
    );
    expect(historyReads).toHaveLength(2);
  },
);

test("首次会话等待 Rail 绑定快照后再区分 worker 和独立讨论", async ({
  rail: {
    projectId,
    container,
    host,
    sessions,
    setPublishedSessions,
    row,
    group,
    scroll,
    items,
    change,
    pinned,
    summary,
    selectedSessions,
  },
}) => {
  const firstWorker = session(
    projectId,
    "no-round",
    "worker:first",
    "First worker",
  );
  const independent = session(
    projectId,
    "no-round",
    "independent:first",
    "New independent discussion",
  );
  host.holdRead = true;
  flushSync(() =>
    setPublishedSessions([...sessions, firstWorker, independent]),
  );
  await vi.waitFor(() => expect(host.pendingRead).toBeDefined());
  expect(row(container!, "First worker")).toBeUndefined();
  expect(
    group(scroll(), "No round change").querySelector(
      ".chat-change-group__work-round",
    ),
  ).toBeNull();

  items[items.findIndex((item) => item.change.id === "no-round")] =
    projectionItem(
      change("no-round", "No round change", "Running"),
      workRound({
        round: {
          roundId: "round:first",
          ordinal: 0,
          role: "worker",
          expectedOutcome: "readyOrBlockerCommand",
          outcome: null,
        },
        workerSessionId: firstWorker.session.id,
        latestSessionId: firstWorker.session.id,
        boundSessionIds: [firstWorker.session.id],
      }),
    );
  sessions.push(firstWorker, independent);
  host.holdRead = false;
  host.pendingRead!();
  await vi.waitFor(() =>
    expect(summary(pinned(), "No round change").textContent).toBe(
      `${t.workRoundActivityImplementing} ${t.workRoundReviewNotSubmitted}`,
    ),
  );
  expect(row(pinned(), "First worker")).toBeUndefined();
  expect(row(pinned(), "New independent discussion")).toBeDefined();
  await userEvent.click(summary(pinned(), "No round change"));
  expect(selectedSessions.at(-1)).toBe(firstWorker.session.id);
});

test("Change 分组标题支持鼠标与键盘折叠，不改变选择", async ({
  rail: { group, pinned, selectedChanges, selectedSessions },
}) => {
  const section = () => group(pinned(), "Working change");
  const title = () =>
    section().querySelector<HTMLButtonElement>(".chat-change-group__title")!;
  const sessionRows = () =>
    section().querySelectorAll(".chat-session-rail__items .global-work-item");
  expect(title().getAttribute("aria-expanded")).toBe("true");
  await userEvent.click(title());
  expect(title().getAttribute("aria-expanded")).toBe("false");
  expect(sessionRows()).toHaveLength(0);
  await userEvent.click(title());
  expect(title().getAttribute("aria-expanded")).toBe("true");
  expect(sessionRows()).toHaveLength(1);
  title().focus();
  await userEvent.keyboard("{Enter}");
  expect(title().getAttribute("aria-expanded")).toBe("false");
  await userEvent.keyboard(" ");
  expect(title().getAttribute("aria-expanded")).toBe("true");
  expect(selectedChanges).toEqual([]);
  expect(selectedSessions).toEqual([]);
});

test("仅折叠时汇总已知待答复事项，按事项数计，结算后清除", async ({
  rail: { projectId, pinned, items, scroll, group, selectedSessions, selectedChanges, summary },
}) => {
  const title = pinned().querySelector<HTMLButtonElement>(".chat-change-group__project-toggle")!;
  expect(title.textContent).toBe(t.railCurrentWork);
  await userEvent.click(title);
  expect(title.getAttribute("aria-expanded")).toBe("false");
  expect(title.textContent).toContain(t.railPendingReplies(2));
  expect(pinned().querySelector('[role="separator"]')).toBeNull();
  const settled = items.find(item => item.change.id === "settled")!.workRound!;
  await emit("sdable-projection-invalidated", {
    revision: getProjectionSignal().revision + 1, domain: "change", projectId, resourceId: "blocking",
    coordinatorOnly: true, workRoundSummary: { summary: settled },
  });
  await vi.waitFor(() => expect(title.textContent).toBe(t.railCurrentWork));
  expect(group(scroll(), "Blocking change")).toBeDefined();
  expect(summary(scroll(), "Stopped change").disabled).toBe(true);
  expect(selectedSessions).toEqual([]);
  expect(selectedChanges).toEqual([]);
});
