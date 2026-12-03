import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { AssistantReasoning } from "./AssistantReasoning";
import { ToolDetails, displayToolValue } from "./ToolDetails";
import type { ToolCallMessagePartProps } from "@assistant-ui/react";
import { memo, useEffect, useRef, useState, type ReactNode } from "react";
import type { Translation } from "../../i18n/locales";
import { ActivityTypeIcon } from "./ActivityTypeIcon";
import { activityHasDetail, activityIsCurrent, activityIsVisible, activityRanges, approvalReviewStatus, reasoningHasReadableContent, type ActivityItemData } from "./activityParts";
import { presentationWorkMetrics } from "./presentation/workMetrics";

import { activityCoverSummary, activityPresentation, activitySummaryPresentation, activityTitle } from "./activityPresentation";
import { useActivityTitleCycle, useActivityTitleMotion } from "./activityTitleMotion";

export type AssistantActivityProps = ToolCallMessagePartProps & {
  sessionId?: string | undefined;
  locale?: import("../../i18n/locales").Locale;
  disclosure?: {
    groupOpen: () => boolean;
    setGroupOpen: (open: boolean) => void;
    itemOpen: (partId: string) => boolean;
    setItemOpen: (partId: string, open: boolean) => void;
  };
  processExpanded?: boolean | undefined;
  titlePaused?: boolean | undefined;
  copy: Pick<Translation,
    | "toolDetailField" | "toolDetailInput" | "toolDetailOutput" | "toolDetailRaw" | "toolDetailItems"
    | "toolDetailProviderContent" | "toolDetailLocations" | "toolDetailReportedDiff" | "toolDetailTruncated"
    | "toolDetailPartialRange" | "toolDetailAutoReading" | "toolDetailUnavailable" | "toolDetailUpstreamTruncated"
    | "agentActivityStatusUnknown"
    | "agentActivityChangedFiles"
    | "agentActivityGeneratedImage"
    | "agentActivityReadFiles"
    | "agentActivityRanCommand"
    | "agentActivitySearchedWeb"
    | "agentActivitySdableCore"
    | "agentActivitySdableTool"
    | "agentActivityProcess"
    | "agentActivityThinking"
    | "agentActivityReasoningRecord"
    | "agentActivityApprovalReview"
    | "agentActivityApprovalReviewStatus"
    | "agentActivityApprovalReviewRationale"
    | "agentActivityApprovalRetryUnavailable"
    | "agentActivityCompactionRunning"
    | "agentActivityCompactionOrganizing"
    | "agentActivityCompactionComplete"
    | "agentActivityCompaction"
    | "agentActivityUsedTool"
    | "agentActivityUsedIntegration"
    | "agentActivityToolActivity"
    | "agentActivityViewedImage"
    | "agentToolComplete"
    | "agentToolRunning"
  >;
};

type ActivityArguments = {
  items?: ActivityItemData[];
  visibleItems?: ActivityItemData[];
  cover?: ActivityItemData | null;
  staticCover?: ActivityItemData | null;
  active?: boolean;
  hasDetail?: boolean;
  status?: ActivityItemData["status"] | "unknown";
};
function reviewRationale(value: string | null): string | null {
  if (!value) return null;
  try {
    const rationale = JSON.parse(value)?.review?.rationale;
    return typeof rationale === "string" && rationale.trim() ? rationale.trim() : null;
  } catch { return null; }
}

function AnimatedActivityItemLabel({ children }: { children: ReactNode }) {
  const [element, setElement] = useState<HTMLElement | null>(null);
  const animating = useActivityTitleMotion(element, true);
  return <strong ref={setElement} className="assistant-activity__item-label" data-active={animating ? "true" : "false"}>{children}</strong>;
}

function ActivityItemLabel({ active, children }: { active: boolean; children: ReactNode }) {
  return active
    ? <AnimatedActivityItemLabel>{children}</AnimatedActivityItemLabel>
    : <strong className="assistant-activity__item-label" data-active="false">{children}</strong>;
}

