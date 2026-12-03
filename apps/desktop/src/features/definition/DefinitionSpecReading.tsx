import { useState, type ReactNode } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { locales, type Locale } from "../../i18n/locales";
import { toAppResponseError } from "../../lib/errors";
import { projectSpecHeadingText } from "../../lib/openSpecPresentation";
import { DefinitionDocumentContent, type DefinitionSpec } from "./DefinitionDocumentContent";
import type { ComparedBlock, MarkdownComparison } from "./definitionRevisionDiff";
import { compareMarkdown } from "./definitionRevisionDiff";
import {
  compareSpecDelta,
  compareSpecRevision,
  parseSpecRequirements,
  requirementComparisonChanged,
  type ParsedSpecRequirement,
  type SpecDocumentComparison,
  type SpecRequirementComparison,
  type SpecScenarioChange,
  type SpecScenarioText,
} from "./specDeltaPresentation";
import "./definitionSpecReading.scss";

const markdownClass = "assistant-markdown";

const operationLabels = {
  added: { "zh-CN": "新增", "en-US": "Added" },
  modified: { "zh-CN": "修改", "en-US": "Modified" },
  removed: { "zh-CN": "移除", "en-US": "Removed" },
  renamed: { "zh-CN": "重命名", "en-US": "Renamed" },
} as const;

function requirementHeading(title: string, locale: Locale): string {
  return projectSpecHeadingText("Requirement: " + title, locale);
}

function scenarioHeading(title: string, locale: Locale): string {
  return projectSpecHeadingText("Scenario: " + title, locale);
}

function DiffLine({ change, children, locale }: { change: "added" | "removed"; children: ReactNode; locale: Locale }) {
  const zh = locale === "zh-CN";
  return <div className="definition-spec-reading__line" data-change={change}>
    <span className="definition-spec-reading__marker" aria-hidden="true">{change === "added" ? "+" : "−"}</span>
    <span className="sr-only">{change === "added" ? (zh ? "新增的条文" : "Added text") : (zh ? "删除的条文" : "Removed text")}</span>
    <div className="definition-spec-reading__body">{children}</div>
  </div>;
}

function ContextRow({ source, locale }: { source: string; locale: Locale }) {
  return <div className="definition-spec-reading__context">
    <DefinitionDocumentContent content={source} locale={locale} className={markdownClass} />
  </div>;
}

function BodyComparison({ comparison, locale }: { comparison: MarkdownComparison; locale: Locale }) {
  const changed = comparison.rows.some(row => row.change !== "same");
  if (!changed) {
    return comparison.proposed === undefined ? null
      : <DefinitionDocumentContent content={comparison.proposed} locale={locale} className={markdownClass} />;
  }
  const rows: ReactNode[] = [];
  for (let index = 0; index < comparison.rows.length;) {
    const row = comparison.rows[index]!;
    if (row.change !== "same") {
      rows.push(<DiffRow key={index} row={row} locale={locale} />);
      index += 1;
      continue;
    }
    const start = index;
    while (comparison.rows[index]?.change === "same") index += 1;
    const same = comparison.rows.slice(start, index);
    const visible = 2;
    if (same.length <= visible * 2) {
      rows.push(...same.flatMap((block, offset) => block.proposed
        ? [<ContextRow key={start + offset} source={block.proposed.source} locale={locale} />] : []));
      continue;
    }
    const hidden = same.slice(visible, same.length - visible);
    rows.push(
      ...same.slice(0, visible).flatMap((block, offset) => block.proposed
        ? [<ContextRow key={start + offset} source={block.proposed.source} locale={locale} />] : []),
      <details className="definition-spec-reading__context" key={"context-" + start}>
        <DisclosureSummary>{locale === "zh-CN"
          ? `未改动的条文（${hidden.length} 段）`
          : `Unchanged text (${hidden.length} blocks)`}</DisclosureSummary>
        {hidden.flatMap((block, offset) => block.proposed
          ? [<ContextRow key={start + visible + offset} source={block.proposed.source} locale={locale} />] : [])}
      </details>,
      ...same.slice(same.length - visible).flatMap((block, offset) => block.proposed
        ? [<ContextRow key={start + same.length - visible + offset} source={block.proposed.source} locale={locale} />] : []),
    );
  }
  return <div className="definition-spec-reading__diff">{rows}</div>;
}

