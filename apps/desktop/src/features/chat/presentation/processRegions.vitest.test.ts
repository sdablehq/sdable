import assert from "node:assert/strict";
import { test } from "vitest";
import type { SessionEvent, SessionMessagePart } from "../../../types/session";
import { agentTurnFixture, messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";
import { SessionPresentationIndex, type SessionPresentationInputs } from "./sessionIndex";
import { splitTimelineEvent } from "../timelineSegments";
import { projectEvent } from "./projectEvent";
import { projectSegment } from "./projectSegment";
import { processRegion } from "./processRegion";

const text = (id: string, messagePhase: "commentary" | "finalAnswer") => messagePartFixture({ id, kind: "text", text: id, messagePhase, status: "complete" });
const summary = messagePartFixture({ id: "summary", kind: "reasoning", text: "A", activityKind: "reasoningSummary", status: "running" });
const event = (parts: SessionMessagePart[]): SessionEvent => ({ eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts });
const current = agentTurnFixture({ id: "core", sessionId: "session", eventId: "answer", phase: "streaming", status: "running" });
const inputs = (events: SessionEvent[], extra: Partial<SessionPresentationInputs> = {}): SessionPresentationInputs => ({
  scope: "scope", sessionId: "session", events, turns: [], turn: current, adapter: "custom:any", runningEventId: "answer",
  governanceEvents: [], requests: [], boundaries: [], revisionAnchors: [], insertions: [], actionExecutions: [], ...extra,
});

test("普通只读分段的过程留在原段，首个输出控制同区全部成员且摘要不搬移", () => {
  const source = event([text("before", "commentary"), summary, text("after", "commentary"), text("final", "finalAnswer")]);
  const segments = splitTimelineEvent(source, [{ afterKey: "summary", steering: false, events: [],
    parts: [{ partId: "before", textOffsetUtf16: "before".length }, { partId: "summary", textOffsetUtf16: 1 }],
  }]);
  assert.equal(segments.length, 2);
  const whole = projectEvent(source, current, "custom:any");
  const projections = new Map(segments.map(segment => [segment.eventId, projectSegment(segment, whole)]));
  const shape = (id: string) => projections.get(id)!.groups.map(group => group.kind === "agentActivity" ? group.id : group.part.id);
  assert.deepEqual(shape(segments[0]!.eventId), ["before", "activity:summary"]);
  assert.deepEqual(shape(segments[1]!.eventId), ["after", "final"]);
  assert.deepEqual([...projections.get(segments[0]!.eventId)!.processIds], ["activity:summary"]);
  assert.deepEqual([...projections.get(segments[1]!.eventId)!.processIds], []);
  const regions = segments.map(segment => processRegion(segment, "answer", segments, id => projections.get(id)));
  assert.deepEqual(regions.map(region => region.first), [true, false]);
  assert.deepEqual(regions.map(region => [...region.ids]), [["activity:summary"], ["activity:summary"]]);
});

test("Steering后的final不让前区取得折叠资格，类别晚到和状态完成不扩大前缀", () => {
  const before = text("before", "commentary");
  const steering: SessionEvent = { eventId: "S", sequence: 2, kind: "userMessage", content: "S", parts: [],
    steeringBoundary: { assistantEventId: "answer", userEventId: "S", parts: [
      { partId: "before", textOffsetUtf16: before.text!.length }, { partId: "summary", textOffsetUtf16: 1 },
    ] } };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  for (const activityKind of [null, "reasoningSummary"] as const) {
    for (const status of ["running", "complete"] as const) {
      index.update(inputs([event([before, { ...summary, text: "AB", activityKind, status }, text("after", "commentary"), text("final", "finalAnswer")]), steering]));
      const segments = index.segmentsForOwner("answer").filter(segment => segment.kind === "assistantMessage");
      assert.deepEqual(segments.map(segment => segment.parts.find(part => part.id === "summary")?.text), ["A", "B"]);
      assert.deepEqual([...index.projection(segments[0]!.eventId)!.processIds], []);
      assert.ok(index.projection(segments[1]!.eventId)!.processIds.has("activity:summary"));
      assert.equal(index.events.findIndex(item => item.eventId === "S"), 1);
    }
  }
});
