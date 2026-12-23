import { expect, test } from "vitest";
import { locales } from "../../i18n/locales";
import type { WorkRoundProjection } from "../../lib/desktop";
import type { WorkRoundListSummary } from "../../types/projection";
import {
  workRoundPauseLabel,
  workRoundOutcomeLabel,
  workRoundPhase,
  workRoundNodePresentation,
  workRoundPhaseReached,
  workRoundRailSummary,
  workRoundIntervals,
  workRoundIntervalLabel,
  workRoundIntervalPresentation,
  workRoundIntervalPhaseReached,
} from "./workRoundPresentation";

const t = locales["zh-CN"];

function summary(overrides: Partial<WorkRoundListSummary> = {}): WorkRoundListSummary {
  return {
    playing: true,
    pauseReason: null,
    working: true,
    awaitingHuman: false,
    round: {
      roundId: "round:1",
      ordinal: 1,
      role: "worker",
      expectedOutcome: "readyOrBlockerCommand",
      outcome: null,
    },
    latestReview: null,
    latestSessionId: "worker:1",
    boundSessionIds: ["worker:1"],
    ...overrides,
  };
}

test("Rail 固定两栏：左栏当前活动，右栏最近受审", () => {
  expect(workRoundRailSummary(t, summary())).toMatchObject({
    kind: "working",
    activity: { label: t.workRoundActivityImplementing, icon: "loading" },
    review: { label: t.workRoundReviewNotSubmitted, icon: "notSubmitted" },
    working: true,
  });
  expect(workRoundRailSummary(t, summary({ round: { ...summary().round!, role: "reviewer" } }))).toMatchObject({
    kind: "working",
    activity: { label: t.workRoundActivityReviewing, icon: "loading" },
    review: { label: t.workRoundReviewNotSubmitted, icon: "notSubmitted" },
  });
  expect(workRoundRailSummary(t, summary({
    round: { ...summary().round!, role: "reviewer" },
    latestReview: { roundId: "round:1", submissionOrdinal: 1, approved: null },
  }))).toMatchObject({
    activity: { label: t.workRoundActivityReviewing },
    review: { label: t.workRoundReviewNumber(1), icon: "awaitingReview" },
  });
  expect(workRoundRailSummary(t, summary({
    latestReview: { roundId: "round:0", submissionOrdinal: 1, approved: false },
  }))).toMatchObject({
    activity: { label: t.workRoundActivityRevising },
    review: { label: t.workRoundReviewRejectedNumber(1), icon: "failure" },
  });
  expect(workRoundRailSummary(t, summary({
    latestReview: { roundId: "round:0", submissionOrdinal: 1, approved: true },
  }))).toMatchObject({
    review: { label: t.workRoundReviewApprovedNumber(1), icon: "pass" },
  });
});

test("下一步等待执行者：左栏静态等待提示，右栏保留最近受审", () => {
  const rejected = { roundId: "round:0", submissionOrdinal: 1, approved: false };
  for (const [executorWait, label] of [
    ["waiting", t.workRoundExecutorWaiting],
    ["needsAction", t.workRoundExecutorNeedsAction],
  ] as const) {
    const status = workRoundRailSummary(t, summary({ executorWait, latestReview: rejected, working: false }))!;
    expect(status).toMatchObject({
      activity: { label, icon: "pause", accessibleLabel: label },
      review: { label: t.workRoundReviewRejectedNumber(1), icon: "failure" },
      working: false,
    });
  }
  expect(workRoundRailSummary(t, summary({
    executorWait: "waiting",
    pendingBlockers: { count: 1, firstId: "blocker", firstTitle: "Choose", workerSessionId: "worker:1" },
  }))?.kind).toBe("awaitingHuman");
  expect(workRoundRailSummary(t, summary({ round: null, executorWait: "waiting" }))).toBeNull();
  expect(workRoundRailSummary(t, summary({ executorWait: "waiting", working: true }))).toMatchObject({
    kind: "working",
    activity: { label: t.workRoundActivityImplementing, icon: "loading" },
  });
});

