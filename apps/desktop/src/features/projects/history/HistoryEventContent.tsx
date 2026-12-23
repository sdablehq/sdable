import { MarkdownView } from "../../../components/ui/MarkdownView";
import { ErrorProjection } from "../../../components/ui/ErrorProjection";
import { BlockerContent } from "../../../components/ui/BlockerContent";
import { evidenceSummary } from "../../evidence/evidenceReading";
import { shortCommit } from "../../../lib/commitIdentity";
import { EvidenceContent } from "../../evidence/EvidenceContent";
import { DefinitionDocumentContent, DefinitionSpecsContent } from "../../definition/DefinitionDocumentContent";
import { DefinitionRevisionContent } from "../../definition/DefinitionRevisionContent";
import type { DefinitionRevisionProposal } from "../../../types/change";
import type { HistoryEvent } from "../../../types/history";
import type { Locale } from "../../../i18n/locales";
import type { EvidenceKind, EvidenceOrigin, EvidenceRange } from "../../../types/evidence";
import type { ActionExecution, HumanBlocker } from "../../../types/action";
import { ExecutionContent } from "../../actions/ExecutionContent";
import { capabilityViews } from "../../../i18n/capabilityViews";
import { ActionButton } from "../../../components/ui/ActionButton";
import "./HistoryEventContent.scss";

const adaptedKinds = new Set(["definitionConfirmed", "definitionRevisionRecorded", "humanAttentionRaised", "humanDecisionRecorded", "evidenceRecorded", "actionStarted", "actionStepRecorded", "actionSettled", "actionObservationPreserved"]);
const labels: Record<string, [string, string]> = {
  title: ["标题", "Title"], description: ["描述", "Description"], specKeys: ["Spec", "Specs"],
  specImpacts: ["Spec 影响", "Spec impact"], requirements: ["需求", "Requirements"],
  principleKeys: ["原则", "Principles"], contextChangeIds: ["关联 Change", "Related Changes"],
  destinationRef: ["目标分支", "Destination"], definitionDocuments: ["定义文档", "Definition documents"],
  definitionFingerprint: ["定义指纹", "Definition fingerprint"], frozen: ["冻结依据", "Frozen basis"],
  documents: ["文档", "Documents"], fields: ["修改字段", "Changed fields"], record: ["记录", "Record"],
  binding: ["绑定", "Binding"], review: ["评审", "Review"], comments: ["意见", "Comments"],
  overall: ["总体意见", "Overall comments"], resolution: ["处理决定", "Resolution"],
  originalBlockers: ["原阻塞项", "Original blockers"], blockers: ["阻塞项", "Blockers"],
  content: ["正文", "Content"], contentSummary: ["历史摘要", "Historical summary"], summary: ["摘要", "Summary"], applicabilityRationale: ["适用理由", "Applicability rationale"],
  limitations: ["局限", "Limitations"], reason: ["原因", "Reason"], outcome: ["结果", "Outcome"],
  from: ["原状态", "From"], to: ["新状态", "To"], stage: ["阶段", "Stage"],
  candidateBasis: ["Candidate 基础", "Candidate basis"], materialBasis: ["材料基础", "Material basis"],
  definitionRevision: ["定义修订", "Definition revision"], supersedesRevision: ["替代修订", "Supersedes revision"],
  field: ["字段", "Field"], value: ["内容", "Value"], explanation: ["说明", "Explanation"], humanAction: ["Human 操作", "Human action"],
};
type ObjectValue = Record<string, unknown>;
const object = (value: unknown): value is ObjectValue => value !== null && typeof value === "object" && !Array.isArray(value);
const string = (value: unknown): value is string => typeof value === "string";
const nullableString = (value: unknown): value is string | null => value === null || string(value);
const nonnegative = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= 0;
const errorCode = (value: unknown) => value === null || (nonnegative(value) && value >= 10_001 && value <= 99_999);
const strings = (value: unknown): value is string[] => Array.isArray(value) && value.every(string);
const kind = (value: unknown): value is EvidenceKind => ["text", "code", "terminal", "image"].includes(String(value));
function evidenceRange(value: unknown): value is EvidenceRange {
  return object(value) && nonnegative(value.startLine) && nonnegative(value.endLine);
}
function evidenceOrigin(value: unknown): value is EvidenceOrigin {
  if (!object(value) || !evidenceRange(value.range)) return false;
  if (value.requestedRange !== undefined && !evidenceRange(value.requestedRange)) return false;
  if (value.type === "commitFile") return string(value.path) && string(value.commit);
  if (value.type === "worktreeFile") return string(value.path) && string(value.fileHash) && (value.head === undefined || string(value.head));
  if (value.type === "terminalCapture") return string(value.captureId);
  return false;
}
const actor = (value: unknown) => object(value) && (
  value.kind === "human" || value.kind === "hostRecovery" || (value.kind === "agent" && string(value.sessionId))
);
function blockers(value: unknown): value is HumanBlocker[] {
  return Array.isArray(value) && value.every(item => object(item) && string(item.title) && string(item.explanation) && string(item.humanAction));
}
function definitionDocuments(value: unknown): value is { proposal: string; specs: { capability: string; content: string }[]; design: string; tasks: string; files?: { path: string; content: string }[] } {
  return object(value) && string(value.proposal) && string(value.design) && string(value.tasks)
    && Array.isArray(value.specs) && value.specs.every(item => object(item) && string(item.capability) && string(item.content))
    && (value.files === undefined || (Array.isArray(value.files)
      && value.files.every(item => object(item) && string(item.path) && string(item.content))));
}
function definitionRevisionProposal(value: unknown): value is DefinitionRevisionProposal {
  if (!object(value) || (value.title === undefined && value.description === undefined && value.documents === undefined)
    || (value.title !== undefined && !string(value.title)) || (value.description !== undefined && !string(value.description))
    || (value.documents !== undefined && !definitionDocuments(value.documents))) return false;
  if (value.review === undefined) return true;
  const review = value.review;
  return object(review) && (review.previousTitle === undefined || string(review.previousTitle))
    && (review.previousDescription === undefined || string(review.previousDescription))
    && (review.previousDocuments === undefined || definitionDocuments(review.previousDocuments))
    && object(review.impact) && [review.impact.titleChanged, review.impact.descriptionChanged, review.impact.documentsChanged, review.impact.definitionChanged].every(item => typeof item === "boolean");
}

