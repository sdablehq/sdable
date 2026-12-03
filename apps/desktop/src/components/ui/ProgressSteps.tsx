import { useId, useState, type ReactNode } from "react";
import type { Locale } from "../../i18n/locales";
import { StatusList, StatusListItem, type StatusListOrientation } from "./StatusList";
import { progressActivity, progressStatus, type ProgressNode } from "./progressNodes";
import { progressRelations } from "./progressRelations";
import { ProgressElapsedTime } from "./ProgressElapsedTime";
import { progressReading, type ProgressReadingEntry } from "./progressReading";
import { ProgressDrawer } from "./ProgressDrawer";
import "./ProgressSteps.scss";

export type { ProgressNode } from "./progressNodes";

type Props = {
  identity: string;
  items: readonly ProgressNode[];
  label: string;
  locale: Locale;
  orientation?: StatusListOrientation;
  className?: string;
  errors?: readonly string[];
  output?: ReactNode;
};

const copy = {
  "zh-CN": { unknown: "执行关系未知", depends: "实际前置", invalid: "步骤关系异常", details: "进度详情", failed: "项失败", active: "进行中", waiting: "项待处理" },
  "en-US": { unknown: "Execution relationships unknown", depends: "Actual prerequisites", invalid: "Invalid step relationships", details: "Progress details", failed: "failed", active: "Active", waiting: "awaiting action" },
} as const;

export function ProgressSteps(props: Props) {
  return <ProgressReader key={props.identity} {...props} />;
}

function ProgressReader({ items, label, locale, orientation = "vertical", className = "", errors = [], output }: Props) {
  const c = copy[locale];
  const regionId = useId();
  const reading = progressReading(items);
  const all = reading.all.map(entry => entry.node);
  const relations = progressRelations(all.filter(node => !node.displayGroup));
  const [selectedKey, setSelectedKey] = useState<string>();
  const [childKey, setChildKey] = useState<string>();
  const current = reading.roots.find(({ node }) => node.status === "running" || progressActivity(node).active.length)
    ?? reading.roots.find(({ node }) => node.status === "failed" || progressActivity(node).failed.length)
    ?? reading.roots.find(({ node }) => node.status === "pending")
    ?? reading.roots.at(-1);
  const chosenChild = childKey ? reading.byKey.get(childKey) : undefined;
  const selected = (chosenChild && reading.byKey.get(chosenChild.rootKey))
    ?? (selectedKey === undefined ? undefined : reading.byKey.get(selectedKey));
  const displayedDetails = selected ?? current;
  const members = (node: ProgressNode): readonly ProgressNode[] => node.displayGroup
    ? (node.children ?? []).flatMap(members) : [node];
  const connects = (from: ProgressNode | undefined, to: ProgressNode | undefined) => {
    if (!from || !to) return false;
    if (!from.displayGroup && !to.displayGroup) return relations.edges.some(edge => edge.from === from.id && edge.to === to.id);
    const sources = members(from), targets = members(to);
    return sources.length > 0 && targets.length > 0 && targets.every(target => sources.every(source => relations.precedes(source.id, target.id)));
  };
  const hasDetails = (node: ProgressNode) => Boolean(node.children?.length || node.detail || node.diagnostic || summary(node) ||
    node.dependsOn?.length || (node.relations !== "known" && all.length > 1));
  function summary(node: ProgressNode) {
    const { active, failed, waiting } = progressActivity(node);
    const status = progressStatus(node, relations.blocked, locale);
    const attention = node.attention ?? node.summary ?? (["failed", "blocked", "dependency-blocked"].includes(status.status) ? status.statusLabel : null);
    const activity = node.children?.length && active.length ? `${c.active} · ${active.map(child => child.title).join(" · ")}` : null;
    return [attention, activity, failed.length ? `${failed.length} ${c.failed}` : null, waiting.length ? `${waiting.length} ${c.waiting}` : null].filter(Boolean).join(" · ") || undefined;
  }
  function facts(node: ProgressNode): ReactNode {
    const context = summary(node);
    return <>
      {context && <p>{context}</p>}
      {!node.displayGroup && node.relations !== "known" && all.length > 1 && <p>{c.unknown}</p>}
      {!!node.dependsOn?.length && <p>{c.depends} · {node.dependsOn.map(id => all.find(item => item.id === id)?.title ?? id).join(" · ")}</p>}
      {node.detail}
      {node.diagnostic}
    </>;
  }
  function childList(entries: readonly ProgressReadingEntry[]): ReactNode {
    return <StatusList variant="progress" label={label} className="progress-steps__children">
      {entries.map((entry, index) => <StatusListItem key={entry.key} stepId={entry.node.id} title={entry.node.title}
        {...progressStatus(entry.node, relations.blocked, locale)} titleMeta={entry.node.timing && <ProgressElapsedTime node={entry.node} locale={locale} />}
        connectsToNext={connects(entry.node, entries[index + 1]?.node)} truncateTitle
        {...(hasDetails(entry.node) ? { onSelect: () => setChildKey(chosenChild?.key === entry.key ? undefined : entry.key), expanded: chosenChild?.key === entry.key } : {})}
        detail={<>{chosenChild?.key === entry.key && facts(entry.node)}{entry.children.length > 0 && childList(entry.children)}</>} />)}
    </StatusList>;
  }
  const faults = [...new Set([...errors, ...relations.errors])];
  const hasDrawer = output != null || reading.roots.some(({ node }) => hasDetails(node));
  const entries = reading.roots.map((entry, index) => ({
    id: entry.key, stepId: entry.node.id, title: entry.node.title, ...progressStatus(entry.node, relations.blocked, locale),
    titleMeta: entry.node.timing && <ProgressElapsedTime node={entry.node} locale={locale} />,
    truncateTitle: true,
    selected: entry.key === selected?.key,
    ...(hasDrawer ? { controls: regionId, onSelect: () => { setSelectedKey(entry.key); setChildKey(undefined); } } : {}),
    connectsFromPrevious: connects(reading.roots[index - 1]?.node, entry.node),
    connectsToNext: connects(entry.node, reading.roots[index + 1]?.node),
  }));
  return <div className={`progress-steps ${className}`}>
    {faults.length > 0 && <p className="progress-steps__errors" role="status">{c.invalid} · {faults.join(" · ")}</p>}
    {orientation === "horizontal"
      ? <StatusList variant="progress" orientation="horizontal" label={label} items={entries} detailRegion={null} />
      : <StatusList variant="progress" label={label}>{entries.map(({ id, ...entry }) => <StatusListItem key={id} {...entry} />)}</StatusList>}
    {hasDrawer && <ProgressDrawer label={c.details} contentId={regionId}>
      <section aria-label={displayedDetails?.node.title ?? c.details}>
        {displayedDetails && <>{facts(displayedDetails.node)}{displayedDetails.children.length > 0 && childList(displayedDetails.children)}</>}
        {output}
      </section>
    </ProgressDrawer>}
  </div>;
}