test("首次实现到首次受审：右栏从静态横杠原位换成空心圆与送审序号", () => {
  const implementing = workRoundRailSummary(t, summary())!;
  expect(implementing).toMatchObject({
    activity: { label: t.workRoundActivityImplementing, icon: "loading" },
    review: { label: t.workRoundReviewNotSubmitted, icon: "notSubmitted" },
  });
  const reviewing = workRoundRailSummary(t, summary({
    round: { ...summary().round!, role: "reviewer" },
    latestReview: { roundId: "round:1", submissionOrdinal: 1, approved: null },
  }))!;
  expect(reviewing).toMatchObject({
    activity: { label: t.workRoundActivityReviewing, icon: "loading" },
    review: { label: t.workRoundReviewNumber(1), icon: "awaitingReview" },
  });
  expect(`${reviewing.activity.accessibleLabel}, ${reviewing.review.accessibleLabel}`)
    .toBe(`${t.workRoundActivityReviewing}, ${t.workRoundReviewNumber(1)}`);
  expect(workRoundRailSummary(t, summary({ round: null }))).toBeNull();
});

test("首次送审前按实际活动识别换人，暂停与结算仍进入当前 worker", () => {
  const bound = summary({
    working: false,
    round: { ...summary().round!, roundId: "round:2", ordinal: 2 },
    latestSessionId: "B", workerSessionId: "B", boundSessionIds: ["B", "A", "old"],
    lastActiveSessionId: "A",
  });
  const current = { kind: "session", sessionId: "B" };
  expect(workRoundRailSummary(t, bound)).toMatchObject({
    kind: "handoff", working: false, target: { kind: "session", sessionId: "A" },
    activity: { icon: "pending" }, review: { icon: "notSubmitted" },
  });
  for (const lastActiveSessionId of [null, "B"]) {
    expect(workRoundRailSummary(t, { ...bound, lastActiveSessionId })).toMatchObject({ kind: "unknown", target: current });
  }
  expect(workRoundRailSummary(t, { ...bound, playing: false, pauseReason: "humanPaused" }))
    .toMatchObject({ kind: "paused", target: current });
  expect(workRoundRailSummary(t, { ...bound, round: { ...bound.round!, role: "closed", outcome: "stopped" } }))
    .toMatchObject({ kind: "settled", target: current });
});

test("结论落下到返工开始：交接中、修改中、审核中与递增送审序号", () => {
  const rejected = {
    ...summary().round!,
    roundId: "round:1",
    role: "closed" as const,
    outcome: "rejected",
  };
  const handoff = workRoundRailSummary(t, summary({
    working: false,
    round: rejected,
    latestReview: { roundId: "round:1", submissionOrdinal: 1, approved: false },
  }));
  expect(handoff).toMatchObject({
    kind: "handoff",
    activity: { label: t.workRoundActivityHandoff, icon: "pending" },
    review: { label: t.workRoundReviewRejectedNumber(1), icon: "failure" },
  });
  const revising = workRoundRailSummary(t, summary({
    round: { ...summary().round!, roundId: "round:2" },
    latestReview: { roundId: "round:1", submissionOrdinal: 1, approved: false },
  }));
  expect(revising).toMatchObject({
    kind: "working",
    activity: { label: t.workRoundActivityRevising },
    review: { label: t.workRoundReviewRejectedNumber(1) },
  });
  expect(workRoundRailSummary(t, summary({
    working: false,
    round: { ...summary().round!, roundId: "round:2" },
    latestReview: { roundId: "round:1", submissionOrdinal: 1, approved: false },
  }))).toMatchObject({
    kind: "handoff",
    activity: { label: t.workRoundActivityHandoff, icon: "pending" },
    working: false,
  });
  const reviewing = workRoundRailSummary(t, summary({
    round: { ...summary().round!, roundId: "round:2", role: "reviewer" },
    latestReview: { roundId: "round:2", submissionOrdinal: 2, approved: null },
  }));
  expect(reviewing).toMatchObject({
    activity: { label: t.workRoundActivityReviewing },
    review: { label: t.workRoundReviewNumber(2) },
  });
});

test("中文结算角色只表达身份，不因当前对象仍为 worker/reviewer 宣称活动", () => {
  for (const reviewSessionId of [null, "reviewer"]) {
    const settled = history({ outcome: "ready", reviewSessionId });
    for (const selected of [null, current({ roundId: "other" }), current({ role: "closed" }), current({ role: "worker" }), current({ role: "reviewer" })]) {
      const result = workRoundNodePresentation(t, settled, selected);
      expect(result.role).toBe(reviewSessionId ? "worker → reviewer" : "worker");
      expect(result.expected).toBeNull();
      expect(result.accessibleLabel).toContain("已 Ready");
      expect(result.accessibleLabel).not.toMatch(/工作中|复核中/);
    }
  }
});

