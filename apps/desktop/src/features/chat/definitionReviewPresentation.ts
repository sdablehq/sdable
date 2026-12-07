import type { DefinitionReview } from "../../lib/definitionReview.ts";
import type { DefinitionReviewProjection, DefinitionReviewState } from "../../types/session.ts";
import type { Locale } from "../../i18n/locales.ts";

export function definitionReviewContentIdentity(review: DefinitionReview) {
  return JSON.stringify([review.version, review.locale, review.title ?? null, review.destinationRef ?? null, review.description,
    review.documents.proposal, review.documents.specs.map(spec => [spec.capability, spec.content]),
    (review.documents.contexts ?? []).map(context => [context.context, context.content]),
    (review.documents.files ?? []).map(file => [file.path, file.content]),
    review.documents.design, review.documents.tasks]);
}

const stateLabels: Record<DefinitionReviewState, [string, string]> = {
  validated: ["方案已通过校验", "Proposal validated"],
  confirmed: ["此版本已确认", "Version confirmed"],
  historical: ["历史方案只供阅读", "Historical proposal; read only"],
};

export function definitionReviewStatus(projection: DefinitionReviewProjection | null | undefined, locale: Locale): string {
  const zh = locale === "zh-CN";
  let status: string;
  switch (projection?.reason) {
    case "unverified-version": status = zh ? "此版本只供阅读，请让 Agent 重新提交完整方案并校验" : "This version is read only. Ask the Agent to resubmit the complete proposal for validation"; break;
    case "qualification-checking": return zh ? "正在核对当前目标资格…" : "Checking current target eligibility…";
    case "qualification-unavailable": status = zh ? "当前目标资格尚未确定，不能确认" : "Current target eligibility is unknown; confirmation unavailable"; break;
    case "qualification-read-failed": status = zh ? "资格读取失败，请查看诊断或重新校验" : "Eligibility could not be read. See diagnostics or recheck eligibility"; break;
    case "target-conflict": status = zh ? "当前目标已变化，不能确认；可重新校验" : "The target changed; confirmation unavailable. Recheck eligibility"; break;
    case "not-current": status = zh ? "此版本已失效，不能确认" : "This version is no longer current and cannot be confirmed"; break;
    case "proposal-unavailable": status = zh ? "此版本尚未登记，不能确认" : "This version is unregistered and cannot be confirmed"; break;
    default: status = stateLabels[projection?.state ?? "historical"][zh ? 0 : 1];
  }
  return projection?.qualificationStale ? `${status} · ${zh ? "资格可能已陈旧" : "eligibility may be stale"}` : status;
}

export function definitionReviewMuted(projection: DefinitionReviewProjection) {
  return projection.state === "historical" || Boolean(projection.reason);
}

export type DefinitionActionsRenderer = (proposalEventId: string, review: DefinitionReview, placement?: "positioned" | "readOnly", decision?: import("react").ReactNode) => import("react").ReactNode;
