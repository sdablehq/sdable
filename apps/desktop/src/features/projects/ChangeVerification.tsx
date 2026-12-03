import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { CancelledIcon, CheckCircleIcon, CircleHintIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { requirementReadingMarkdown } from "../../lib/markdown";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { RequirementEvidenceTabs } from "./RequirementEvidenceTabs";
import { ChangeReviewEditor } from "./ChangeReviewEditor";
import { evidenceSourceLabel } from "../evidence/evidenceReading";
import type { Change, Requirement } from "../../types/change";
import type { EvidenceBinding, EvidenceKind, EvidenceRecord } from "../../types/evidence";
import type { Translation, Locale } from "../../i18n/locales";
import type { ChangeReadProjection } from "../../types/projection";
import "./ChangeVerification.scss";

type Props = {
  locale: Locale; change: Change; t: Translation;
  bindingStates: ChangeReadProjection["bindings"];
  requirementEvidence: ChangeReadProjection["requirementEvidence"];
  recordedReview?: boolean;
  requirements: Requirement[]; evidence: EvidenceRecord[]; evidenceBindings: EvidenceBinding[];
  evidenceKindLabel: (kind: EvidenceKind) => string;
  onViewEvidence: (record: EvidenceRecord) => void;
  onReworkReview?: (change: import("../../types/change").ChangeSummary) => Promise<void>;
  reworkDialogOpen?: boolean;
  onCloseReworkDialog?: () => void;
  requestedRequirement?: { requirementKey: string } | null;
};

function statusLabel(status: ChangeReadProjection["requirementEvidence"][number]["status"], zh: boolean): string {
  if (status === "approved") return zh ? "已通过" : "Approved";
  if (status === "notApproved") return zh ? "未通过" : "Not approved";
  return zh ? "未验证" : "Unverified";
}

export function ChangeVerification(props: Props) {
  const zh = props.locale === "zh-CN";
  const [selected, setSelected] = useState<string | null>(props.requestedRequirement?.requirementKey ?? null);
  useLayoutEffect(() => { if (props.requestedRequirement) selectRequirement(props.requestedRequirement.requirementKey); }, [props.requestedRequirement]);
  const current = props.requirements.find(item => item.id === selected) ?? props.requirements[0];
  const root = useRef<HTMLElement>(null);
  const positions = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    if (!current) return;
    const scroll = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (scroll) scroll.scrollTop = positions.current.get(current.id) ?? 0;
  }, [current?.id]);

  function selectRequirement(id: string) {
    const scroll = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (scroll && current) positions.current.set(current.id, scroll.scrollTop);
    setSelected(id);
  }

  function renderOriginal(record: EvidenceRecord) {
    return <article className="requirement-evidence requirement-evidence--unbound" key={record.id}>
      <header className="requirement-evidence__facts"><span>{props.evidenceKindLabel(record.kind)}</span><span>{evidenceSourceLabel(record.source, props.locale)}</span></header>
      <p className="requirement-evidence__summary"><strong>{zh ? "证据摘要：" : "Evidence summary: "}</strong>{record.summary ?? (zh ? "无" : "None")}</p>
      <ActionButton purpose="manage" onClick={() => props.onViewEvidence(record)}>{props.t.evidenceRawMaterial}</ActionButton>
    </article>;
  }

  function renderRequirement(requirement: Requirement, index: number, reviewComment?: ReactNode) {
    const projection = props.requirementEvidence.find(item => item.requirementKey === requirement.id);
    const status = projection?.status ?? "unverified";
    const selectedIds = new Set(projection?.bindingIds ?? []);
    const allBindings = props.evidenceBindings.filter(binding => binding.requirementKey === requirement.id);
    const bindings = allBindings.filter(binding => selectedIds.has(binding.id));
    const isCurrent = current?.id === requirement.id;
    return <li className={`execution-verification__requirement execution-verification__requirement--${status}`}
      key={requirement.id} hidden={!isCurrent} data-requirement-key={requirement.id} aria-label={`${zh ? "需求" : "Requirement"}${index + 1}`}>
      <details className="requirement-content" open>
        <DisclosureSummary><span>{props.t.requirementContent}</span></DisclosureSummary>
        <div className="requirement-content__body"><MarkdownView preserveSource content={requirementReadingMarkdown(requirement, zh ? "场景" : "Scenario")} /></div>
      </details>
      <details className="requirement-evidence-region" open>
        <DisclosureSummary><span>{zh ? "复核与证据" : "Review and evidence"}</span></DisclosureSummary>
        <div className="requirement-review">
          <section className="execution-verification__reason" aria-label={zh ? "复核结论" : "Review conclusion"}>
            <header className="requirement-review__heading"><h4>{props.recordedReview ? (zh ? "已记录的复核结论" : "Recorded review conclusion") : (zh ? "复核结论" : "Review conclusion")}</h4>{status !== "unverified" && <span className={`requirement-switcher__status requirement-switcher__status--${status}`}>{statusLabel(status, zh)}</span>}</header>
            {status === "unverified" ? <p className="requirement-review__empty">{zh ? "尚未形成复核结论" : "No review conclusion yet"}</p> : <>
              {props.recordedReview && <p>{zh ? "当前工作区的适用性尚未验证" : "Applicability to the current workspace is unverified"}</p>}
              {projection?.reviewSummary && <p>{projection.reviewSummary}</p>}
              {projection?.reviewReason && <ReadingDisclosure className="requirement-review__reason" expand={zh ? "展开复核理由" : "Expand review reason"} collapse={zh ? "收起复核理由" : "Collapse review reason"}><MarkdownView content={projection.reviewReason} /></ReadingDisclosure>}
            </>}
          </section>
          <section className="execution-verification__evidence" aria-label={zh ? "相关证据" : "Related evidence"}>
            <h4>{zh ? "相关证据" : "Related evidence"}</h4>
          <RequirementEvidenceTabs t={props.t} zh={zh} active={isCurrent} onView={props.onViewEvidence}
            materials={bindings.map((binding, materialIndex) => {
              const record = props.evidence.find(candidate => candidate.id === binding.evidenceId);
              if (!record) throw new Error("EvidenceBinding references unavailable Evidence");
              const state = props.bindingStates.find(item => item.bindingId === binding.id);
              const feedback = projection?.evidenceFeedback.find(item => item.bindingId === binding.id);
              const limitations = [...new Set(binding.limitations.filter(Boolean))];
              return { id: binding.id, label: `${zh ? "证据" : "Evidence"}${materialIndex + 1}`, record,
                details: <article className="requirement-evidence" key={binding.id}>
                  <header className="requirement-evidence__facts"><span>{props.evidenceKindLabel(record.kind)}</span><span>{evidenceSourceLabel(binding.source, props.locale)}</span></header>
                  <p className="requirement-evidence__summary"><strong>{zh ? "证据摘要：" : "Evidence summary: "}</strong>{record.summary ?? (zh ? "无" : "None")}</p>
                  <ReadingDisclosure className="requirement-evidence__explanation" expand={zh ? "展开证明说明" : "Expand evidence explanation"} collapse={zh ? "收起证明说明" : "Collapse evidence explanation"}>
                    {binding.applicabilityRationale.trim() && <section><h5>{zh ? "适用理由" : "Applicability"}</h5><MarkdownView content={binding.applicabilityRationale} /></section>}
                    {state?.stale === true && <p>{props.t.evidenceGapStaleBasis}</p>}
                    {state?.stale === null && <p>{zh ? "当前适用性尚未确定" : "Current applicability is unknown"}</p>}
                    {state?.missingRationale && <p>{props.t.evidenceGapMissingRationale}</p>}
                    {limitations.length > 0 && <section><h5>{zh ? "证明限制" : "Limitations"}</h5><ul>{limitations.map(limit => <li key={limit}><MarkdownView content={limit} /></li>)}</ul></section>}
                    {feedback && <section aria-label={zh ? "这份证据的定点反馈" : "Feedback for this evidence"}><h5>{zh ? "复核反馈" : "Review feedback"}</h5><MarkdownView content={feedback.reason} /></section>}
                  </ReadingDisclosure>
                </article> };
            })} />
          {bindings.length === 0 && <p className="execution-verification__empty">{props.t.evidenceNotProvided}</p>}
          {reviewComment}
          </section>
        </div>
      </details>
    </li>;
  }

  const unboundEvidence = props.evidence.filter(record => !props.evidenceBindings.some(binding => binding.evidenceId === record.id));
  const body = props.onReworkReview
    ? <ChangeReviewEditor key={props.change.id} change={props.change} requirements={props.requirements} t={props.t} onRework={props.onReworkReview} dialogOpen={props.reworkDialogOpen ?? false} onCloseDialog={props.onCloseReworkDialog} renderRequirement={renderRequirement} />
    : <ol className="execution-verification__list">{props.requirements.map((requirement, index) => renderRequirement(requirement, index))}</ol>;
  return <>
    {(props.requirements.length > 0 || props.change.stage === "Ready") && <section ref={root} className="execution-verification" aria-label={zh ? "需求与验收" : "Requirements and evidence"}>
      {current ? <DocumentTabs tabs={props.requirements.map((requirement, index) => {
        const status = props.requirementEvidence.find(item => item.requirementKey === requirement.id)?.status ?? "unverified";
        const StatusIcon = status === "approved" ? CheckCircleIcon : status === "notApproved" ? CancelledIcon : CircleHintIcon;
        return { id: requirement.id, label: <>{zh ? "需求" : "Requirement"}{index + 1}
          <small className={`requirement-switcher__status requirement-switcher__status--${status}`}><StatusIcon size={14} aria-hidden="true" />{statusLabel(status, zh)}</small>
        </> };
      })} value={current.id} onChange={selectRequirement} label={zh ? "需求切换" : "Requirement selection"} tabsClassName="requirement-switcher" className="requirement-switcher__panel">
        {body}
      </DocumentTabs> : body}
    </section>}
    {unboundEvidence.length > 0 && <section className="execution-workspace__unbound" aria-label={props.t.evidenceUnbound}>
      <h3>{props.t.evidenceUnbound}</h3>{unboundEvidence.map(renderOriginal)}
    </section>}
  </>;
}

function ReadingDisclosure({ className, expand, collapse, children }: {
  className: string; expand: string; collapse: string; children: ReactNode;
}) {
  return <details className={`requirement-reading-disclosure ${className}`}>
    <DisclosureSummary><span className="requirement-reading-disclosure__expand">{expand}</span><span className="requirement-reading-disclosure__collapse">{collapse}</span></DisclosureSummary>
    <div className="requirement-reading-disclosure__body">{children}</div>
  </details>;
}
