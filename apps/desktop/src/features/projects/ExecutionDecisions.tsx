import { ActionButton } from "../../components/ui/ActionButton";
import { useEffect, useRef, useState } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { HistoryEventContent } from "./history/HistoryEventContent";
import { useHistoryReading, type ReadingSlot } from "./history/useHistoryReading";
import { locales, type Locale } from "../../i18n/locales";
import type { Change } from "../../types/change";
import type { HistoryLocalizedText, HistoryMemberTarget, HistoryStepLine, HistoryTimelineNode } from "../../types/history";
import { ProgressSteps, type ProgressNode } from "../../components/ui/ProgressSteps";

function translated(value: HistoryLocalizedText, locale: Locale): string {
  return locale === "zh-CN" ? value.zhCN : value.enUS;
}

function date(value: number, locale: Locale): string {
  return new Date(value).toLocaleString(locale);
}

function duration(value: number, locale: Locale): string {
  if (value < 1000) return `${value} ms`;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(value / 1000)}${locale === "zh-CN" ? " 秒" : "s"}`;
}

function timeDescription(item: Pick<HistoryTimelineNode, "endRecorded" | "endAtMs" | "timeKind" | "durationMs">, locale: Locale, includeDuration = true): string[] {
  const zh = locale === "zh-CN";
  if (!item.endRecorded) return [zh ? "未记录结束" : "No recorded end"];
  const lines = [item.endAtMs === null ? (zh ? "结束时间未知" : "End time unknown") : `${zh ? "结束" : "Ended"} ${date(item.endAtMs, locale)}`];
  if (includeDuration && item.timeKind === "longRunning") lines.push(item.durationMs === null ? (zh ? "耗时未知" : "Duration unknown") : `${zh ? "实际耗时" : "Actual duration"} ${duration(item.durationMs, locale)}`);
  return lines;
}

function sourceDescription(item: HistoryTimelineNode, locale: Locale): string {
  const zh = locale === "zh-CN";
  const lane = item.lane === "human" ? (zh ? "Human 操作" : "Human action")
    : item.lane === "system" ? (zh ? "系统推进" : "System progress")
      : (zh ? "来源未知" : "Source unknown");
  const actor = item.actor?.kind === "agent" ? "Agent"
    : item.actor?.kind === "hostRecovery" ? (zh ? "Host 恢复" : "Host recovery")
      : item.actor?.kind === "human" ? "Human" : null;
  return actor ? `${lane} · ${zh ? "发起者" : "Initiated by"} ${actor}` : lane;
}

function resultDescription(item: HistoryTimelineNode, locale: Locale): string | null {
  if (item.result === "none") return null;
  const result = {
    succeeded: ["成功", "Succeeded"], failed: ["失败", "Failed"],
    cancelled: ["取消", "Cancelled"], needsInput: ["当时需要 Human 处理", "Needed human input"],
    unknown: ["结果未知", "Result unknown"],
  }[item.result];
  return result?.[locale === "zh-CN" ? 0 : 1] ?? null;
}

function stepName(step: HistoryStepLine, locale: Locale): string {
  const label = locales[locale].actionExecutionStepLabel(step.key);
  return label === step.key ? (locale === "zh-CN" ? "步骤名称未记录" : "Step name unrecorded") : label;
}

function PageTail({ slot, locale, more, load }: { slot: Pick<ReadingSlot<unknown, unknown>, "pending" | "error" | "nextCursor" | "retry">; locale: Locale; more: string; load: () => void }) {
  const zh = locale === "zh-CN";
  return <div className="execution-decisions__tail">
    {Boolean(slot.error) && <ErrorProjection error={slot.error} compact />}
    {slot.pending ? <p role="status" className="muted">{zh ? "读取中…" : "Loading…"}</p>
      : slot.error ? <ActionButton purpose="assist" type="button" className="execution-decisions__more" onClick={() => slot.retry?.()}>{zh ? "重试本页" : "Retry this page"}</ActionButton>
        : Boolean(slot.nextCursor) && <ActionButton purpose="assist" type="button" className="execution-decisions__more" onClick={load}>{more}</ActionButton>}
  </div>;
}

export function ExecutionDecisions({ change, locale, active, onInspectAction, onOpenSession }: { change: Change; locale: Locale; active: boolean; onInspectAction?: (executionId: string) => void; onOpenSession?: (sessionId: string) => void }) {
  const zh = locale === "zh-CN";
  const root = useRef<HTMLElement | null>(null);
  const reading = useHistoryReading(change, active, root);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [openRawId, setOpenRawId] = useState<string | null>(null);
  const [selectedSource, setSelectedSource] = useState<Record<string, string>>({});
  const [executionOpen, setExecutionOpen] = useState<Set<string>>(new Set());
  useEffect(() => { setExpanded(new Set()); setOpenRawId(null); setSelectedSource({}); setExecutionOpen(new Set()); }, [change.projectId, change.id, reading.epoch]);
  function detailBody(eventId: string) {
    const slot = reading.details[eventId];
    const sessionId = slot?.value?.data.kind === "actionStarted" && typeof slot.value.data.sessionId === "string" ? slot.value.data.sessionId : null;
    return <>
      {sessionId && onOpenSession && <ActionButton purpose="assist" type="button" onClick={() => onOpenSession(sessionId)}>{zh ? "查看会话" : "View conversation"}</ActionButton>}
      {slot?.value && <HistoryEventContent event={slot.value} locale={locale} onRetry={() => void reading.detail(eventId, true)} />}
      {Boolean(slot?.error) && <><ErrorProjection error={slot!.error} compact /><ActionButton purpose="assist" type="button" onClick={() => void reading.detail(eventId, true)}>{zh ? "重试正文" : "Retry details"}</ActionButton></>}
      {slot?.pending && <p role="status" className="muted">{zh ? "读取正文…" : "Loading details…"}</p>}
    </>;
  }
  function chooseNode(node: HistoryTimelineNode) {
    const opening = !expanded.has(node.id);
    setExpanded(old => { const next = new Set(old); if (opening) next.add(node.id); else next.delete(node.id); return next; });
    if (!opening) return;
    void reading.detail(selectedSource[node.id] ?? node.anchorEventId);
    if (node.stepCount && !reading.stepSlot(node.id).loaded) void reading.stepPage(node.id);
    const target: HistoryMemberTarget = { kind: "node", nodeId: node.id };
    if (!reading.memberSlot(target).loaded) void reading.memberPage(target);
  }
  function selectSource(nodeId: string, eventId: string) {
    setSelectedSource(old => ({ ...old, [nodeId]: eventId })); void reading.detail(eventId);
  }
  function memberList(target: HistoryMemberTarget, nodeId: string) {
    const slot = reading.memberSlot(target);
    return <div className="execution-decisions__sources">
      {slot.items.map(item => <button type="button" key={item.eventId} aria-current={selectedSource[nodeId] === item.eventId ? "true" : undefined} onClick={() => selectSource(nodeId, item.eventId)}>{zh ? `原始事件 #${item.sequence}` : `Raw event #${item.sequence}`}</button>)}
      <PageTail slot={slot} locale={locale} more={zh ? "加载更多成员" : "Load more members"} load={() => void reading.memberPage(target, slot.nextCursor)} />
    </div>;
  }
  function stepLine(step: HistoryStepLine): ProgressNode {
    const time = timeDescription(step, locale, false);
    return {
      id: step.id, title: stepName(step, locale),
      status: step.status === "active" ? "running" : step.status === "completed" ? "success" : step.status,
      statusLabel: locales[locale].actionStepStatus(step.status), relations: "unknown",
      ...(step.timeKind === "longRunning" && step.endRecorded ? { timing: { recordedDurationMs: step.durationMs ?? undefined } } : {}),
      summary: [step.fragment ? zh ? "历史片段" : "History fragment" : null, ...time].filter(Boolean).join(" · "),
      detail: <>{time.map(line => <p key={line}>{line}</p>)}{step.fragment && <p>{zh ? "历史片段" : "History fragment"}</p>}</>,
    };
  }
  function nodeCard(node: HistoryTimelineNode) {
    const open = expanded.has(node.id), slot = reading.stepSlot(node.id);
    const result = resultDescription(node, locale);
    return <article className="execution-decisions__card" data-result={node.result}>
      <header className="execution-decisions__card-header"><div><strong>{translated(node.title, locale)}</strong>{result && <span className="execution-decisions__result">{result}</span>}</div>
        <small>{sourceDescription(node, locale)}</small>{timeDescription(node, locale).map(line => <small key={line}>{line}</small>)}
      </header>
      {node.fragment && <p className="execution-decisions__fragment">{zh ? "历史片段；仅表示已记录的过程" : "History fragment; only recorded facts"}</p>}
      {node.summaries.length > 0 && <div className="execution-decisions__summary">{node.summaries.map((line, index) => <p key={index}>{translated(line, locale)}</p>)}</div>}
      {node.summariesTruncated && <p className="muted">{zh ? "展开阅读完整原文" : "Expand to read the full original"}</p>}
      <button type="button" className="execution-decisions__toggle" aria-expanded={open} onClick={() => chooseNode(node)}>{open ? (zh ? "收起过程与原件" : "Hide process and originals") : (zh ? "查看过程与原件" : "View process and originals")}<DisclosureChevron /></button>
      {open && <div className="execution-decisions__details-body" data-detail-id={selectedSource[node.id] ?? node.anchorEventId}>
        {node.content.kind === "action" && node.content.key === "acceptChange" && onInspectAction && <ActionButton purpose="assist" type="button" onClick={() => { if (node.content.kind === "action") onInspectAction(node.content.executionId); }}>{zh ? "查看验收详情" : "View acceptance details"}</ActionButton>}
        {node.stepCount > 0 && <div><ProgressSteps identity={`${change.projectId}:${change.id}:${node.id}`} locale={locale}
          label={zh ? "已记录的步骤" : "Recorded steps"} className="execution-decisions__steps" items={slot.items.map(stepLine)} />
          <PageTail slot={slot} locale={locale} more={zh ? "加载更多步骤" : "Load more steps"} load={() => void reading.stepPage(node.id, slot.nextCursor)} /></div>}
        {detailBody(selectedSource[node.id] ?? node.anchorEventId)}
        {memberList({ kind: "node", nodeId: node.id }, node.id)}
        {node.content.kind === "action" && <div className="execution-decisions__related"><button type="button" aria-expanded={executionOpen.has(node.id)} onClick={() => {
          if (node.content.kind !== "action") return;
          const opening = !executionOpen.has(node.id); setExecutionOpen(old => { const next = new Set(old); if (opening) next.add(node.id); else next.delete(node.id); return next; });
          const target: HistoryMemberTarget = { kind: "execution", executionId: node.content.executionId };
          if (opening && !reading.memberSlot(target).loaded) void reading.memberPage(target);
        }}>{zh ? "同次执行的关联记录" : "Related records for this execution"}<DisclosureChevron /></button>
          {executionOpen.has(node.id) && <div data-execution-id={node.content.executionId}>{memberList({ kind: "execution", executionId: node.content.executionId }, node.id)}</div>}
        </div>}
      </div>}
    </article>;
  }
  const selectedSlot = reading.mode === "timeline" ? reading.main : reading.raw;
  return <section ref={root} className="execution-decisions" aria-label={zh ? "Change 历程" : "Change history"}>
    <div className="execution-decisions__view-switch" role="group" aria-label={zh ? "记录视图" : "History view"}>
      <button type="button" aria-pressed={reading.mode === "timeline"} onClick={() => reading.setMode("timeline")}>{zh ? "主线" : "Timeline"}</button>
      <button type="button" aria-pressed={reading.mode === "raw"} onClick={() => reading.setMode("raw")}>{zh ? "原始事件" : "Raw events"}</button>
    </div>
    {reading.metadata?.hasEarlierGap && <p className="execution-decisions__gap">{zh ? "此前历史有缺口，不能推断未记录的过程。" : "Earlier history has a gap; unrecorded steps cannot be inferred."}</p>}
    {selectedSlot.loaded && !selectedSlot.items.length && <p className="muted">{reading.mode === "timeline" && reading.metadata?.hasRawEvents ? (zh ? "现存事件没有主线节点，可在原始事件中阅读。" : "No timeline nodes; read the raw events.") : (zh ? "尚无记录" : "No records yet")}</p>}
    {reading.mode === "timeline" && <div className="execution-decisions__axis"><ol className="execution-decisions__track">{reading.main.items.map(node => <li key={node.id} className={`execution-decisions__event execution-decisions__event--${node.lane}`} data-node-id={node.id} data-reading-id={node.id}><span className="execution-decisions__node" aria-hidden="true" />{nodeCard(node)}</li>)}</ol>
      <PageTail slot={reading.main} locale={locale} more={zh ? "加载更多记录" : "Load more records"} load={() => void reading.mainPage(reading.main.nextCursor)} />
    </div>}
    {reading.mode === "raw" && <><ol className="execution-decisions__raw-list" aria-label={zh ? "原始事件" : "Raw events"}>{reading.raw.items.map(item => <li key={item.eventId} className="execution-decisions__raw-event" data-reading-id={item.eventId}>
      <button type="button" className="execution-decisions__toggle" aria-expanded={openRawId === item.eventId} onClick={() => { const opening = openRawId !== item.eventId; setOpenRawId(opening ? item.eventId : null); if (opening) void reading.detail(item.eventId); }}><strong>{zh ? `原始事件 #${item.sequence}` : `Raw event #${item.sequence}`}</strong><code>{item.kind}</code><small>{item.occurredAtMs === null ? `${zh ? "发生时间未知" : "Occurrence time unknown"} · ${zh ? "记录" : "Recorded"} ${date(item.recordedAtMs, locale)}` : date(item.occurredAtMs, locale)}</small><DisclosureChevron /></button>
      {openRawId === item.eventId && <div className="execution-decisions__raw-body" data-detail-id={item.eventId}>{detailBody(item.eventId)}</div>}
    </li>)}</ol><PageTail slot={reading.raw} locale={locale} more={zh ? "加载更多记录" : "Load more records"} load={() => void reading.rawPage(reading.raw.nextCursor)} /></>}
  </section>;
}
