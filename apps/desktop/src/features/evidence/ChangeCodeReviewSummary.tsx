import { ActionButton } from "../../components/ui/ActionButton";
import type { Change } from "../../types/change";
import type { EvidenceReviewSummary } from "../../types/evidenceReview";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { InfoIcon } from "../../components/ui/icons";
import { EvidenceReviewPopover } from "./EvidenceReviewPopover";
import { useEvidenceReviewScope } from "./EvidenceReviewScope";

function conclusion(review: EvidenceReviewSummary, zh: boolean) {
  const code = review.codebase;
  const codeLabel = code?.approved ? (zh ? "代码通过" : "Code approved") : (zh ? "代码未通过" : "Code changes requested");
  if (review.applicability.state === "unknown") return {
    title: zh ? "适用性待确认" : "Applicability unknown", tone: "neutral",
    context: code ? `${zh ? "已有" : "Saved: "}${codeLabel}${zh ? "记录 · 当前适用性未知" : " · applicability unknown"}` : (zh ? "当前适用性未知" : "Current applicability is unknown"),
  };
  if (review.applicability.state === "historical") return {
    title: code ? (zh ? "结论已过期" : "Result out of date") : (zh ? "尚未形成结论" : "No formal conclusion"), tone: "warning",
    context: code ? `${zh ? "上轮" : "Previous: "}${codeLabel}${zh ? " · 不适用于当前材料" : " · no longer applicable"}` : (zh ? "历史复核记录 · 不适用于当前材料" : "Historical review · no longer applicable"),
  };
  if (code) return { title: codeLabel, tone: code.approved ? "success" : "danger", context: "" };
  if (review.status === "working") return { title: zh ? "正在复核" : "Review in progress", tone: "active", context: zh ? "尚无正式代码结论" : "No formal code conclusion yet" };
  if (review.status === "failed") return { title: zh ? "复核未完成" : "Review incomplete", tone: "warning", context: zh ? "本轮执行失败，尚无正式代码结论" : "This review failed; no formal code conclusion" };
  return { title: zh ? "尚未形成结论" : "No formal conclusion", tone: "neutral", context: zh ? "本轮尚无正式代码结论" : "This round has no formal code conclusion" };
}

export function ChangeCodeReviewSummary({ change }: { change: Pick<Change, "stage" | "attemptId" | "stageEntryTimes"> }) {
  const scope = useEvidenceReviewScope();
  if (!scope?.changeId || change.stage === "Draft" || change.stage === "Done" || (change.stage === "Cancelled" && !change.attemptId && change.stageEntryTimes?.Running == null)) return null;
  const { directory, locale } = scope;
  const zh = locale === "zh-CN";
  const review = directory.page?.codeReview;
  const readFailed = Boolean(directory.error);
  const state = review ? conclusion(review, zh) : readFailed ? {
    title: zh ? "暂时无法读取" : "Temporarily unavailable", tone: "warning", context: zh ? "代码复核状态暂不可用" : "Code review status is unavailable",
  } : !directory.page && directory.loading ? {
    title: zh ? "正在读取…" : "Reading…", tone: "neutral", context: "",
  } : { title: zh ? "尚未复核" : "Not reviewed yet", tone: "neutral", context: "" };
  const context = [
    (readFailed || directory.loading) && review ? (zh ? "上次读取" : "Last read") : "",
    state.context,
    review?.codebase && directory.page?.reviewInProgress ? (zh ? "新一轮复核中" : "new review in progress") : "",
  ].filter(Boolean).join(" · ");
  return <section className="change-code-review" aria-label={zh ? "代码复核" : "Code review"}>
    <div className="change-code-review__copy" role="status" aria-live="polite" aria-atomic="true">
      <span className="change-code-review__label">{zh ? "代码复核" : "Code review"}</span>
      <span className="change-code-review__result"><strong className={`change-code-review__conclusion change-code-review__conclusion--${state.tone}`}>{state.title}</strong>
        {review?.codebase?.summary && <TooltipIcon label={zh ? "复核摘要" : "Review summary"} content={review.codebase.summary} icon={<InfoIcon size={14} aria-hidden="true" />} />}
      </span>
      {context && <span className="change-code-review__context">{context}</span>}
    </div>
    {review && <EvidenceReviewPopover key={JSON.stringify([review.projectId, review.changeId, review.reviewSessionId])} reference={review} revision={scope.revision} locale={locale} label={zh ? "查看" : "View"} title={zh ? "代码复核" : "Code review"} triggerClassName="change-code-review__action" />}
    {readFailed && <div className="change-code-review__read-error"><span>{zh ? "读取失败" : "Read failed"}</span><ActionButton purpose="assist" type="button" className="change-code-review__action" busy={directory.loading} onClick={directory.retry}>{zh ? "重读" : "Read again"}</ActionButton></div>}
    {directory.loading && directory.page && <span className="change-code-review__refresh">{zh ? "正在读取…" : "Reading…"}</span>}
  </section>;
}
