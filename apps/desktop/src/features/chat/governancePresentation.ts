import type { SessionEvent } from "../../types/session.ts";

export type DelegatedCoordinationFact = {
  id: string;
  sourceSessionId: string;
  sourceTurnId: string;
  targetSessionId: string;
  sequence: number;
  kind:
    | { message: { delivery_digest: string } }
    | { stopRequested: { target_turn_id: string | null } }
    | { result: { parent_turn_id: string; child_turn_id: string; status: string | null; error: string | null; delivery_digest: string | null } };
};

const object = (value: unknown): value is Record<string, unknown> => value !== null && typeof value === "object" && !Array.isArray(value);
const identity = (value: unknown): value is string => typeof value === "string" && value.trim().length > 0;
const nullableText = (value: unknown) => value === null || typeof value === "string";
const onlyKeys = (value: Record<string, unknown>, keys: string[]) => Object.keys(value).length === keys.length && keys.every(key => key in value);

export function delegatedCoordinationFact(event: SessionEvent): DelegatedCoordinationFact | null {
  if (event.kind !== "systemNotice" || event.source !== "delegated" || event.parts.length !== 0) return null;
  let value: unknown;
  try { value = JSON.parse(event.content); } catch { return null; }
  if (!object(value) || !onlyKeys(value, ["id", "sourceSessionId", "sourceTurnId", "targetSessionId", "sequence", "kind"])
    || value.id !== event.eventId || value.sequence !== event.sequence
    || !identity(value.id) || !identity(value.sourceSessionId) || !identity(value.sourceTurnId) || !identity(value.targetSessionId)
    || !object(value.kind) || Object.keys(value.kind).length !== 1) return null;
  const kind = value.kind;
  if (object(kind.message) && onlyKeys(kind.message, ["delivery_digest"]) && identity(kind.message.delivery_digest)) {
    return value as DelegatedCoordinationFact;
  }
  if (object(kind.stopRequested) && onlyKeys(kind.stopRequested, ["target_turn_id"])
    && (kind.stopRequested.target_turn_id === null || identity(kind.stopRequested.target_turn_id))) return value as DelegatedCoordinationFact;
  if (object(kind.result) && onlyKeys(kind.result, ["parent_turn_id", "child_turn_id", "status", "error", "delivery_digest"])
    && identity(kind.result.parent_turn_id) && identity(kind.result.child_turn_id)
    && nullableText(kind.result.status) && nullableText(kind.result.error) && nullableText(kind.result.delivery_digest)) {
    return value as DelegatedCoordinationFact;
  }
  return null;
}

export function isInteractionResponseEvent(event: SessionEvent): boolean {
  return event.kind === "systemNotice" && event.source === "sdable" && event.eventId.startsWith("user-input:");
}

export function classifyGovernanceEvent(event: SessionEvent) {
  const fact = delegatedCoordinationFact(event);
  if (fact && "stopRequested" in fact.kind) return { kind: "stopRequested" as const, targetKnown: fact.kind.stopRequested.target_turn_id !== null };
  if (fact) return { kind: "coordination" as const, fact };
  if (isInteractionResponseEvent(event)) return { kind: "interaction" as const };
  if (event.kind === "humanCommand" && event.source === "sdable") return { kind: "confirmation" as const };
  return { kind: "unknown" as const };
}

export function governanceDisplayKey(event: SessionEvent): string {
  return JSON.stringify([event.eventId, event.kind, event.source ?? null, event.content, event.parts, Boolean(event.interrupted), event.replacesEventId ?? null]);
}

export function conflictingGovernanceIdentity(event: SessionEvent, records: SessionEvent[]): boolean {
  return records.some(other => other.eventId === event.eventId && governanceDisplayKey(other) !== governanceDisplayKey(event));
}

export function necessaryGovernanceEvents(events: SessionEvent[]): SessionEvent[] {
  const observed = new Set<string>();
  return events.filter(event => {
    if (classifyGovernanceEvent(event).kind === "coordination") return false;
    const key = governanceDisplayKey(event);
    if (observed.has(key)) return false;
    observed.add(key);
    return true;
  });
}
