import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { CancelledIcon, CheckCircleIcon, CircleHintIcon, CliIcon, CodeIcon, ImageIcon, TextIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { requirementReadingMarkdown } from "../../lib/markdown";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { RequirementEvidenceTabs } from "./RequirementEvidenceTabs";
import { RequirementReviewReasonDialog } from "./RequirementReviewReasonDialog";
import { ChangeReviewEditor } from "./ChangeReviewEditor";
import { evidenceSourceLabel } from "../evidence/evidenceReading";
import type { Change, Requirement } from "../../types/change";
import type { EvidenceBinding, EvidenceKind, EvidenceRecord, EvidenceSource } from "../../types/evidence";
import type { Translation, Locale } from "../../i18n/locales";
import type { ChangeReadProjection } from "../../types/projection";
import "./ChangeVerification.scss";

function EvidenceKindIcon({ kind }: { kind: EvidenceKind }) {
  const Icon = kind === "text" ? TextIcon : kind === "code" ? CodeIcon : kind === "terminal" ? CliIcon : ImageIcon;
  return <Icon size={14} aria-hidden="true" />;
}

function materialTab(record: EvidenceRecord, number: number, kindLabel: string, title: string) {
  return {
    label: <>
      <span className="requirement-evidence-tab__number">{title} {number}</span>
      <EvidenceKindIcon kind={record.kind} />
    </>,
    accessibleName: `${title} ${number} · ${kindLabel}`,
  };
}

function MaterialDetails({ record, source, locale, entries, diagnostic }: {
  record: EvidenceRecord; source: EvidenceSource; locale: Locale; entries?: ReactNode; diagnostic?: ReactNode;
}) {
  const zh = locale === "zh-CN";
  return <section className="requirement-evidence__details" aria-label={zh ? "详情" : "Details"}>
    <h5>{zh ? "详情" : "Details"}</h5>
    <dl className="requirement-evidence__detail-list">
      <div><dt>{zh ? "提交来源" : "Submission source"}</dt><dd>{evidenceSourceLabel(source, locale)}</dd></div>
      <div><dt>{zh ? "采集者" : "Captured by"}</dt><dd>{record.observerSession ? <code>{record.observerSession}</code> : (zh ? "未知" : "Unknown")}</dd></div>
      {entries}
    </dl>
    {diagnostic}
  </section>;
}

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
  const [openReasonFor, setOpenReasonFor] = useState<string | null>(null);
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

  function renderBoundMaterial(binding: EvidenceBinding, materialIndex: number, projection: Props["requirementEvidence"][number] | undefined) {
    const record = props.evidence.find(candidate => candidate.id === binding.evidenceId);
    if (!record) throw new Error("EvidenceBinding references unavailable Evidence");
    const state = props.bindingStates.find(item => item.bindingId === binding.id);
    const feedback = projection?.evidenceFeedback.find(item => item.bindingId === binding.id);
    const limitations = [...new Set(binding.limitations.filter(Boolean))];
    const diagnostic = state?.stale === true || state?.stale === null || state?.missingRationale === true;
    return { id: binding.id, record,
      ...materialTab(record, materialIndex + 1, props.evidenceKindLabel(record.kind), zh ? "证据" : "Evidence"),
      details: <article className="requirement-evidence" key={binding.id}>
        <div className="requirement-evidence__summary"><h5>{zh ? "摘要" : "Summary"}</h5><p>{record.summary ?? (zh ? "无" : "None")}</p></div>
        <MaterialDetails record={record} source={binding.source} locale={props.locale}
          entries={<>
            {binding.applicabilityRationale.trim() && <div><dt>{zh ? "适用理由" : "Applicability"}</dt><dd><MarkdownView content={binding.applicabilityRationale} /></dd></div>}
            {limitations.length > 0 && <div><dt>{zh ? "已知限制" : "Known limitations"}</dt><dd><ul>{limitations.map(limit => <li key={limit}><MarkdownView content={limit} /></li>)}</ul></dd></div>}
            {feedback && <div><dt>{zh ? "复核反馈" : "Review feedback"}</dt><dd><MarkdownView content={feedback.reason} /></dd></div>}
          </>}
          {...(diagnostic ? { diagnostic: <div className="requirement-evidence__diagnostics">
            {state?.stale === true && <p>{props.t.evidenceGapStaleBasis}</p>}
            {state?.stale === null && <p>{zh ? "当前适用性尚未确定" : "Current applicability is unknown"}</p>}
            {state?.missingRationale && <p>{props.t.evidenceGapMissingRationale}</p>}
          </div> } : {})} />
      </article> };
  }

  function renderUnboundMaterial(record: EvidenceRecord, materialIndex: number) {
    return { id: record.id, record,
      ...materialTab(record, materialIndex + 1, props.evidenceKindLabel(record.kind), zh ? "材料" : "Material"),
      details: <article className="requirement-evidence" key={record.id}>
        <div className="requirement-evidence__summary"><h5>{zh ? "摘要" : "Summary"}</h5><p>{record.summary ?? (zh ? "无" : "None")}</p></div>
        <MaterialDetails record={record} source={record.source} locale={props.locale} />
      </article> };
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
            <div className="requirement-review__verdict">
              {projection?.reviewReason && <ActionButton purpose="assist" onClick={() => setOpenReasonFor(requirement.id)}>{zh ? "查看复核理由" : "View review reason"}</ActionButton>}
              {status !== "unverified" && <span className={`requirement-switcher__status requirement-switcher__status--${status}`}>{statusLabel(status, zh)}</span>}
              {status === "unverified"
                ? <p className="requirement-review__empty">{zh ? "尚未形成复核结论" : "No review conclusion yet"}</p>
                : projection?.reviewSummary && <p className="requirement-review__summary">{projection.reviewSummary}</p>}
            </div>
            {props.recordedReview && props.change.stage !== "Done" && <p className="requirement-review__note">{zh ? "当前工作区的适用性尚未验证" : "Applicability to the current workspace is unverified"}</p>}
          </section>
          <section className="execution-verification__evidence" aria-label={zh ? "相关证据" : "Related evidence"}>
          <RequirementEvidenceTabs t={props.t} zh={zh} active={isCurrent} onView={props.onViewEvidence}
            materials={bindings.map((binding, materialIndex) => renderBoundMaterial(binding, materialIndex, projection))} />
          {bindings.length === 0 && <p className="execution-verification__empty">{props.t.evidenceNotProvided}</p>}
          {reviewComment}
          </section>
        </div>
      </details>
    </li>;
  }

  const unboundEvidence = props.evidence.filter(record => !props.evidenceBindings.some(binding => binding.evidenceId === record.id));
  const reasonTarget = openReasonFor ? props.requirements.find(item => item.id === openReasonFor) : undefined;
  const reasonProjection = reasonTarget ? props.requirementEvidence.find(item => item.requirementKey === reasonTarget.id) : undefined;
  const reason = reasonProjection?.reviewReason ?? null;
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
      <h3>{props.t.evidenceUnbound}</h3>
      <RequirementEvidenceTabs t={props.t} zh={zh} active onView={props.onViewEvidence}
        materials={unboundEvidence.map((record, materialIndex) => renderUnboundMaterial(record, materialIndex))} />
    </section>}
    {reasonTarget && reasonProjection && reason && <RequirementReviewReasonDialog
      identity={`${zh ? "需求" : "Requirement"} ${props.requirements.indexOf(reasonTarget) + 1} · ${reasonTarget.spec}`}
      status={reasonProjection.status} statusLabel={statusLabel(reasonProjection.status, zh)}
      reason={reason} historical={props.recordedReview === true && props.change.stage !== "Done"}
      locale={props.locale} t={props.t} onClose={() => setOpenReasonFor(null)} />}
  </>;
}
