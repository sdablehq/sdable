import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentTurn, SessionEvent, SessionProviderTurn } from "../../types/session";
import { primeMessageParts } from "../projects/history/projectionIndex";
import { truncateDisplayArray, updateDisplayArray } from "../projects/history/persistentDisplayArray";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { settledTurnSeconds, turnStartedAtMs, runningTurnStartMs, nativeTurnCuts, nativeTurnForSegment, turnTimeForSegment } from "./turnTimePresentation";
import { projectMessageTurnFooter } from "./messageTurnPresentation";
import { splitTimelineEvent } from "./timelineSegments";
import { SessionPresentationIndex, type SessionPresentationInputs } from "./presentation/sessionIndex";

const native = (providerTurnId: string, overrides: Partial<SessionProviderTurn> = {}): SessionProviderTurn => ({
  providerTurnId, startedAtMs: 1_000, completedAtMs: 8_000, durationMs: 5_000, ...overrides,
});
const core = { phase: "terminal", startedAtMs: 0, finishedAtMs: 999_000 } as AgentTurn;
const part = (id: string, providerTurnId: string | null) => messagePartFixture({ id, kind: "text", status: "complete", providerTurnId, text: id });
const event = (id: string): SessionEvent => ({ eventId: id, sequence: 1, kind: "assistantMessage", content: "",
  parts: [part("a", "n1"), part("b", "n2")], providerTurns: [native("n1"), native("n2", { durationMs: 9_000 })] });
const inputs = (events: SessionEvent[]): SessionPresentationInputs => ({ scope: "native", sessionId: "session", events,
  governanceEvents: [], turns: [], turn: null, adapter: "codex", runningEventId: null, requests: [],
  boundaries: [], revisionAnchors: [], insertions: [], actionExecutions: [] });

test("原生整体用时没有轮次身份时仅展示一次，不补造时间或分段身份", () => {
  const source: SessionEvent = { ...event("duration"), parts: [part("a", null), part("b", null)],
    providerTurns: [], providerDurationMs: 4200 };
  const pieces = splitTimelineEvent(source, [{ afterKey: "a", steering: false, events: [],
    parts: [{ partId: "a", textOffsetUtf16: 1 }] }]);
  assert.deepEqual(pieces.map(piece => turnTimeForSegment(source, piece, pieces).promptSeconds), [null, 4.2]);
  assert.ok(pieces.every(piece => nativeTurnForSegment(source, piece, pieces).native === null));
  assert.equal(projectMessageTurnFooter(core).finishedAtMs, null);
  const { providerDurationMs: _providerDurationMs, ...withoutDuration } = source;
  assert.equal(turnTimeForSegment(withoutDuration, pieces[1]!, pieces).promptSeconds, null);
  assert.equal(turnTimeForSegment({ ...source, providerTurns: [native("other")] }, pieces[1]!, pieces).promptSeconds, null);
});

test("原生耗时优先，缺失时只用原生起止，不使用Core时间", () => {
  assert.equal(settledTurnSeconds(native("n")), 5);
  assert.equal(settledTurnSeconds(native("n", { durationMs: null })), 7);
  assert.equal(settledTurnSeconds(native("n", { startedAtMs: null, completedAtMs: null })), 5);
  for (const durationMs of [-1, NaN, Infinity]) assert.equal(settledTurnSeconds(native("n", { durationMs })), null);
  for (const completedAtMs of [null, 999, NaN, Infinity]) {
    assert.equal(settledTurnSeconds(native("n", { durationMs: null, completedAtMs })), null);
  }
  assert.equal(turnStartedAtMs(native("n", { startedAtMs: null })), null);
  assert.equal(settledTurnSeconds(undefined), null);
});

test("运行起点优先本轮原生时刻，缺失时使用同轮Core接纳时刻", () => {
  const source = event("answer");
  const turn = { ...core, sessionId: "session", eventId: "answer", phase: "streaming", startedAtMs: 2_000 } as AgentTurn;
  assert.equal(runningTurnStartMs("session", turn, source, native("n", { startedAtMs: 1_000 })), 1_000);
  assert.equal(runningTurnStartMs("session", turn, source, native("n", { startedAtMs: null })), 2_000);
  assert.equal(runningTurnStartMs("session", turn, source, native("n", { startedAtMs: Number.NaN })), 2_000);
  assert.equal(runningTurnStartMs("session", turn, undefined, null), 2_000);
  assert.equal(runningTurnStartMs("session", turn, { ...source, eventId: "other" }, null), null);
  assert.equal(runningTurnStartMs("session", turn, { ...source, kind: "userMessage" }, null), null);
  assert.equal(runningTurnStartMs("another-session", turn, source, null), null);
  assert.equal(runningTurnStartMs("session", { ...turn, startedAtMs: Number.NaN }, source, null), null);
  assert.equal(runningTurnStartMs("session", null, source, native("n", { startedAtMs: null })), null);
});

