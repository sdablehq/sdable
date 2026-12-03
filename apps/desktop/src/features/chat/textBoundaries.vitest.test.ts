import { expect, test } from "vitest";
import { partBoundary } from "./textBoundaries.ts";
import { steeringCuts, splitTimelineEvent } from "./timelineSegments.ts";
import type { SessionEvent, SessionMessagePart } from "../../types/session";

const output = (part: SessionMessagePart) => ({ eventId: "a", sequence: 1, kind: "assistantMessage", content: "", parts: [part] }) as SessionEvent;
const steering = (offset: number) => ({ eventId: "S", sequence: 2, kind: "userMessage", content: "S", parts: [],
  steeringBoundary: { userEventId: "S", assistantEventId: "a", parts: [{ partId: "p", textOffsetUtf16: offset }] } }) as SessionEvent;

test("sequential text keeps the published prefix through append, category and completion", () => {
  const before = { id: "p", kind: "reasoning", text: "One🌿\n\nTwo", status: "running" } as SessionMessagePart;
  const cut = steering(partBoundary(before).textOffsetUtf16);
  for (const status of ["running", "complete", "incomplete"] as const) {
    const event = output({ ...before, status, activityKind: "reasoningSummary", text: before.text + " appended😀" });
    expect(splitTimelineEvent(event, steeringCuts(event, [cut])).map(event => event.kind === "assistantMessage" ? event.parts[0]?.text : event.content))
      .toEqual([before.text, "S", " appended😀"]);
  }
});

test.each([1, 33000])("bounded original text retains Steering at %s without giving slices whole-value tails", offset => {
  const part = { id: "p", kind: "reasoning", text: "A".repeat(32768), activityKind: "reasoningSummary",
    displayRanges: { text: { eventId: "a", partId: "p", field: "text", inlineBytes: 32768, totalBytes: 34000,
      historySnapshotGeneration: 1, revision: 1, upstreamTruncated: false } } } as SessionMessagePart;
  const event = output(part);
  const cuts = steeringCuts(event, [steering(offset)]);
  expect(cuts).toHaveLength(1);
  const parts = splitTimelineEvent(event, cuts).filter(event => event.kind === "assistantMessage").flatMap(event => event.parts);
  expect(parts.map(part => part.displayRanges?.text?.selection)).toEqual([
    { startUtf16: 0, endUtf16: offset }, { startUtf16: offset },
  ]);
  const full = "A".repeat(34000);
  expect(parts.map(part => { const span = part.displayRanges!.text!.selection!; return full.slice(span.startUtf16, span.endUtf16); }).join(""))
    .toBe(full);
});
