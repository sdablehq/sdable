import type { TimelineEvent } from "../interactionTimeline";

export function processRegion(segment: TimelineEvent, ownerId: string, siblings: readonly TimelineEvent[],
  projection: (id: string) => { processIds: Set<string> } | undefined) {
  const id = segment.presentationRegionId ?? ownerId;
  const members = siblings.filter(item => item.kind === "assistantMessage" && (item.presentationRegionId ?? ownerId) === id);
  const ids = new Set(members.flatMap(item => [...(projection(item.eventId)?.processIds ?? [])]));
  return { id, ids, first: members[0]?.eventId === segment.eventId };
}
