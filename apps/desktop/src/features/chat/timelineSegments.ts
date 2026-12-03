import type { SessionEvent, SessionMessagePart, SteeringBoundary } from "../../types/session";
import type { TimelineEvent } from "./interactionTimeline.ts";
import { partBoundary, selectContentRange } from "./textBoundaries.ts";

export type TimelineCut = {
  parts: SteeringBoundary["parts"];
  events: TimelineEvent[];
  afterKey: string;
  steering: boolean;
  isolateProcess?: boolean;
  segmentId?: string;
};

function steeringPrefix(target: SessionEvent, boundary: SteeringBoundary): SteeringBoundary["parts"] | null {
  if (!Array.isArray(boundary.parts) || boundary.parts.length > target.parts.length
    || !target.parts.length && Boolean(target.content)
    || new Set(target.parts.map(part => part.id)).size !== target.parts.length) return null;

  const first = boundary.parts[0];
  const start = first ? target.parts.findIndex(part => part.id === first.partId) : 0;
  if (start < 0 || start + boundary.parts.length > target.parts.length) return null;
  const prefix = target.parts.slice(0, start);
  const turn = target.parts[start]?.providerTurnId;
  if (prefix.length && (target.partWindow || !turn || prefix.some(part => !part.providerTurnId || part.providerTurnId === turn))) return null;
  const valid = boundary.parts.every((observed, index) => {
    const part = target.parts[start + index]!;
    const offset = observed.textOffsetUtf16;
    if (part.id !== observed.partId || !Number.isInteger(offset) || offset < 0) return false;
    if (part.kind !== "text" && part.kind !== "reasoning") return true;
    if (typeof part.text !== "string") return false;
    if (offset > part.text.length) return Boolean(part.displayRanges?.text
      && offset <= part.displayRanges.text.totalBytes);
    const before = part.text.charCodeAt(offset - 1);
    const after = part.text.charCodeAt(offset);
    return !(before >= 0xd800 && before <= 0xdbff && after >= 0xdc00 && after <= 0xdfff);
  });
  if (!valid) return null;
  return start === 0 ? boundary.parts
    : [...prefix.map(partBoundary), ...boundary.parts];
}

function provisionalSteering(event: TimelineEvent | undefined): number {
  return Number(Boolean(event?.presentationProvisionalSteering));
}

export function steeringCuts(target: SessionEvent, events: TimelineEvent[]): TimelineCut[] {
  const cuts: TimelineCut[] = [];
  const seen = new Set<string>();
  for (const event of [...events].sort((a, b) => provisionalSteering(a) - provisionalSteering(b) || a.sequence - b.sequence)) {
    const boundary = event.steeringBoundary;
    if (event.kind !== "userMessage" || !boundary || boundary.userEventId !== event.eventId
      || boundary.assistantEventId !== target.eventId || seen.has(event.eventId)) continue;
    const parts = steeringPrefix(target, boundary);
    if (!parts) continue;
    const previous = cuts.at(-1);
    if (!event.presentationProvisionalSteering && previous && (previous.parts.length > parts.length || previous.parts.some((part, index) =>
      (target.parts[index]?.kind === "text" || target.parts[index]?.kind === "reasoning")
        && part.textOffsetUtf16 > parts[index]!.textOffsetUtf16))) continue;
    cuts.push({ parts, events: [event], afterKey: `steering:${event.eventId}`, steering: true });
    seen.add(event.eventId);
  }
  return cuts;
}

export function splitTimelineEvent(event: SessionEvent, cuts: TimelineCut[]): TimelineEvent[] {
  const lastOffset = (cut: TimelineCut) => {
    const last = event.parts[cut.parts.length - 1];
    return last?.kind === "text" || last?.kind === "reasoning" ? cut.parts.at(-1)?.textOffsetUtf16 ?? 0 : 0;
  };
  const ordered = [...cuts].sort((a, b) => a.parts.length - b.parts.length
    || lastOffset(a) - lastOffset(b)
    || provisionalSteering(a.events[0]) - provisionalSteering(b.events[0])
    || (a.events[0]?.sequence ?? 0) - (b.events[0]?.sequence ?? 0));
  const hardBoundary = ordered.some(cut => cut.steering || cut.isolateProcess);
  const pieces: TimelineEvent[] = [];
  let previous: SteeringBoundary["parts"] = [];
  const consumedWhole = new Set<string>();
  let startsAfter: string | null = null;
  let region = `${event.eventId}:region:start`;
  const finalLimit = event.parts.map(partBoundary);
  const flush = (limit: SteeringBoundary["parts"], bounded: boolean, endsAfterPartId?: string, segmentId?: string) => {
    const chunk: SessionMessagePart[] = [];
    for (let index = 0; index < limit.length; index++) {
      const part = event.parts[index]!;
      const seen = previous[index];
      if (consumedWhole.has(part.id)) continue;
      if (part.kind !== "text" && part.kind !== "reasoning") {
        if (!seen) chunk.push(part);
        continue;
      }
      if (typeof part.text !== "string" || !hardBoundary && part.text.length === 0) {
        if (!seen) chunk.push(part);
        continue;
      }
      const start = seen?.textOffsetUtf16 ?? 0;
      const end = limit[index]!.textOffsetUtf16;
      const whole = !bounded;
      if (whole) consumedWhole.add(part.id);
      if (end <= start && !(whole && part.displayRanges?.text)) continue;
      const text = part.text.slice(start, end);
      const slice = { ...part, text, ...(start > 0 ? { presentationTextStart: start } : {}) };
      const range = part.displayRanges?.text;
      if (range && start === 0 && whole) chunk.push(part);
      else if (range) chunk.push({ ...slice, displayRanges: { ...part.displayRanges,
        text: selectContentRange(range, part.text, { startUtf16: start, ...(whole ? {} : { endUtf16: end }) }) } });
      else if (text) chunk.push(start === 0 && end === part.text.length ? part : slice);
    }
    if (chunk.length) pieces.push({ ...event,
      eventId: segmentId ?? (startsAfter === null ? event.eventId : `${event.eventId}:after:${startsAfter}`),
      presentationOwnerEventId: event.eventId, presentationLastSegment: false,
      ...(endsAfterPartId === undefined ? {} : { presentationEndsAfterPartId: endsAfterPartId }),
      ...(hardBoundary ? { presentationRegionId: region } : {}),
      parts: chunk, content: chunk.filter(part => part.kind === "text").map(part => part.text).join(""),
    });
    previous = limit;
  };
  for (let index = 0; index < ordered.length; index++) {
    const cut = ordered[index]!;
    const nextSteering = !cut.steering && ordered.slice(index + 1).find(item => item.steering);
    const limit = nextSteering ? cut.parts.map((part, index) =>
      nextSteering.parts[index] ?? part) : cut.parts;
    flush(limit, cut.steering || Boolean(nextSteering), cut.steering ? undefined : cut.afterKey, cut.segmentId);
    pieces.push(...cut.events);
    startsAfter = cut.afterKey;
    if (cut.steering || cut.isolateProcess) region = `${event.eventId}:region:${cut.steering ? cut.events[0]!.eventId : cut.afterKey}`;
  }
  flush(finalLimit, false);
  const assistants = pieces.filter(piece => piece.kind === "assistantMessage");
  return pieces.map(piece => piece.kind === "assistantMessage" ? { ...piece,
    presentationFirstSegment: piece === assistants[0], presentationLastSegment: piece === assistants.at(-1),
  } : piece);
}
