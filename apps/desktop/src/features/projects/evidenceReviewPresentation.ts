import type { AgentSession } from "../../types/session";
import type { SessionProjection } from "../../types/projection";

export type EvidenceReviewNavigation = NonNullable<SessionProjection["evidenceReview"]>;
export type EvidenceReviewBySessionId = Record<string, EvidenceReviewNavigation>;

export function isEvidenceReviewSession(session: AgentSession, reviews: EvidenceReviewBySessionId): boolean {
  return session.trigger === "evidenceReview" || reviews[session.id] !== undefined;
}