function ActivityItemImpl({ item, copy, sessionId, locale = "en-US", standalone = false, expanded, titleActive, onExpandedChange }: { locale?: import("../../i18n/locales").Locale; item: ActivityItemData; copy: AssistantActivityProps["copy"]; sessionId?: string | undefined; standalone?: boolean; expanded?: boolean; titleActive?: boolean; onExpandedChange?: (expanded: boolean) => void }) {
  presentationWorkMetrics.activityItemRenders += 1;
  useEffect(() => {
    presentationWorkMetrics.mountedActivityItems += 1;
    return () => { presentationWorkMetrics.mountedActivityItems -= 1; };
  }, []);
  const [localExpanded, setLocalExpanded] = useState(false);
  const reasoning = item.kind === "reasoning";
  const ranges = activityRanges(item);
  const reasoningText = reasoning && reasoningHasReadableContent(item);
  const hasDetail = activityHasDetail(item);
  const presentation = activityPresentation(item, copy);
  const showFailure = item.status === "failed";
  const open = expanded ?? localExpanded;
  const diagnostic = (reasoningText || open) && (showFailure || item.status === "incomplete")
    ? displayToolValue({ title: item.toolName, name: item.toolData?.name, status: item.status,
      arguments: item.kind === "reasoning" ? "" : displayToolValue(item.arguments), result: displayToolValue(item.result), text: item.text, toolData: item.toolData }) : null;
  const generating = activityIsCurrent(item) && item.activityKind !== "approvalReview";
  const labelActive = titleActive ?? generating;
  const isReview = item.kind === "toolCall" && item.activityKind === "approvalReview";
  const nativeReviewStatus = approvalReviewStatus(item);
  const nativeReviewRationale = isReview ? reviewRationale(item.result) ?? reviewRationale(item.arguments) : null;

  if (!activityIsVisible(item)) return null;

  if (reasoningText) return <div className="assistant-activity__item assistant-activity__item--reasoning"
    data-kind="reasoning" data-activity-kind={item.activityKind ?? undefined}>
    <AssistantReasoning text={item.text ?? ""} range={ranges?.text} generating={generating} locale={locale}
      sessionId={sessionId} activityKind={item.activityKind} status={item.status} />
    {showFailure && <ErrorProjection error={diagnostic} compact announce={false} />}
    {item.status === "incomplete" && <ErrorCopyButton error={diagnostic} copyLabel={copy.toolDetailRaw} />}
  </div>;

  const heading = <>
    {presentation.icon && <ActivityTypeIcon kind={presentation.icon} />}
    <ActivityItemLabel active={labelActive}>{activityTitle(item, presentation.label)}</ActivityItemLabel>
    {nativeReviewStatus && <small className="assistant-activity__review-status">{copy.agentActivityApprovalReviewStatus(nativeReviewStatus)}</small>}
    {item.parentToolName && <small className="assistant-activity__parent">↳ {item.parentToolName}</small>}
  </>;
  const className = `assistant-activity__item${standalone ? " assistant-activity__item--standalone" : ""}`;
  if (!hasDetail) return <div data-kind={item.kind} data-activity-kind={item.activityKind ?? undefined} className={`${className} assistant-activity__item--static`}><div className="assistant-activity__item-heading">{heading}</div></div>;

  return (
    <details data-kind={item.kind} data-activity-kind={item.activityKind ?? undefined} className={className} open={open} onToggle={onExpandedChange ? undefined : (event) => { if (event.target === event.currentTarget) setLocalExpanded(event.currentTarget.open); }}>
      <DisclosureSummary reveal="hover" onClick={onExpandedChange ? (event) => { event.preventDefault(); onExpandedChange(!open); } : undefined}>{heading}</DisclosureSummary>
      {open && <div className="assistant-activity__item-content">
        {nativeReviewRationale && <p className="assistant-activity__review-note">{copy.agentActivityApprovalReviewRationale}: {nativeReviewRationale}</p>}
        {nativeReviewStatus === "denied" && <p className="assistant-activity__review-note muted">{copy.agentActivityApprovalRetryUnavailable}</p>}
        {!isReview && item.toolName && <small>{item.toolName}</small>}
        <ToolDetails args={item.arguments} result={item.result} text={reasoning ? null : item.text} toolData={item.toolData} status={item.status} copy={copy} locale={locale} sessionId={sessionId} ranges={ranges} />
        {showFailure && <ErrorProjection error={diagnostic} compact announce={false} />}
        {item.status === "incomplete" && <ErrorCopyButton error={diagnostic} copyLabel={copy.toolDetailRaw} />}
      </div>}
    </details>
  );
}

export const ActivityItem = memo(ActivityItemImpl, (previous, next) =>
  previous.item === next.item && previous.copy === next.copy
  && previous.sessionId === next.sessionId && previous.locale === next.locale && previous.standalone === next.standalone
  && previous.expanded === next.expanded && previous.titleActive === next.titleActive);

function ReasoningTail({ text }: { text: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = ref.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [text]);
  return <div ref={ref} className="assistant-activity__tail"><span>{text}</span></div>;
}

type ActivitySummary = NonNullable<ReturnType<typeof activityCoverSummary>>;

function ActivitySummaryFrame({ title, status, active, unknownLabel, elementRef }: {
  title: ActivitySummary;
  status: ActivitySummary["status"];
  active: boolean;
  unknownLabel: string;
  elementRef?: (element: HTMLSpanElement | null) => void;
}) {
  return <span ref={elementRef} className="assistant-activity__summary" data-active={active ? "true" : "false"}>
    <span className="assistant-activity__ordinary-roll" data-channel={title.kind}>
      {title.icon && <ActivityTypeIcon kind={title.icon} />}
      <span key="label">{title.label}</span>
    </span>
    {status === "unknown" && <small className="assistant-activity__status-unknown">{unknownLabel}</small>}
  </span>;
}

