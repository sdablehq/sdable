import type { ReactNode } from "react";
import type { Locale } from "../../i18n/locales";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { DefinitionDocumentContent } from "./DefinitionDocumentContent";
import type { ComparedBlock, MarkdownComparison } from "./definitionRevisionDiff";
import "./DefinitionRevisionComparison.scss";

export type ComparisonBasis = "recorded" | "unavailable";

const statusLabels = {
  changed: { "zh-CN": "已修改", "en-US": "Changed" },
  added: { "zh-CN": "新增", "en-US": "Added" },
  removed: { "zh-CN": "移除", "en-US": "Removed" },
} as const;

function ComparisonBlockRow({ row, locale, kind, beforeLabel }: {
  row: ComparedBlock;
  locale: Locale;
  kind: "openSpec" | "description";
  beforeLabel: string;
}) {
  const zh = locale === "zh-CN";
  const beforeChange = row.change === "added" || row.change === "same" ? "same" : "removed";
  const proposedChange = row.change === "removed" || row.change === "same" ? "same" : "added";
  return <div className="definition-comparison__row" data-change={row.change}>
    <div className="definition-comparison__cell definition-comparison__cell--before" data-change={beforeChange}>
      {row.before ? <>
        <span className="definition-comparison__side-label">{beforeLabel}</span>
        {row.change !== "same" && <span className="definition-comparison__marker definition-comparison__marker--removed" aria-hidden="true">−</span>}
        {row.change !== "same" && <span className="sr-only">{zh ? "删除的内容" : "Removed content"}</span>}
        <div className="definition-comparison__body"><DefinitionDocumentContent content={row.before.source} locale={locale} kind={kind} /></div>
      </> : <span className="definition-comparison__empty" aria-hidden="true" />}
    </div>
    <div className="definition-comparison__cell definition-comparison__cell--proposed" data-change={proposedChange}>
      {row.proposed ? <>
        <span className="definition-comparison__side-label">{zh ? "本次提议" : "Proposed"}</span>
        {row.change !== "same" && <span className="definition-comparison__marker definition-comparison__marker--added" aria-hidden="true">+</span>}
        {row.change !== "same" && <span className="sr-only">{zh ? "新增的内容" : "Added content"}</span>}
        <div className="definition-comparison__body"><DefinitionDocumentContent content={row.proposed.source} locale={locale} kind={kind} /></div>
      </> : <span className="definition-comparison__empty" aria-hidden="true" />}
    </div>
  </div>;
}

function ComparisonRows({ rows, locale, kind, beforeLabel }: {
  rows: readonly ComparedBlock[];
  locale: Locale;
  kind: "openSpec" | "description";
  beforeLabel: string;
}) {
  const result: ReactNode[] = [];
  const renderRow = (row: ComparedBlock, index: number) =>
    <ComparisonBlockRow key={index} row={row} locale={locale} kind={kind} beforeLabel={beforeLabel} />;
  for (let index = 0; index < rows.length;) {
    const row = rows[index]!;
    if (row.change !== "same") {
      result.push(renderRow(row, index));
      index += 1;
      continue;
    }
    const start = index;
    while (rows[index]?.change === "same") index += 1;
    const end = index;
    const visible = 2;
    if (end - start <= visible * 2) {
      result.push(...rows.slice(start, end).map((block, offset) => renderRow(block, start + offset)));
      continue;
    }
    const hidden = rows.slice(start + visible, end - visible);
    result.push(
      ...rows.slice(start, start + visible).map((block, offset) => renderRow(block, start + offset)),
      <details className="definition-comparison__context" key={"context-" + start}>
        <DisclosureSummary>{locale === "zh-CN" ? "未改动的内容（" + hidden.length + " 段）" : "Unchanged content (" + hidden.length + " blocks)"}</DisclosureSummary>
        {hidden.map((block, offset) => renderRow(block, start + visible + offset))}
      </details>,
      ...rows.slice(end - visible, end).map((block, offset) => renderRow(block, end - visible + offset)),
    );
  }
  return result;
}

export function MarkdownComparisonRegion({ label, comparison, locale, kind = "openSpec", basis = "recorded", emptyMessage, unchangedNote, beforeLabel }: {
  label: string;
  comparison: MarkdownComparison;
  locale: Locale;
  kind?: "openSpec" | "description";
  basis?: ComparisonBasis;
  emptyMessage?: string | undefined;
  unchangedNote?: string | undefined;
  beforeLabel?: string | undefined;
}) {
  const zh = locale === "zh-CN";
  if (basis === "unavailable") {
    return <section className="definition-comparison definition-comparison--single" aria-label={label}>
      <h4 className="definition-comparison__title">{label}</h4>
      {comparison.proposed !== undefined
        ? <DefinitionDocumentContent content={comparison.proposed} locale={locale} kind={kind} />
        : <p className="muted">{emptyMessage ?? (zh ? "本次提议没有此区域内容。" : "This proposal has no content for this region.")}</p>}
    </section>;
  }
  if (comparison.status === "same") {
    return <details className="definition-comparison definition-comparison--same">
      <DisclosureSummary>{label} · {zh ? "未修改" : "Unchanged"}</DisclosureSummary>
      {comparison.proposed !== undefined
        ? <DefinitionDocumentContent content={comparison.proposed} locale={locale} kind={kind} />
        : <p className="muted">{emptyMessage ?? (zh ? "两侧均无此区域内容。" : "Neither side has content for this region.")}</p>}
      {unchangedNote !== undefined && <p className="muted">{unchangedNote}</p>}
    </details>;
  }
  const status = statusLabels[comparison.status === "changed" ? "changed" : comparison.status];
  return <section className="definition-comparison" data-status={comparison.status} aria-label={label}>
    <h4 className="definition-comparison__title">{label}<span className="definition-comparison__status">{status[locale]}</span></h4>
    <div className="definition-comparison__grid">
      <div className="definition-comparison__header" aria-hidden="true">
        <span>{beforeLabel ?? (zh ? "修改前" : "Before")}</span><span>{zh ? "本次提议" : "Proposed"}</span>
      </div>
      <ComparisonRows rows={comparison.rows} locale={locale} kind={kind} beforeLabel={beforeLabel ?? (zh ? "修改前" : "Before")} />
    </div>
  </section>;
}
