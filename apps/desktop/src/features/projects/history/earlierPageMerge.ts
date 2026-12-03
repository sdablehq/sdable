import type { SessionEvent } from "../../../types/session";
import { AppResponseError } from "../../../lib/errors";
import { ERROR_CODES } from "../../../lib/errorCatalog";
import { mergeMessageSnapshot } from "./messageSnapshotMerge";

function rejectEarlierPage(reason: string, message: string, data: Record<string, unknown>): never {
  throw new AppResponseError({ code: ERROR_CODES.list_agent_events, message,
    data: { module: "session-history", phase: "merge-earlier-page", reason, ...data } });
}

export function mergeEarlierPage(existing: readonly SessionEvent[], current: readonly SessionEvent[],
  incoming: readonly SessionEvent[], revisions: Record<string, number>): SessionEvent[] {
  const ids = new Set<string>();
  let position = Number.MIN_SAFE_INTEGER;
  for (const event of incoming) {
    if (ids.has(event.eventId) || !Number.isSafeInteger(event.sequence) || event.sequence <= position) {
      rejectEarlierPage("invalid-page-position", "原生历史页的身份或位置不连续，已保留当前窗口",
        { eventId: event.eventId, sequence: event.sequence, previousSequence: position, duplicateIdentity: ids.has(event.eventId) });
    }
    ids.add(event.eventId); position = event.sequence;
  }
  if (!incoming.length) return [...current];
  const positions = new Map<string, number>();
  const incomingById = new Map(incoming.map(event => [event.eventId, event]));
  let from = 0, offset = 0, previousAnchor = -1;
  for (let index = 0; index < existing.length; index++) {
    const old = existing[index]!;
    const anchor = incomingById.get(old.eventId);
    if (!anchor) continue;
    const nextOffset = anchor.sequence - old.sequence;
    if (anchor.kind !== old.kind || anchor.sequence <= previousAnchor || nextOffset < offset) {
      rejectEarlierPage("observed-order-conflict", "原生历史页与已观察消息的身份或顺序冲突，已保留当前窗口",
        { eventId: old.eventId, previousSequence: old.sequence, receivedSequence: anchor.sequence, previousAnchor });
    }
    for (; from <= index; from++) positions.set(existing[from]!.eventId, existing[from]!.sequence + nextOffset);
    offset = nextOffset; previousAnchor = anchor.sequence;
  }
  if (from < existing.length) {
    offset = Math.max(offset, incoming.at(-1)!.sequence + 1 - existing[from]!.sequence);
    for (; from < existing.length; from++) positions.set(existing[from]!.eventId, existing[from]!.sequence + offset);
  }
  const byId = new Map<string, SessionEvent>();
  let priorPosition = -1;
  for (const event of current) {
    const sequence = positions.get(event.eventId) ?? Math.max(event.sequence, priorPosition + 1);
    priorPosition = sequence;
    byId.set(event.eventId, sequence === event.sequence ? event : { ...event, sequence });
  }
  for (const event of incoming) {
    const previous = byId.get(event.eventId);
    if (previous && previous.kind !== event.kind) rejectEarlierPage("message-identity-conflict", "原生历史页的消息身份冲突，已保留当前窗口",
      { eventId: event.eventId, previousKind: previous.kind, receivedKind: event.kind });
    byId.set(event.eventId, mergeMessageSnapshot(previous, { ...event, liveRevision: revisions[event.eventId] ?? 0 }));
  }
  const result = [...byId.values()].sort((left, right) => left.sequence - right.sequence);
  const order = new Map(result.map((event, index) => [event.eventId, index]));
  if (result.some((event, index) => index > 0 && event.sequence <= result[index - 1]!.sequence)
    || current.some((event, index) => index > 0 && order.get(event.eventId)! <= order.get(current[index - 1]!.eventId)!)) {
    rejectEarlierPage("unproven-window-order", "原生历史页不能证明当前窗口的顺序，已保留当前窗口",
      { incomingIds: incoming.map(event => event.eventId), retainedIds: current.map(event => event.eventId) });
  }
  return result;
}
