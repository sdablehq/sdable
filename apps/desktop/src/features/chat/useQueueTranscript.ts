import { partBoundary } from "./textBoundaries.ts";
import { useMemo } from "react";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { emptyQueueFeedback, emptyQueueRead, ordinaryInputPrecedence, projectSessionQueue, queueBodies, type QueueDisplayState, type QueueFeedback, type QueueRow } from "../../state/project/sessionQueue";
import type { AgentTurn, SessionEvent } from "../../types/session";
import type { QueuedSessionMessage, SessionMessageQueue } from "../../lib/desktop";
import { locales, type Locale } from "../../i18n/locales";
import { updateDisplayArray } from "../projects/history/persistentDisplayArray";
import { retainPresentationEventChanges } from "../projects/chatEventProjection";
import type { TimelineEvent } from "./interactionTimeline";

const noInputs: readonly SessionEvent[] = [];

type QueueRows = { rows: ReadonlyMap<string, QueueRow>; composerRows: readonly QueueRow[] };
const emptyQueueRows: QueueRows = { rows: new Map(), composerRows: [] };

export type QueueTranscript = QueueRows & {
  events: SessionEvent[];
  statuses: Map<string, string>;
  errors: Map<string, unknown>;
  awaitingTranscript: Set<string>;
  provisionalInputs: readonly SessionEvent[];
};

export function useQueueTranscript(projectId: string | undefined, sessionId: string | undefined, stored: SessionEvent[], locale: Locale, composerKey: string, turns: readonly AgentTurn[], turn: AgentTurn | null) {
  const project = useProjectScope(projectId ?? "");
  const feedback = useStore(project.store, state => sessionId ? state.sessions.queueFeedback[sessionId] ?? emptyQueueFeedback : emptyQueueFeedback);
  const draft = useStore(project.store, state => !sessionId && composerKey.startsWith("draft:") ? state.sessions.draftSubmissions[composerKey.slice(6)] : undefined);
  const requests = useStore(project.store, state => state.sessions.interactions);
  const queue = useStore(project.store, state => sessionId ? state.sessions.queues[sessionId]?.value ?? emptyQueueRead.value : emptyQueueRead.value);
  const continuationIds = useMemo(() => new Set(Object.values(requests).filter(request => request.processed && request.sessionId === sessionId && request.continuation?.turnId)
    .map(request => request.continuation!.turnId!)), [requests, sessionId]);
  const effectiveTurns = useMemo(() => turn ? [...turns.filter(item => item.id !== turn.id), turn] : turns, [turns, turn]);
  const bodyIds = queueBodies(stored);
  const rows = useMemo(() => queueRows(projectSessionQueue(queue, feedback, stored, effectiveTurns, bodyIds)), [queue, feedback, effectiveTurns, bodyIds]);
  return useMemo(() => {
    const result = projectQueueTranscript(feedback, queue, stored, locale, effectiveTurns, continuationIds, rows);
    if (draft) result.awaitingTranscript.add(`user:${draft.turnId}`);
    const { statuses } = result;
    if (draft?.phase === "unknown") statuses.set(`user:${draft.turnId}`, locale === "zh-CN" ? "提交结果待确认" : "Submission unconfirmed");
    const pending = Object.values(feedback.submissions).filter(item => {
      const row = rows.rows.get(item.turnId);
      return item.timeline && row?.inTimeline && row.state !== "suspended" && row.state !== "uncertain"
        && !item.steering && item.phase !== "rejected" && item.turnId !== turn?.id
        && !turns.some(known => known.id === item.turnId);
    }).at(-1);
    const draftTurn = draft?.result?.kind === "admission-failed" ? undefined : draft;
    const localTurn = draftTurn ?? pending;
    return { ...result, feedback, draft, pendingTurnId: localTurn?.turnId, pendingTurnWaiting: localTurn ? localTurn.phase !== "unknown" : undefined };
  }, [feedback, queue, stored, locale, draft, turns, turn, continuationIds, effectiveTurns, rows]);
}

const submissionEvents = new WeakMap<object, Map<string, SessionEvent>>();
const steeringSuffixes = new WeakMap<SessionEvent, {
  source: SessionEvent[];
  inputs: SessionEvent[];
  result: SessionEvent[];
}>();

