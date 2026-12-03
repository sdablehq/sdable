import { historyWorkMetrics as work } from "./history/historyWorkMetrics";
import { updateDisplayArray, truncateDisplayArray, displayArrayText } from "./history/persistentDisplayArray";
import { chatEventPosition, inheritChatEventsIndex, inheritChatUserBodies, primeMessageParts } from "./history/projectionIndex";
import type { AgentContextPreparation, AgentInternalRetry, AgentMessageUpdate, SessionEvent, SessionMessagePart } from "../../types/session";

const changedFromByEvent = new WeakMap<SessionEvent, number>();

export function presentationChangedFrom(event: SessionEvent): number | undefined {
  return changedFromByEvent.get(event);
}

export type ChatEventsChange = {
  eventId: string;
  index: number;
  appended: boolean;
  partCountChanged: boolean;
  partIdsChanged: boolean;
  truncated: boolean;
  changedPartKinds: readonly string[];
  textOnly: boolean;
};

const changesByEvents = new WeakMap<SessionEvent[], ChatEventsChange[]>();

export function presentationEventsChanges(events: SessionEvent[]): readonly ChatEventsChange[] {
  return changesByEvents.get(events) ?? [];
}

export function presentationEventsChange(events: SessionEvent[]): ChatEventsChange | undefined {
  return presentationEventsChanges(events).at(-1);
}

export function retainPresentationEventChanges(source: SessionEvent[], display: SessionEvent[]) {
  const changes = changesByEvents.get(source);
  if (changes?.length && changes.every(change => !change.appended)) {
    changesByEvents.set(display, changes);
  }
}

export function clearPresentationEventsChanges(events: SessionEvent[]): void {
  changesByEvents.delete(events);
}

function mergeChange(previous: ChatEventsChange, next: ChatEventsChange): ChatEventsChange {
  return {
    eventId: next.eventId,
    index: next.index,
    appended: previous.appended,
    partCountChanged: previous.partCountChanged || next.partCountChanged,
    partIdsChanged: previous.partIdsChanged || next.partIdsChanged,
    truncated: previous.truncated || next.truncated,
    changedPartKinds: [...new Set([...previous.changedPartKinds, ...next.changedPartKinds])],
    textOnly: previous.textOnly && next.textOnly,
  };
}

export function clearPresentationChange(event: SessionEvent): void {
  changedFromByEvent.delete(event);
}

export type ChatEventSurface =
  | { kind: "closed" | "draft" }
  | { kind: "established"; sessionId: string };

export function chatEventSurfaceIdentityChanged(
  current: ChatEventSurface,
  next: ChatEventSurface,
) {
  if (current.kind !== next.kind) return true;
  return current.kind === "established"
    && next.kind === "established"
    && current.sessionId !== next.sessionId;
}

export function visibleChatEventSessionId(
  surface: ChatEventSurface,
  activeDraftStreamId: string | null,
) {
  if (surface.kind === "established") return surface.sessionId;
  if (surface.kind === "draft") return activeDraftStreamId;
  return null;
}

export function chatSurfaceOwnsSessionResult(
  surface: ChatEventSurface,
  activeDraftStreamId: string | null,
  streamSessionId: string,
  establishedSessionId: string,
) {
  return surface.kind === "established"
    ? surface.sessionId === establishedSessionId
    : surface.kind === "draft" && activeDraftStreamId === streamSessionId;
}

export function chatSurfaceOwnsDraft(
  surface: ChatEventSurface,
  activeDraftStreamId: string | null,
  streamSessionId: string,
) {
  return surface.kind === "draft" && activeDraftStreamId === streamSessionId;
}

