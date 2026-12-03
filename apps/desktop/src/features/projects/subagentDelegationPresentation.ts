import type { AgentSession, AgentTurn, AgentTurnOutcome, AgentTurnStatus, SessionEvent, SessionMessagePart } from "../../types/session.ts";
import { sdableMcpToolName, sdableToolResult, serializeActivityItem } from "../chat/activityParts.ts";
import { delegatedCoordinationFact, governanceDisplayKey } from "../chat/governancePresentation.ts";
import type { MessageAnchor } from "../chat/interactionTimeline.ts";

export type SubagentDelegationPlacement = {
  id: string;
  anchor: MessageAnchor;
  sessionId: string;
  turnId: string;
  task: string;
  kind: "create" | "followup";
};

export type SubagentDelegationState = {
  status: AgentTurnStatus | null;
  outcome: AgentTurnOutcome | null;
  error: string | null;
};

type ObjectValue = Record<string, unknown>;
const object = (value: unknown): ObjectValue | null => value !== null && typeof value === "object" && !Array.isArray(value)
  ? value as ObjectValue : null;
const nonEmptyString = (value: unknown): value is string => typeof value === "string" && value.trim().length > 0;
const emptyState = (): SubagentDelegationState => ({ status: null, outcome: null, error: null });

function toolInput(part: SessionMessagePart, expectedTool: string): ObjectValue | null {
  if (part.kind !== "toolCall" || part.status !== "complete" || part.argumentsTruncated || !part.arguments) return null;
  if (sdableMcpToolName(serializeActivityItem(part)) !== expectedTool) return null;
  try {
    const parsed = object(JSON.parse(part.arguments));
    if (!parsed) return null;
    if ("server" in parsed || "tool" in parsed) {
      if (parsed.server !== "sdable" || parsed.tool !== expectedTool) return null;
      return object(parsed.arguments);
    }
    return parsed;
  } catch { return null; }
}

function receipt(part: SessionMessagePart): ObjectValue | null {
  if (part.kind !== "toolCall" || part.status !== "complete" || part.resultTruncated || !part.result) return null;
  return object(sdableToolResult(part.result));
}

export function subagentDelegationCalls(
  parentSessionId: string,
  sessions: AgentSession[],
  events: SessionEvent[],
): SubagentDelegationPlacement[] {
  if (!nonEmptyString(parentSessionId)) return [];
  const childCount = new Map<string, number>();
  for (const session of sessions) {
    if (session.parentSessionId === parentSessionId && session.trigger !== "evidenceReview") {
      childCount.set(session.id, (childCount.get(session.id) ?? 0) + 1);
    }
  }

  const candidates: SubagentDelegationPlacement[] = [];
  for (const event of events) {
    if (event.kind !== "assistantMessage") continue;
    for (const part of event.parts) {
      const createInput = toolInput(part, "sdable_create_subagent");
      const followupInput = createInput ? null : toolInput(part, "sdable_followup_subagent");
      const input = createInput ?? followupInput;
      if (!input) continue;
      const kind = createInput ? "create" : "followup";
      const task = createInput ? input.task : input.message;
      if (!nonEmptyString(task)) continue;
      const result = receipt(part);
      if (!result || result.accepted !== true || !nonEmptyString(result.sessionId) || !nonEmptyString(result.turnId)) continue;
      const sessionId = result.sessionId;
      const turnId = result.turnId;
      if (childCount.get(sessionId) !== 1) continue;
      const child = sessions.find(session => session.id === sessionId && session.parentSessionId === parentSessionId
        && session.trigger !== "evidenceReview");
      if (!child || (kind === "followup" && input.sessionId !== sessionId)) continue;
      if (events.filter(candidate => candidate.eventId === event.eventId).length !== 1
        || event.parts.filter(candidate => candidate.id === part.id).length !== 1) continue;
      candidates.push({
        id: JSON.stringify([sessionId, turnId]),
        anchor: { assistantEventId: event.eventId, afterPartId: part.id },
        sessionId,
        turnId,
        task,
        kind,
      });
    }
  }

  return candidates;
}

export function subagentDelegationState(
  parentSessionId: string,
  placement: Pick<SubagentDelegationPlacement, "sessionId" | "turnId">,
  turns: AgentTurn[],
  governanceEvents: SessionEvent[],
): SubagentDelegationState {
  if (!nonEmptyString(parentSessionId) || !nonEmptyString(placement.sessionId) || !nonEmptyString(placement.turnId)) return emptyState();
  const matches = turns.filter(turn => turn.sessionId === placement.sessionId && turn.id === placement.turnId);
  if (matches.length === 1) {
    const turn = matches[0]!;
    return { status: turn.status, outcome: turn.outcome, error: turn.error };
  }
  if (matches.length > 1) return emptyState();

  const seen = new Set<string>();
  const facts = governanceEvents.flatMap(event => {
    const key = governanceDisplayKey(event);
    if (seen.has(key)) return [];
    seen.add(key);
    const fact = delegatedCoordinationFact(event);
    const result = fact && "result" in fact.kind ? fact.kind.result : null;
    if (!fact || !result || fact.sourceSessionId !== placement.sessionId || fact.targetSessionId !== parentSessionId
      || fact.sourceTurnId !== placement.turnId || result.child_turn_id !== placement.turnId
      ) return [];
    return [result];
  });
  if (facts.length !== 1) return emptyState();
  const result = facts[0]!;
  const supported = ["starting", "running", "cancelling", "completed", "failed", "interrupted"];
  const status = result.status && supported.includes(result.status) ? result.status as AgentTurnStatus : null;
  return { status, outcome: status === "failed" ? "failed" : status === "interrupted" ? "unknown" : null,
    error: result.error };
}