test.each(["toString", "constructor", "__proto__", "hasOwnProperty", "futureValue"])("未知原值 %s 不命中原型映射", value => {
  expect(workRoundPauseLabel(t, value)).toBe(value);
  expect(workRoundOutcomeLabel(t, value)).toBe(value);
  expect(workRoundRailSummary(t, summary({ working: false, round: { ...summary().round!, role: "closed", outcome: value } })))
    .toMatchObject({ activity: { label: value, icon: "failure", accessibleLabel: value } });
  const unknownHistory: WorkRoundProjection["history"][number] = JSON.parse(JSON.stringify({ ...history(), outcome: value, submissionStatus: value, stopReason: value }));
  const result = workRoundNodePresentation(t, unknownHistory, null);
  expect(result).toMatchObject({ outcome: value, submission: value, stopReason: value, symbol: "?" });
  expect(result.accessibleLabel).toContain(value);
  const unknownCurrent: NonNullable<WorkRoundProjection["round"]> = JSON.parse(JSON.stringify({ ...current(), expectedOutcome: value }));
  expect(workRoundNodePresentation(t, history(), unknownCurrent).expected).toBe(value);
});

test("Rail 等待 Human blocker 时显示 blocking 与 pause，并暴露原因", () => {
  const status = workRoundRailSummary(t, summary({
    playing: false,
    working: false,
    awaitingHuman: true,
    pauseReason: "humanBlocker",
  }));
  expect(status).toMatchObject({ kind: "awaitingHuman", activity: { label: t.workRoundStatusBlocking, icon: "pause" }, working: false });
  expect(status?.activity.accessibleLabel).toContain(t.workRoundPauseHumanBlocker);
});

test("Rail 已结算结果替代预期，并按结果选择状态图标", () => {
  expect(workRoundRailSummary(t, summary({ working: false, round: { ...summary().round!, role: "closed", outcome: "ready" } }))).toMatchObject({
    kind: "settled",
    activity: { label: t.workRoundOutcomeReady, icon: "pass" },
  });
  expect(workRoundRailSummary(t, summary({ playing: false, working: false, round: { ...summary().round!, role: "closed", outcome: "rejected" } }))).toMatchObject({
    kind: "settled",
    activity: { label: t.workRoundOutcomeRejected, icon: "failure" },
  });
  expect(workRoundRailSummary(t, summary({ working: false, round: { ...summary().round!, role: "closed", outcome: "stopped" } }))).toMatchObject({
    kind: "settled",
    activity: { label: t.workRoundOutcomeStopped, icon: "stop" },
  });
  expect(workRoundRailSummary(t, summary({ working: false, round: { ...summary().round!, role: "closed", outcome: "failed" } }))).toMatchObject({
    activity: { icon: "failure" },
  });
});

test("Rail 暂停与停止显示 pause/stop，且不伪装为工作态", () => {
  expect(workRoundRailSummary(t, summary({ playing: false, working: false, pauseReason: "humanPaused" }))).toMatchObject({
    kind: "paused",
    activity: { icon: "pause" },
    working: false,
  });
  expect(workRoundRailSummary(t, summary({ playing: false, working: false, pauseReason: "humanStopped" }))).toMatchObject({
    kind: "paused",
    activity: { icon: "stop" },
  });
  expect(workRoundRailSummary(t, summary({ playing: false, working: false, pauseReason: "noProgress" }))?.activity.label).toBe(t.workRoundPauseNoProgress);
});

test("Rail 没有可用轮次事实时不伪造状态", () => {
  expect(workRoundRailSummary(t, summary({ round: null }))).toBeNull();
});

test("未知暂停原因保留原值，不猜测具体原因", () => {
  expect(workRoundPauseLabel(t, "futureReason")).toBe("futureReason");
  expect(workRoundPauseLabel(t, null)).toBe(t.workRoundPaused);
});

test("轮次阶段只从持久化的轮次事实推导", () => {
  const round = (input: Partial<WorkRoundProjection["history"][number]>) => ({
    roundId: "r", ordinal: 0, workerSessionId: "w", reviewSessionId: null, submissionId: null,
    submissionStatus: null, submissionResultReason: null, submissionRequestKey: null, submissionCreatedAtMs: null,
    outcome: null, stopReason: null, reviewApproved: null, reviewReason: null,
    handoffId: null, handoffReason: null, handoffDelivered: null, createdAtMs: 1, closedAtMs: null,
    ...input,
  });
  expect(workRoundPhase(round({}))).toBe("worker");
  expect(workRoundPhase(round({ submissionId: "s" }))).toBe("submission");
  expect(workRoundPhase(round({ submissionId: "s", reviewSessionId: "r" }))).toBe("review");
  expect(workRoundPhase(round({ submissionId: "s", reviewSessionId: "r", outcome: "rejected" }))).toBe("result");
});


