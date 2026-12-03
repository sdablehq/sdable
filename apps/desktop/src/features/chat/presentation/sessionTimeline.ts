import { primeDisplayArray, updateDisplayArray, truncateDisplayArray } from "../../projects/history/persistentDisplayArray";
import { historyWorkMetrics } from "../../projects/history/historyWorkMetrics";
import { presentationLookup } from "./workMetrics";
import type { InteractionTimelineIndex, TimelineEvent } from "../interactionTimeline";
import { type SessionInsertion, ownerOfSegment } from "./sessionIndexInputs";
import { presentationWorkMetrics } from "./workMetrics";

export function buildOwnerBlocks(timeline: readonly TimelineEvent[], interaction: InteractionTimelineIndex) {
  const inlineOwner = new Map<string, string>();
  for (const [owner, events] of interaction.cuts.responseEvents) for (const event of events) inlineOwner.set(event.eventId, owner);
  for (const [owner, events] of interaction.cuts.steering) for (const event of events) inlineOwner.set(event.eventId, owner);
  const blocks = new Map<string, TimelineEvent[]>();
  const order: string[] = [];
  const firstAssistant = new Map<string, string>();
  let current: string | null = null;
  let block: TimelineEvent[] = [];
  const flush = () => {
    if (current !== null) {
      presentationWorkMetrics.presentationOwnerVisits++;
      blocks.set(current, block); order.push(current);
    }
  };
  for (const segment of timeline) {
    const owner = interaction.inlineIds.has(segment.eventId)
      ? inlineOwner.get(segment.eventId) ?? ownerOfSegment(segment) : ownerOfSegment(segment);
    if (owner !== current) { flush(); current = owner; block = []; }
    block.push(segment);
    if (segment.kind === "assistantMessage" && !interaction.inlineIds.has(segment.eventId)
      && ownerOfSegment(segment) === owner && !firstAssistant.has(owner)) firstAssistant.set(owner, segment.eventId);
  }
  flush();
  return { blocks, order, firstAssistant };
}

export function assembleOwnerBlocks(order: readonly string[], blocks: ReadonlyMap<string, TimelineEvent[]>, interaction: InteractionTimelineIndex) {
  const timeline: TimelineEvent[] = [];
  const indexByOwner = new Map<string, number>();
  const spanEndByOwner = new Map<string, number>();
  const segmentsByOwner = new Map<string, TimelineEvent[]>();
  const firstAssistant = new Map<string, string>();
  for (const owner of order) {
    presentationWorkMetrics.presentationOwnerVisits += 1;
    const segments = blocks.get(owner) ?? [];
    let first = -1;
    for (let offset = 0; offset < segments.length; offset++) {
      const segment = segments[offset]!;
      if (interaction.inlineIds.has(segment.eventId)) continue;
      if (ownerOfSegment(segment) === owner) {
        if (first < 0) first = timeline.length + offset;
        if (segment.kind === "assistantMessage" && !firstAssistant.has(owner)) firstAssistant.set(owner, segment.eventId);
      }
    }
    if (first < 0) first = timeline.length;
    indexByOwner.set(owner, first);
    timeline.push(...segments);
    spanEndByOwner.set(owner, timeline.length);
    segmentsByOwner.set(owner, segments.filter(segment => !interaction.inlineIds.has(segment.eventId) && ownerOfSegment(segment) === owner));
  }
  interaction.timeline = timeline;
  interaction.segmentsByOwner = segmentsByOwner;
  interaction.indexByOwner = indexByOwner;
  interaction.spanEndByOwner = spanEndByOwner;
  presentationWorkMetrics.timelineEntriesCopied += timeline.length;
  return { timeline, firstAssistant };
}

