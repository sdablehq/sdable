import type { AgentContentRangeRef, SessionEvent, SessionMessagePart } from "../../../types/session";

function share<T>(previous: T, next: T): T {
  if (Object.is(previous, next)) return previous;
  if (!previous || !next || typeof previous !== "object" || typeof next !== "object") return next;
  if (Array.isArray(previous) !== Array.isArray(next)) return next;
  const old = previous as Record<string, unknown>;
  const value = next as Record<string, unknown>;
  const keys = Object.keys(value);
  let equal = keys.length === Object.keys(old).length;
  const result: Record<string, unknown> = Array.isArray(next) ? [] as unknown as Record<string, unknown> : {};
  for (const key of keys) {
    result[key] = share(old[key], value[key]);
    if (!Object.is(result[key], old[key])) equal = false;
  }
  return equal ? previous : result as T;
}

export function sameContentRange(old: AgentContentRangeRef | undefined, next: AgentContentRangeRef) {
  return old && old.historySnapshotGeneration === next.historySnapshotGeneration && old.revision === next.revision
    && old.totalBytes === next.totalBytes && old.eventId === next.eventId && old.partId === next.partId
    && old.field === next.field && old.index === next.index;
}

function preservePart(old: SessionMessagePart | undefined, next: SessionMessagePart): SessionMessagePart {
  if (!old || old.id !== next.id) return next;
  const result: SessionMessagePart = { ...next, displayRanges: { ...next.displayRanges } };
  for (const field of ["text", "arguments", "result", "toolData"] as const) {
    const range = next.displayRanges?.[field];
    const prior = old.displayRanges?.[field];
    if (range && (sameContentRange(prior, range) && prior!.inlineBytes > range.inlineBytes
      || !prior && old[field] != null && new TextEncoder().encode(typeof old[field] === "string" ? old[field] : JSON.stringify(old[field])).length >= range.totalBytes)) {
      Object.assign(result, { [field]: old[field] });
      if (prior) result.displayRanges![field] = prior;
      else delete result.displayRanges![field];
    }
  }
  if (!Object.keys(result.displayRanges!).length) delete result.displayRanges;
  return result;
}

export function mergeMessageSnapshot(previous: SessionEvent | undefined, incoming: SessionEvent): SessionEvent {
  if (!previous) return incoming;
  const oldRevision = previous.liveRevision ?? 0;
  const revision = incoming.liveRevision ?? 0;
  if (oldRevision > revision) return previous;
  let next = incoming;
  if (oldRevision === revision) {
    const oldStart = previous.partWindow?.start ?? 0;
    const start = incoming.partWindow?.start ?? 0;
    const total = incoming.partWindow?.total ?? incoming.parts.length;
    const oldTotal = previous.partWindow?.total ?? previous.parts.length;
    let parts = incoming.parts.map((part, index) => preservePart(previous.parts[index + start - oldStart], part));
    if (oldStart < start && oldTotal === total) parts = [...previous.parts.slice(0, start - oldStart), ...parts];
    const mergedStart = oldTotal === total ? Math.min(oldStart, start) : start;
    next = { ...incoming, parts };
    if (mergedStart === 0 && parts.length === total) delete next.partWindow;
    else next.partWindow = { eventId: incoming.eventId, start: mergedStart, total };
    if (incoming.imageRanges?.length && !previous.imageRanges?.length && previous.images
      && previous.images.length === (incoming.images?.length ?? 0) + incoming.imageRanges.length) {
      next.images = previous.images;
      delete next.imageRanges;
    }
    const range = incoming.contentRange;
    if (range && (sameContentRange(previous.contentRange, range) && previous.contentRange!.inlineBytes > range.inlineBytes
      || !previous.contentRange && new TextEncoder().encode(previous.content).length >= range.totalBytes)) {
      next.content = previous.content;
      if (previous.contentRange) next.contentRange = previous.contentRange;
      else delete next.contentRange;
    }
  }
  return share(previous, next);
}