function DiffRow({ row, locale }: { row: ComparedBlock; locale: Locale }) {
  return <>
    {row.before && <DiffLine change="removed" locale={locale}>
      <DefinitionDocumentContent content={row.before.source} locale={locale} className={markdownClass} />
    </DiffLine>}
    {row.proposed && <DiffLine change="added" locale={locale}>
      <DefinitionDocumentContent content={row.proposed.source} locale={locale} className={markdownClass} />
    </DiffLine>}
  </>;
}

function ScenarioBody({ change, scenario, locale }: { change: "added" | "removed"; scenario: SpecScenarioText; locale: Locale }) {
  return <section className="definition-spec-reading__scenario" data-change={change}>
    <h5>{scenarioHeading(scenario.title, locale)}</h5>
    <DiffLine change={change} locale={locale}>
      <DefinitionDocumentContent content={scenario.body} locale={locale} className={markdownClass} />
    </DiffLine>
  </section>;
}

function UnchangedScenario({ scenario, locale }: { scenario: SpecScenarioText; locale: Locale }) {
  return <section className="definition-spec-reading__scenario">
    <h5>{scenarioHeading(scenario.title, locale)}</h5>
    <DefinitionDocumentContent content={scenario.body} locale={locale} className={markdownClass} />
  </section>;
}

function ChangedScenario({ scenario, locale }: { scenario: SpecScenarioChange; locale: Locale }) {
  if (scenario.change === "modified" && scenario.before && scenario.proposed) {
    return <section className="definition-spec-reading__scenario" data-change={scenario.change}>
      <h5>{scenarioHeading(scenario.title, locale)}</h5>
      <BodyComparison comparison={compareMarkdown(scenario.before.body, scenario.proposed.body)} locale={locale} />
    </section>;
  }
  return <ScenarioBody change={scenario.change === "removed" ? "removed" : "added"} scenario={(scenario.before ?? scenario.proposed)!} locale={locale} />;
}

function RequirementReading({ requirement, locale }: { requirement: SpecRequirementComparison; locale: Locale }) {
  const zh = locale === "zh-CN";
  const [carriedOpen, setCarriedOpen] = useState(false);
  const renamed = requirement.operation === "renamed" && requirement.previousTitle !== undefined;
  const withdrawnRename = requirement.operation === "removed" && requirement.previousTitle !== undefined;
  const marker = requirement.operation === "added" ? "added" : requirement.operation === "removed" ? "removed" : null;
  return <article className="definition-spec-reading__requirement" data-operation={requirement.operation}>
    <header className="definition-spec-reading__requirement-header">
      {marker && <span className="definition-spec-reading__marker" data-change={marker} aria-hidden="true">{marker === "added" ? "+" : "−"}</span>}
      <h4>
        {renamed
          ? <>
              <span className="definition-spec-reading__previous-title">{requirementHeading(requirement.previousTitle!, locale)}</span>
              <span aria-hidden="true"> → </span>
              <span className="sr-only">{zh ? "重命名为" : "renamed to"}</span>
              {requirementHeading(requirement.title, locale)}
            </>
          : withdrawnRename
            ? <>
                {requirementHeading(requirement.previousTitle!, locale)}
                <span aria-hidden="true"> → </span>
                {requirementHeading(requirement.title, locale)}
              </>
            : requirementHeading(requirement.title, locale)}
      </h4>
      <span className="definition-spec-reading__operation">{operationLabels[requirement.operation][locale]}</span>
    </header>
    {renamed
      ? <>
          <p className="muted">{zh ? "标题重命名；正文和场景保持不变。" : "The Requirement is renamed; its text and scenarios are unchanged."}</p>
          {requirement.body.proposed !== undefined && <DefinitionDocumentContent content={requirement.body.proposed} locale={locale} className={markdownClass} />}
          {(requirement.unchangedScenarios ?? []).map(scenario => <UnchangedScenario key={scenario.title} scenario={scenario} locale={locale} />)}
        </>
      : <>
          <BodyComparison comparison={requirement.body} locale={locale} />
          {requirement.scenarios.map(scenario => <ChangedScenario key={(scenario.change === "removed" ? "before:" : "after:") + scenario.title} scenario={scenario} locale={locale} />)}
          {requirement.carried.length > 0 && <div className="definition-spec-reading__carried">
            <button type="button" aria-expanded={carriedOpen} onClick={() => setCarriedOpen(current => !current)}>
              {zh ? `查看沿用的 ${requirement.carried.length} 个场景` : `View ${requirement.carried.length} carried-over scenarios`}
            </button>
            {carriedOpen && requirement.carried.map(scenario => <UnchangedScenario key={scenario.title} scenario={scenario} locale={locale} />)}
          </div>}
        </>}
  </article>;
}

