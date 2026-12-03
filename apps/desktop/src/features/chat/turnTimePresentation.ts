import { nativeCompletionMs, validTimestamp } from "./messageTurnPresentation";
import { partBoundary } from "./textBoundaries.ts";
import { displayArrayUniformKey } from "../projects/history/persistentDisplayArray";
import type { AgentTurn, SessionEvent, SessionProviderTurn } from "../../types/session";
import type { TimelineEvent } from "./interactionTimeline";
import type { TimelineCut } from "./timelineSegments";

export const RUN_INDICATOR_DELAY_MS = 150;

export function isTurnRunning(turn: AgentTurn | null | undefined): boolean {
  return Boolean(turn && turn.phase !== "terminal" && turn.outcome === null
    && turn.status !== "cancelling");
}

export function isTurnTimeLive(turn: AgentTurn | null | undefined): boolean {
  return Boolean(turn && turn.phase !== "terminal");
}

export function turnStartedAtMs(turn: SessionProviderTurn | null | undefined): number | null {
  return turn && turn.startedAtMs !== null && Number.isFinite(turn.startedAtMs) ? turn.startedAtMs : null;
}

function coreAcceptedMs(sessionId: string | undefined, turn: AgentTurn | null | undefined,
  source: SessionEvent | undefined): number | null {
  return turn && turn.sessionId === sessionId && validTimestamp(turn.startedAtMs)
    && (source === undefined || source.kind === "assistantMessage" && source.eventId === turn.eventId)
    ? turn.startedAtMs : null;
}

export function runningTurnStartMs(sessionId: string | undefined, turn: AgentTurn | null | undefined,
  source: SessionEvent | undefined, native: SessionProviderTurn | null | undefined): number | null {
  return turnStartedAtMs(native) ?? coreAcceptedMs(sessionId, turn, source);
}

export function settledTurnSeconds(turn: SessionProviderTurn | null | undefined): number | null {
  if (!turn) return null;
  if (turn.durationMs !== null) return Number.isFinite(turn.durationMs) && turn.durationMs >= 0 ? turn.durationMs / 1_000 : null;
  const start = turnStartedAtMs(turn);
  return start !== null && turn.completedAtMs !== null && Number.isFinite(turn.completedAtMs) && turn.completedAtMs >= start
    ? (turn.completedAtMs - start) / 1_000 : null;
}

export function nativeTurnCuts(event: SessionEvent): TimelineCut[] {
  if (event.kind !== "assistantMessage" || displayArrayUniformKey(event.parts) !== undefined) return [];
  const cuts: TimelineCut[] = [];
  for (let index = 1; index < event.parts.length; index++) {
    const previous = event.parts[index - 1]!;
    if ((previous.providerTurnId ?? null) === (event.parts[index]!.providerTurnId ?? null)) continue;
    cuts.push({ afterKey: previous.id, steering: false, isolateProcess: true, events: [],
      parts: event.parts.slice(0, index).map(partBoundary) });
  }
  return cuts;
}

function nativeTurnForParts(source: SessionEvent | undefined, segment: TimelineEvent) {
  const id = segment.parts[0]?.providerTurnId;
  const matches = id ? source?.providerTurns?.filter(turn => turn.providerTurnId === id) ?? [] : [];
  if (matches.length !== 1) return null;
  const uniformKey = displayArrayUniformKey(segment.parts);
  return (uniformKey === undefined ? segment.parts.every(part => part.providerTurnId === id) : uniformKey === id)
    ? matches[0]! : null;
}

export function firstProjectedNativeTurn(source: SessionEvent | undefined, segments: readonly TimelineEvent[]) {
  if (!source?.providerTurns?.length) return null;
  if (source.parts.length === 0 && source.providerTurns.length === 1) return source.providerTurns[0]!;
  for (const segment of segments) {
    const native = nativeTurnForParts(source, segment);
    if (native) return native;
  }
  return null;
}

export function nativeTurnForSegment(source: SessionEvent | undefined, segment: TimelineEvent, siblings: readonly TimelineEvent[]) {
  const id = segment.parts[0]?.providerTurnId;
  if (source?.parts.length === 0 && source.providerTurns?.length === 1 && segment.kind === "assistantMessage") {
    const first = siblings.find(item => item.kind === "assistantMessage")?.eventId === segment.eventId;
    return { native: source.providerTurns[0]!, first, last: first };
  }
  const native = nativeTurnForParts(source, segment);
  const members = siblings.filter(item => item.kind === "assistantMessage" && item.parts[0]?.providerTurnId === id);
  const first = Boolean(native && members[0]?.eventId === segment.eventId);
  const last = Boolean(native && members.at(-1)?.eventId === segment.eventId);
  return { native, first, last };
}

function promptTiming(source: SessionEvent | undefined, siblings: readonly TimelineEvent[]) {
  const duration = source?.providerDurationMs;
  if (duration === undefined || duration === null || !Number.isFinite(duration) || duration < 0) return null;
  const uniformKey = source ? displayArrayUniformKey(source.parts) : undefined;
  if (source?.providerTurns?.length
    || (uniformKey === undefined ? source?.parts.some(part => part.providerTurnId) : Boolean(uniformKey))) return null;
  return { owner: siblings.filter(item => item.kind === "assistantMessage").at(-1)?.eventId, seconds: duration / 1_000 };
}

export function turnTimeForSegment(source: SessionEvent | undefined, segment: TimelineEvent, siblings: readonly TimelineEvent[]) {
  const timing = nativeTurnForSegment(source, segment, siblings);
  const prompt = promptTiming(source, siblings);
  const promptSeconds = prompt?.owner === segment.eventId ? prompt.seconds : null;
  const first = siblings.find(item => item.kind === "assistantMessage"
    && (item.parts[0]?.providerTurnId ?? null) === (segment.parts[0]?.providerTurnId ?? null));
  const ownsTime = timing.native ? timing.first : prompt ? promptSeconds !== null : first?.eventId === segment.eventId;
  return { ...timing, promptSeconds, ownsTime };
}

export function hasTurnOutput(source: SessionEvent | undefined) {
  return source?.kind === "assistantMessage" && Boolean(source.parts.length || source.content.trim() || source.contentRange);
}

export function showTurnTime(source: SessionEvent | undefined, native: SessionProviderTurn | null, turn: AgentTurn | null | undefined) {
  return hasTurnOutput(source) || isTurnTimeLive(turn) && native?.completedAtMs == null && native?.durationMs == null;
}

export function coreTurnEntryTiming(sessionId: string | undefined, turn: AgentTurn | null | undefined,
  source: SessionEvent | undefined, segments: readonly TimelineEvent[]) {
  if (!turn || turn.sessionId !== sessionId || turn.phase !== "terminal" || source?.kind !== "assistantMessage"
    || source.eventId !== turn.eventId || !hasTurnOutput(source)
    || turn.finishedAtMs === null || !validTimestamp(turn.startedAtMs) || !validTimestamp(turn.finishedAtMs)
    || turn.finishedAtMs < turn.startedAtMs) return null;
  const native = source.parts.length === 0
    ? source.providerTurns?.length === 1 ? source.providerTurns : []
    : source.providerTurns?.length ? segments.flatMap(segment => nativeTurnForParts(source, segment) ?? []) : [];
  const hasDuration = promptTiming(source, segments) !== null || native.some(item => settledTurnSeconds(item) !== null);
  return {
    durationSeconds: hasDuration ? null : (turn.finishedAtMs - turn.startedAtMs) / 1_000,
    finishedAtMs: native.some(item => nativeCompletionMs(item) !== null) ? null : turn.finishedAtMs,
  };
}