function queueRows(rows: QueueRow[]): QueueRows {
  if (!rows.length) return emptyQueueRows;
  return {
    rows: new Map(rows.map(row => [row.turnId, row])),
    composerRows: rows.filter(row => row.input != null && !row.inTimeline),
  };
}

export function isQueueInputFailure(state: QueueDisplayState | undefined): boolean {
  return state === "rejected" || state === "failed";
}

export function promptDeliveryLabel(delivery: QueuedSessionMessage["promptDelivery"], locale: Locale) {
  const zh = locale === "zh-CN";
  switch (delivery) {
    case "notSent": return zh ? "消息未发出" : "Message not sent";
    case "admitted": return zh ? "消息已写入传输通道，等待接收确认" : "Message sent, awaiting confirmation";
    case "accepted": return zh ? "Agent 已接收消息" : "Agent received the message";
    case "rejected": return zh ? "Agent 已拒收消息" : "Agent rejected the message";
    case "unknown": return zh ? "无法确认消息是否送达" : "Message delivery unknown";
    default: return undefined;
  }
}

export function queueDiagnosticLabel(row: QueueRow, retryTurnId: string | null | undefined, locale: Locale): string | undefined {
  if (row.state === "pending" && retryTurnId === row.turnId) {
    return locale === "zh-CN" ? "准备失败，正在重试" : "Preparation failed, retrying";
  }
  const labels: Partial<Record<QueueDisplayState, [string, string]>> = {
    unknown: ["提交结果待确认", "Submission unconfirmed"],
    suspended: ["已暂停", "Paused"],
    uncertain: ["投递结果待确认", "Delivery unconfirmed"],
    interrupted: ["已中断", "Interrupted"],
    executionUnknown: ["执行结果待确认", "Execution unconfirmed"],
  };
  const label = labels[row.state]?.[locale === "zh-CN" ? 0 : 1];
  if (row.state === "interrupted" || row.state === "executionUnknown") {
    const receipt = promptDeliveryLabel(row.message?.promptDelivery, locale);
    if (receipt && label) return `${receipt} · ${label}`;
  }
  return label;
}

export function projectQueueTranscript(feedback: QueueFeedback, queue: SessionMessageQueue, stored: SessionEvent[], locale: Locale, turns: readonly AgentTurn[], continuationIds: ReadonlySet<string> = new Set(), rowProjection = queueRows(projectSessionQueue(queue, feedback, stored, turns))): QueueTranscript {
  const awaitingTranscript = new Set<string>();
  const submissions = Object.values(feedback.submissions);
  if (submissions.length === 0 && queue.messages.length === 0 && queue.error == null
    && !turns.some(turn => turn.error != null)) {
    return { events: stored, statuses: new Map(), errors: new Map(), ...rowProjection, awaitingTranscript, provisionalInputs: noInputs };
  }
  const storedIds = queueBodies(stored);
  const steering = new Set<string>();
  const insertions: SessionEvent[] = [];
  for (const row of rowProjection.rows.values()) {
    if (!row.input || !row.inTimeline) continue;
    const { input, turnId } = row;
    const item = feedback.submissions[turnId];
    const source = item?.draftEvent?.source ?? (continuationIds.has(turnId) ? "sdable" : "composer");
    const transcriptSequence = row.message?.transcriptSequence;
    const sequence = transcriptSequence ?? 0;
    const id = `user:${turnId}`;
    if (transcriptSequence == null) awaitingTranscript.add(id);
    if (item?.steering) steering.add(id);
    const captured = item?.steering ? item.steeringPosition : undefined;
    const output = captured ? stored.find(event => event.eventId === captured.assistantEventId) : undefined;
    const boundary = captured && output ? { ...captured, parts: output.parts.map(partBoundary) } : captured;
    let byTurn = submissionEvents.get(input);
    if (!byTurn) { byTurn = new Map(); submissionEvents.set(input, byTurn); }
    const cacheKey = `${turnId}:${source}:${sequence}:${Boolean(boundary)}:${(input.imageOffsets ?? []).join(",")}`;
    const prior = byTurn.get(cacheKey);
    const sameBoundary = prior?.steeringBoundary === boundary || (prior?.steeringBoundary?.assistantEventId === boundary?.assistantEventId
      && prior?.steeringBoundary?.parts.length === boundary?.parts.length
      && prior?.steeringBoundary?.parts.every((part, index) => part.partId === boundary?.parts[index]?.partId && part.textOffsetUtf16 === boundary?.parts[index]?.textOffsetUtf16));
    const event: TimelineEvent = prior && sameBoundary ? prior : { eventId: id, kind: "userMessage", source,
      sequence, content: item?.draftEvent?.content ?? input.content, images: input.images, ...(input.imageOffsets ? { imageOffsets: input.imageOffsets } : {}), parts: item?.draftEvent?.parts ?? [],
      ...(boundary ? { steeringBoundary: boundary, presentationProvisionalSteering: true } : {}) };
    byTurn.set(cacheKey, event);
    insertions.push(event);
  }
  const statuses = new Map<string, string>();
  const errors = new Map<string, unknown>();
  for (const row of rowProjection.rows.values()) {
    const id = `user:${row.turnId}`;
    if (!storedIds.has(id) && !(row.input && row.inTimeline)) continue;
    const held = row.message?.state === "suspended" || row.message?.state === "uncertain";
    const label = row.state === "unknown" && feedback.submissions[row.turnId]?.steering
      ? locales[locale].agentSteeringUnconfirmed : queueDiagnosticLabel(row, queue.retryTurnId, locale);
    if (label) statuses.set(id, label);
    const error = row.error ?? (held ? queue.error : null);
    if (error != null) errors.set(id, error);
  }
  return {
    events: mergeTimeline(stored, insertions, turns, awaitingTranscript, steering, queue, feedback), statuses, errors, awaitingTranscript,
    ...rowProjection,
    provisionalInputs: insertions.length ? insertions : noInputs,
  };
}

