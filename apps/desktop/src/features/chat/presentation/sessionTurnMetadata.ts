import type { AgentTurn } from "../../../types/session";
import { sameArray, sameTurn, sameAnchors, sameInsertions, type SessionPresentationInputs } from "./sessionIndexInputs";
import { presentationWorkMetrics } from "./workMetrics";

type TurnInputs = Pick<SessionPresentationInputs, "turns" | "turn">;

export function turnMapChanges(previous: TurnInputs, next: TurnInputs, current: ReadonlyMap<string, AgentTurn>) {
  const changes = new Map<string, AgentTurn | undefined>();
  if (previous.turns === next.turns && (!previous.turn || previous.turn.eventId === next.turn?.eventId)) {
    presentationWorkMetrics.turnMetadataVisits += 1;
    if (next.turn && !sameTurn(current.get(next.turn.eventId), next.turn)) changes.set(next.turn.eventId, next.turn);
    return changes;
  }
  const owners = new Set<string>();
  for (const turn of next.turns) {
    presentationWorkMetrics.turnMetadataVisits += 1;
    owners.add(turn.eventId);
    const effective = next.turn?.eventId === turn.eventId ? next.turn : turn;
    if (!sameTurn(current.get(turn.eventId), effective)) changes.set(turn.eventId, effective);
  }
  if (next.turn) {
    presentationWorkMetrics.turnMetadataVisits += 1;
    owners.add(next.turn.eventId);
    if (!sameTurn(current.get(next.turn.eventId), next.turn)) changes.set(next.turn.eventId, next.turn);
  }
  for (const id of current.keys()) {
    presentationWorkMetrics.turnMetadataVisits += 1;
    if (!owners.has(id)) changes.set(id, undefined);
  }
  return changes;
}

export function turnMetadataFrame(previous: SessionPresentationInputs, next: SessionPresentationInputs): SessionPresentationInputs | null {
  if (sameArray(previous.turns, next.turns) && previous.turn === next.turn
    && previous.runningEventId === next.runningEventId) return null;
  return { ...previous, sessionId: next.sessionId, adapter: next.adapter,
    governanceEvents: next.governanceEvents, requests: next.requests, actionExecutions: next.actionExecutions,
    turns: next.turns, turn: next.turn, runningEventId: next.runningEventId };
}

export function turnMetadataOwners(previous: SessionPresentationInputs, next: SessionPresentationInputs,
  turns: Map<string, AgentTurn>): Set<string> | null {
  if (previous.events !== next.events || previous.sessionId !== next.sessionId || previous.adapter !== next.adapter
    || !sameArray(previous.governanceEvents, next.governanceEvents) || !sameArray(previous.requests, next.requests)
    || !sameAnchors(previous.boundaries, next.boundaries) || !sameAnchors(previous.revisionAnchors, next.revisionAnchors)
    || !sameInsertions(previous.insertions, next.insertions) || !sameArray(previous.actionExecutions, next.actionExecutions)) return null;
  const changes = turnMapChanges(previous, next, turns);
  for (const [owner, turn] of changes) {
    const prior = turns.get(owner);
    if (prior?.id === turn?.id && prior?.eventId === turn?.eventId) continue;
    const ids = new Set([prior?.id, turn?.id].filter((id): id is string => Boolean(id)));
    if (next.requests.some(request => ids.has(request.turnId ?? "") || ids.has(request.continuation?.turnId ?? ""))) return null;
  }
  const owners = new Set(changes.keys());
  if (previous.runningEventId !== next.runningEventId) {
    if (previous.runningEventId) owners.add(previous.runningEventId);
    if (next.runningEventId) owners.add(next.runningEventId);
  }
  for (const [owner, turn] of changes) {
    if (turn) turns.set(owner, turn); else turns.delete(owner);
  }
  return owners;
}
