import type { ActionExecution } from "../../../types/action";
import type { AgentInteractionRequest } from "../../../types/agentInteraction";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import type { CutInputs, MessageAnchor, TimelineEvent } from "../interactionTimeline";

export type SessionInsertion = { id: string; anchor: MessageAnchor };

export type SessionPresentationInputs = {
  scope: string;
  sessionId: string | undefined;
  events: readonly SessionEvent[];
  governanceEvents: readonly SessionEvent[];
  turns: readonly AgentTurn[];
  turn: AgentTurn | null | undefined;
  adapter: string;
  runningEventId: string | null;
  requests: readonly AgentInteractionRequest[];
  boundaries: readonly MessageAnchor[];
  revisionAnchors: readonly MessageAnchor[];
  insertions: readonly SessionInsertion[];
  actionExecutions: readonly ActionExecution[];
};

export function sameArray<T>(previous: readonly T[], next: readonly T[]): boolean {
  return previous === next || (previous.length === next.length && previous.every((item, index) => item === next[index]));
}

export function sameAnchors(previous: readonly MessageAnchor[], next: readonly MessageAnchor[]): boolean {
  return previous === next || (previous.length === next.length && previous.every((item, index) => {
    const other = next[index]!;
    return item.assistantEventId === other.assistantEventId && item.afterPartId === other.afterPartId
      && Boolean(item.isolateProcess) === Boolean(other.isolateProcess);
  }));
}

export function sameInsertions(previous: readonly SessionInsertion[], next: readonly SessionInsertion[]): boolean {
  return previous === next || (previous.length === next.length && previous.every((item, index) => {
    const other = next[index]!;
    return item.id === other.id && item.anchor.assistantEventId === other.anchor.assistantEventId
      && item.anchor.afterPartId === other.anchor.afterPartId
      && Boolean(item.anchor.isolateProcess) === Boolean(other.anchor.isolateProcess);
  }));
}

export function stableInputs(previous: SessionPresentationInputs, next: SessionPresentationInputs): boolean {
  return previous.events === next.events
    && sameArray(previous.governanceEvents, next.governanceEvents)
    && sameArray(previous.turns, next.turns) && previous.turn === next.turn
    && previous.adapter === next.adapter && previous.runningEventId === next.runningEventId
    && sameArray(previous.requests, next.requests)
    && sameAnchors(previous.boundaries, next.boundaries)
    && sameAnchors(previous.revisionAnchors, next.revisionAnchors)
    && sameInsertions(previous.insertions, next.insertions)
    && sameArray(previous.actionExecutions, next.actionExecutions)
    && previous.sessionId === next.sessionId;
}

export function anchorSignatures(anchors: readonly MessageAnchor[]): Map<string, string> {
  const grouped = new Map<string, string[]>();
  for (const anchor of anchors) {
    const list = grouped.get(anchor.assistantEventId) ?? [];
    list.push(JSON.stringify([anchor.afterPartId, Boolean(anchor.isolateProcess)]));
    grouped.set(anchor.assistantEventId, list);
  }
  return new Map([...grouped].map(([owner, list]) => [owner, list.sort().join("\n")]));
}

export function insertionSignatures(insertions: readonly SessionInsertion[]): Map<string, string> {
  const grouped = new Map<string, string[]>();
  for (const item of insertions) {
    const list = grouped.get(item.anchor.assistantEventId) ?? [];
    list.push(JSON.stringify([item.id, item.anchor.afterPartId, Boolean(item.anchor.isolateProcess)]));
    grouped.set(item.anchor.assistantEventId, list);
  }
  return new Map([...grouped].map(([owner, list]) => [owner, list.sort().join("\n")]));
}

export function ownerOfSegment(segment: TimelineEvent): string {
  return segment.presentationOwnerEventId ?? segment.eventId;
}

const eventSerials = new WeakMap<SessionEvent, number>();
let nextEventSerial = 1;
export function serialOf(event: SessionEvent): number {
  const existing = eventSerials.get(event);
  if (existing !== undefined) return existing;
  eventSerials.set(event, nextEventSerial);
  return nextEventSerial++;
}


export function cutSignature(cuts: CutInputs, anchors: readonly MessageAnchor[], owner: string): string {
    return JSON.stringify([
      (cuts.responseEvents.get(owner) ?? []).map(serialOf),
      (cuts.steering.get(owner) ?? []).map(serialOf),
      (cuts.boundaries.get(owner) ?? []).map(anchor => `${anchor.afterPartId}${anchor.isolateProcess ? 1 : 0}`).sort(),
      anchors.filter(anchor => anchor.assistantEventId === owner).map(anchor => anchor.afterPartId).sort(),
    ]);
  }



export function groupAnchors(anchors: readonly MessageAnchor[]): Map<string, MessageAnchor[]> {
  const grouped = new Map<string, MessageAnchor[]>();
  for (const anchor of anchors) {
    const list = grouped.get(anchor.assistantEventId) ?? [];
    list.push(anchor);
    grouped.set(anchor.assistantEventId, list);
  }
  return grouped;
}


export function turnMap(inputs: Pick<SessionPresentationInputs, "turns" | "turn">): Map<string, AgentTurn> {
    const turns = new Map(inputs.turns.map(turn => [turn.eventId, turn]));
    if (inputs.turn) turns.set(inputs.turn.eventId, inputs.turn);
    return turns;
  }

export function sameTurn(a: AgentTurn | undefined, b: AgentTurn | undefined): boolean {
  return a === b || (!a && !b) || Boolean(a && b && a.id === b.id && a.revision === b.revision
    && a.phase === b.phase && a.status === b.status && a.outcome === b.outcome
    && a.startedAtMs === b.startedAtMs && a.finishedAtMs === b.finishedAtMs && a.error === b.error);
}