export function projectChatMessageUpdate(
  surface: ChatEventSurface,
  activeDraftStreamId: string | null,
  events: SessionEvent[],
  update: AgentMessageUpdate,
  currentPreparation: AgentContextPreparation | null = null,
  currentRetry: AgentInternalRetry | null = null,
): { events: SessionEvent[]; status: "applied" | "ignored"; contextPreparation: AgentContextPreparation | null; internalRetry: AgentInternalRetry | null } {
  if (!chatSurfaceOwnsSessionResult(surface, activeDraftStreamId, update.streamSessionId, update.sessionId)) {
    return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
  }
  const previousIndex = chatEventPosition(events, update.eventId);
  const previous = previousIndex === undefined ? undefined : events[previousIndex];
  const previousRevision = previous?.liveRevision ?? 0;
  if (update.revision <= previousRevision || !Number.isInteger(update.partCount) || update.partCount < 0) {
    return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
  }
  const start = previous?.partWindow?.start ?? 0;
  if (update.partCount < start) return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
  const visibleLength = Math.max(0, update.partCount - start);
  let visible = previous?.parts ?? [];
  primeMessageParts(visible);
  if (visible.length > visibleLength) visible = truncateDisplayArray(visible, visibleLength);
  const previousLength = previous?.parts.length ?? 0;
  const ranges = rangesByPart(update.contentRanges);
  const rangeFor = (partId: string) => ranges.get(partId);
  let changedFrom = Number.POSITIVE_INFINITY;
  for (const change of update.parts) {
    const index = change.index;
    if (!Number.isInteger(index) || index < 0 || index >= update.partCount) {
      return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
    }
    if (index < start) continue;
    const offset = index - start;
    if (offset > visible.length) return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
    if (offset < changedFrom) changedFrom = offset;
    const prior = visible[offset];
    if (change.appendText) {
      if (!prior || prior.id !== change.part.id) return { events, status: "ignored", contextPreparation: currentPreparation, internalRetry: currentRetry };
      visible = updateDisplayArray(visible, offset, prior.displayRanges?.text || rangeFor(change.part.id)?.text
        ? withPartRanges(prior, rangeFor(change.part.id))
        : { ...change.part, text: prior.text + change.part.text }, Math.max(visible.length, offset + 1));
    } else {
      visible = updateDisplayArray(visible, offset, withPartRanges(change.part, rangeFor(change.part.id)), Math.max(visible.length, offset + 1));
    }
  }
  if (visible.length > update.partCount - start) visible = truncateDisplayArray(visible, update.partCount - start);
  if (visible.length !== previousLength) changedFrom = Math.min(changedFrom, Math.min(visible.length, previousLength));
  const earlier = previous ? presentationChangedFrom(previous) : undefined;
  if (earlier !== undefined) changedFrom = Math.min(changedFrom, earlier);
  const partWindow = start > 0 || visible.length < update.partCount
    ? { eventId: update.eventId, start, total: update.partCount }
    : undefined;
  const complete = !partWindow && visible.length === update.partCount;
  const contentRange = (update.contentRanges ?? []).find(range => !range.partId && range.field === "content");
  const next: SessionEvent = {
    ...(previous ?? { eventId: update.eventId, kind: "assistantMessage" as const }),
    sequence: previous?.sequence ?? update.sequence,
    content: complete ? updatedContent(previous, visible) : previous?.content ?? "",
    parts: visible,
    liveRevision: update.revision,
    ...(update.providerDurationMs === undefined ? {} : { providerDurationMs: update.providerDurationMs }),
    ...(update.providerTurns === undefined ? {} : { providerTurns: update.providerTurns }),
    ...(partWindow ? { partWindow } : {}),
    ...(contentRange ? { contentRange } : {}),
  };
  if (!partWindow && previous?.partWindow) delete (next as { partWindow?: unknown }).partWindow;
  if (Number.isFinite(changedFrom)) changedFromByEvent.set(next, Math.min(changedFrom, visible.length));
  const tailAppend = !previous && (!events.length || events.at(-1)!.sequence < next.sequence);
  const changedIndex = previousIndex ?? (tailAppend ? events.length : -1);
  if (changedIndex < 0) { work.slotsRead += events.length; work.slotsCopied += events.length + 1; }
  const nextEvents = changedIndex >= 0
    ? updateDisplayArray(events, changedIndex, next, tailAppend ? events.length + 1 : events.length)
    : [...events, next].sort((left, right) => { work.slotsRead += 2; return left.sequence - right.sequence; });
  if (changedIndex >= 0) inheritChatEventsIndex(events, nextEvents, next.eventId, changedIndex);
  if (next.kind !== "userMessage") inheritChatUserBodies(events, nextEvents);
  const actualIndex = changedIndex >= 0 ? changedIndex : nextEvents.findIndex(event => event === next);
  const priorChanges = previous ? presentationEventsChanges(events) : [];
  const prior = priorChanges.find(item => item.eventId === update.eventId);
  const partCountChanged = previous ? visible.length !== previous.parts.length : true;
  const truncated = previous ? visible.length < previous.parts.length : false;
  const partIdsChanged = previous ? update.parts.some(change => {
    const prior = previous.parts[change.index - start];
    return prior !== undefined && (prior.id !== change.part.id || (prior.providerTurnId ?? null) !== (change.part.providerTurnId ?? null));
  }) : true;
  const previousTurns = previous?.providerTurns ?? [];
  const timingUnchanged = (update.providerDurationMs === undefined
      || update.providerDurationMs === (previous?.providerDurationMs ?? null))
    && (update.providerTurns === undefined || update.providerTurns.length === previousTurns.length
      && update.providerTurns.every((turn, index) => {
        const prior = previousTurns[index]!;
        return turn.providerTurnId === prior.providerTurnId && turn.startedAtMs === prior.startedAtMs
          && turn.completedAtMs === prior.completedAtMs && turn.durationMs === prior.durationMs;
      }));
  const textDelta = update.parts.length > 0
    && timingUnchanged
    && update.parts.every(change => change.appendText && change.part.kind === "text")
    && !(update.contentRanges?.length)
    && !update.parts.some(change => Boolean(change.part.displayRanges?.text))
    && !partIdsChanged
    && !partCountChanged;
  const kinds: string[] = update.parts.map(change => change.part.kind);
  if (partCountChanged) kinds.push("truncate");
  const currentChange: ChatEventsChange = {
    eventId: update.eventId,
    index: Math.max(0, actualIndex),
    appended: !previous,
    partCountChanged,
    partIdsChanged,
    truncated,
    changedPartKinds: kinds,
    textOnly: textDelta,
  };
  changesByEvents.set(nextEvents, prior
    ? [...priorChanges.filter(item => item.eventId !== update.eventId), mergeChange(prior, currentChange)]
    : [...priorChanges, currentChange]);
  return { events: nextEvents, status: "applied",
    contextPreparation: update.contextPreparation === "contextCompaction"
      ? { eventId: update.eventId, kind: "contextCompaction" }
      : null,
    internalRetry: update.internalRetry ? { eventId: update.eventId, ...update.internalRetry } : null };
}

