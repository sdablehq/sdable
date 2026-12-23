import type { Translation } from "../../i18n/locales";
import type { WorkRoundProjection } from "../../lib/desktop";
import type { WorkRoundListSummary, WorkRoundRole } from "../../types/projection";

type StringKey = { [Key in keyof Translation]: Translation[Key] extends string ? Key : never }[keyof Translation];

function ownValue<Value>(labels: Record<string, Value>, value: string): Value | undefined {
  return Object.hasOwn(labels, value) ? labels[value] : undefined;
}

const pauseReasonLabels = {
  humanPaused: "workRoundPauseHumanPaused",
  humanStopped: "workRoundPauseHumanStopped",
  humanBlocker: "workRoundPauseHumanBlocker",
  hostRestart: "workRoundPauseHostRestart",
  noProgress: "workRoundPauseNoProgress",
  definitionGate: "workRoundPauseDefinitionGate",
  humanGate: "workRoundPauseHumanGate",
  workerUnavailable: "workRoundPauseWorkerUnavailable",
  reviewerUnavailable: "workRoundPauseReviewerUnavailable",
  migratedRunningChange: "workRoundPauseMigratedRunningChange",
  readyCommandFailed: "workRoundPauseReadyCommandFailed",
} as const satisfies Record<string, StringKey>;

const outcomeLabels = {
  ready: "workRoundOutcomeReady",
  rejected: "workRoundOutcomeRejected",
  incomplete: "workRoundOutcomeIncomplete",
  blocked: "workRoundOutcomeBlocked",
  stopped: "workRoundOutcomeStopped",
  superseded: "workRoundOutcomeSuperseded",
  failed: "workRoundOutcomeFailed",
} as const satisfies Record<string, StringKey>;

export function workRoundPauseLabel(t: Translation, reason: string | null | undefined) {
  if (!reason) return t.workRoundPaused;
  const key = ownValue(pauseReasonLabels, reason);
  return key ? t[key] : reason;
}

export function workRoundRoleLabel(t: Translation, role: Exclude<WorkRoundRole, "closed">) {
  return role === "reviewer" ? t.workRoundRoleReviewer : t.workRoundRoleWorker;
}

export function workRoundOutcomeLabel(t: Translation, outcome: string | null) {
  if (!outcome) return null;
  const key = ownValue(outcomeLabels, outcome);
  return key ? t[key] : outcome;
}

export function workRoundExecutorWait(reason: string | null | undefined): "waiting" | "needsAction" | null {
  return reason === "executorWaiting" ? "waiting" : reason === "executorNeedsAction" ? "needsAction" : null;
}

export function workRoundExecutorLabel(t: Translation, wait: "waiting" | "needsAction") {
  return wait === "needsAction" ? t.workRoundExecutorNeedsAction : t.workRoundExecutorWaiting;
}

export type WorkRoundStatusIcon = "loading" | "pending" | "notSubmitted" | "awaitingReview" | "pass" | "pause" | "stop" | "failure";

export type WorkRoundRailColumn = {
  label: string;
  icon: WorkRoundStatusIcon;
  accessibleLabel: string;
};

export type WorkRoundRailSummary = {
  kind: "working" | "awaitingHuman" | "executorWaiting" | "executorNeedsAction" | "settled" | "paused" | "handoff" | "unknown";
  target: { kind: "session"; sessionId: string } | { kind: "blocker"; blockerId: string } | { kind: "executor" } | null;
  activity: WorkRoundRailColumn;
  review: WorkRoundRailColumn;
  working: boolean;
};

export function workRoundBlockerLabel(t: Translation, count: number) {
  return count === 1 ? t.workRoundBlockerPending : t.workRoundBlockersPending(count);
}

function workRoundReviewColumn(t: Translation, summary: WorkRoundListSummary): WorkRoundRailColumn {
  const review = summary.latestReview;
  if (!review) {
    return { label: t.workRoundReviewNotSubmitted, icon: "notSubmitted", accessibleLabel: t.workRoundReviewNotSubmitted };
  }
  const label = review.approved === true
    ? t.workRoundReviewApprovedNumber(review.submissionOrdinal)
    : review.approved === false
      ? t.workRoundReviewRejectedNumber(review.submissionOrdinal)
      : t.workRoundReviewNumber(review.submissionOrdinal);
  const icon: WorkRoundStatusIcon = review.approved === true ? "pass" : review.approved === false ? "failure" : "awaitingReview";
  return { label, icon, accessibleLabel: label };
}