function AnimatedActivitySummaryTitle({ summary, fallback, paused, unknownLabel }: {
  summary: ActivitySummary;
  fallback: ActivitySummary;
  paused: boolean;
  unknownLabel: string;
}) {
  const [element, setElement] = useState<HTMLSpanElement | null>(null);
  const visible = useActivityTitleMotion(element, true);
  const animating = visible && !paused;
  const displayed = useActivityTitleCycle<ActivitySummary | null>(summary, fallback, true, animating) ?? summary;
  return <ActivitySummaryFrame title={displayed} status={summary.status} active={animating}
    unknownLabel={unknownLabel} elementRef={setElement} />;
}

function ActivitySummaryTitle({ summary, fallback, active, paused, unknownLabel }: {
  summary: ActivitySummary;
  fallback: ActivitySummary;
  active: boolean;
  paused: boolean;
  unknownLabel: string;
}) {
  return active
    ? <AnimatedActivitySummaryTitle summary={summary} fallback={fallback} paused={paused} unknownLabel={unknownLabel} />
    : <ActivitySummaryFrame title={fallback} status={summary.status} active={false} unknownLabel={unknownLabel} />;
}

function AssistantActivityImpl({ args, copy, disclosure, sessionId, locale, processExpanded = false, titlePaused = false }: AssistantActivityProps) {
  const [expanded, setExpanded] = useState(false);
  const [expandedItems, setExpandedItems] = useState<Record<string, boolean>>({});
  const value = args as ActivityArguments | undefined;
  const items = Array.isArray(value?.items) ? value.items : [];
  const visibleItems = Array.isArray(value?.visibleItems) ? value.visibleItems : items.filter(activityIsVisible);
  const itemDisclosure = (item: ActivityItemData, titleActive = false) => <ActivityItem item={item} copy={copy} key={item.id} sessionId={sessionId} {...(locale ? { locale } : {})} standalone={visibleItems.length === 1}
    titleActive={titleActive}
    expanded={disclosure?.itemOpen(item.id) ?? expandedItems[item.id] ?? false}
    onExpandedChange={(open) => { disclosure?.setItemOpen(item.id, open); if (open) disclosure?.setGroupOpen(true); setExpandedItems(previous => ({ ...previous, [item.id]: open })); if (open) setExpanded(true); }} />;
  const onlyItem = visibleItems[0];
  const singleReasoning = onlyItem?.kind === "reasoning" && reasoningHasReadableContent(onlyItem);
  const summary = value?.cover !== undefined
    ? activityCoverSummary(value.cover, value.active ?? false, copy, value.status)
    : activitySummaryPresentation(visibleItems, copy, value?.status);
  const staticSummary = value?.staticCover !== undefined
    ? activityCoverSummary(value.staticCover, false, copy, value.status)
    : summary;
  const active = Boolean(value?.active) && summary !== null;
  if (visibleItems.length === 1 && onlyItem && !singleReasoning) return <>
    {value?.status === "unknown" && <div className="assistant-activity__status-unknown" role="status">{copy.agentActivityStatusUnknown}</div>}
    {itemDisclosure(onlyItem, active && !titlePaused)}
  </>;
  if (!summary) return null;
  const canExpand = (value?.hasDetail ?? visibleItems.some(activityHasDetail))
    || visibleItems.length > 1;
  const groupOpen = processExpanded || (disclosure?.groupOpen() ?? expanded);
  const tail = !groupOpen && visibleItems.length === 1 && onlyItem?.kind === "reasoning"
    && activityIsCurrent(onlyItem) && (onlyItem.text ?? "").trim() ? onlyItem : null;
  const heading = tail
    ? <ReasoningTail text={tail.text ?? ""} />
    : <ActivitySummaryTitle summary={summary} fallback={staticSummary ?? summary} active={active} paused={titlePaused}
      unknownLabel={copy.agentActivityStatusUnknown} />;

  if (!canExpand) return <div className="assistant-activity assistant-activity--static"><div className="assistant-activity__heading">{heading}</div></div>;

  return (
    <details className="assistant-activity" open={groupOpen} onToggle={(event) => { if (event.target !== event.currentTarget) return; disclosure?.setGroupOpen(event.currentTarget.open); setExpanded(event.currentTarget.open); }}>
      <DisclosureSummary reveal="hover">{heading}</DisclosureSummary>
      {groupOpen && <div className="assistant-activity__content">
        {visibleItems.map(item => itemDisclosure(item))}
      </div>}
    </details>
  );
}

export const AssistantActivity = memo(AssistantActivityImpl, (previous, next) =>
  previous.args === next.args && previous.copy === next.copy && previous.sessionId === next.sessionId
  && previous.locale === next.locale && previous.processExpanded === next.processExpanded
  && previous.titlePaused === next.titlePaused);