function rangesByPart(ranges: AgentMessageUpdate["contentRanges"]): Map<string, NonNullable<SessionMessagePart["displayRanges"]>> {
  const byPart = new Map<string, NonNullable<SessionMessagePart["displayRanges"]>>();
  for (const range of ranges ?? []) {
    if (!range.partId) continue;
    const current = byPart.get(range.partId) ?? {};
    current[range.field] = range;
    byPart.set(range.partId, current);
  }
  return byPart;
}

function withPartRanges(part: SessionMessagePart, own: NonNullable<SessionMessagePart["displayRanges"]> | undefined): SessionMessagePart {
  return own ? { ...part, displayRanges: { ...part.displayRanges, ...own } } : part;
}

function updatedContent(previous: SessionEvent | undefined, parts: SessionMessagePart[]): string {
  const text = displayArrayText(parts);
  return previous && displayArrayText(previous.parts) === text ? previous.content : text;
}

export function projectChatRecordedEvent(
  surface: ChatEventSurface,
  events: SessionEvent[],
  sessionId: string,
  event: SessionEvent,
): SessionEvent[] {
  if (surface.kind !== "established" || surface.sessionId !== sessionId || events.some((item) => item.eventId === event.eventId)) return events;
  return [...events, event].sort((left, right) => left.sequence - right.sequence);
}
