import type { DefinitionPlanRecord } from "../../types/session";

export function planRecord(planId: string, latestProposalEventId: string | null, patch: Partial<DefinitionPlanRecord> = {}): DefinitionPlanRecord {
  return { planId, creationSequence: 1, latestProposalEventId, currentProposalEventId: latestProposalEventId,
    fingerprint: null, submissionEventId: null, terminal: false, abandoned: false, createdChange: null, ...patch };
}