test("复制资格仅由Core终态决定，完成时刻只来自关联原生轮", () => {
  assert.deepEqual(projectMessageTurnFooter(core), { canCopy: true, finishedAtMs: null });
  assert.deepEqual(projectMessageTurnFooter(undefined, native("n")), { canCopy: false, finishedAtMs: null });
  assert.deepEqual(projectMessageTurnFooter({ ...core, phase: "streaming" }, native("n")), { canCopy: false, finishedAtMs: null });
  for (const outcome of ["completed", "failed", "interrupted", "unknown"] as const) {
    assert.deepEqual(projectMessageTurnFooter({ ...core, outcome }, native("n")), { canCopy: true, finishedAtMs: 8_000 });
  }
  assert.equal(projectMessageTurnFooter(core, native("n", { startedAtMs: null })).finishedAtMs, 8_000);
  assert.equal(projectMessageTurnFooter(core, native("n", { completedAtMs: 9e15 })).finishedAtMs, null);
});

test("同一业务prompt的原生轮按Part身份分段，额外切分不复制同轮时间", () => {
  const source = event("answer");
  source.parts = [part("a", "n1"), part("a2", "n1"), part("b", "n2")];
  const cuts = nativeTurnCuts(source);
  const pieces = splitTimelineEvent(source, [...cuts, { afterKey: "a", steering: false, events: [],
    parts: [{ partId: "a", textOffsetUtf16: 1 }] }]);
  const timings = pieces.map(piece => nativeTurnForSegment(source, piece, pieces));
  assert.deepEqual(timings.map(value => value.native?.providerTurnId), ["n1", "n1", "n2"]);
  assert.deepEqual(timings.map(value => value.first), [true, false, true]);
  assert.deepEqual(timings.map(value => value.last), [false, true, true]);
  assert.deepEqual(timings.filter(value => value.first).map(value => settledTurnSeconds(value.native)), [5, 9]);
});

test("持久 Parts 的原生轮边界随跨叶追加、替换和截短更新", () => {
  const source = event("answer");
  const parts = Array.from({ length: 32 }, (_, index) => part(`p${index}`, "n1"));
  primeMessageParts(parts);
  assert.deepEqual(nativeTurnCuts({ ...source, parts }), []);
  const appended = updateDisplayArray(parts, 32, part("tail", "n2"), 33);
  assert.deepEqual(nativeTurnCuts({ ...source, parts: appended }).map(cut => cut.afterKey), ["p31"]);
  const replaced = updateDisplayArray(appended, 32, part("tail", "n1"));
  assert.deepEqual(nativeTurnCuts({ ...source, parts: replaced }), []);
  const truncated = truncateDisplayArray(appended, 32);
  assert.deepEqual(nativeTurnCuts({ ...source, parts: truncated }), []);
});

test("部分页与未知身份保留原事实，不借用未加载轮或最后一轮时间", () => {
  const source = event("answer");
  source.parts = [part("unknown", null), part("b", "n2")];
  source.partWindow = { eventId: source.eventId, start: 4, total: 6 };
  const pieces = splitTimelineEvent(source, nativeTurnCuts(source));
  assert.equal(nativeTurnForSegment(source, pieces[0]!, pieces).native, null);
  assert.equal(nativeTurnForSegment(source, pieces[1]!, pieces).native?.providerTurnId, "n2");
  const { providerTurns: _providerTurns, ...withoutTime } = source;
  assert.equal(nativeTurnForSegment(withoutTime, pieces[1]!, pieces).native, null);
  assert.equal(nativeTurnForSegment({ ...source, providerTurns: [native("n2"), native("n2")] }, pieces[1]!, pieces).native, null);
});

test("历史重载、追加新业务轮与补页均保留每个原生轮边界", () => {
  const first = event("first"), second = { ...event("second"), sequence: 2 };
  const index = new SessionPresentationIndex(() => undefined);
  index.update(inputs([first]));
  const firstIds = index.segmentsForOwner("first").map(segment => segment.eventId);
  assert.equal(firstIds.length, 2);
  index.update(inputs([first, second]));
  assert.deepEqual(index.segmentsForOwner("first").map(segment => segment.eventId), firstIds);
  assert.equal(index.segmentsForOwner("second").length, 2);
  const reloaded = new SessionPresentationIndex(() => undefined).update(inputs([first, second]));
  assert.deepEqual(reloaded.events.map(segment => segment.eventId), index.events.map(segment => segment.eventId));
  const partial = new SessionPresentationIndex(() => undefined).update(inputs([second]));
  partial.update(inputs([first, second]));
  assert.deepEqual(partial.events.map(segment => segment.eventId), reloaded.events.map(segment => segment.eventId));
});

test("只有原生时间更新也刷新缓存，不回读正文且不改变消息身份", () => {
  const source = event("answer");
  const index = new SessionPresentationIndex(value => value);
  index.update(inputs([source]));
  const ids = index.events.map(segment => segment.eventId);
  const changed = { ...source, providerTurns: [native("n1", { durationMs: 6_000 }), native("n2")] };
  index.update(inputs([changed]));
  assert.deepEqual(index.events.map(segment => segment.eventId), ids);
  const first = index.events[0]!;
  assert.equal(settledTurnSeconds(nativeTurnForSegment(index.sourceEvent("answer"), first, index.segmentsForOwner("answer")).native), 6);
});
