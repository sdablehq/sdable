import { useState, type SyntheticEvent } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { requirementReadingMarkdown } from "../../lib/markdown";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { enumLabel, runtimePresentationLabels, serviceStateLabels } from "../../i18n/enumLabels";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import type { Locale } from "../../i18n/locales";
import type { EvidenceReviewDetail, ReviewPreviewContext } from "../../types/evidenceReview";
import { evidenceSummary } from "./evidenceReading";
import { EvidenceContent } from "./EvidenceContent";
import { EvidenceReviewSummary } from "./EvidenceReviewSummary";

function PreviewFacts({ context, locale }: { context: ReviewPreviewContext | null; locale: Locale }) {
  const zh = locale === "zh-CN";
  if (!context) return <p>{zh ? "本轮未记录 Preview 能力事实，无法判断当时的可用性。" : "This review has no recorded Preview capability facts; its availability at the time is unknown."}</p>;
  const labels = { available: zh ? "可用" : "Available", unavailable: zh ? "不可用" : "Unavailable", unknown: zh ? "未知" : "Unknown" };
  return <>
    <p>Preview · {labels[context.availability]}</p>
    <SourceExplanation text={context.reason} locale={locale} />
    {context.diagnostic !== null && <ErrorProjection error={context.diagnostic} locale={locale} compact announce={false} />}
    {context.projectServices && <p>{zh ? "当轮项目配置" : "Project configuration at review"}: {context.projectServices.length ? context.projectServices.map(service => service.name).join(", ") : (zh ? "无服务" : "No services")}</p>}
    {context.selection && <p>{context.selection.source === "frozen" ? (zh ? "冻结选择" : "Frozen selection") : (zh ? "解析选择" : "Resolved selection")}: {context.selection.effectiveServices.length ? context.selection.effectiveServices.map(service => service.name).join(", ") : (zh ? "无服务" : "No services")}</p>}
    {context.services.map(service => <section key={service.serviceId} className="evidence-review-preview-service">
      <strong>{service.name}</strong>
      <dl><div><dt>{zh ? "可用性" : "Availability"}</dt><dd>{labels[service.availability]}</dd></div>
        <div><dt>{zh ? "运行状态" : "Runtime state"}</dt><dd>{service.state ? enumLabel(serviceStateLabels, service.state, locale, labels.unknown) : (zh ? "未记录" : "Not recorded")}</dd></div>
        {service.presentation && <div><dt>{zh ? "呈现方式" : "Presentation"}</dt><dd>{enumLabel(runtimePresentationLabels, service.presentation, locale, labels.unknown)}</dd></div>}</dl>
      {(service.error || service.diagnostic !== null) && <ErrorProjection error={service.diagnostic ?? service.error} locale={locale} compact announce={false} {...(service.diagnostic == null ? { summary: labels[service.availability] } : {})} />}
    </section>)}
  </>;
}

export type EvidenceReviewReading = {
  disclosures: Readonly<Record<string, boolean>>;
  onDisclosureChange: (id: string, open: boolean) => void;
};