function FullRequirement({ requirement, locale }: { requirement: ParsedSpecRequirement; locale: Locale }) {
  const renamed = requirement.operation === "renamed" && requirement.previousTitle !== undefined;
  return <article className="definition-spec-reading__requirement" data-operation={requirement.operation}>
    <header className="definition-spec-reading__requirement-header">
      <h4>{renamed
        ? requirementHeading(requirement.previousTitle!, locale) + " → " + requirementHeading(requirement.title, locale)
        : requirementHeading(requirement.title, locale)}</h4>
      <span className="definition-spec-reading__operation">{operationLabels[requirement.operation][locale]}</span>
    </header>
    {requirement.body && <DefinitionDocumentContent content={requirement.body} locale={locale} className={markdownClass} />}
    {requirement.scenarios.map(scenario => <UnchangedScenario key={scenario.title} scenario={scenario} locale={locale} />)}
  </article>;
}

function SpecBlock({ capability, children }: { capability: string | undefined; children: ReactNode }) {
  return <section className="definition-spec-reading__spec">
    {capability && <h3 className="definition-spec-reading__capability">{capability}</h3>}
    {children}
  </section>;
}

function FullSpec({ spec, locale }: { spec: DefinitionSpec; locale: Locale }) {
  const requirements = spec.content === undefined ? [] : parseSpecRequirements(spec.content, "delta");
  return <SpecBlock capability={spec.capability}>
    {requirements.length > 0
      ? requirements.map((requirement, index) => <FullRequirement key={index} requirement={requirement} locale={locale} />)
      : spec.content !== undefined && <DefinitionDocumentContent content={spec.content} locale={locale} className={markdownClass} />}
  </SpecBlock>;
}

function DeltaSpec({ spec, currentSpecs, locale }: {
  spec: DefinitionSpec;
  currentSpecs: readonly DefinitionSpec[];
  locale: Locale;
}) {
  const baseline = currentSpecs.flatMap(item => item.content === undefined
    ? []
    : [{ capability: item.capability ?? "", content: item.content }]);
  const comparison = spec.content === undefined ? undefined
    : compareSpecDelta([{ capability: spec.capability ?? "", content: spec.content }], baseline)[0];
  return <SpecBlock capability={spec.capability}>
    {comparison && comparison.requirements.length > 0
      ? comparison.requirements.map((requirement, index) => <RequirementReading key={index} requirement={requirement} locale={locale} />)
      : spec.content !== undefined && <DefinitionDocumentContent content={spec.content} locale={locale} className={markdownClass} />}
  </SpecBlock>;
}

export function DefinitionSpecProposal({ specs, locale, emptyMessage }: {
  specs?: readonly DefinitionSpec[] | undefined;
  locale: Locale;
  emptyMessage: string;
}) {
  if (!specs?.length) return <p className="muted">{emptyMessage}</p>;
  return <div className="definition-spec-reading">
    {specs.map((spec, index) => <FullSpec key={spec.capability ?? index} spec={spec} locale={locale} />)}
  </div>;
}

