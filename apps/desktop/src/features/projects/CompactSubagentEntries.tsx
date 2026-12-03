import type { ReactNode } from "react";
import type { Locale } from "../../i18n/locales";
import "./compactSubagentEntries.scss";

export type CompactSubagentEntry = {
  id: string;
  name: string;
  kindLabel: string;
  statusLabel: string;
  tone?: "normal" | "failed" | "unknown" | "waiting";
  details?: ReactNode;
  onOpen: () => void;
};

type Props = {
  id: string;
  entries: readonly CompactSubagentEntry[];
  locale: Locale;
  label?: string;
  expanded: boolean;
  onExpandedChange: (expanded: boolean) => void;
};

export function CompactSubagentEntries({ id, entries, locale, label, expanded, onExpandedChange }: Props) {
  if (entries.length === 0) return null;
  const zh = locale === "zh-CN";
  const single = entries.length === 1 ? entries[0]! : null;
  const statuses = new Map<string, number>();
  entries.forEach(entry => statuses.set(entry.statusLabel, (statuses.get(entry.statusLabel) ?? 0) + 1));
  const heading = label ?? (single ? single.kindLabel : zh ? `${entries.length} 项子任务` : `${entries.length} tasks`);
  return <section className="compact-subagents" data-session-id={single?.id} aria-label={heading}>
    <div className="compact-subagents__row">
      <span aria-hidden="true" className="compact-subagents__icon">◇</span>
      {single && !label && <small className="compact-subagents__kind">{single.kindLabel}</small>}
      {single && !label ? <button type="button" className="compact-subagents__name" title={single.name} onClick={single.onOpen}>{single.name}</button>
        : <span className="compact-subagents__name">{heading}</span>}
      <span className="compact-subagents__statuses" role="status">{[...statuses].map(([status, count]) => <span key={status} data-tone={entries.find(entry => entry.statusLabel === status)?.tone}>{status}{entries.length > 1 ? ` · ${count}` : ""}</span>)}</span>
      <button type="button" className="compact-subagents__toggle" aria-expanded={expanded} aria-controls={id} aria-label={`${expanded ? zh ? "收起" : "Collapse" : zh ? "展开" : "Expand"} ${heading}`} onClick={() => onExpandedChange(!expanded)}>{expanded ? "⌃" : "⌄"}</button>
    </div>
    <div id={id} className="compact-subagents__entries" hidden={!expanded}>{entries.map(entry => <div key={entry.id} className="compact-subagents__entry" data-entry-id={entry.id}>
      {!single && <div className="compact-subagents__row"><span className="compact-subagents__kind">{entry.kindLabel}</span><button type="button" className="compact-subagents__name" title={entry.name} onClick={entry.onOpen}>{entry.name}</button><small data-tone={entry.tone}>{entry.statusLabel}</small></div>}
      {entry.details && <div className="compact-subagents__details">{entry.details}</div>}
    </div>)}</div>
  </section>;
}