test("the pending and working labels stay visible and the full title stays accessible", () => {
  const status = workRoundRailSummary(t, summary({
    working: true,
    awaitingHuman: true,
    pendingBlockers: { count: 1, firstId: "blocker", firstTitle: "Choose a file", workerSessionId: "worker:1" },
  }));
  expect(status).toMatchObject({ kind: "awaitingHuman", working: true, activity: { icon: "loading" } });
  expect(status?.activity.label).toContain(t.workRoundBlockerPending);
  expect(status?.activity.label).not.toContain("Choose a file");
  expect(status?.activity.accessibleLabel).toContain("Choose a file");
  expect(status?.activity.label).toContain(t.changeTaskStillRunning);
});


function history(overrides: Partial<WorkRoundProjection["history"][number]> = {}): WorkRoundProjection["history"][number] {
  return { roundId: "r", ordinal: 0, workerSessionId: "w", reviewSessionId: null, submissionId: null,
    submissionStatus: null, submissionResultReason: null, submissionRequestKey: null, submissionCreatedAtMs: null,
    outcome: null, stopReason: null, reviewApproved: null, reviewReason: null,
    handoffId: null, handoffReason: null, handoffDelivered: null, createdAtMs: 1, closedAtMs: null, ...overrides };
}

function current(overrides: Partial<NonNullable<WorkRoundProjection["round"]>> = {}): NonNullable<WorkRoundProjection["round"]> {
  return { ...history(), role: "reviewer", expectedOutcome: "independentReview", ...overrides };
}

test("只有当前身份拥有预期，历史角色来自自己的绑定", () => {
  for (const locale of Object.values(locales)) {
    const result = workRoundNodePresentation(locale, history({ reviewSessionId: "reviewer" }), current());
    expect(result).toMatchObject({ isCurrent: true, role: locale.workRoundRoleReviewer,
      expected: locale.workRoundExpectedIndependentReview, phase: "review" });
    expect(result.accessibleLabel).toContain(locale.workRoundRoundLabel(0));
    expect(result.accessibleLabel).toContain(locale.workRoundRoleReviewer);
    expect(result.accessibleLabel).not.toContain(locale.workRoundExpectedIndependentReview);
    for (const round of [null, current({ roundId: "other" }), current({ role: "closed" })]) {
      expect(workRoundNodePresentation(locale, history(), round)).toMatchObject({ role: locale.workRoundRoleWorker, expected: null });
    }
  }
});

test("所有结论和未知值均有图形与名称，提前结算不补造阶段", () => {
  const symbols = { ready: "✓", rejected: "×", failed: "×", blocked: "⊣", stopped: "■", incomplete: "◌", superseded: "↪", futureOutcome: "?" };
  for (const [outcome, symbol] of Object.entries(symbols)) {
    const round = history({ outcome });
    const result = workRoundNodePresentation(t, round, current());
    expect(result).toMatchObject({ phase: "result", symbol, expected: null });
    expect(result.accessibleLabel).toContain(result.outcome!);
    expect(workRoundPhaseReached(round, "submission")).toBe(false);
    expect(workRoundPhaseReached(round, "review")).toBe(false);
  }
  expect(workRoundNodePresentation(t, history({ outcome: "futureOutcome" }), null).outcome).toBe("futureOutcome");
});

test("详情保留所属历史轮次的 review、handoff、停止原因且本地化 submission", () => {
  const round = history({ submissionStatus: "completed", reviewApproved: false, reviewReason: "review reason",
    handoffReason: "handoff reason", stopReason: "futureStop" });
  expect(workRoundNodePresentation(t, round, current({ roundId: "other" }))).toMatchObject({
    submission: t.workRoundSubmissionCompleted, review: `${t.workRoundReviewRejected} · review reason`,
    handoff: t.workRoundHandoff("handoff reason"), stopReason: "futureStop", expected: null,
  });
  expect(workRoundNodePresentation(t, history(), current())).toMatchObject({ review: null, handoff: null, stopReason: null });
  for (const locale of Object.values(locales)) {
    for (const [status, label] of [["working", locale.workRoundSubmissionWorking], ["completed", locale.workRoundSubmissionCompleted], ["failed", locale.workRoundSubmissionFailed]] as const) {
      expect(workRoundNodePresentation(locale, history({ submissionStatus: status }), null).submission).toBe(label);
    }
  }
});