export function DefinitionSpecDeltaReading({ specs, currentSpecs, currentSpecsError, locale, emptyMessage }: {
  specs?: readonly DefinitionSpec[] | undefined;
  currentSpecs?: readonly DefinitionSpec[] | undefined;
  currentSpecsError?: unknown;
  locale: Locale;
  emptyMessage: string;
}) {
  const zh = locale === "zh-CN";
  const [showFull, setShowFull] = useState(false);
  if (!specs?.length) return <p className="muted">{emptyMessage}</p>;
  const baselineAvailable = currentSpecs !== undefined && currentSpecsError == null;
  return <div className="definition-spec-reading">
    {!baselineAvailable && <>
      <p className="muted" role="status">{zh
        ? "无法读取该方案固定的 Current Spec；以下为已登记的提案原文。"
        : "The Current Spec fixed for this proposal is unavailable; the registered proposal text is shown below."}</p>
      {currentSpecsError != null && <ErrorProjection error={toAppResponseError(currentSpecsError, locales[locale].unknownError)} locale={locale} />}
    </>}
    {baselineAvailable && <div className="definition-spec-reading__toolbar">
      <button type="button" aria-pressed={showFull} onClick={() => setShowFull(current => !current)}>
        {showFull
          ? (zh ? "查看相对当前 Spec 的差异" : "View changes against the current spec")
          : (zh ? "查看完整提案条文" : "View full proposed text")}
      </button>
    </div>}
    {showFull || !baselineAvailable
      ? specs.map((spec, index) => <FullSpec key={spec.capability ?? index} spec={spec} locale={locale} />)
      : specs.map((spec, index) => <DeltaSpec key={spec.capability ?? index} spec={spec} currentSpecs={currentSpecs} locale={locale} />)}
  </div>;
}

function UnchangedRequirement({ requirement, locale }: { requirement: SpecRequirementComparison; locale: Locale }) {
  const zh = locale === "zh-CN";
  const renamed = requirement.previousTitle !== undefined;
  return <article className="definition-spec-reading__requirement" data-operation="unchanged">
    <header className="definition-spec-reading__requirement-header">
      <h4>{renamed
        ? requirementHeading(requirement.previousTitle!, locale) + " → " + requirementHeading(requirement.title, locale)
        : requirementHeading(requirement.title, locale)}</h4>
      <span className="definition-spec-reading__operation">{zh ? "未修改" : "Unchanged"}</span>
    </header>
    {requirement.body.proposed !== undefined && <DefinitionDocumentContent content={requirement.body.proposed} locale={locale} className={markdownClass} />}
    {requirement.carried.map(scenario => <UnchangedScenario key={scenario.title} scenario={scenario} locale={locale} />)}
  </article>;
}

function RevisionSpecBlock({ comparison, locale }: { comparison: SpecDocumentComparison; locale: Locale }) {
  const zh = locale === "zh-CN";
  const changed = comparison.requirements.filter(requirementComparisonChanged);
  const unchanged = comparison.requirements.filter(requirement => !requirementComparisonChanged(requirement));
  return <SpecBlock capability={comparison.capability}>
    {changed.map((requirement, index) => <RequirementReading key={index} requirement={requirement} locale={locale} />)}
    {unchanged.length > 0 && <details className="definition-spec-reading__unchanged">
      <DisclosureSummary>{zh
        ? `未修改的 ${unchanged.length} 条需求`
        : `${unchanged.length} unchanged requirements`}</DisclosureSummary>
      {unchanged.map((requirement, index) => <UnchangedRequirement key={index} requirement={requirement} locale={locale} />)}
    </details>}
  </SpecBlock>;
}

export function DefinitionSpecRevisionReading({ specs, previousSpecs, locale, emptyMessage, showFull }: {
  specs?: readonly DefinitionSpec[] | undefined;
  previousSpecs?: readonly DefinitionSpec[] | undefined;
  locale: Locale;
  emptyMessage: string;
  showFull: boolean;
}) {
  const zh = locale === "zh-CN";
  const proposed = specs ?? [];
  const previous = previousSpecs ?? [];
  if (!proposed.length && !previous.length) return <p className="muted">{emptyMessage}</p>;
  if (showFull) return proposed.length
    ? <div className="definition-spec-reading">
      {proposed.map((spec, index) => <FullSpec key={spec.capability ?? index} spec={spec} locale={locale} />)}
    </div>
    : <p className="muted">{previous.length
      ? (zh ? "本次修订没有拟采纳的 Spec 条文。" : "This revision has no proposed Spec text.")
      : emptyMessage}</p>;
  const comparison = compareSpecRevision(
    proposed.map(spec => ({ capability: spec.capability ?? "", content: spec.content ?? "" })),
    previous.map(spec => ({ capability: spec.capability ?? "", content: spec.content ?? "" })),
  );
  if (!comparison.some(capability => capability.requirements.some(requirementComparisonChanged)))
    return <p className="muted">{zh ? "本次未修改。" : "No changes in this revision."}</p>;
  return <div className="definition-spec-reading">
    {comparison.map(capability => <RevisionSpecBlock key={capability.capability} comparison={capability} locale={locale} />)}
  </div>;
}
