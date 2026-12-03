import type { RuntimeWorkRoundBlocker } from "../../../apps/desktop/src/lib/workRoundBlockers";
import type { AgentInteractionRequest } from "../../../apps/desktop/src/types/agentInteraction";

export function humanDecisionsFixture(blockers: RuntimeWorkRoundBlocker[] = [], revisions: AgentInteractionRequest[] = []) {
  const proposals = revisions.flatMap(item => item.payload.kind === "definitionRevision" ? [{ ...item, proposalRevision: item.payload.arguments.proposalRevision }] : []);
  return {
    waiting: { workRoundBlocker: blockers.some(item => item.actionable), definitionRevision: proposals.find(item => !item.processed)?.proposalRevision ?? null },
    items: [
      ...blockers.map(blocker => ({ kind: "workRoundBlocker", blocker })),
      ...proposals.map(item => ({ kind: "definitionRevision", requestId: item.requestId,
        proposalRevision: item.proposalRevision, pending: !item.processed, turnStartedAtMs: item.turnStartedAtMs ?? null })),
    ],
  };
}
