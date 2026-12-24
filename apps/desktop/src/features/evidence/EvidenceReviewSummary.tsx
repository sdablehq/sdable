import { locales, type Locale } from "../../i18n/locales";
import { evidenceReviewStatusLabel } from "./evidenceReviewStatus";
import type { EvidenceReviewSummary as ReviewSummary } from "../../types/evidenceReview";

const applicabilityLabels = {
  current: ["适用于当前材料", "Applicable to current material"],
  historical: ["历史结果 · 不再适用", "Historical result · no longer applicable"],
  unknown: ["适用性未知", "Applicability unknown"],
} satisfies Record<ReviewSummary["applicability"]["state"], readonly [string, string]>;

export function EvidenceReviewSummary({ review, locale }: { review: ReviewSummary; locale: Locale }) {
  const language = locale === "zh-CN" ? 0 : 1;
  return <span className="evidence-review-summary" data-review-session-id={review.reviewSessionId}>
    <strong className={`evidence-review-status evidence-review-status--${review.status}`}>{evidenceReviewStatusLabel(review.status, locales[locale])}</strong>
    <span>{locale === "zh-CN" ? `${review.approvedCount}/${review.requirementCount} 个验收项通过` : `${review.approvedCount}/${review.requirementCount} requirements approved`}</span>
    <small className={`evidence-review-applicability evidence-review-applicability--${review.applicability.state}`}>{applicabilityLabels[review.applicability.state][language]}</small>
    {review.createdAtMs !== null && <time dateTime={new Date(review.createdAtMs).toISOString()}>{new Date(review.createdAtMs).toLocaleString(locale)}</time>}
  </span>;
}
