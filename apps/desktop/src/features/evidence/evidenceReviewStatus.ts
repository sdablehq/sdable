import type { Translation } from "../../i18n/locales";
import type { EvidenceReviewSummary } from "../../types/evidenceReview";

const statusLabels = {
  working: "evidenceReviewWorking",
  incomplete: "evidenceReviewIncomplete",
  approved: "evidenceReviewApproved",
  changesRequested: "evidenceReviewChangesRequested",
  failed: "evidenceReviewFailed",
} satisfies Record<EvidenceReviewSummary["status"], keyof Translation>;

export function evidenceReviewStatusLabel(status: EvidenceReviewSummary["status"], t: Translation): string {
  return t[statusLabels[status]];
}
