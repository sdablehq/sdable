import { partBoundary } from "./textBoundaries.ts";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import { splitTimelineEvent, type TimelineCut, steeringCuts } from "./timelineSegments.ts";
import { conflictingGovernanceIdentity, isInteractionResponseEvent, necessaryGovernanceEvents } from "./governancePresentation.ts";
import { nativeTurnCuts } from "./turnTimePresentation.ts";
export { isInteractionResponseEvent } from "./governancePresentation.ts";

export type MessageAnchor = { assistantEventId: string; afterPartId: string; isolateProcess?: boolean };

export function definitionRevisionAnchor(request: AgentInteractionRequest, sessionId: string | undefined, messages: SessionEvent[], turns: AgentTurn[]): MessageAnchor | null {
  if (request.payload.kind !== "definitionRevision" || !request.definitionProposal) return null;
  return interactionSourceAnchor(request, sessionId, messages, turns);
}

export function interactionSourceAnchor(request: AgentInteractionRequest, sessionId: string | undefined, messages: SessionEvent[], turns: readonly AgentTurn[]): MessageAnchor | null {
  if (!sessionId || request.sessionId !== sessionId) return null;
  const anchor = request.sourceAnchor;
  if (!anchor) return null;
  const origins = turns.filter(turn => turn.id === request.turnId && turn.sessionId === sessionId);
  if (origins.length !== 1 || origins[0]!.eventId !== anchor.assistantEventId) return null;
  const message = uniqueMessage(messages, anchor.assistantEventId, "assistantMessage");
  return message && hasUniquePart(message, anchor.afterPartId) ? anchor : null;
}

function revisionDisplayPart(part: SessionMessagePart): SessionMessagePart {
  const displayed = { ...part, text: "", arguments: null, result: null, toolData: null };
  delete displayed.displayRanges;
  return displayed;
}

export function revisionTimelinePresentation(events: TimelineEvent[], anchors: readonly MessageAnchor[]): TimelineEvent[] {
  return events.map(event => {
    const owner = event.presentationOwnerEventId ?? event.eventId;
    const ids = new Set(anchors.filter(anchor => anchor.assistantEventId === owner).map(anchor => anchor.afterPartId));
    if (!event.parts.some(part => ids.has(part.id))) return event;
    return { ...event, parts: event.parts.map(part => ids.has(part.id) ? revisionDisplayPart(part) : part) };
  });
}

export type TimelineEvent = SessionEvent & {
  readonly presentationOwnerEventId?: string;
  readonly presentationProvisionalSteering?: boolean;
  readonly presentationLastSegment?: boolean;
  readonly presentationFirstSegment?: boolean;
  readonly presentationEndsAfterPartId?: string;
  readonly presentationRegionId?: string;
};

export function responseMetadata(event: SessionEvent): object | null {
  const part = event.parts[0];
  if (!isInteractionResponseEvent(event) || event.parts.length !== 1
    || part?.kind !== "text" || part.argumentsTruncated) return null;
  let value: unknown;
  try { value = JSON.parse(part.arguments ?? "null"); }
  catch { return null; }
  return value && typeof value === "object" ? value : null;
}

export function permissionWasCancelled(metadata: object | null): boolean {
  return metadata !== null && "permissionOutcome" in metadata && metadata.permissionOutcome === "cancelled";
}

export function responseAnchor(event: SessionEvent): { assistantEventId: string; afterPartId: string } | null {
  const anchor = responseMetadata(event);
  return anchor && "assistantEventId" in anchor && "afterPartId" in anchor
    && typeof anchor.assistantEventId === "string" && anchor.assistantEventId
    && typeof anchor.afterPartId === "string" && anchor.afterPartId
    ? { assistantEventId: anchor.assistantEventId, afterPartId: anchor.afterPartId } : null;
}

function uniqueMessage(messages: readonly SessionEvent[], eventId: string, kind: SessionEvent["kind"]): SessionEvent | null {
  const matches = messages.filter(message => message.eventId === eventId);
  return matches.length === 1 && matches[0]?.kind === kind ? matches[0] : null;
}

export function verifiedPlanPart(messages: readonly SessionEvent[], anchor: MessageAnchor): boolean {
  const message = uniqueMessage(messages, anchor.assistantEventId, "assistantMessage");
  const parts = message?.parts.filter(part => part.id === anchor.afterPartId);
  return parts?.length === 1 && parts[0]?.kind === "toolCall";
}