test("按正式受理的送审区间分组：换人不新增方块，受理后才显示送审序号", () => {
  const handoff = history({ roundId: "r0", ordinal: 0, workerSessionId: "w0", outcome: "superseded" });
  const first = history({ roundId: "r1", ordinal: 1, workerSessionId: "w1", submissionId: "s1", reviewSessionId: "rev1", outcome: "rejected" });
  const second = history({ roundId: "r2", ordinal: 2, workerSessionId: "w1", submissionId: "s2", reviewSessionId: "rev2" });
  const rework = history({ roundId: "r3", ordinal: 3, workerSessionId: "w2" });
  const intervals = workRoundIntervals([rework, second, first, handoff], "r3");
  expect(intervals).toHaveLength(3);
  expect(intervals[0]).toMatchObject({
    id: "r0",
    submissionOrdinal: 1,
    workerSessionIds: ["w0", "w1"],
    reviewerSessionId: "rev1",
    phase: "result",
    outcome: "rejected",
    isCurrent: false,
  });
  expect(intervals[0]!.rounds.map(round => round.roundId)).toEqual(["r0", "r1"]);
  expect(intervals[1]).toMatchObject({ id: "r2", submissionOrdinal: 2, workerSessionIds: ["w1"], phase: "review", isCurrent: false });
  expect(intervals[2]).toMatchObject({ id: "r3", submissionOrdinal: null, workerSessionIds: ["w2"], phase: "worker", isCurrent: true });

  expect(intervals.map((interval, index) => workRoundIntervalLabel(t, interval, index))).toEqual([
    t.workRoundSubmissionNumber(1),
    t.workRoundSubmissionNumber(2),
    t.workRoundActivityRevising,
  ]);
  expect(workRoundIntervalPhaseReached(intervals[0]!, "result")).toBe(true);
  expect(workRoundIntervalPhaseReached(intervals[1]!, "submission")).toBe(true);
  expect(workRoundIntervalPhaseReached(intervals[1]!, "review")).toBe(true);
  expect(workRoundIntervalPhaseReached(intervals[1]!, "result")).toBe(false);
  expect(workRoundIntervalPhaseReached(intervals[2]!, "submission")).toBe(false);
});

test("首个未受理区间显示实现中；相邻区间同一 worker 保留各自入口", () => {
  const first = history({ roundId: "a", ordinal: 0, workerSessionId: "worker:shared", submissionId: "s1", reviewSessionId: "rev1", outcome: "rejected" });
  const second = history({ roundId: "b", ordinal: 1, workerSessionId: "worker:shared" });
  const intervals = workRoundIntervals([first, second], "b");
  expect(intervals.map((interval, index) => workRoundIntervalLabel(t, interval, index))).toEqual([
    t.workRoundSubmissionNumber(1),
    t.workRoundActivityRevising,
  ]);
  const single = workRoundIntervals([history({ roundId: "c", ordinal: 0 })], null);
  expect(workRoundIntervalLabel(t, single[0]!, 0)).toBe(t.workRoundActivityImplementing);
  const presentation = workRoundIntervalPresentation(t, intervals[1]!, 1, current({ roundId: "b", role: "worker", expectedOutcome: "readyOrBlockerCommand" }));
  expect(presentation).toMatchObject({
    label: t.workRoundActivityRevising,
    workers: ["worker:shared"],
    reviewerSessionId: null,
    isCurrent: true,
    expected: t.workRoundExpectedReadyOrBlocker,
  });
  expect(presentation.accessibleLabel).toContain(t.workRoundActivityRevising);
});

test("区间参与记录按接手顺序列出多个 worker，并保留 reviewer", () => {
  const first = history({ roundId: "a", ordinal: 0, workerSessionId: "worker:first", outcome: "superseded" });
  const second = history({ roundId: "b", ordinal: 1, workerSessionId: "worker:second", submissionId: "s1", reviewSessionId: "reviewer:one" });
  const intervals = workRoundIntervals([first, second], null);
  const presentation = workRoundIntervalPresentation(t, intervals[0]!, 0, null);
  expect(presentation.workers).toEqual(["worker:first", "worker:second"]);
  expect(presentation.reviewerSessionId).toBe("reviewer:one");
  expect(presentation.role).toBe("worker 1 → worker 2 → reviewer");
  expect(presentation.accessibleLabel).toContain(t.workRoundSubmissionNumber(1));
});


test("暂停派发期间尚未结束的执行仍保留真实活动", () => {
  expect(workRoundRailSummary(t, summary({ playing: false, pauseReason: "humanPaused", working: true }))).toMatchObject({
    working: true, activity: { icon: "loading", label: t.workRoundActivityImplementing },
  });
});
