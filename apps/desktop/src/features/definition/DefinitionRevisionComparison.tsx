import type { Locale } from "../../i18n/locales";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { DefinitionDocumentContent } from "./DefinitionDocumentContent";
import { changedRange, type ComparedLine, type MarkdownComparison } from "./definitionRevisionDiff";
import { projectOpenSpecMarkdownForDisplay } from "../../lib/openSpecPresentation";
import "./DefinitionRevisionComparison.scss";

export type ComparisonBasis = "recorded" | "unavailable";

const statusLabels = {
  changed: { "zh-CN": "已修改", "en-US": "Changed" },
  added: { "zh-CN": "新增", "en-US": "Added" },
  removed: { "zh-CN": "移除", "en-US": "Removed" },
} as const;

function ChangedText({ text, range }: { text: string; range: readonly [number, number] | null }) {
  if (!range || range[0] >= range[1]) return <>{text}</>;
  return <>
    {text.slice(0, range[0])}
    <mark className="definition-comparison__change">{text.slice(range[0], range[1])}</mark>
    {text.slice(range[1])}
  </>;
}

function LineContent({ text, range, code }: { text: string; range: readonly [number, number] | null; code: boolean }) {
  const task = code ? null : /^(\s*[-*+]\s+\[)([ xX])(\]\s*)([\s\S]*)$/.exec(text);
  if (!task) return <ChangedText text={text} range={range} />;
  const prefix = task[1]!.length + task[2]!.length + task[3]!.length;
  const adjusted = range && range[1] > prefix
    ? [Math.max(prefix, range[0]) - prefix, range[1] - prefix] as const : null;
  return <>
    <input type="checkbox" checked={task[2] !== " "} readOnly aria-label={task[4] ?? ""} />
    {" "}
    <ChangedText text={task[4] ?? ""} range={adjusted} />
  </>;
}

function LineCell({ side, line, locale }: { side: "before" | "proposed"; line: ComparedLine; locale: Locale }) {
  const zh = locale === "zh-CN";
  const before = side === "before";
  const text = before ? line.beforeText : line.proposedText;
  const lineNumber = before ? line.beforeLine : line.proposedLine;
  const range = before ? line.beforeRange : line.proposedRange;
  if (text === null) return <div className={`definition-comparison__cell definition-comparison__cell--${side}`} data-change="same">
    <span className="definition-comparison__empty" aria-hidden="true" />
  </div>;
  const code = before ? line.beforeCode : line.proposedCode;
  const change = line.change === "same" ? "same" : before ? "removed" : "added";
  const marker = change === "removed" ? "−" : change === "added" ? "+" : "";
  const companion = before && line.change === "same" && line.proposedLine !== null
    ? <span className="definition-comparison__line-number definition-comparison__line-number--companion" data-side="proposed">{line.proposedLine}</span> : null;
  return <div className={`definition-comparison__cell definition-comparison__cell--${side}`} data-change={change}>
    <span className="definition-comparison__line-numbers">
      <span className="definition-comparison__line-number" data-side={side}>{lineNumber ?? ""}</span>
      {companion}
    </span>
    <span className={`definition-comparison__marker${marker === "−" ? " definition-comparison__marker--removed" : marker === "+" ? " definition-comparison__marker--added" : ""}`} aria-hidden="true">{marker}</span>
    {change !== "same" && <span className="sr-only">{zh ? (change === "removed" ? "删除的内容" : "新增的内容") : (change === "removed" ? "Removed content" : "Added content")}</span>}
    <p className="definition-comparison__text"><LineContent text={text} range={range} code={code} /></p>
  </div>;
}

function displayLine(line: ComparedLine, kind: "openSpec" | "description", locale: Locale): ComparedLine {
  if (kind !== "openSpec" || locale !== "zh-CN") return line;
  const project = (text: string | null, code: boolean) => text === null || code ? text : projectOpenSpecMarkdownForDisplay(text, locale);
  const beforeText = project(line.beforeText, line.beforeCode);
  const proposedText = project(line.proposedText, line.proposedCode);
  if (line.change === "modified" && beforeText !== null && proposedText !== null) {
    const range = changedRange(beforeText, proposedText);
    return { ...line, beforeText, proposedText, beforeRange: range.before, proposedRange: range.proposed };
  }
  return { ...line, beforeText, proposedText };
}

function LineRow({ line, locale, kind }: { line: ComparedLine; locale: Locale; kind: "openSpec" | "description" }) {
  const displayed = displayLine(line, kind, locale);
  return <div className="definition-comparison__row" data-change={displayed.change}>
    <LineCell side="before" line={displayed} locale={locale} />
    <LineCell side="proposed" line={displayed} locale={locale} />
  </div>;
}

type LineEntry =
  | { kind: "line"; line: ComparedLine; index: number }
  | { kind: "context"; key: string; hidden: { line: ComparedLine; index: number }[] };

function groupLines(lines: readonly ComparedLine[]): LineEntry[] {
  const result: LineEntry[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index]!;
    if (line.change !== "same") {
      result.push({ kind: "line", line, index });
      index += 1;
      continue;
    }
    const start = index;
    while (lines[index]?.change === "same") index += 1;
    const same = lines.slice(start, index).map((line, offset) => ({ line, index: start + offset }));
    const visible = 2;
    if (same.length <= visible * 2) {
      result.push(...same.map(item => ({ kind: "line" as const, ...item })));
      continue;
    }
    result.push(...same.slice(0, visible).map(item => ({ kind: "line" as const, ...item })));
    result.push({ kind: "context", key: `context-${start}`, hidden: same.slice(visible, same.length - visible) });
    result.push(...same.slice(same.length - visible).map(item => ({ kind: "line" as const, ...item })));
  }
  return result;
}

function ContextRows({ entries, locale, kind }: { entries: readonly { line: ComparedLine; index: number }[]; locale: Locale; kind: "openSpec" | "description" }) {
  return <details className="definition-comparison__context">
    <DisclosureSummary>{locale === "zh-CN" ? `未改动的内容（${entries.length} 行）` : `Unchanged content (${entries.length} lines)`}</DisclosureSummary>
    {entries.map(({ line, index }) => <LineRow key={`context-line-${index}`} line={line} locale={locale} kind={kind} />)}
  </details>;
}

function ComparisonRows({ lines, locale, kind }: { lines: readonly ComparedLine[]; locale: Locale; kind: "openSpec" | "description" }) {
  const entries = groupLines(lines);
  return <>{entries.map(entry => entry.kind === "context"
    ? <ContextRows key={entry.key} entries={entry.hidden} locale={locale} kind={kind} />
    : <LineRow key={`line-${entry.index}`} line={entry.line} locale={locale} kind={kind} />)}</>;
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
      <ComparisonRows lines={comparison.lines} locale={locale} kind={kind} />
    </div>
  </section>;
}