function OtherField({ value, name, zh, contentKind, cleared = false, commitIdentity = false }: { value: unknown; name: string; zh: boolean; contentKind?: string | undefined; cleared?: boolean; commitIdentity?: boolean }) {
  if (name === "summary" && value === null) return <span className="muted">{evidenceSummary(null, zh ? "zh-CN" : "en-US")}</span>;
  if (value == null || value === "") return <span className="muted">{cleared ? (zh ? "已清空" : "Cleared") : (zh ? "未记录" : "Unrecorded")}</span>;
  if (commitIdentity && string(value)) return <code title={value}>{shortCommit(value)}</code>;
  if (name === "definitionDocuments" && definitionDocuments(value)) return <RecordedDocuments documents={value} locale={zh ? "zh-CN" : "en-US"} />;
  if (Array.isArray(value)) return value.length ? <ul>{value.map((item, index) => <li key={index}><OtherField value={item} name={name} zh={zh} contentKind={contentKind} /></li>)}</ul> : <span className="muted">{zh ? "空列表" : "Empty list"}</span>;
  if (object(value)) {
    const nestedKind = string(value.kind) ? value.kind : contentKind;
    return <dl className="execution-decisions__fields">{Object.entries(value).map(([key, child]) => <div key={key}><dt>{labels[key]?.[zh ? 0 : 1] ?? key}</dt><dd><OtherField value={child} name={key} zh={zh} contentKind={nestedKind} commitIdentity={name === "origin" && (key === "commit" || key === "head")} /></dd></div>)}</dl>;
  }
  if (["content", "description", "overall", "resolution"].includes(name) && string(value)) {
    if (value.startsWith("data:image/")) return <img className="execution-decisions__image" src={value} alt={zh ? "历史证明图片" : "Historical evidence image"} />;
    if (name === "content" && contentKind === "code") return <EvidenceContent kind="code" content={value} locale={zh ? "zh-CN" : "en-US"} />;
    if (name === "content" && contentKind === "terminal") return <EvidenceContent kind="terminal" content={value} locale={zh ? "zh-CN" : "en-US"} />;
    return <MarkdownView content={value} />;
  }
  return <span>{String(value)}</span>;
}
function OtherContent({ event, zh }: { event: HistoryEvent; zh: boolean }) {
  const fields = event.data.fields;
  const edited = ["changeCreated", "draftUpdated"].includes(event.kind) && Array.isArray(fields) ? fields : null;
  return <>
    {edited && <dl className="execution-decisions__fields">{edited.map((item, index) => {
      const entry = object(item) ? item : {};
      const name = string(entry.field) ? entry.field : "field";
      return <div key={index}><dt>{labels[name]?.[zh ? 0 : 1] ?? name}</dt><dd><OtherField value={entry.value} name={name} zh={zh} cleared /></dd></div>;
    })}</dl>}
    <dl className="execution-decisions__fields">{Object.entries(event.data).filter(([key]) => key !== "kind" && !(edited && key === "fields")).map(([key, value]) => <div key={key}><dt>{labels[key]?.[zh ? 0 : 1] ?? key}</dt><dd><OtherField value={value} name={key} zh={zh} /></dd></div>)}</dl>
  </>;
}
function Metadata({ value, omit, zh }: { value: ObjectValue; omit: readonly string[]; zh: boolean }) {
  return <dl className="execution-decisions__fields">{Object.entries(value).filter(([key]) => !omit.includes(key)).map(([key, item]) => <div key={key}><dt>{labels[key]?.[zh ? 0 : 1] ?? key}</dt><dd><OtherField value={item} name={key} zh={zh} /></dd></div>)}</dl>;
}
type Documents = { proposal: string; specs: { capability: string; content: string }[]; design: string; tasks: string; files?: { path: string; content: string }[] };
function RecordedDocuments({ documents, locale }: { documents: Documents; locale: Locale }) {
  const zh = locale === "zh-CN";
  if (documents.files?.length) {
    return <div className="execution-decisions__documents">
      {documents.files.map(file => <section key={file.path}>
        <h4>{file.path}</h4><DefinitionDocumentContent content={file.content} locale={locale} />
      </section>)}
    </div>;
  }
  return <div className="execution-decisions__documents">
    <section><h4>{zh ? "提案" : "Proposal"}</h4><DefinitionDocumentContent content={documents.proposal} locale={locale} /></section>
    <section><h4>{zh ? "需求" : "Specs"}</h4><DefinitionSpecsContent specs={documents.specs} locale={locale} emptyMessage={zh ? "Specs 为空" : "No specs"} /></section>
    <section><h4>{zh ? "设计" : "Design"}</h4><DefinitionDocumentContent content={documents.design} locale={locale} /></section>
    <section><h4>{zh ? "任务" : "Tasks"}</h4><DefinitionDocumentContent content={documents.tasks} locale={locale} /></section>
  </div>;
}