export function visibleExecutorWait(status: Pick<WorkRoundListSummary, "working" | "awaitingHuman" | "pendingBlockers" | "executorWait">) {
  return status.working || status.awaitingHuman || status.pendingBlockers ? null : status.executorWait;
}

export function workRoundRailSummary(t: Translation, summary: WorkRoundListSummary): WorkRoundRailSummary | null {
  const round = summary.round;
  if (!round) return null;
  const review = workRoundReviewColumn(t, summary);
  const column = (kind: WorkRoundRailSummary["kind"], activity: WorkRoundRailColumn, working = false): WorkRoundRailSummary => {
    const sessionId = kind === "handoff" ? summary.lastActiveSessionId
      : working && round.role === "reviewer" ? summary.latestSessionId
      : summary.workerSessionId;
    const target: WorkRoundRailSummary["target"] = summary.pendingBlockers
      ? { kind: "blocker", blockerId: summary.pendingBlockers.firstId }
      : kind === "executorWaiting" || kind === "executorNeedsAction" ? { kind: "executor" }
      : sessionId ? { kind: "session", sessionId } : null;
    return { kind, activity, review, working, target };
  };
  if (summary.pendingBlockers) {
    const blocker = workRoundBlockerLabel(t, summary.pendingBlockers.count);
    const label = summary.working ? `${blocker} · ${t.changeTaskStillRunning}` : blocker;
    return column("awaitingHuman", { label, icon: summary.working ? "loading" : "pause", accessibleLabel: `${label} · ${summary.pendingBlockers.firstTitle}` }, summary.working);
  }
  if (summary.awaitingHuman) {
    const label = summary.working ? `${t.workRoundStatusBlocking} · ${t.changeTaskStillRunning}` : t.workRoundStatusBlocking;
    return column("awaitingHuman", { label, icon: summary.working ? "loading" : "pause", accessibleLabel: summary.pauseReason ? `${label} · ${workRoundPauseLabel(t, summary.pauseReason)}` : label }, summary.working);
  }
  const wait = visibleExecutorWait(summary);
  if (wait) {
    const label = workRoundExecutorLabel(t, wait);
    return column(
      wait === "needsAction" ? "executorNeedsAction" : "executorWaiting",
      { label, icon: "pause", accessibleLabel: label },
      false,
    );
  }
  if (round.role !== "closed" && summary.working) {
    const label = round.role === "reviewer"
      ? t.workRoundActivityReviewing
      : summary.latestReview && summary.latestReview.roundId !== round.roundId
        ? t.workRoundActivityRevising
        : t.workRoundActivityImplementing;
    return column("working", { label, icon: "loading", accessibleLabel: label }, true);
  }
  const workerChanged = summary.lastActiveSessionId != null && summary.workerSessionId != null &&
    summary.lastActiveSessionId !== summary.workerSessionId;
  const betweenTurns = round.role !== "closed" &&
    (round.expectedOutcome !== "readyOrBlockerCommand" || summary.latestReview != null || workerChanged);
  if (summary.playing && (round.outcome === "rejected" || betweenTurns)) {
    return column("handoff", { label: t.workRoundActivityHandoff, icon: "pending", accessibleLabel: t.workRoundActivityHandoff });
  }
  if (round.outcome) {
    const label = workRoundOutcomeLabel(t, round.outcome) ?? t.workRoundStatusUnknown;
    const icon: WorkRoundStatusIcon = round.outcome === "ready" ? "pass" : round.outcome === "stopped" ? "stop" : "failure";
    const reason = summary.playing ? null : workRoundPauseLabel(t, summary.pauseReason);
    return column("settled", { label, icon, accessibleLabel: reason ? `${label} · ${reason}` : label });
  }
  if (!summary.playing) {
    const label = summary.pauseReason === "humanBlocker" ? t.workRoundPaused : workRoundPauseLabel(t, summary.pauseReason);
    return column("paused", { label, icon: summary.pauseReason === "humanStopped" ? "stop" : "pause", accessibleLabel: label });
  }
  return column("unknown", { label: t.workRoundStatusUnknown, icon: "failure", accessibleLabel: t.workRoundStatusUnknown });
}

export type WorkRoundPhase = "worker" | "submission" | "review" | "result";

export function workRoundPhase(round: WorkRoundProjection["history"][number]): WorkRoundPhase {
  if (round.outcome != null) return "result";
  if (round.reviewSessionId) return "review";
  if (round.submissionId) return "submission";
  return "worker";
}

