import { useLayoutEffect, useRef, type ReactNode } from "react";
import { CheckIcon, CloseIcon, PauseIcon, RefreshIcon, WarningIcon } from "./icons";
import { DisclosureSummary } from "./Disclosure";
import "./StatusList.scss";

export type StatusListStatus = "success" | "failed" | "blocked" | "dependency-blocked" | "running" | "pending" | "stopped" | "skipped" | "not-applicable";

export type StatusListOrientation = "horizontal" | "vertical";

type ListProps = {
  variant: "check" | "progress";
  density?: "compact" | "comfortable";
  label: string;
  className?: string;
} & ({
  orientation?: "vertical";
  children: ReactNode;
} | {
  orientation: "horizontal";
  items: readonly StatusListEntry[];
  detailRegion?: ReactNode;
});

export function StatusList(props: ListProps) {
  const { variant, density = "comfortable", label, className = "" } = props;
  if (props.orientation === "horizontal") return <HorizontalStatusList {...props} />;
  const Tag = variant === "progress" ? "ol" : "ul";
  return <Tag className={`status-list ${className}`} data-variant={variant} data-density={density} aria-label={label}>{props.children}</Tag>;
}

type ItemProps = {
  stepId?: string;
  status: StatusListStatus;
  title: ReactNode;
  titleMeta?: ReactNode;
  detail?: ReactNode;
  statusLabel: string;
  truncateTitle?: boolean;
  blockedTone?: "danger" | "neutral";
  onSelect?: () => void;
  selected?: boolean;
  expanded?: boolean;
  controls?: string | undefined;
  connectsToNext?: boolean;
  connectsFromPrevious?: boolean;
};

export type StatusListEntry = ItemProps & { id: string };

function HorizontalStatusList({ variant, density = "comfortable", label, className = "", items, detailRegion }: Extract<ListProps, { orientation: "horizontal" }>) {
  const Tag = variant === "progress" ? "ol" : "ul";
  const list = useRef<HTMLOListElement & HTMLUListElement>(null);
  useLayoutEffect(() => {
    const element = list.current;
    if (!element) return;
    const measure = () => {
      const nodes = [...element.children] as HTMLElement[];
      nodes.forEach((node, index) => {
        const previous = nodes[index - 1];
        node.dataset.sameRow = previous && Math.abs(previous.offsetTop - node.offsetTop) < 1 ? "true" : "false";
      });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    for (const node of element.children) observer.observe(node);
    return () => observer.disconnect();
  }, [items]);
  const current = items.find(item => item.selected)
    ?? ["running", "failed", "blocked", "stopped", "pending", "dependency-blocked"].reduce<StatusListEntry | undefined>(
      (found, status) => found ?? items.find(item => item.status === status), undefined)
    ?? items.at(-1);
  const reasons = items.filter(item => item.status !== "success" && item.detail != null);
  return <div className={`status-list-layout ${className}`} data-variant={variant} data-density={density}>
    <Tag ref={list} className="status-list" data-orientation="horizontal" data-variant={variant} data-density={density} aria-label={label}>
      {items.map(({ id, detail: _detail, ...item }) => <StatusListItem key={id} {...item} />)}
    </Tag>
    {variant === "progress" && (detailRegion !== undefined ? detailRegion : current && <div className="status-list__current-region" aria-live="polite">
      <details className="status-list__current" key={current.id}>
        <DisclosureSummary><span className="status-list__current-summary"><strong>{current.title}</strong>{": "}{typeof current.detail === "string" || typeof current.detail === "number" ? current.detail : current.statusLabel}</span></DisclosureSummary>
        <div className="status-list__current-content">{current.detail ?? current.statusLabel}</div>
      </details>
    </div>)}
    {variant === "check" && reasons.length > 0 && <dl className="status-list__reasons">
      {reasons.map(item => <div className="status-list__reason" key={item.id}>
        <dt>{item.title}</dt><dd>{item.detail}</dd>
      </div>)}
    </dl>}
  </div>;
}

export function StatusListItem({ stepId, status, title, titleMeta, detail, statusLabel, blockedTone = "danger", onSelect, selected, expanded, controls, truncateTitle, connectsToNext, connectsFromPrevious }: ItemProps) {
  const tone = status === "success" ? "success" : status === "failed" || status === "blocked" && blockedTone === "danger" ? "danger" : "neutral";
  const Icon = status === "success" ? CheckIcon : status === "failed" ? CloseIcon : status === "blocked" || status === "dependency-blocked" ? WarningIcon : status === "running" ? RefreshIcon : status === "stopped" ? PauseIcon : null;
  const heading = <><strong title={typeof title === "string" ? title : undefined}>{title}</strong>{titleMeta}<span className="sr-only">{statusLabel}</span></>;
  return <li className="status-list__item" data-step-id={stepId} data-status={status} data-tone={tone} data-selected={selected || undefined} data-connects-next={connectsToNext || undefined} data-connects-previous={connectsFromPrevious || undefined} aria-current={status === "running" ? "step" : undefined}>
    <span className="status-list__mark" aria-hidden="true">{Icon ? <Icon /> : <span className="status-list__dash">{status === "pending" ? "·" : "−"}</span>}</span>
    <div className="status-list__body">
      {onSelect ? <button className="status-list__title" data-has-meta={Boolean(titleMeta) || undefined} data-truncate={truncateTitle || undefined} type="button" onClick={onSelect} aria-pressed={expanded === undefined ? selected : undefined} aria-expanded={expanded} aria-controls={controls}>{heading}</button> : <div className="status-list__title" data-has-meta={Boolean(titleMeta) || undefined} data-truncate={truncateTitle || undefined}>{heading}</div>}
      {detail != null && <div className="status-list__detail">{detail}</div>}
    </div>
  </li>;
}
