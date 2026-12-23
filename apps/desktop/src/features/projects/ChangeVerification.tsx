import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { CancelledIcon, CheckCircleIcon, CircleHintIcon, CliIcon, CodeIcon, ImageIcon, TextIcon } from "../../components/ui/icons";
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

type Status = "approved" | "notApproved" | "unverified";

function statusLabel(status: Status, zh: boolean): string {
  if (status === "approved") return zh ? "已通过" : "Approved";
  if (status === "notApproved") return zh ? "未通过" : "Not approved";
  return zh ? "未验证" : "Unverified";
}

function StatusIcon({ status }: { status: Status }) {
  const Icon = status === "approved" ? CheckCircleIcon : status === "notApproved" ? CancelledIcon : CircleHintIcon;
  return <Icon size={14} aria-hidden="true" />;
}

function materialDetails(props: Props, binding: EvidenceBinding, materialIndex: number, projection: Props["requirementEvidence"][number] | undefined, zh: boolean) {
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

function unboundMaterialDetails(record: EvidenceRecord, materialIndex: number, props: Props, zh: boolean) {
  return { id: record.id, record,
    ...materialTab(record, materialIndex + 1, props.evidenceKindLabel(record.kind), zh ? "材料" : "Material"),
    details: <article className="requirement-evidence" key={record.id}>
      <div className="requirement-evidence__summary"><h5>{zh ? "摘要" : "Summary"}</h5><p>{record.summary ?? (zh ? "无" : "None")}</p></div>
      <MaterialDetails record={record} source={record.source} locale={props.locale} />
    </article> };
}

export function ChangeVerification(props: Props) {
  const zh = props.locale === "zh-CN";
  const root = useRef<HTMLElement>(null);
  const rows = useRef(new Map<string, HTMLElement>());
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [openReasonFor, setOpenReasonFor] = useState<string | null>(null);
  const requestedKey = props.requestedRequirement?.requirementKey ?? null;
  const previousRequested = useRef<string | null>(null);

  const evidenceByKey = new Map(props.requirementEvidence.map(item => [item.requirementKey, item]));
  const orderedItems = props.requirements.map((requirement, originalIndex) => ({
    requirement, originalIndex, status: (evidenceByKey.get(requirement.id)?.status ?? "unverified") as Status,
  }));
  const ordered = requestedKey
    ? orderedItems
    : [...orderedItems].sort((left, right) => {
      const rank: Record<Status, number> = { notApproved: 0, unverified: 1, approved: 2 };
      return rank[left.status] - rank[right.status] || left.originalIndex - right.originalIndex;
    });
  const totals: Record<Status, number> = { approved: 0, notApproved: 0, unverified: 0 };
  for (const item of orderedItems) totals[item.status]++;

  useLayoutEffect(() => {
    if (!requestedKey) { previousRequested.current = null; return; }
    const identity = `${props.change.id}:${requestedKey}`;
    if (previousRequested.current === identity) return;
    previousRequested.current = identity;
    setExpanded(current => current[requestedKey] === false ? { ...current, [requestedKey]: true } : current);
    const frame = requestAnimationFrame(() => {
      const row = rows.current.get(requestedKey);
      if (!row) return;
      row.scrollIntoView({ block: "nearest" });
      row.querySelector<HTMLButtonElement>(".requirement-title")?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [props.change.id, requestedKey]);

  function toggle(requirementId: string) {
    setExpanded(current => ({ ...current, [requirementId]: !(current[requirementId] ?? true) }));
  }

  function renderRequirement(requirement: Requirement, _index: number, reviewComment?: ReactNode) {
    const heading = requirement.spec || requirement.content.split("\\n")[0] || (zh ? "交付需求" : "Outcome");
    const originalIndex = props.requirements.findIndex(item => item.id === requirement.id);
    const index = originalIndex >= 0 ? originalIndex : _index;
    const projection = evidenceByKey.get(requirement.id);
    const status = (projection?.status ?? "unverified") as Status;
    const selectedIds = new Set(projection?.bindingIds ?? []);
    const bindings = props.evidenceBindings.filter(binding =>
      binding.requirementKey === requirement.id && selectedIds.has(binding.id));
    const isExpanded = expanded[requirement.id] ?? true;
    const bodyId = `${props.change.id}-requirement-${encodeURIComponent(requirement.id)}`;
    const verdict = <span className={`requirement-switcher__status requirement-switcher__status--${status}`}>
      <StatusIcon status={status} />{statusLabel(status, zh)}
    </span>;
    const reasonLabel = zh ? "查看复核理由" : "View review reason";
    return <li
      className={`execution-verification__requirement execution-verification__requirement--${status}`}
      key={requirement.id}
      data-requirement-key={requirement.id}
      data-expanded={isExpanded}
      aria-label={`${zh ? "需求" : "Requirement"} ${index + 1} · ${heading}`}
      ref={element => { if (element) rows.current.set(requirement.id, element); else rows.current.delete(requirement.id); }}>
      <div className="requirement-heading">
        <button type="button" className="requirement-title" aria-expanded={isExpanded} aria-controls={bodyId}
          onClick={() => toggle(requirement.id)}>
          <span className="requirement-title__number">{String(index + 1).padStart(2, "0")}</span>
          <strong className="requirement-title__text" title={heading}>{heading}</strong>
          <DisclosureChevron size={14} />
        </button>
        <div className="requirement-review__verdict">
          {projection?.reviewReason
            ? <button type="button" title={reasonLabel} aria-label={reasonLabel} aria-description={statusLabel(status, zh)}
                aria-haspopup="dialog" onClick={() => setOpenReasonFor(requirement.id)}>{verdict}</button>
            : verdict}
        </div>
      </div>
      <div className="requirement-body" id={bodyId} hidden={!isExpanded}>
        <div className="requirement-content__body">
          <MarkdownView preserveSource content={requirementReadingMarkdown(requirement, zh ? "场景" : "Scenario")} />
        </div>
        <div className="requirement-review">
          {status === "unverified"
              ? <p className="requirement-review__empty">{zh ? "尚未形成复核结论" : "No review conclusion yet"}</p>
              : projection?.reviewSummary && <p className="requirement-review__summary">{projection.reviewSummary}</p>}
          {props.recordedReview && props.change.stage !== "Done" && <p className="requirement-review__note">{zh ? "当前工作区的适用性尚未验证" : "Applicability to the current workspace is unverified"}</p>}
          {reviewComment}
          <section className="execution-verification__evidence" aria-label={zh ? "相关证据" : "Related evidence"}>
            <RequirementEvidenceTabs t={props.t} zh={zh} onView={props.onViewEvidence}
              materials={bindings.map((binding, materialIndex) => materialDetails(props, binding, materialIndex, projection, zh))} />
            {bindings.length === 0 && <p className="execution-verification__empty">{props.t.evidenceNotProvided}</p>}
          </section>
        </div>
      </div>
    </li>;
  }

  const unboundEvidence = props.evidence.filter(record => !props.evidenceBindings.some(binding => binding.evidenceId === record.id));
  const reasonTarget = openReasonFor ? props.requirements.find(item => item.id === openReasonFor) : undefined;
  const reasonProjection = reasonTarget ? evidenceByKey.get(reasonTarget.id) : undefined;
  const reason = reasonProjection?.reviewReason ?? null;
  const orderedRequirements = ordered.map(item => item.requirement);
  const body = props.onReworkReview
    ? <ChangeReviewEditor key={props.change.id} change={props.change} requirements={orderedRequirements} t={props.t} onRework={props.onReworkReview} dialogOpen={props.reworkDialogOpen ?? false} onCloseDialog={props.onCloseReworkDialog} renderRequirement={renderRequirement} />
    : <ol className="execution-verification__list">{ordered.map(({ requirement, originalIndex }) => renderRequirement(requirement, originalIndex))}</ol>;
  return <>
    {props.change.stage !== "Draft" && <section ref={root} className="execution-verification" aria-label={zh ? "需求与验收" : "Requirements and evidence"}>
      <div className="execution-verification__totals" role="group" aria-label={zh ? "需求评定数量" : "Requirement assessment counts"}>
        <span className="execution-verification__total execution-verification__total--approved" data-status="approved">
          <StatusIcon status="approved" /><span>{statusLabel("approved", zh)}</span><strong>{totals.approved}</strong>
        </span>
        <span className="execution-verification__total execution-verification__total--notApproved" data-status="notApproved">
          <StatusIcon status="notApproved" /><span>{statusLabel("notApproved", zh)}</span><strong>{totals.notApproved}</strong>
        </span>
        <span className="execution-verification__total execution-verification__total--unverified" data-status="unverified">
          <StatusIcon status="unverified" /><span>{statusLabel("unverified", zh)}</span><strong>{totals.unverified}</strong>
        </span>
      </div>
      {orderedItems.length > 0 && <div className="verification-distribution" aria-hidden="true">
        {(["approved", "notApproved", "unverified"] as const).map(status =>
          <span key={status} data-status={status} style={{ flexGrow: totals[status] }} />)}
      </div>}
      {body}
    </section>}
    {unboundEvidence.length > 0 && <section className="execution-workspace__unbound" aria-label={props.t.evidenceUnbound}>
      <h3>{props.t.evidenceUnbound}</h3>
      <RequirementEvidenceTabs t={props.t} zh={zh} onView={props.onViewEvidence}
        materials={unboundEvidence.map((record, materialIndex) => unboundMaterialDetails(record, materialIndex, props, zh))} />
    </section>}
    {reasonTarget && reasonProjection && reason && <RequirementReviewReasonDialog
      identity={`${zh ? "需求" : "Requirement"} ${props.requirements.indexOf(reasonTarget) + 1} · ${reasonTarget.spec || reasonTarget.content}`}
      status={reasonProjection.status} statusLabel={statusLabel(reasonProjection.status, zh)}
      reason={reason} historical={props.recordedReview === true && props.change.stage !== "Done"}
      locale={props.locale} t={props.t} onClose={() => setOpenReasonFor(null)} />}
  </>;
}
