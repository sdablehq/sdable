import { DefinitionReferences } from "../projects/DefinitionReferences";
import { useState } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import type { DefinitionRevisionProposal } from "../../types/change";
import type { DefinitionRevisionProposal as ReadProposal, SavedRevisionDecision } from "../../types/agentInteraction";
import { locales, type Locale } from "../../i18n/locales";
import { DefinitionDocumentContent, DefinitionSpecsContent, definitionDocumentLabel, definitionDocumentSections, type DefinitionDocumentSection } from "./DefinitionDocumentContent";
import { MarkdownComparisonRegion } from "./DefinitionRevisionComparison";
import { compareMarkdown, type MarkdownComparison } from "./definitionRevisionDiff";
import { compareSpecRevision, requirementComparisonChanged } from "./specDeltaPresentation";
import { DefinitionSpecRevisionReading } from "./DefinitionSpecReading";
import { DefinitionContextsReading } from "./DefinitionContextReading";
import "./DefinitionRevisionContent.scss";

const decisionLabels = {
  "zh-CN": { accept: "已采纳", decline: "已拒绝", cancel: "已忽略", withdraw: "已撤回", notAdopted: "未采纳" },
  "en-US": { accept: "Adopted", decline: "Declined", cancel: "Ignored", withdraw: "Withdrawn", notAdopted: "Not adopted" },
};

export function definitionRevisionDecisionLabel(decision: SavedRevisionDecision | null | undefined, locale: Locale) {
  return decision == null ? undefined : decisionLabels[locale][decision];
}

type RevisionSection = "overview" | "description" | DefinitionDocumentSection | `file:${string}`;
type RevisionDocumentSection = DefinitionDocumentSection;
type RevisionTextDocumentSection = Exclude<DefinitionDocumentSection, "specs">;
type RevisionProposal = DefinitionRevisionProposal & Partial<Pick<ReadProposal, "actionable" | "unavailableReason" | "stage" | "resultStage" | "basisStage">>;
type Layout = "unified" | "split";

const fileSection = (path: string) => `file:${encodeURIComponent(path)}` as const;
const filePath = (section: `file:${string}`) =>
  decodeURIComponent(section.slice("file:".length));

function filePaths(proposal: RevisionProposal): string[] {
  const previous = proposal.review?.previousDocuments?.files ?? [];
  const current = proposal.documents?.files ?? [];
  return Array.from(new Set([...previous.map(file => file.path), ...current.map(file => file.path)]));
}

function changedFilePaths(proposal: RevisionProposal): { path: string; status: "added" | "removed" | "changed" }[] {
  const previous = new Map((proposal.review?.previousDocuments?.files ?? []).map(file => [file.path, file.content]));
  const current = new Map((proposal.documents?.files ?? []).map(file => [file.path, file.content]));
  return filePaths(proposal).flatMap(path => {
    const status = compareMarkdown(previous.get(path), current.get(path)).status;
    return status === "same" ? [] : [{ path, status }];
  });
}

function isDraftBasis(proposal: RevisionProposal): boolean {
  return proposal.basisStage === "Draft" || proposal.stage === "Draft" || proposal.resultStage === "Draft";
}

function beforeLabel(draftBasis: boolean, locale: Locale): string {
  return draftBasis
    ? (locale === "zh-CN" ? "修订前已保存" : "Saved before revision")
    : (locale === "zh-CN" ? "修改前" : "Before");
}

function keepDocumentsMessage(draftBasis: boolean, locale: Locale): string {
  return draftBasis
    ? (locale === "zh-CN" ? "这次修订保留已保存的方案文档。" : "This revision keeps the saved plan documents.")
    : (locale === "zh-CN" ? "这次修订保留已确认的方案。" : "This revision keeps the confirmed plan.");
}

function unavailableComparisonMessage(locale: Locale): string {
  return locale === "zh-CN"
    ? "此提案未记录修改前的精确内容，无法还原差异；以下为已登记的拟稿。"
    : "The exact previous content was not recorded, so the difference cannot be restored; the registered proposal is shown below.";
}