export function replaceOwnerBlock(timeline: TimelineEvent[], blocks: Map<string, TimelineEvent[]>,
  interaction: InteractionTimelineIndex, owner: string, segments: TimelineEvent[]) {
  const changedSlots: number[] = [];
  const oldSegments = presentationLookup(blocks, owner) ?? [];
  presentationWorkMetrics.presentationOwnerVisits += 1;
  const start = presentationLookup(interaction.indexByOwner, owner);
  const end = presentationLookup(interaction.spanEndByOwner, owner);
  if (start === undefined || end === undefined) return null;
  const delta = segments.length - oldSegments.length;
  const firstChangedId = oldSegments.findIndex((segment, offset) => segment.eventId !== segments[offset]?.eventId);
  const directoryFrom = firstChangedId >= 0 ? start + firstChangedId : delta !== 0 ? end : null;
  if (delta === 0) {
    for (let offset = 0; offset < segments.length; offset++) {
      const position = start + offset;
      const copied = historyWorkMetrics.slotsCopied;
      timeline = updateDisplayArray(timeline, position, segments[offset]!);
      presentationWorkMetrics.timelineEntriesCopied += historyWorkMetrics.slotsCopied - copied;
      changedSlots.push(position);
      presentationWorkMetrics.timelineSlotWrites += 1;
    }
  } else {
    const previous = timeline;
    const copied = historyWorkMetrics.slotsCopied;
    timeline = truncateDisplayArray(timeline, start);
    for (let offset = 0; offset < segments.length + previous.length - end; offset++) {
      const segment = offset < segments.length ? segments[offset]! : previous[end + offset - segments.length]!;
      changedSlots.push(timeline.length);
      timeline = updateDisplayArray(timeline, timeline.length, segment, timeline.length + 1);
      presentationWorkMetrics.timelineSlotWrites++;
    }
    presentationWorkMetrics.timelineEntriesCopied += historyWorkMetrics.slotsCopied - copied;
    const shifted = new Set<string>();
    for (let position = start + segments.length; position < timeline.length; position++) {
      const other = ownerOfSegment(timeline[position]!);
      presentationWorkMetrics.presentationOwnerVisits += 1;
      if (other === owner || shifted.has(other)) continue;
      shifted.add(other);
      const index = presentationLookup(interaction.indexByOwner, other);
      const span = presentationLookup(interaction.spanEndByOwner, other);
      if (index === undefined || span === undefined || index < end) continue;
      interaction.indexByOwner.set(other, index + delta);
      interaction.spanEndByOwner.set(other, span + delta);
    }
  }
  interaction.indexByOwner.set(owner, start);
  interaction.spanEndByOwner.set(owner, start + segments.length);
  blocks.set(owner, segments);
  const own = segments.filter(segment => !interaction.inlineIds.has(segment.eventId)
    && ownerOfSegment(segment) === owner);
  interaction.segmentsByOwner.set(owner, own);
  const firstAssistant = own.find(segment => segment.kind === "assistantMessage")?.eventId;
  interaction.timeline = timeline;
  return { timeline, firstAssistant, changedSlots, directoryFrom };
}

export function appendOwnerBlocks(timeline: TimelineEvent[], appended: readonly { owner: string; segments: TimelineEvent[] }[],
  interaction: InteractionTimelineIndex, firstAssistant: Map<string, string>, owners: Set<string>): TimelineEvent[] {
  for (const block of appended) {
    presentationWorkMetrics.presentationOwnerVisits += 1;
    const start = timeline.length;
    timeline = appendTimelineEvents(timeline, block.segments);
    interaction.indexByOwner.set(block.owner, start);
    interaction.spanEndByOwner.set(block.owner, timeline.length);
    interaction.segmentsByOwner.set(block.owner, block.segments);
    const first = block.segments.find(segment => segment.kind === "assistantMessage");
    if (first) firstAssistant.set(block.owner, first.eventId);
    owners.add(block.owner);
  }
  interaction.timeline = timeline;
  return timeline;
}

export function appendTimelineEvents<T>(previous: T[], values: readonly T[]): T[] {
  const copied = historyWorkMetrics.slotsCopied;
  primeDisplayArray(previous);
  let next = previous;
  for (const value of values) next = updateDisplayArray(next, next.length, value, next.length + 1);
  presentationWorkMetrics.timelineEntriesCopied += historyWorkMetrics.slotsCopied - copied;
  return next;
}

export function buildTimelineInsertions(timeline: readonly TimelineEvent[], insertions: readonly SessionInsertion[]) {
  const result = new Map<string, readonly SessionInsertion[]>();
  const byOwner = new Map<string, Map<string, readonly SessionInsertion[]>>();
  for (const item of insertions) {
    const byPart = presentationLookup(byOwner, item.anchor.assistantEventId) ?? new Map();
    const list = presentationLookup(byPart, item.anchor.afterPartId) ?? [];
    byPart.set(item.anchor.afterPartId, [...list, item]);
    byOwner.set(item.anchor.assistantEventId, byPart);
  }
  for (const event of timeline) {
    const owner = event.presentationOwnerEventId ?? event.eventId;
    const afterPartId = event.presentationOwnerEventId ? event.presentationEndsAfterPartId : event.parts.at(-1)?.id;
    const list = afterPartId === undefined ? undefined : presentationLookup(byOwner, owner)?.get(afterPartId);
    if (list?.length) result.set(event.eventId, list);
  }
  return result;
}

export function projectOwnerInsertions(owner: string, oldIds: readonly string[], segments: readonly TimelineEvent[],
  insertions: readonly SessionInsertion[], result: Map<string, readonly SessionInsertion[]>): void {
    for (const id of oldIds) result.delete(id);
    const byPart = new Map<string, readonly SessionInsertion[]>();
    for (const item of insertions) {
      if (item.anchor.assistantEventId !== owner) continue;
      const list = presentationLookup(byPart, item.anchor.afterPartId) ?? [];
      byPart.set(item.anchor.afterPartId, [...list, item]);
    }
    for (const segment of segments) {
      if (ownerOfSegment(segment) !== owner) continue;
      const afterPartId = segment.presentationOwnerEventId ? segment.presentationEndsAfterPartId : segment.parts.at(-1)?.id;
      const list = afterPartId === undefined ? undefined : presentationLookup(byPart, afterPartId);
      if (list?.length) result.set(segment.eventId, list);
    }
}