function hasUniquePart(message: SessionEvent, partId: string): boolean {
  return message.parts.filter(part => part.id === partId).length === 1;
}

function continuationMessage(sessionId: string, messages: SessionEvent[], request: AgentInteractionRequest, requests: AgentInteractionRequest[], turns: AgentTurn[]): SessionEvent | null {
  const inputId = request.continuation?.turnId;
  if (!inputId || request.sessionId !== sessionId || !request.processed) return null;
  const event = uniqueMessage(messages, "user:" + inputId, "userMessage");
  const admitted = turns.filter(turn => turn.id === inputId);
  if (event?.source !== "sdable" || admitted.length > 1 || admitted.some(turn => turn.sessionId !== sessionId)
    || requests.filter(item => item.sessionId === sessionId && item.continuation?.turnId === inputId).length !== 1) return null;
  return event;
}

export function interactionContinuationIds(sessionId: string | undefined, messages: SessionEvent[], requests: AgentInteractionRequest[], turns: AgentTurn[]): Set<string> {
  const ids = new Set<string>();
  if (!sessionId) return ids;
  for (const request of requests) {
    const turnId = request.continuation?.turnId;
    if (!request.processed || request.sessionId !== sessionId || !turnId || !["questions", "form", "url"].includes(request.payload.kind)) continue;
    const event = continuationMessage(sessionId, messages, request, requests, turns);
    if (event) ids.add(event.eventId);
  }
  return ids;
}

export function interactionPlacements(sessionId: string | undefined, messages: SessionEvent[], records: SessionEvent[], requests: AgentInteractionRequest[], turns: AgentTurn[]) {
  const placements = new Map<string, { requestId: string; response: SessionEvent; at: "origin" | "continuation" | "unplaced"; continuationId: string | null }>();
  if (!sessionId) return placements;
  for (const request of requests) {
    if (!request.processed || request.sessionId !== sessionId || !["questions", "form", "url"].includes(request.payload.kind)
      || !request.historyText || requests.filter(item => item.requestId === request.requestId).length !== 1) continue;
    const responseId = `user-input:${request.requestId}`;
    const found = [...messages, ...records].filter(item => item.eventId === responseId);
    if (!found.length || found.some(item => !isInteractionResponseEvent(item) || item.parts.length !== 1
      || item.parts[0]?.kind !== "text" || item.parts[0].text !== request.historyText
      || item.parts[0].argumentsTruncated || JSON.stringify(item.parts) !== JSON.stringify(found[0]?.parts)
      || item.content !== found[0]?.content)) continue;
    const response = found[0]!;
    const anchor = responseAnchor(response);
    const assistant = anchor && uniqueMessage(messages, anchor.assistantEventId, "assistantMessage");
    const originTurns = turns.filter(item => item.id === request.turnId);
    const origin = assistant && anchor && hasUniquePart(assistant, anchor.afterPartId) && originTurns.length === 1
      && originTurns[0]?.sessionId === sessionId && originTurns[0]?.eventId === anchor.assistantEventId;
    const turnId = request.continuation?.turnId;
    const continuationId = turnId ? `user:${turnId}` : null;
    const validContinuation = continuationMessage(sessionId, messages, request, requests, turns);
    if (origin) placements.set(responseId, { requestId: request.requestId, response, at: "origin", continuationId: validContinuation ? continuationId : null });
    else if (validContinuation) placements.set(responseId, { requestId: request.requestId, response, at: "continuation", continuationId });
    else placements.set(responseId, { requestId: request.requestId, response, at: "unplaced", continuationId: null });
  }
  return placements;
}

export function projectGovernanceTimeline(messages: SessionEvent[], governanceEvents: SessionEvent[]) {
  const presented = [...messages];
  const transcriptResponses = messages.filter(isInteractionResponseEvent);
  const unplaced: SessionEvent[] = [];
  const records = necessaryGovernanceEvents(governanceEvents);
  for (const event of records) {
    if (isInteractionResponseEvent(event)) {
      if (conflictingGovernanceIdentity(event, records)) { unplaced.push(event); continue; }
      const existing = uniqueMessage(presented, event.eventId, "systemNotice");
      if (existing && isInteractionResponseEvent(existing) && existing.content === event.content && JSON.stringify(existing.parts) === JSON.stringify(event.parts)) continue;
      const anchor = responseAnchor(event);
      const assistant = anchor && uniqueMessage(messages, anchor.assistantEventId, "assistantMessage");
      if (assistant && anchor && hasUniquePart(assistant, anchor.afterPartId)
        && !presented.some(message => message.eventId === event.eventId)) {
        presented.push(event);
        continue;
      }
    } else if (event.kind === "humanCommand" && event.source === "sdable") {
      const user = uniqueMessage(messages, event.eventId, "humanCommand");
      if (user?.source === "sdable" && user.content === event.content
        && (event.parts.length === 0 || JSON.stringify(user.parts) === JSON.stringify(event.parts))) continue;
    }
    unplaced.push(event);
  }
  return { events: presented, unplaced, transcriptResponses };
}

