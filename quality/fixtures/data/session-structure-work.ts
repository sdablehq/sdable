import type { TimelineEvent } from "../../../apps/desktop/src/features/chat/interactionTimeline";
import type { SessionEvent, SessionMessagePart } from "../../../apps/desktop/src/types/session";
import type { SessionPresentationInputs } from "../../../apps/desktop/src/features/chat/presentation/sessionIndex";
import { projectChatMessageUpdate } from "../../../apps/desktop/src/features/projects/chatEventProjection";

export const structureFields = ["boundaries", "revisionAnchors", "insertions"] as const;
export type StructureField = typeof structureFields[number];
const empty: never[] = [];
export const structurePart = (id: string, text: string): SessionMessagePart => ({ id, text, kind: "text", status: "complete",
  toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
export function structureHistory(length: number): SessionEvent[] {
  return Array.from({ length }, (_, i) => ({ eventId: `m${i}`, sequence: i, kind: "assistantMessage", content: "",
    parts: i === length - 1 ? [structurePart("before", "before"), { ...structurePart("after", "after"), status: "running" }]
      : [structurePart(`p${i}`, `message ${i}`)] }));
}
export function structureInputs(events: SessionEvent[], extra: Partial<SessionPresentationInputs> = {}): SessionPresentationInputs {
  return { scope: "structure", sessionId: "structure", events, governanceEvents: empty, turns: empty, turn: null,
    adapter: "standard", runningEventId: events.at(-1)!.eventId, requests: empty, boundaries: empty,
    revisionAnchors: empty, insertions: empty, actionExecutions: empty, ...extra };
}
export function structureExtra(field: StructureField, owner: string, metadata = false): Partial<SessionPresentationInputs> {
  const anchor = { assistantEventId: owner, afterPartId: field === "insertions" || !metadata ? "before" : "after", isolateProcess: true };
  return field === "insertions" ? { boundaries: [anchor], insertions: [{ id: metadata ? "slot-new" : "slot", anchor }] } : { [field]: [anchor] };
}
export function structureDelta(events: SessionEvent[]): SessionEvent[] {
  const target = events.at(-1)!;
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "structure" }, null, events, {
    streamSessionId: "structure", sessionId: "structure", eventId: target.eventId, sequence: target.sequence,
 revision: (target.liveRevision ?? 0) + 1, partCount: 2, historySnapshotGeneration: 1,
    parts: [{ index: 1, part: { ...target.parts[1]!, text: " more" }, appendText: true }],
  });
  if (update.status !== "applied") throw new Error(`Unexpected structure delta: ${update.status}`);
  return update.events;
}
export function structureDisplay(events: readonly TimelineEvent[]) {
  return events.map(event => {
    if (!event.presentationOwnerEventId) return event;
    const { liveRevision: _revision, ...segment } = event;
    return segment;
  });
}