function mergeTimeline(stored: SessionEvent[], projected: SessionEvent[], turns: readonly AgentTurn[], awaitingTranscript: ReadonlySet<string>, steering: ReadonlySet<string>, queue: SessionMessageQueue, feedback: QueueFeedback): SessionEvent[] {
  const publishedSteering = projected.filter(event => steering.has(event.eventId) && !awaitingTranscript.has(event.eventId)).sort((left, right) => left.sequence - right.sequence);
  const turnInputs = projected.filter(event => !steering.has(event.eventId) || awaitingTranscript.has(event.eventId));
  if (!publishedSteering.length && turnInputs.length && turnInputs.every(event => steering.has(event.eventId))) {
    const key = turnInputs[0]!;
    const previous = steeringSuffixes.get(key);
    const stable = previous?.inputs.length === turnInputs.length
      && turnInputs.every((event, index) => event === previous.inputs[index]);
    if (stable && previous.source === stored) return previous.result;
    let result = stored;
    for (const event of turnInputs) result = updateDisplayArray(result, result.length, event, result.length + 1);
    if (stable && previous.source.length === stored.length) retainPresentationEventChanges(stored, result);
    steeringSuffixes.set(key, { source: stored, inputs: turnInputs, result });
    return result;
  }
  let ordered = stored;
  for (const event of publishedSteering) {
    const at = ordered.findIndex(item => item.sequence > event.sequence);
    ordered = at < 0 ? [...ordered, event] : [...ordered.slice(0, at), event, ...ordered.slice(at)];
  }
  if (!turnInputs.length) return ordered;
  const replyIds = new Map(turns.map(turn => [turn.id, turn.eventId]));
  const replyFor = (turnId: string) => replyIds.get(turnId) ?? `assistant:${turnId}`;
  const turnByReply = new Map(turns.map(turn => [turn.eventId, turn.id]));
  const precedes = ordinaryInputPrecedence(queue, feedback);
  function followsInput(item: SessionEvent, before: string): boolean {
    const id = item.eventId;
    let after: string | undefined;
    if (item.kind === "userMessage" && id.startsWith("user:")) after = id.slice("user:".length);
    if (item.kind === "assistantMessage") {
      after = turnByReply.get(id) ?? (id.startsWith("assistant:") ? id.slice("assistant:".length) : undefined);
    }
    return after !== undefined && !steering.has(`user:${after}`) && precedes(before, after);
  }
  for (const event of turnInputs) {
    const turnId = event.eventId.slice("user:".length);
    const assistantId = replyFor(turnId);
    const at = steering.has(event.eventId) ? -1 : ordered.findIndex(item =>
      item.eventId === assistantId && item.kind === "assistantMessage"
      || followsInput(item, turnId));
    ordered = at < 0 ? [...ordered, event] : [...ordered.slice(0, at), event, ...ordered.slice(at)];
  }
  return ordered;
}