export function EvidenceReviewContent({ review, locale, onNavigateRequirement, reading }: { reading?: EvidenceReviewReading | undefined; review: EvidenceReviewDetail; locale: Locale; onNavigateRequirement?: ((requirementKey: string) => (() => void) | null) | undefined }) {
  const zh = locale === "zh-CN";
  const [localRawOpen, setRawOpen] = useState(false);
  const rawOpen = reading?.disclosures.raw ?? localRawOpen;
  const disclosure = (id: string, initialOpen = false) => ({
    "data-review-disclosure": id,
    open: reading ? reading.disclosures[id] ?? initialOpen : initialOpen,
    onToggle: (event: SyntheticEvent<HTMLDetailsElement>) => {
      if (event.target === event.currentTarget) reading?.onDisclosureChange(id, event.currentTarget.open);
    },
  });
  return <article className="evidence-review-content" data-review-session-id={review.reviewSessionId}>
    <EvidenceReviewSummary review={review} locale={locale} />
    {review.codebase ? <section className={`evidence-review-codebase evidence-review-codebase--${review.codebase.approved ? "approved" : "changesRequested"}`} aria-label={zh ? "代码结论" : "Codebase conclusion"}>
      <h3>{review.codebase.approved ? (zh ? "代码通过" : "Code approved") : (zh ? "代码未通过" : "Code changes requested")}</h3>
      <p>{evidenceSummary(review.codebase.summary, locale)}</p>
      <MarkdownView content={review.codebase.reason} />
    </section> : <p className="muted">{zh ? "本轮没有已保存的代码结论。" : "This review has no saved codebase conclusion."}</p>}
    <SourceExplanation text={review.applicability.reason} locale={locale} />
    {(review.failure || review.failureDiagnostic !== null) && <section className="evidence-review-failure">
      <ErrorProjection error={review.failureDiagnostic ?? review.failure} title={zh ? "复核诊断" : "Review diagnostic"} locale={locale} compact announce={false}
        {...(review.failureDiagnostic == null ? { summary: zh ? "本次复核未完成。" : "This review did not complete." } : {})} />
      {review.failure && review.failureDiagnostic === null && <small>{zh ? "本记录未保存结构化诊断。" : "This record has no structured diagnostic."}</small>}
    </section>}
    {review.requirements.length === 0 && <p>{zh ? "本轮未记录冻结需求。" : "This review has no recorded frozen requirements."}</p>}
    <ol className="evidence-review-requirements">{review.requirements.map((requirement, index) => {
      const verdict = review.verdicts?.find(item => item.requirementKey === requirement.id);
      const bindings = review.bindings.filter(binding => binding.requirementKey === requirement.id);
      const navigate = onNavigateRequirement?.(requirement.id);
      return <li key={requirement.id} data-requirement-key={requirement.id}>
        <header><h3>{zh ? "需求" : "Requirement"} {index + 1}</h3><span className={verdict ? `evidence-review-status evidence-review-status--${verdict.approved ? "approved" : "changesRequested"}` : "muted"}>{verdict ? verdict.approved ? (zh ? "通过" : "Approved") : (zh ? "未通过" : "Not approved") : (zh ? "未记录逐需求结论" : "No recorded requirement conclusion")}</span>{navigate && <ActionButton purpose="assist" onClick={navigate}>{zh ? "在 Change 中查看此需求" : "View this requirement in Change"}</ActionButton>}</header>
        <details className="evidence-review-commitment" {...disclosure(`commitment:${requirement.id}`, true)}><DisclosureSummary>{zh ? "冻结承诺" : "Frozen commitment"}</DisclosureSummary>
          <MarkdownView preserveSource content={requirementReadingMarkdown(requirement, zh ? "场景" : "Scenario")} />
        </details>
        {verdict && <section className="evidence-review-reason" aria-label={zh ? "复核理由" : "Review reason"}><p>{evidenceSummary(verdict.summary, locale)}</p><MarkdownView content={verdict.reason} /></section>}
        <details className="evidence-review-materials" {...disclosure(`materials:${requirement.id}`)}><DisclosureSummary>{zh ? "关联证据" : "Related evidence"} · {bindings.length}</DisclosureSummary>
          {bindings.length === 0 && <p>{zh ? "本轮没有关联材料。" : "This review has no related material."}</p>}
          {bindings.map(binding => {
            const evidence = review.evidence.find(record => record.id === binding.evidenceId);
            const feedback = verdict?.evidenceFeedback.find(item => item.bindingId === binding.id);
            const historical = review.historicalBindingVerdicts?.find(item => item.bindingId === binding.id);
            return <section key={binding.id} className="evidence-review-material">
              <h4>{evidence?.summary ?? evidenceSummary(null, locale)}</h4>
              {binding.applicabilityRationale && <MarkdownView content={binding.applicabilityRationale} />}
              {feedback && <section aria-label={zh ? "这份证据的定点反馈" : "Feedback for this evidence"}><MarkdownView content={feedback.reason} /></section>}
              {historical && <section aria-label={zh ? "历史材料评估" : "Historical material assessment"}><strong>{zh ? `历史材料评估 · ${historical.approved ? "通过" : "未通过"}` : `Historical material assessment · ${historical.approved ? "Approved" : "Not approved"}`}</strong><MarkdownView content={historical.reason} /></section>}
              {binding.limitations.length > 0 && <section aria-label={zh ? "已知限制" : "Known limitations"}><strong>{zh ? "已知限制" : "Known limitations"}</strong><ul>{binding.limitations.map((limitation, limitationIndex) => <li key={limitationIndex}><MarkdownView content={limitation} /></li>)}</ul></section>}
              {evidence ? <EvidenceContent key={`${evidence.id}:${evidence.contentHash}`} kind={evidence.kind} content={evidence.content} summary={evidence.summary} origin={evidence.origin} locale={locale} /> : <p>{zh ? "本轮快照缺少这份材料。" : "This material is missing from the review snapshot."}</p>}
              <small>{binding.evidenceId}</small>
            </section>;
          })}
        </details>
      </li>;
    })}</ol>
    <details className="evidence-review-preview" {...disclosure("preview")}><DisclosureSummary>{zh ? "本轮 Preview 能力事实" : "Preview capability facts for this review"}</DisclosureSummary><PreviewFacts context={review.previewContext} locale={locale} /></details>
    <details className="evidence-review-raw" data-review-disclosure="raw" open={rawOpen} onToggle={event => { if (event.target === event.currentTarget) { if (reading) reading.onDisclosureChange("raw", event.currentTarget.open); else setRawOpen(event.currentTarget.open); } }}>
      <DisclosureSummary>{zh ? "原始技术材料" : "Original technical data"}</DisclosureSummary>
      {rawOpen && <pre>{JSON.stringify(review, null, 2)}</pre>}
    </details>
  </article>;
}
