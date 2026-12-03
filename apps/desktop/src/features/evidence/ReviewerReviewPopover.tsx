import type { Locale } from "../../i18n/locales";
import { EvidenceReviewPopover } from "./EvidenceReviewPopover";
import { useEvidenceReviewScope } from "./EvidenceReviewScope";

export function ReviewerReviewPopover({ reviewSessionId, revision, locale }: { reviewSessionId: string; revision: number; locale: Locale }) {
  const scope = useEvidenceReviewScope();
  if (!scope?.changeId) return null;
  const reference = { projectId: scope.projectId, changeId: scope.changeId, reviewSessionId };
  const label = locale === "zh-CN" ? "本轮证明复核" : "This proof review";
  return <EvidenceReviewPopover key={JSON.stringify(reference)} reference={reference} revision={revision} locale={locale} label={label} title={label} />;
}
