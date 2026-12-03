import type { BoardChange, Change } from "../../types/change";

export function draftApproveAndRunEligible(change: Change | BoardChange) {
  const hasDescription = "description" in change ? Boolean(change.description.trim()) : Boolean(change.hasDescription);
  const hasCurrentPlan = "definitionFingerprint" in change ? Boolean(change.definitionFingerprint) : Boolean(change.hasCurrentDefinition);
  return hasDescription && hasCurrentPlan;
}