export function subagentResultFacts(parentSessionId: string, sessions: readonly AgentSession[], events: readonly SessionEvent[]) {
  const seen = new Set<string>();
  const facts = events.flatMap(event => {
    const key = governanceDisplayKey(event);
    if (seen.has(key)) return [];
    seen.add(key);
    const fact = delegatedCoordinationFact(event);
    const result = fact && "result" in fact.kind ? fact.kind.result : null;
    if (!fact || !result || fact.targetSessionId !== parentSessionId
      || result.child_turn_id !== fact.sourceTurnId
      || sessions.filter(session => session.id === fact.sourceSessionId && session.parentSessionId === parentSessionId && session.trigger !== "evidenceReview").length !== 1) return [];
    const id = JSON.stringify([fact.sourceSessionId, fact.sourceTurnId]);
    return [{ id, displayKey: key, sessionId: fact.sourceSessionId, turnId: fact.sourceTurnId, error: nonEmptyString(result.error) ? result.error : null,
      status: typeof result.status === "string" ? result.status : null }];
  });
  return facts.map(fact => facts.filter(item => item.id === fact.id).length === 1 ? fact : { ...fact, id: `${fact.id}:${fact.displayKey}`, status: null });
}

export function directDelegatedSessions(parentSessionId: string | null, sessions: readonly AgentSession[]) {
  return parentSessionId ? sessions.filter(session => session.parentSessionId === parentSessionId && session.trigger !== "evidenceReview") : [];
}

export function relatedSubagentSessions(parent: AgentSession | null, sessions: AgentSession[]) {
  if (!parent || parent.status === "archived") return [];
  const unique = new Map<string, AgentSession>();
  for (const child of directDelegatedSessions(parent.id, sessions)) {
    if (child.projectId !== parent.projectId || child.status === "archived") continue;
    const prior = unique.get(child.id);
    if (!prior || child.revision > prior.revision) unique.set(child.id, child);
  }
  return [...unique.values()].sort((a, b) => {
    return (a.delegatedOrder ?? Number.MAX_SAFE_INTEGER)
      - (b.delegatedOrder ?? Number.MAX_SAFE_INTEGER) || a.id.localeCompare(b.id);
  });
}

export type SubagentTaskRecord = {
  id: string;
  sessionId: string;
  turnId: string;
  calls: SubagentDelegationPlacement[];
  state: SubagentDelegationState;
  diagnostics: string[];
  stopRequested: boolean;
};

export function subagentStopRequests(parentSessionId: string, childIds: readonly string[], events: SessionEvent[]) {
  return events.flatMap(event => {
    const fact = delegatedCoordinationFact(event);
    return fact && "stopRequested" in fact.kind && fact.sourceSessionId === parentSessionId && childIds.includes(fact.targetSessionId)
      ? [{ sessionId: fact.targetSessionId, turnId: fact.kind.stopRequested.target_turn_id }] : [];
  });
}

export function subagentTaskRecords(parentSessionId: string, sessions: AgentSession[], events: SessionEvent[],
  governanceEvents: SessionEvent[], turns: AgentTurn[]): SubagentTaskRecord[] {
  const records = new Map<string, SubagentTaskRecord>();
  const ensure = (sessionId: string, turnId: string) => {
    const id = JSON.stringify([sessionId, turnId]);
    if (!records.has(id)) records.set(id, { id, sessionId, turnId, calls: [], state: emptyState(), diagnostics: [], stopRequested: false });
    return records.get(id)!;
  };
  const calls = subagentDelegationCalls(parentSessionId, sessions, events);
  for (const call of calls) {
    const record = ensure(call.sessionId, call.turnId);
    if (!record.calls.some(prior => JSON.stringify(prior) === JSON.stringify(call))) record.calls.push(call);
  }
  for (const fact of subagentResultFacts(parentSessionId, sessions, governanceEvents)) {
    const record = ensure(fact.sessionId, fact.turnId);
    if (fact.error && !record.diagnostics.includes(fact.error)) record.diagnostics.push(fact.error);
  }
  const childIds = new Set(directDelegatedSessions(parentSessionId, sessions).map(child => child.id));
  for (const request of subagentStopRequests(parentSessionId, [...childIds], governanceEvents)) {
    if (request.turnId) ensure(request.sessionId, request.turnId).stopRequested = true;
  }
  for (const turn of [...turns].sort((a, b) => a.startedAtMs - b.startedAtMs || a.id.localeCompare(b.id))) {
    if (childIds.has(turn.sessionId)) ensure(turn.sessionId, turn.id);
  }
  for (const record of records.values()) {
    record.state = subagentDelegationState(parentSessionId, record, turns, governanceEvents);
  }
  return [...records.values()];
}