export function workRoundPhaseReached(round: WorkRoundProjection["history"][number], phase: WorkRoundPhase): boolean {
  switch (phase) {
    case "worker": return true;
    case "submission": return round.submissionId != null;
    case "review": return round.reviewSessionId != null;
    case "result": return round.outcome != null;
  }
}

export const WORK_ROUND_PHASES: readonly WorkRoundPhase[] = ["worker", "submission", "review", "result"];

type WorkRoundHistoryRound = WorkRoundProjection["history"][number];

export type WorkRoundInterval = {
  id: string;
  rounds: WorkRoundHistoryRound[];
  acceptedRound: WorkRoundHistoryRound | null;
  submissionOrdinal: number | null;
  workerSessionIds: string[];
  reviewerSessionId: string | null;
  representative: WorkRoundHistoryRound;
  phase: WorkRoundPhase;
  outcome: string | null;
  isCurrent: boolean;
};

function compareRounds(left: WorkRoundHistoryRound, right: WorkRoundHistoryRound) {
  if (left.ordinal !== right.ordinal) return left.ordinal - right.ordinal;
  return left.roundId < right.roundId ? -1 : left.roundId === right.roundId ? 0 : 1;
}

function intervalPhase(rounds: WorkRoundHistoryRound[], acceptedRound: WorkRoundHistoryRound | null): WorkRoundPhase {
  if (acceptedRound?.outcome != null) return "result";
  if (acceptedRound?.reviewSessionId != null) return "review";
  if (rounds.some(round => round.submissionId != null)) return "submission";
  return "worker";
}

export function workRoundIntervals(
  history: WorkRoundProjection["history"],
  currentRoundId: string | null,
): WorkRoundInterval[] {
  const sorted = [...history].sort(compareRounds);
  const grouped: WorkRoundHistoryRound[][] = [];
  let open: WorkRoundHistoryRound[] = [];
  for (const round of sorted) {
    open.push(round);
    if (round.reviewSessionId != null) {
      grouped.push(open);
      open = [];
    }
  }
  if (open.length > 0) grouped.push(open);
  let accepted = 0;
  return grouped.flatMap(rounds => {
    const first = rounds[0];
    const last = rounds[rounds.length - 1];
    if (!first || !last) return [];
    const acceptedRound = [...rounds].reverse().find(round => round.reviewSessionId != null) ?? null;
    const submissionOrdinal = acceptedRound ? ++accepted : null;
    const representative = acceptedRound ?? last;
    const workerSessionIds = [...new Set(rounds.map(round => round.workerSessionId))];
    const outcome = acceptedRound
      ? acceptedRound.outcome
      : representative.outcome === "superseded" ? null : representative.outcome;
    return [{
      id: first.roundId,
      rounds,
      acceptedRound,
      submissionOrdinal,
      workerSessionIds,
      reviewerSessionId: acceptedRound?.reviewSessionId ?? null,
      representative,
      phase: intervalPhase(rounds, acceptedRound),
      outcome,
      isCurrent: currentRoundId != null && rounds.some(round => round.roundId === currentRoundId),
    }];
  });
}

export function workRoundIntervalPhaseReached(interval: WorkRoundInterval, phase: WorkRoundPhase): boolean {
  switch (phase) {
    case "worker": return true;
    case "submission": return interval.rounds.some(round => round.submissionId != null);
    case "review": return interval.rounds.some(round => round.reviewSessionId != null);
    case "result": return interval.outcome != null;
  }
}

export function workRoundIntervalLabel(t: Translation, interval: WorkRoundInterval, index: number): string {
  if (interval.submissionOrdinal != null) return t.workRoundSubmissionNumber(interval.submissionOrdinal);
  return index === 0 ? t.workRoundActivityImplementing : t.workRoundActivityRevising;
}

export function workRoundIntervalRole(t: Translation, interval: WorkRoundInterval): string {
  const workers = interval.workerSessionIds.length === 1
    ? t.workRoundRoleWorker
    : interval.workerSessionIds.map((_, index) => `${t.workRoundRoleWorker} ${index + 1}`).join(" → ");
  return interval.reviewerSessionId ? `${workers} → ${t.workRoundRoleReviewer}` : workers;
}

export type WorkRoundIntervalPresentation = WorkRoundNodePresentation & {
  label: string;
  workers: string[];
  reviewerSessionId: string | null;
};