export type CutInputs = {
  responseEvents: Map<string, SessionEvent[]>;
  boundaries: Map<string, MessageAnchor[]>;
  steering: Map<string, SessionEvent[]>;
};

function ownerCuts(target: SessionEvent, inputs: CutInputs): TimelineCut[] {
  const cuts: TimelineCut[] = [];
  const owner = target.eventId;
  const cutParts = (afterPartId: string) => target.parts.slice(0, target.parts.findIndex(part => part.id === afterPartId) + 1)
    .map(partBoundary);
  for (const event of inputs.responseEvents.get(owner) ?? []) {
    const anchor = responseAnchor(event);
    if (!anchor || !hasUniquePart(target, anchor.afterPartId)) continue;
    const existing = cuts.find(cut => !cut.steering && cut.afterKey === anchor.afterPartId);
    if (existing) existing.events.push(event);
    else cuts.push({ afterKey: anchor.afterPartId, parts: cutParts(anchor.afterPartId), events: [event], steering: false });
  }
  for (const anchor of inputs.boundaries.get(owner) ?? []) {
    if (!hasUniquePart(target, anchor.afterPartId)) continue;
    const existing = cuts.find(cut => !cut.steering && cut.afterKey === anchor.afterPartId);
    const cut = existing ?? { afterKey: anchor.afterPartId, parts: cutParts(anchor.afterPartId), events: [], steering: false };
    if (anchor.isolateProcess) {
      cut.isolateProcess = true;
      cut.segmentId = `${owner}:through:${anchor.afterPartId}`;
    }
    if (!existing) cuts.push(cut);
  }
  for (const native of nativeTurnCuts(target)) {
    const existing = cuts.find(cut => cut.afterKey === native.afterKey);
    if (existing) existing.isolateProcess = true;
    else cuts.push(native);
  }
  return [...cuts, ...steeringCuts(target, inputs.steering.get(owner) ?? [])];
}

export type InteractionTimelineIndex = {
  readonly events: readonly SessionEvent[];
  timeline: TimelineEvent[];
  readonly assistant: Map<string, SessionEvent>;
  readonly ambiguous: Set<string>;
  readonly cuts: CutInputs;
  readonly inlineIds: Set<string>;
  segmentsByOwner: Map<string, TimelineEvent[]>;
  indexByOwner: Map<string, number>;
  spanEndByOwner: Map<string, number>;
};

export type InteractionMetadata = {
  events: SessionEvent[];
  assistant: Map<string, SessionEvent>;
  ambiguous: Set<string>;
  cuts: CutInputs;
  inlineIds: Set<string>;
};

