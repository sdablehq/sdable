import type { BoardCard } from "../types/projection";
import { listen } from "../lib/events";
import { getChangeSummarySyncRevisions } from "../lib/desktop";

export type BoardWorkRoundPatch = {
  changeRevision: number;
  status: NonNullable<BoardCard["workRound"]>;
};

export type BoardSummarySignal = {
  projectId: string;
  revision: number;
  changeId: string | null;
  membership: boolean;
  metadata: boolean;
  total: boolean;
  previousStage: string | null;
  removed: boolean;
  unresolved: boolean;
  summary?: BoardCard;
  workRound?: BoardWorkRoundPatch;
};

type BoardSummaryPayload = {
  projectId: string;
  revision: number;
  changeId?: string | null;
  membership?: boolean;
  metadata?: boolean;
  total?: boolean;
  previousStage?: string | null;
  removed?: boolean;
  unresolved?: boolean;
  summary?: BoardCard;
  workRound?: BoardWorkRoundPatch;
};

export function subscribeBoardSummaries(listener: (signal: BoardSummarySignal) => void): Promise<() => void> {
  return listen<BoardSummaryPayload>("sdable-change-summaries-changed", event => {
    const payload = event.payload;
    if (!payload || typeof payload.projectId !== "string" || !Number.isFinite(payload.revision)) return;
    listener({
      projectId: payload.projectId,
      revision: payload.revision,
      changeId: typeof payload.changeId === "string" ? payload.changeId : null,
      membership: payload.membership === true,
      metadata: payload.metadata === true,
      total: payload.total === true,
      previousStage: typeof payload.previousStage === "string" ? payload.previousStage : null,
      removed: payload.removed === true,
      unresolved: payload.unresolved === true,
      ...(payload.summary?.change?.id === payload.changeId && payload.summary?.change?.projectId === payload.projectId
        ? { summary: payload.summary } : {}),
      ...(payload.changeId && payload.workRound?.status && Number.isSafeInteger(payload.workRound.changeRevision)
        ? { workRound: payload.workRound } : {}),
    });
  });
}

export function readBoardSummaryRevisions(projectIds: string[]) {
  return getChangeSummarySyncRevisions(projectIds);
}