export function workRoundIntervalPresentation(
  t: Translation,
  interval: WorkRoundInterval,
  index: number,
  currentRound: WorkRoundProjection["round"],
): WorkRoundIntervalPresentation {
  const base = workRoundNodePresentation(t, interval.representative, currentRound);
  const label = workRoundIntervalLabel(t, interval, index);
  const role = workRoundIntervalRole(t, interval);
  const outcome = interval.outcome == null ? null : base.outcome;
  const phaseLabel = {
    worker: t.workRoundStageWorker,
    submission: t.workRoundStageSubmission,
    review: t.workRoundStageReview,
    result: t.workRoundStageResult,
  }[interval.phase];
  const accessibleLabel = [label, role, phaseLabel, outcome,
    base.submission, base.review, base.handoff, base.stopReason].filter(Boolean).join(" · ");
  return {
    ...base,
    phase: interval.phase,
    phaseLabel,
    role,
    outcome,
    label,
    accessibleLabel,
    symbol: interval.outcome == null ? null : base.symbol,
    isCurrent: interval.isCurrent,
    workers: interval.workerSessionIds,
    reviewerSessionId: interval.reviewerSessionId,
  };
}


export type WorkRoundNodePresentation = {
  phase: WorkRoundPhase;
  phaseLabel: string;
  role: string | null;
  outcome: string | null;
  expected: string | null;
  submission: string | null;
  review: string | null;
  handoff: string | null;
  stopReason: string | null;
  accessibleLabel: string;
  symbol: string | null;
  isCurrent: boolean;
};

export function workRoundNodePresentation(
  t: Translation,
  historyRound: WorkRoundProjection["history"][number],
  currentRound: WorkRoundProjection["round"],
): WorkRoundNodePresentation {
  const phase = workRoundPhase(historyRound);
  const phaseLabel = {
    worker: t.workRoundStageWorker,
    submission: t.workRoundStageSubmission,
    review: t.workRoundStageReview,
    result: t.workRoundStageResult,
  }[phase];
  const current = currentRound?.roundId === historyRound.roundId ? currentRound : null;
  const currentRole = current && current.role !== "closed" && historyRound.outcome == null ? current.role : null;
  const role = currentRole ? workRoundRoleLabel(t, currentRole)
    : historyRound.reviewSessionId ? `${t.workRoundRoleWorker} → ${t.workRoundRoleReviewer}` : t.workRoundRoleWorker;
  const outcome = historyRound.outcome === "rejected" && historyRound.submissionResultReason === "basisChanged"
    ? t.workRoundVerificationBasisChanged
    : workRoundOutcomeLabel(t, historyRound.outcome);
  const expectedLabels: Record<string, string> = {
    readyOrBlockerCommand: t.workRoundExpectedReadyOrBlocker,
    independentReview: t.workRoundExpectedIndependentReview,
    formalReview: t.workRoundExpectedFormalReview,
  };
  const expected = current && currentRole ? ownValue(expectedLabels, current.expectedOutcome) ?? current.expectedOutcome : null;
  const submissionLabels: Record<string, string> = {
    working: t.workRoundSubmissionWorking,
    completed: t.workRoundSubmissionCompleted,
    failed: t.workRoundSubmissionFailed,
  };
  const submission = historyRound.submissionStatus == null ? null
    : ownValue(submissionLabels, historyRound.submissionStatus) ?? historyRound.submissionStatus;
  const reviewConclusion = historyRound.reviewApproved == null ? null
    : historyRound.reviewApproved ? t.workRoundReviewApproved : t.workRoundReviewRejected;
  const review = [reviewConclusion, historyRound.reviewReason].filter(Boolean).join(" · ") || null;
  const handoff = historyRound.handoffReason ? t.workRoundHandoff(historyRound.handoffReason) : null;
  const stopReason = historyRound.stopReason ? workRoundPauseLabel(t, historyRound.stopReason) : null;
  const symbols: Record<string, string> = {
    ready: "✓", blocked: "⊣", failed: "×", rejected: "×", stopped: "■", incomplete: "◌", superseded: "↪",
  };
  const symbol = historyRound.outcome == null ? null : ownValue(symbols, historyRound.outcome) ?? "?";
  const accessibleLabel = [t.workRoundRoundLabel(historyRound.ordinal), role, phaseLabel, outcome,
    submission, review, handoff, stopReason].filter(Boolean).join(" · ");
  return { phase, phaseLabel, role, outcome, expected, submission, review, handoff, stopReason,
    accessibleLabel, symbol, isCurrent: current != null };
}