function InvalidContent({ locale, onRetry, version = false }: { locale: Locale; onRetry: () => void; version?: boolean }) {
  const zh = locale === "zh-CN";
  return <div><ErrorProjection error={version ? (zh ? "不支持的历史事件结构或版本。" : "Unsupported history event structure or version.") : (zh ? "历史事件材料结构无效。" : "Invalid history event material.")} locale={locale} compact /><ActionButton purpose="assist" onClick={onRetry}>{zh ? "重试读取" : "Retry read"}</ActionButton></div>;
}

function AdaptedContent({ event, locale, onRetry }: { event: HistoryEvent; locale: Locale; onRetry: () => void }) {
  const zh = locale === "zh-CN";
  const data = event.data;
  switch (event.kind) {
    case "definitionConfirmed": {
      const content = data.content;
      if (!object(content) || !string(content.description) || !object(content.frozen) || !Array.isArray(content.requirements) || (content.documents != null && !definitionDocuments(content.documents))) break;
      const docs = content.documents;
      return <><Metadata value={content} omit={["description", "documents"]} zh={zh} /><section><h4>{zh ? "说明" : "Description"}</h4><DefinitionDocumentContent content={content.description} locale={locale} kind="description" /></section>
        {docs && definitionDocuments(docs) && <RecordedDocuments documents={docs} locale={locale} />}</>;
    }
    case "definitionRevisionRecorded": {
      if (data.pending === null) return <p className="muted">{zh ? "没有待处理修订" : "No pending revision"}</p>;
      const pending = data.pending;
      if (!object(pending) || !nonnegative(pending.revision) || !(pending.baseFrozenRevision === null || nonnegative(pending.baseFrozenRevision)) || typeof pending.approved !== "boolean" || (pending.proposal != null && !object(pending.proposal))) break;
      const proposal = pending.proposal;
      if (proposal != null && !definitionRevisionProposal(proposal)) break;
      return <><Metadata value={pending} omit={["proposal"]} zh={zh} />{proposal != null && definitionRevisionProposal(proposal) && <DefinitionRevisionContent proposal={proposal} locale={locale} />}</>;
    }
    case "humanAttentionRaised":
      if (string(data.executionId) && blockers(data.blockers) && nullableString(data.confirmationBasis)) return <><Metadata value={data} omit={["kind", "blockers"]} zh={zh} /><BlockerContent blockers={data.blockers} locale={locale} /></>;
      break;
    case "humanDecisionRecorded":
      if (string(data.executionId) && string(data.commandId) && string(data.resolution) && blockers(data.originalBlockers) && (data.definitionRevision === null || nonnegative(data.definitionRevision))) return <><Metadata value={data} omit={["kind", "originalBlockers", "resolution"]} zh={zh} /><BlockerContent blockers={data.originalBlockers} locale={locale}><MarkdownView content={data.resolution} /></BlockerContent></>;
      break;
    case "evidenceRecorded": {
      const material = data.record;
      if (!object(material) || !string(material.id) || !string(material.projectId) || !string(material.changeId) || !kind(material.kind) || !string(material.content) || !string(material.contentHash) || !nullableString(material.summary)) break;
      if (material.projectId !== event.projectId || material.changeId !== event.changeId || material.id !== event.source.evidenceId) break;
      const origin = evidenceOrigin(material.origin) ? material.origin : undefined;
      return <><p>{evidenceSummary(material.summary as string | null, locale)}</p><Metadata value={material} omit={["content", "summary"]} zh={zh} /><EvidenceContent key={`${event.eventId}:${material.contentHash}`} kind={material.kind} content={material.content} summary={string(material.summary) ? material.summary : null} origin={origin} locale={locale} /></>;
    }
    case "actionStarted":
      if (string(data.key) && actor(data.actor) && (data.sessionId === null || string(data.sessionId)) && (data.attemptId === null || string(data.attemptId)) && (data.supersedesExecutionId === null || string(data.supersedesExecutionId)) && strings(data.steps)) return <><Metadata value={data} omit={["kind", "steps"]} zh={zh} /><p>{zh ? "已记录的步骤" : "Recorded steps"}</p><ol>{data.steps.map((step, index) => <li key={`${step}:${index}`}>{step}</li>)}</ol></>;
      break;
    case "actionStepRecorded":
      if (string(data.key) && string(data.status) && (data.startedAtMs === null || nonnegative(data.startedAtMs)) && (data.finishedAtMs === null || nonnegative(data.finishedAtMs))) return <Metadata value={data} omit={["kind"]} zh={zh} />;
      break;
    case "actionSettled": {
      const receipt = data.receipt;
      if (!object(receipt) || !string(receipt.actionExecutionId) || !string(receipt.projectId) || !string(receipt.domain) || !string(receipt.kind) || !string(receipt.status) || !nonnegative(receipt.updatedAtMs) || !nonnegative(receipt.revision) || typeof receipt.recoverable !== "boolean" || !nullableString(receipt.failedStep) || !errorCode(receipt.errorCode)) break;
      if (receipt.projectId !== event.projectId || receipt.actionExecutionId !== event.source.executionId || receipt.changeId !== event.changeId) break;
      return <><p className="muted">{zh ? "仅含结算摘要；未记录完整步骤和原始错误正文。" : "Settlement summary only; full steps and original error text were not recorded."}</p><Metadata value={receipt} omit={[]} zh={zh} /></>;
    }
    case "actionObservationPreserved": {
      const saved = data.execution;
      if (!object(saved) || saved.id !== event.source.executionId || saved.projectId !== event.projectId
        || saved.changeId !== event.changeId || saved.kind !== "defineChange"
        || !Array.isArray(saved.steps) || !Array.isArray(saved.outputs)
        || !["active", "needsInput", "completed", "failed", "cancelled"].includes(String(saved.status))) break;
      const execution = saved as unknown as ActionExecution;
      return <>
        <p>{zh ? "恢复前的执行记录" : "Execution before recovery"} · {capabilityViews[locale].executionStatus[execution.status]}</p>
        <ExecutionContent execution={execution} locale={locale} />
        <details><summary>{zh ? "原执行身份与结果" : "Original execution identity and result"}</summary>
          <Metadata value={saved} omit={["steps", "nextAction"]} zh={zh} />
        </details>
      </>;
    }
  }
  return <InvalidContent locale={locale} onRetry={onRetry} />;
}

export function HistoryEventContent({ event, locale, onRetry }: { event: HistoryEvent; locale: Locale; onRetry: () => void }) {
  const zh = locale === "zh-CN";
  if (event.schemaVersion !== 1 || event.data.kind !== event.kind) return <InvalidContent locale={locale} onRetry={onRetry} version />;
  return <div className="execution-decisions__record-body">
    {event.applicability !== "notApplicable" && <p className="execution-decisions__applicability">{event.applicability === "current" ? (zh ? "当前适用" : "Currently applicable") : event.applicability === "historical" ? (zh ? "旧修订或已替代 · 不作为当前有效决定" : "Older revision or superseded · inactive") : (zh ? "当前适用性未确认" : "Current applicability unverified")}</p>}
    {adaptedKinds.has(event.kind) ? <AdaptedContent event={event} locale={locale} onRetry={onRetry} /> : <OtherContent event={event} zh={zh} />}
  </div>;
}
