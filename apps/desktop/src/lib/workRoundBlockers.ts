import { invoke } from "./desktopInvoke";
import type { WorkRoundBlocker, WorkRoundBlockerDecision } from "../types/projection";

export type { WorkRoundBlocker, WorkRoundBlockerDecision } from "../types/projection";

export type RuntimeWorkRoundBlocker = WorkRoundBlocker & {
  turnStartedAtMs: number | null;
  actionable: boolean;
};

export function getWorkRoundBlockers(projectId: string, changeId: string): Promise<RuntimeWorkRoundBlocker[]> {
  return invoke("get_work_round_blockers", { projectId, changeId });
}

export function decideWorkRoundBlocker(
  projectId: string, item: WorkRoundBlocker, commandId: string, decision: WorkRoundBlockerDecision,
): Promise<WorkRoundBlocker> {
  return invoke("decide_work_round_blocker", {
    projectId,
    scope: { changeId: item.changeId, attemptId: item.attemptId, roundId: item.roundId },
    blockerId: item.id, expectedRevision: item.revision, commandId, decision,
  });
}