function proposalContext(content: string): string {
  const lines = content.split(/\r?\n/);
  const selected: string[] = [];
  let sectionLevel: number | null = null;
  let fence: string | null = null;
  for (const line of lines) {
    const marker = /^\s*(`{3,}|~{3,})/.exec(line)?.[1];
    const heading = fence ? null : /^(#{1,6})\s+(.+?)\s*#*\s*$/.exec(line);
    if (heading) {
      const level = heading[1]!.length;
      if (sectionLevel !== null && level <= sectionLevel) sectionLevel = null;
      if (/^(Why|What Changes|Impact|原因|为何|背景|变更内容|影响)$/i.test(heading[2]!)) sectionLevel = level;
    }
    if (sectionLevel !== null) selected.push(line);
    if (marker && (!fence || marker[0] === fence[0] && marker.length >= fence.length)) fence = fence ? null : marker;
  }
  return selected.join("\n").trim();
}

function TitleRegion({ proposal, previousTitle, previousLabel, draftBasis, locale }: {
  proposal: DefinitionRevisionProposal;
  previousTitle: string | undefined;
  previousLabel: string;
  draftBasis: boolean;
  locale: Locale;
}) {
  const zh = locale === "zh-CN";
  if (proposal.title === undefined) return <section aria-label={zh ? "标题修订" : "Title revision"}>
    <h4>{zh ? "标题" : "Title"}</h4>
    <p>{draftBasis ? (zh ? "未提供标题，保持当前已保存标题不变。" : "Title omitted; keep the saved title unchanged.") : (zh ? "未提供标题，保持当前已确认标题不变。" : "Title omitted; keep the confirmed title unchanged.")}</p>
  </section>;
  if (previousTitle === undefined) return <section aria-label={zh ? "标题修订" : "Title revision"}>
    <h4>{zh ? "标题" : "Title"}</h4>
    <p role="status">{zh ? "历史信息缺失：未记录修改前的标题，无法还原修改前内容。" : "Historical information is missing: the previous title was not recorded, so the prior content cannot be restored."}</p>
    <p>{proposal.title}</p>
  </section>;
  if (previousTitle === proposal.title) return <section aria-label={zh ? "标题修订" : "Title revision"}>
    <h4>{zh ? "标题" : "Title"}</h4>
    <p><span className="definition-comparison__status">{zh ? "未修改" : "Unchanged"}</span>{proposal.title}</p>
  </section>;
  return <section className="definition-comparison" data-status="changed" aria-label={zh ? "标题修订" : "Title revision"}>
    <h4 className="definition-comparison__title">{zh ? "标题" : "Title"}<span className="definition-comparison__status">{zh ? "已修改" : "Changed"}</span></h4>
    <div className="definition-comparison__grid">
      <div className="definition-comparison__header" aria-hidden="true">
        <span>{previousLabel}</span><span>{zh ? "本次提议" : "Proposed"}</span>
      </div>
      <div className="definition-comparison__row" data-change="modified">
        <div className="definition-comparison__cell definition-comparison__cell--before" data-change="removed">
          <span className="definition-comparison__side-label">{previousLabel}</span>
          <span className="definition-comparison__marker definition-comparison__marker--removed" aria-hidden="true">−</span>
          <span className="sr-only">{zh ? "删除的内容" : "Removed content"}</span>
          <div className="definition-comparison__body"><p>{previousTitle}</p></div>
        </div>
        <div className="definition-comparison__cell definition-comparison__cell--proposed" data-change="added">
          <span className="definition-comparison__side-label">{zh ? "本次提议" : "Proposed"}</span>
          <span className="definition-comparison__marker definition-comparison__marker--added" aria-hidden="true">+</span>
          <span className="sr-only">{zh ? "新增的内容" : "Added content"}</span>
          <div className="definition-comparison__body"><p>{proposal.title}</p></div>
        </div>
      </div>
    </div>
  </section>;
}

function ChangeLink({ label, action, onClick }: { label: string; action: string; onClick: () => void }) {
  return <button type="button" className="definition-revision-content__link" onClick={onClick}>
    <span>{label}</span> · {action}
  </button>;
}

function changedSpecItems(proposal: RevisionProposal): { capability: string; title: string }[] {
  const documents = proposal.documents;
  if (!documents) return [];
  return compareSpecRevision(
    documents.specs.map(spec => ({ capability: spec.capability, content: spec.content })),
    (proposal.review?.previousDocuments?.specs ?? []).map(spec => ({ capability: spec.capability, content: spec.content })),
  ).flatMap(capability => capability.requirements
    .filter(requirementComparisonChanged)
    .map(requirement => ({ capability: capability.capability, title: requirement.title })));
}

function AdoptionImpact({ proposal, locale }: { proposal: RevisionProposal; locale: Locale }) {
  const zh = locale === "zh-CN";
  const impact = proposal.review?.impact;
  if (!impact) return null;
  const draftBasis = isDraftBasis(proposal);
  return <section aria-label={zh ? "采纳后的实际影响" : "Actual impact on adoption"}>
    <h4>{zh ? "采纳后的实际影响" : "Actual impact on adoption"}</h4>
    {proposal.resultStage && <p>{zh ? `原确认命令的结果阶段：${proposal.resultStage}。` : `Stage recorded by the original confirmation: ${proposal.resultStage}.`}</p>}
    {impact.definitionChanged
      ? <>
        <p>{proposal.stage === "Draft" ? (zh ? "采纳后保存修改，变更保持 Draft。" : "Adoption saves the changes and keeps the Change in Draft.") : proposal.stage === "Running" ? (zh ? "采纳后更新 Definition，变更保持 Running。" : "Adoption updates the Definition and keeps the Change Running.") : proposal.stage === "Ready" ? (zh ? "采纳后更新 Definition，变更回到 Running。" : "Adoption updates the Definition and returns the Change to Running.") : (zh ? "阶段影响以原处理结果为准。" : "The recorded outcome determines the stage impact.")}</p>
        <p>{impact.documentsChanged
          ? (zh ? "验收项会按修订后的方案重新提取。" : "Requirements will be taken from the revised plan.")
          : (zh ? "这次修订保留原方案文档和验收项。" : "This revision keeps the existing plan documents and requirements.")}</p>
        <p>{zh ? "旧证明保留为历史记录，不自动适用于新依据。" : "Existing evidence remains historical and does not automatically apply to the new basis."}</p>
      </>
      : <p>{impact.titleChanged
        ? draftBasis ? (zh ? "仅标题实际变化。变更描述、方案文档、变更状态及原有适用基础保持不变。" : "Only the title changes. The change description, plan documents, change stage and the existing basis remain unchanged.") : (zh ? "仅标题实际变化。变更描述、方案文档、变更状态、冻结 Definition、验收项、Candidate 与现有证明适用基础保持不变。" : "Only the title actually changes. The change description, plan documents, change stage, frozen Definition, Requirements, Candidate and existing evidence basis remain unchanged.")
        : (zh ? "本次内容没有实际变化，变更状态与已确认的定义保持不变。" : "This proposal leaves the stage and confirmed Definition unchanged.")}</p>}
  </section>;
}

function RevisionOverview({ proposal, locale, hideTitle, onNavigate }: {
  proposal: RevisionProposal;
  locale: Locale;
  hideTitle: boolean;
  onNavigate: (section: RevisionSection) => void;
}) {
  const zh = locale === "zh-CN";
  const { review, documents } = proposal;
  const impact = review?.impact;
  const draftBasis = isDraftBasis(proposal);
  const external = filePaths(proposal).length > 0;
  const context = documents && !external ? proposalContext(documents.proposal) : "";
  const descriptionLabel = zh ? "描述" : "Description";
  const specItems = documents && !external && impact?.documentsChanged ? changedSpecItems(proposal) : [];
  const fileChanges = external && impact?.documentsChanged ? changedFilePaths(proposal) : [];
  const documentChanges = documents && !external && impact?.documentsChanged
    ? definitionDocumentSections.filter(section => section === "specs"
      ? specItems.length > 0
      : compareMarkdown(review?.previousDocuments?.[section], documents[section]).status !== "same")
    : [];
  const changed = impact ? impact.titleChanged || impact.descriptionChanged || impact.documentsChanged : false;
  return <>
    {!hideTitle && proposal.title !== undefined && !impact?.titleChanged && <h4>{proposal.title}</h4>}
    {proposal.description !== undefined && documents === undefined && <DefinitionDocumentContent
      content={proposal.description} locale={locale} kind="description" />}
    {impact && <section aria-label={zh ? "本次实际改动" : "Actual changes in this revision"}>
      <h4>{zh ? "本次实际改动" : "Actual changes"}</h4>
      {impact.titleChanged && <TitleRegion proposal={proposal} previousTitle={review?.previousTitle}
        previousLabel={beforeLabel(draftBasis, locale)} draftBasis={draftBasis} locale={locale} />}
      {!changed && <p role="status">{zh ? "本次无实际修改。" : "No actual changes in this revision."}</p>}
      {impact.descriptionChanged && <ChangeLink label={descriptionLabel}
        action={zh ? "查看描述差异" : "View description changes"} onClick={() => onNavigate("description")} />}
      {external && impact.documentsChanged && <section aria-label={zh ? "方案文件改动" : "Plan file changes"}>
        <h5>{zh ? "方案文件" : "Plan files"}</h5>
        {fileChanges.length === 0
          ? <p>{zh ? "方案文件有更新。" : "The plan files were updated."}</p>
          : <ul>{fileChanges.map(file => <li key={file.path}>
            <ChangeLink label={file.path}
              action={zh ? "查看差异" : "View changes"} onClick={() => onNavigate(fileSection(file.path))} />
          </li>)}</ul>}
      </section>}
      {impact.documentsChanged && documents && !external && <section aria-label={zh ? "方案文档改动" : "Plan document changes"}>
        <h5>{zh ? "方案文档" : "Plan documents"}</h5>
        {documentChanges.length === 0
          ? <p>{zh ? "方案文档有更新。" : "The plan documents were updated."}</p>
          : <ul>{documentChanges.map(section => <li key={section}>
            <ChangeLink label={definitionDocumentLabel(section, locales[locale])}
              action={zh ? "查看差异" : "View changes"} onClick={() => onNavigate(section)} />
            {section === "specs" && specItems.length > 0 && <ul>
              {specItems.map((item, index) => <li key={index} className="definition-revision-content__clause">
                {item.capability} · {item.title}
              </li>)}
            </ul>}
          </li>)}</ul>}
      </section>}
    </section>}
    {documents
      ? <>
        {!external && documents.contexts && documents.contexts.length > 0 && <section aria-label={locales[locale].definitionReviewContexts}>
          <h4>{locales[locale].definitionReviewContexts}</h4>
          <DefinitionContextsReading contexts={documents.contexts} specs={documents.specs}
            emptyMessage={locales[locale].definitionReviewContextEmpty} locale={locale} />
        </section>}
        {!external && (context
          ? <section aria-label={zh ? "提案说明与影响" : "Proposal rationale and impact"}>
            <h4>{zh ? "提案说明与影响" : "Proposal rationale and impact"}</h4>
            <DefinitionDocumentContent content={context} locale={locale} />
          </section>
          : <p className="muted">{zh ? "可在提案页阅读完整 Proposal。" : "Read the complete Proposal on the Proposal page."}</p>)}
        {review && !review.previousDocuments && <p className="muted">{zh ? "此前没有保存方案文档。" : "There were no saved plan documents."}</p>}
      </>
      : (!impact || impact.definitionChanged) && <p className="muted">{keepDocumentsMessage(draftBasis, locale)}</p>}
    {changed && <AdoptionImpact proposal={proposal} locale={locale} />}
  </>;
}

function RevisionToolbar({ showFull, onToggleFull, layout, onLayout, locale, comparable }: {
  showFull: boolean;
  onToggleFull: () => void;
  layout: Layout;
  onLayout: (layout: Layout) => void;
  locale: Locale;
  comparable: boolean;
}) {
  const zh = locale === "zh-CN";
  return <div className="definition-revision-content__toolbar">
    <button type="button" aria-pressed={showFull} onClick={onToggleFull}>
      {showFull
        ? (zh ? "查看与修改前版本的差异" : "View changes against the previous version")
        : (zh ? "查看完整拟采纳内容" : "View full proposed text")}
    </button>
    {comparable && !showFull && <div className="definition-revision-content__layout" role="group" aria-label={zh ? "对比布局" : "Diff layout"}>
      <button type="button" aria-pressed={layout === "unified"} onClick={() => onLayout("unified")}>{zh ? "单栏" : "Unified"}</button>
      <button type="button" aria-pressed={layout === "split"} onClick={() => onLayout("split")}>{zh ? "双栏" : "Split"}</button>
    </div>}
  </div>;
}

export function DefinitionRevisionContent({ proposal, locale, projectId, hideTitle = false }: {
  projectId?: string | null | undefined;
  hideTitle?: boolean;
  proposal: RevisionProposal | null | undefined;
  locale: Locale;
}) {
  const [selected, setSelected] = useState<RevisionSection>("overview");
  const [layout, setLayout] = useState<Layout>("unified");
  const zh = locale === "zh-CN";
  const t = locales[locale];
  if (!proposal) return <p role="status">{zh ? "无法读取此提案的精确内容，当前不可确认。" : "The exact proposal content is unavailable and cannot be confirmed."}</p>;
  const { review, documents } = proposal;
  const draftBasis = isDraftBasis(proposal);
  const external = filePaths(proposal).length > 0;
  const tabs: { id: RevisionSection; label: string }[] = external
    ? [
      { id: "overview", label: zh ? "总览" : "Overview" },
      { id: "description", label: t.definitionReviewDescription },
      ...filePaths(proposal).map(path => ({ id: fileSection(path), label: path })),
    ]
    : [
      { id: "overview", label: zh ? "总览" : "Overview" },
      { id: "description", label: t.definitionReviewDescription },
      ...definitionDocumentSections.map(section => ({ id: section, label: definitionDocumentLabel(section, t) })),
    ];
  const keep = keepDocumentsMessage(draftBasis, locale);
  return <div className="definition-revision-content">
    {(proposal.unavailableReason || proposal.actionable === false) && <p role="status">{proposal.unavailableReason
      ?? (zh ? "此提案当前不可确认。" : "This proposal cannot currently be confirmed.")}</p>}
    {!review && <details>
      <DisclosureSummary>{zh ? "诊断" : "Diagnostics"}</DisclosureSummary>
      <p>{zh ? "此历史提案未记录修改前的值和实际影响，无法还原当时的对比。" : "This historical proposal has no recorded previous values or actual impact; its original comparison is unavailable."}</p>
    </details>}
    <DocumentTabs tabs={tabs} value={selected} onChange={setSelected}
      label={zh ? "方案修订审阅" : "Revision review"}
      className="definition-revision-content__panel" tabsClassName="definition-revision-content__tabs">
      {selected === "overview" && documents && <>
        <DefinitionReferences project={projectId ?? ""} items={review?.previousDocuments?.references} zh={zh} label={zh ? "修订前的定稿与验收范围" : "Previous originals and requirements"} />
        <DefinitionReferences project={projectId ?? ""} items={documents.references} zh={zh} label={zh ? "修订后的定稿与验收范围" : "Proposed originals and requirements"} />
        {Boolean(review?.previousDocuments?.references?.length) && !documents.references?.length && <p>{zh ? "本次修订将移除全部定稿引用。" : "This revision removes all original references."}</p>}
      </>}
      {selected === "overview" && <RevisionOverview proposal={proposal} locale={locale} hideTitle={hideTitle} onNavigate={setSelected} />}
      {selected === "description" && (proposal.description === undefined
        ? <p className="muted">{draftBasis
          ? (zh ? "未提供描述，保持当前已保存描述不变。" : "Description omitted; keep the saved Description unchanged.")
          : (zh ? "未提供描述，保持当前已确认描述不变。" : "Description omitted; keep the confirmed Description unchanged.")}</p>
        : review === undefined || review.previousDescription === undefined
          ? <section className="definition-revision-content__page">
            <p className="muted" role="status">{unavailableComparisonMessage(locale)}</p>
            <DefinitionDocumentContent content={proposal.description} locale={locale} kind="description" />
          </section>
          : <section className="definition-revision-content__page">
            <RevisionDescriptionComparison proposal={proposal} locale={locale} layout={layout} onLayout={setLayout} />
          </section>)}
      {selected !== "overview" && selected !== "description" && (documents === undefined
        ? <p className="muted">{keep}</p>
        : external && selected.startsWith("file:")
          ? (() => {
            const path = filePath(selected as `file:${string}`);
            const previous = review?.previousDocuments?.files?.find(file => file.path === path)?.content;
            const proposed = documents.files?.find(file => file.path === path)?.content;
            return review === undefined
              ? <section className="definition-revision-content__page">
                <p className="muted" role="status">{unavailableComparisonMessage(locale)}</p>
                {proposed !== undefined && <DefinitionDocumentContent content={proposed} locale={locale} />}
              </section>
              : <section className="definition-revision-content__page">
                <DocumentComparison proposal={proposal} label={path}
                  comparison={compareMarkdown(previous, proposed)} proposed={proposed}
                  locale={locale} layout={layout} onLayout={setLayout} />
              </section>;
          })()
          : review === undefined
            ? <section className="definition-revision-content__page">
              <p className="muted" role="status">{unavailableComparisonMessage(locale)}</p>
              {selected === "specs"
                ? <DefinitionSpecsContent specs={documents.specs} locale={locale} emptyMessage={t.definitionReviewNoSpecs} />
                : <DefinitionDocumentContent content={documents[selected as RevisionTextDocumentSection]} locale={locale} />}
            </section>
            : <section className="definition-revision-content__page">
              <RevisionDocumentComparison proposal={proposal} section={selected as RevisionDocumentSection} documents={documents}
                locale={locale} layout={layout} onLayout={setLayout} />
            </section>)}
    </DocumentTabs>
  </div>;
}

function RevisionDescriptionComparison({ proposal, locale, layout, onLayout }: {
  proposal: RevisionProposal;
  locale: Locale;
  layout: Layout;
  onLayout: (layout: Layout) => void;
}) {
  const review = proposal.review!;
  const description = proposal.description!;
  const comparison = compareMarkdown(review.previousDescription, description);
  return <DocumentComparison proposal={proposal} label={locale === "zh-CN" ? "描述" : "Description"}
    comparison={comparison} proposed={description} kind="description" locale={locale} layout={layout} onLayout={onLayout} />;
}

function RevisionDocumentComparison({ proposal, section, documents, locale, layout, onLayout }: {
  proposal: RevisionProposal;
  section: RevisionDocumentSection;
  documents: NonNullable<DefinitionRevisionProposal["documents"]>;
  locale: Locale;
  layout: Layout;
  onLayout: (layout: Layout) => void;
}) {
  const t = locales[locale];
  const review = proposal.review!;
  if (section === "specs") return <SpecsComparison proposal={proposal} locale={locale} />;
  const label = definitionDocumentLabel(section, t);
  const proposed = documents[section];
  return <DocumentComparison proposal={proposal} label={label}
    comparison={compareMarkdown(review.previousDocuments?.[section], proposed)} proposed={proposed}
    locale={locale} layout={layout} onLayout={onLayout} />;
}

function SpecsComparison({ proposal, locale }: { proposal: RevisionProposal; locale: Locale }) {
  const [showFull, setShowFull] = useState(false);
  const documents = proposal.documents!;
  const review = proposal.review!;
  return <>
    <RevisionToolbar showFull={showFull} onToggleFull={() => setShowFull(current => !current)}
      layout="unified" onLayout={() => undefined} locale={locale} comparable={false} />
    <DefinitionSpecRevisionReading specs={documents.specs}
      previousSpecs={review.previousDocuments?.specs} locale={locale}
      emptyMessage={locales[locale].definitionReviewNoSpecs} showFull={showFull} />
  </>;
}

function DocumentComparison({ proposal, label, comparison, proposed, kind = "openSpec", locale, layout, onLayout }: {
  proposal: RevisionProposal;
  label: string;
  comparison: MarkdownComparison;
  proposed: string | undefined;
  kind?: "openSpec" | "description";
  locale: Locale;
  layout: Layout;
  onLayout: (layout: Layout) => void;
}) {
  const [showFull, setShowFull] = useState(false);
  const same = comparison.status === "same";
  return <>
    <RevisionToolbar showFull={showFull} onToggleFull={() => setShowFull(current => !current)}
      layout={layout} onLayout={onLayout} locale={locale} comparable={!same} />
    {showFull
      ? proposed !== undefined
        ? <DefinitionDocumentContent content={proposed} locale={locale} kind={kind} className="assistant-markdown" />
        : <p className="muted">{locale === "zh-CN" ? "此文件在本次修订中移除。" : "This file is removed in this revision."}</p>
      : same
        ? <p className="muted">{locale === "zh-CN" ? "本次未修改。" : "No changes in this revision."}</p>
        : <div className="definition-revision-content__changes" data-layout={layout}>
          <MarkdownComparisonRegion label={label} comparison={comparison} locale={locale} kind={kind}
            beforeLabel={beforeLabel(isDraftBasis(proposal), locale)} />
        </div>}
  </>;
}