export function buildInteractionMetadata(events: readonly SessionEvent[],
  boundaries: readonly MessageAnchor[] = [], placements?: ReturnType<typeof interactionPlacements>): InteractionMetadata {
  const visible = events.filter(event => {
    const placement = placements?.get(event.eventId);
    if (placement && placement.at !== "origin") return false;
    if (!isInteractionResponseEvent(event)) return true;
    const anchor = responseAnchor(event);
    const owner = anchor && uniqueMessage(events, anchor.assistantEventId, "assistantMessage");
    return Boolean(owner && anchor && hasUniquePart(owner, anchor.afterPartId));
  });
  const assistant = new Map<string, SessionEvent>();
  const ambiguous = new Set<string>();
  for (const event of visible) if (event.kind === "assistantMessage") {
    if (assistant.has(event.eventId)) ambiguous.add(event.eventId);
    else assistant.set(event.eventId, event);
  }
  const cuts: CutInputs = { responseEvents: new Map(), boundaries: new Map(), steering: new Map() };
  const inlineIds = new Set<string>();
  for (const event of visible) {
    if (event.kind === "userMessage" && event.steeringBoundary) {
      const id = event.steeringBoundary.assistantEventId;
      const candidates = cuts.steering.get(id) ?? [];
      candidates.push(event);
      cuts.steering.set(id, candidates);
    }
    const anchor = responseAnchor(event);
    if (!anchor || ambiguous.has(anchor.assistantEventId)) continue;
    const target = assistant.get(anchor.assistantEventId);
    if (!target || !hasUniquePart(target, anchor.afterPartId)) continue;
    const responseEvents = cuts.responseEvents.get(anchor.assistantEventId) ?? [];
    responseEvents.push(event);
    cuts.responseEvents.set(anchor.assistantEventId, responseEvents);
    inlineIds.add(event.eventId);
  }
  for (const anchor of boundaries) {
    const list = cuts.boundaries.get(anchor.assistantEventId) ?? [];
    list.push(anchor);
    cuts.boundaries.set(anchor.assistantEventId, list);
  }
  for (const [id, candidates] of cuts.steering) {
    if (ambiguous.has(id) || !assistant.has(id)) continue;
    for (const cut of steeringCuts(assistant.get(id)!, candidates)) for (const event of cut.events) inlineIds.add(event.eventId);
  }
  return { events: visible, assistant, ambiguous, cuts, inlineIds };
}

export function buildInteractionTimeline(events: readonly SessionEvent[], boundaries: readonly MessageAnchor[] = [], placements?: ReturnType<typeof interactionPlacements>): InteractionTimelineIndex {
  const metadata = buildInteractionMetadata(events, boundaries, placements);
  const { events: visible, assistant, ambiguous, cuts, inlineIds } = metadata;
  const timeline: TimelineEvent[] = [];
  const segmentsByOwner = new Map<string, TimelineEvent[]>();
  const indexByOwner = new Map<string, number>();
  const spanEndByOwner = new Map<string, number>();
  for (const event of visible) {
    if (inlineIds.has(event.eventId)) continue;
    const target = assistant.get(event.eventId);
    const ownerCutsValue = target && !ambiguous.has(event.eventId) ? ownerCuts(target, cuts) : [];
    const owner = event.eventId;
    const first = timeline.length;
    const segments = ownerCutsValue.length ? splitTimelineEvent(event, ownerCutsValue) : [event as TimelineEvent];
    timeline.push(...segments);
    const own = segments.filter(segment => segment.kind === "assistantMessage"
      && (segment.presentationOwnerEventId ?? segment.eventId) === owner);
    if (own.length) {
      const existing = segmentsByOwner.get(owner);
      if (existing) existing.push(...own);
      else {
        segmentsByOwner.set(owner, own);
        indexByOwner.set(owner, first + segments.indexOf(own[0]!));
        spanEndByOwner.set(owner, first + segments.length);
      }
    }
  }
  return { ...metadata, timeline, segmentsByOwner, indexByOwner, spanEndByOwner };
}

export function interactionTimeline(events: SessionEvent[], boundaries: readonly MessageAnchor[] = [], placements?: ReturnType<typeof interactionPlacements>): TimelineEvent[] {
  return buildInteractionTimeline(events, boundaries, placements).timeline;
}

function applyRevisionAnchors(events: TimelineEvent[], owner: string, anchors: readonly MessageAnchor[]): TimelineEvent[] {
  const ids = new Set(anchors.filter(anchor => anchor.assistantEventId === owner).map(anchor => anchor.afterPartId));
  if (!ids.size) return events;
  return events.map(event => event.parts.some(part => ids.has(part.id))
    ? { ...event, parts: event.parts.map(part => ids.has(part.id) ? revisionDisplayPart(part) : part) }
    : event);
}

export function resegmentOwner(target: SessionEvent, cuts: CutInputs,
  revisionAnchors: readonly MessageAnchor[]): { anchored: TimelineEvent[]; own: TimelineEvent[] } | null {
  if (target.kind !== "assistantMessage") return null;
  const ownerCutsValue = ownerCuts(target, cuts);
  const pieces = ownerCutsValue.length ? splitTimelineEvent(target, ownerCutsValue) : [target as TimelineEvent];
  const anchored = applyRevisionAnchors(pieces, target.eventId, revisionAnchors);
  const own = anchored.filter(segment => segment.kind === "assistantMessage"
    && (segment.presentationOwnerEventId ?? segment.eventId) === target.eventId);
  return { anchored, own };
}
