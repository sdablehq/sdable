import type { DefinitionQualification, DefinitionPlanRecord } from "../../../types/session";

export type ObservedQualification =
  | DefinitionQualification
  | { proposalEventId: string; fingerprint: string; state: "checking"; reason: null; basis: null; diagnostics: [] };

export function applyDefinitionQualification(
  plans: DefinitionPlanRecord[],
  qualification: ObservedQualification,
  stale: boolean,
  requestedFingerprint = qualification.fingerprint,
): DefinitionPlanRecord[] {
  const reason = qualification.state === "eligible" || qualification.state === "initiative" ? null
    : qualification.state === "checking" ? "qualification-checking"
    : qualification.reason ?? "qualification-unavailable";
  return plans.map(plan => plan.currentProposalEventId === qualification.proposalEventId
    && plan.fingerprint === requestedFingerprint
    ? { ...plan, reviewReason: reason, qualificationStale: stale, diagnostics: qualification.diagnostics,
      confirmationInitiative: "initiative" in qualification ? qualification.initiative : undefined }
    : plan);
}

export function qualificationKey(proposalEventId: string | null, fingerprint: string | null, basis: string | null = null) {
  return proposalEventId && fingerprint ? `${proposalEventId}\u0000${fingerprint}\u0000${basis ?? ""}` : null;
}
