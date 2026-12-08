import type { DefinitionReview } from "../../lib/definitionReview";
import type { DefinitionPlanRecord, DefinitionReviewProjection } from "../../types/session";
import { definitionReviewContentIdentity } from "./definitionReviewPresentation";

export type DefinitionPlan = {
  id: string;
  proposalEventId: string;
  review: DefinitionReview;
  projection: DefinitionReviewProjection;
  current: boolean;
  readOnly: boolean;
  currentSpecs?: readonly { capability: string; content: string }[] | undefined;
  currentSpecsError?: unknown;
  currentContexts?: readonly { context: string; content: string | null }[] | undefined;
  currentContextsError?: unknown;
  sourceAnchor?: DefinitionPlanRecord["sourceAnchor"];
};

export const definitionPlanIdentity = (proposalEventId: string, review: DefinitionReview) => JSON.stringify([proposalEventId, definitionReviewContentIdentity(review)]);

export function activeDefinitionPlans(records: DefinitionPlanRecord[]) {
  return records.filter(record => !record.abandoned).map(record => {
    const proposalEventId = record.latestProposalEventId;
    const content: DefinitionPlan | null = record.review && proposalEventId
      ? { id: definitionPlanIdentity(proposalEventId, record.review), proposalEventId,
          sourceAnchor: record.sourceAnchor, review: record.review, current: record.currentProposalEventId === proposalEventId && !record.terminal,
          readOnly: record.terminal || (record.currentProposalEventId === null && !record.versionConfirmed),
          currentSpecs: record.currentSpecs, currentSpecsError: record.currentSpecsError,
          currentContexts: record.currentContexts, currentContextsError: record.currentContextsError,
          projection: { state: record.versionConfirmed ? "confirmed" : record.currentProposalEventId ? "validated" : "historical",
            reason: record.reviewReason ?? null, qualificationStale: record.qualificationStale ?? false, diagnostics: record.diagnostics ?? [] } }
      : null;
    return { record, content };
  });
}

export function definitionPlanEntryState(items: ReturnType<typeof activeDefinitionPlans>) {
  return sessionPlanEntryState(items.map(({ content, record }) => ({
    readable: content !== null, complete: record.createdChange !== null,
  })));
}

export function sessionPlanEntryState(items: readonly { readable: boolean; complete: boolean }[]) {
  const readable = items.some(item => item.readable);
  return { readable, complete: readable && items.every(item => item.complete) };
}
