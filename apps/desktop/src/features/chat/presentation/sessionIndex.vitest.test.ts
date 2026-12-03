import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../../types/session";
import type { ActionExecution } from "../../../types/action";
import { presentationEventsChanges, projectChatMessageUpdate } from "../../projects/chatEventProjection.ts";
import { SessionPresentationIndex, type SessionPresentationInputs } from "./sessionIndex.ts";
import { messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./workMetrics.ts";

const governance: SessionEvent[] = [];
const turns: AgentTurn[] = [];
const requests: readonly never[] = [];
const boundaries: readonly never[] = [];
const revisions: readonly never[] = [];
const insertions: readonly never[] = [];
const executions: readonly never[] = [];

function textPart(id: string, text: string, status: SessionMessagePart["status"] = "complete"): SessionMessagePart {
  return { id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}

function message(id: string, sequence: number, parts: SessionMessagePart[]): SessionEvent {
  return { eventId: id, sequence, kind: "assistantMessage", content: "", parts };
}

function inputs(events: SessionEvent[], overrides: Partial<SessionPresentationInputs> = {}): SessionPresentationInputs {
  return { scope: "session", sessionId: "session", events, governanceEvents: governance, turns, turn: undefined,
    adapter: "standard", runningEventId: events.at(-1)?.eventId ?? null, requests, boundaries, revisionAnchors: revisions,
    insertions, actionExecutions: executions, ...overrides };
}

function appendUpdate(events: SessionEvent[], eventId: string, index: number, part: SessionMessagePart, partCount: number) {
  const previous = events.find(event => event.eventId === eventId)!;
  return projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
    streamSessionId: "session", sessionId: "session", eventId, sequence: previous.sequence,
 revision: (previous.liveRevision ?? 0) + 1,
    partCount, historySnapshotGeneration: 1, parts: [{ index, part, appendText: true }],
  });
}

function groupShape(index: SessionPresentationIndex<unknown>, eventId: string) {
  return index.projection(eventId)?.groups.map(group => group.kind === "agentActivity"
    ? { kind: group.kind, id: group.id, status: group.status, cover: group.cover?.id ?? null,
      genericCover: group.genericCover?.id ?? null, lastTool: group.lastTool?.id ?? null,
      lastReasoning: group.lastReasoning?.id ?? null,
      activeCount: group.activeCount, runningCount: group.runningCount, detailCount: group.detailCount,
      items: group.items.map(item => [item.id, item.status]) }
    : group.kind === "part" ? { kind: group.kind, id: group.part.id, text: group.part.text }
      : { kind: group.kind, id: group.part.id });
}

test("a tail text append updates one message in a long history", () => {
  const history = Array.from({ length: 300 }, (_, index) => message(`m${index}`, index, [textPart(`p${index}`, `text ${index}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history));
  const before = index.events.map(event => event.eventId);
  const stable = history.slice(0, -1).map(event => index.messageById.get(event.eventId));
  const last = history.at(-1)!;
  const update = appendUpdate(history, last.eventId, 0, { ...(last.parts[0] as SessionMessagePart), text: " continued" }, 1);
  assert.equal(update.status, "applied");

  resetPresentationWorkMetrics();
  const updated = index.update(inputs(update.events, { governanceEvents: [...governance] }));
  assert.equal(presentationWorkMetrics.governanceReuses, 1);
  assert.equal(presentationWorkMetrics.timelineReuses, 1);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.ok(presentationWorkMetrics.reconcileVisits <= 1);
  assert.equal(presentationWorkMetrics.conversions, 1);
  assert.deepEqual(updated.events.map(event => event.eventId), before);
  for (let position = 0; position < stable.length; position += 1) {
    assert.equal(updated.messageById.get(stable[position]!.eventId), stable[position]);
  }
  assert.equal((updated.projection(last.eventId)!.groups[0] as { part: SessionMessagePart }).part.text, "text 299 continued");

  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events));
  assert.deepEqual(groupShape(updated, last.eventId), groupShape(fresh, last.eventId));
});

test("per-update projection work does not grow with loaded history", () => {
  const measure = (length: number) => {
    const history = Array.from({ length }, (_, index) => message(`m${index}`, index, [textPart(`p${index}`, `text ${index}`)]));
    const index = new SessionPresentationIndex<unknown>(() => undefined);
    index.update(inputs(history));
    const target = `m${length - 1}`;
    let events = history;
    let text = `text ${length - 1}`;
    const samples: { visits: number; conversions: number; builds: number; groupCopies: number; summaryScans: number }[] = [];
    for (let step = 0; step < 20; step += 1) {
      text += " x";
      const update = appendUpdate(events, target, 0, textPart(`p${length - 1}`, " x"), 1);
      assert.equal(update.status, "applied");
      events = update.events;
      resetPresentationWorkMetrics();
      index.update(inputs(events));
      samples.push({ visits: presentationWorkMetrics.reconcileVisits,
        conversions: presentationWorkMetrics.conversions, builds: presentationWorkMetrics.timelineBuilds,
        groupCopies: presentationWorkMetrics.groupItemsCopied,
        summaryScans: presentationWorkMetrics.summaryScanItems });
    }
    return samples;
  };
  const short = measure(30);
  const long = measure(300);
  assert.deepEqual(short, long);
  assert.ok(short.every(sample => sample.visits <= 1 && sample.conversions === 1 && sample.builds === 0
    && sample.groupCopies === 0 && sample.summaryScans === 0));
});

test("a newly appended message does not force a full rebuild on its next update", () => {
  const base = [message("m0", 0, [textPart("p0", "zero")])];
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(base));
  const added = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, base, {
    streamSessionId: "session", sessionId: "session", eventId: "m1", sequence: 1, revision: 1,
    partCount: 1, historySnapshotGeneration: 1, parts: [{ index: 0, part: textPart("p1", "new", "running"), appendText: false }],
  });
  assert.equal(added.status, "applied");
  index.update(inputs(added.events));
  assert.equal(index.events.at(-1)?.eventId, "m1");

  const next = appendUpdate(added.events, "m1", 0, textPart("p1", " more"), 1);
  assert.equal(next.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(next.events));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal((index.projection("m1")!.groups[0] as { part: SessionMessagePart }).part.text, "new more");
});

test("a frame with two changed messages advances both display entries", () => {
  const first = message("m0", 0, [textPart("p0", "zero")]);
  const second = message("m1", 1, [textPart("p1", "one")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([first, second]));
  const updateA = appendUpdate([first, second], "m0", 0, textPart("p0", " A"), 1);
  assert.equal(updateA.status, "applied");
  const updateB = appendUpdate(updateA.events, "m1", 0, textPart("p1", " B"), 1);
  assert.equal(updateB.status, "applied");
  assert.deepEqual(presentationEventsChanges(updateB.events).map(change => change.eventId).sort(), ["m0", "m1"]);

  resetPresentationWorkMetrics();
  index.update(inputs(updateB.events));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 2);
  assert.equal(presentationWorkMetrics.conversions, 2);
  assert.equal((index.projection("m0")!.groups[0] as { part: SessionMessagePart }).part.text, "zero A");
  assert.equal((index.projection("m1")!.groups[0] as { part: SessionMessagePart }).part.text, "one B");
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(updateB.events));
  for (const id of ["m0", "m1"]) assert.deepEqual(groupShape(index, id), groupShape(fresh, id));
});

test("a 16,000-item activity group updates only its changed tail", () => {
  const parts = Array.from({ length: 16_000 }, (_, position) =>
    messagePartFixture({ id: `tool:${position}`, kind: "toolCall", status: "complete", text: "", toolName: "Read" }));
  const event = message("m0", 0, parts);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event]));
  const group = index.projection("m0")!.groups[0]!;
  assert.equal(group.kind, "agentActivity");
  assert.equal(group.cover?.id, "tool:15999");
  assert.equal(group.activeCount, 0);
  const firstItem = group.items[0];

  const next = messagePartFixture({ id: "tool:16000", kind: "toolCall", status: "running", text: "", toolName: "Read" });
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [event], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 16_001, historySnapshotGeneration: 1, parts: [{ index: 16_000, part: next, appendText: false }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events));
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 1);
  assert.ok(presentationWorkMetrics.reconcileVisits <= 1);
  const updated = index.projection("m0")!.groups[0]!;
  assert.equal(updated.kind, "agentActivity");
  assert.equal(updated.items.length, 16_001);
  assert.equal(updated.items[0], firstItem);
  assert.equal(updated.items.at(-1)?.id, "tool:16000");
  assert.equal(updated.cover?.id, "tool:16000");
  assert.equal(updated.activeCount, 1);
  assert.ok(presentationWorkMetrics.groupItemsCopied > 0 && presentationWorkMetrics.groupItemsCopied <= 128);
  assert.equal(presentationWorkMetrics.summaryScanItems, 0);
});

test("a replaced Part keeps other messages and matches a full projection", () => {
  const history = Array.from({ length: 60 }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, `body ${position}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history));
  const replacement = textPart("p59", "replaced body");
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, history, {
    streamSessionId: "session", sessionId: "session", eventId: "m59", sequence: 59, revision: 1,
    partCount: 1, historySnapshotGeneration: 1, parts: [{ index: 0, part: replacement, appendText: false }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events));
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events));
  assert.deepEqual(groupShape(index, "m59"), groupShape(fresh, "m59"));
  for (let position = 0; position < 59; position += 1) {
    assert.deepEqual(groupShape(index, `m${position}`), groupShape(fresh, `m${position}`));
  }
});

test("incremental activity summaries match the full projection", () => {
  const tool = (id: string, status: SessionMessagePart["status"]) =>
    messagePartFixture({ id, kind: "toolCall", status, text: "", toolName: "Read", arguments: "{}", result: status === "complete" ? "ok" : null });
  const initial = message("m0", 0, [textPart("intro", "intro", "complete"), tool("a", "complete"), tool("b", "running")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([initial]));

  const steps: SessionEvent[] = [initial];
  const apply = (revision: number, partIndex: number, part: SessionMessagePart, appendText: boolean, partCount: number) => {
    const projection = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, steps, {
      streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0,
 revision, partCount, historySnapshotGeneration: 1,
      parts: [{ index: partIndex, part, appendText }],
    });
    assert.equal(projection.status, "applied", `revision ${revision}`);
    steps.splice(0, steps.length, projection.events[0]!);
    index.update(inputs(projection.events));
    const fresh = new SessionPresentationIndex<unknown>(() => undefined);
    fresh.update(inputs(projection.events));
    assert.deepEqual(groupShape(index, "m0"), groupShape(fresh, "m0"), `step ${revision}`);
  };

  apply(1, 3, tool("c", "running"), false, 4);
  apply(2, 2, tool("b", "complete"), false, 4);
  apply(3, 3, { ...tool("c", "complete"), result: "done" }, false, 4);
  apply(4, 4, textPart("outro", "outro", "running"), false, 5);

  let truncated = steps.at(-1)!;
  let projection = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [truncated], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 5,
    partCount: 2, historySnapshotGeneration: 1, parts: [],
  });
  assert.equal(projection.status, "applied");
  truncated = projection.events[0]!;
  index.update(inputs([truncated]));
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([truncated]));
  assert.deepEqual(groupShape(index, "m0"), groupShape(fresh, "m0"));
});

test("an inline interaction response survives a split tail update exactly once", () => {
  const event = message("m0", 0, [textPart("before", "before"), textPart("after", "after")]);
  const response: SessionEvent = { eventId: "user-input:r", sequence: 5, kind: "systemNotice", source: "sdable",
    content: "Answered", parts: [{ ...textPart("response", "Answered"), arguments: JSON.stringify({ assistantEventId: "m0", afterPartId: "after" }) }] };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event, response]));
  assert.deepEqual(index.events.map(item => item.eventId), ["m0", "user-input:r"]);

  const update = appendUpdate([event, response], "m0", 1, textPart("after", " after"), 2);
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events));
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.deepEqual(index.events.map(item => item.eventId), ["m0", "user-input:r"]);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events));
  for (const id of ["m0", "user-input:r"]) assert.deepEqual(groupShape(index, id), groupShape(fresh, id));
});

test("advancing one message keeps revision anchors on unchanged messages", () => {
  const anchoredMessage = message("m0", 0, [textPart("raw", "raw body")]);
  const streaming = message("m1", 1, [textPart("p1", "tail")]);
  const revisionAnchors = [{ assistantEventId: "m0", afterPartId: "raw" }];
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([anchoredMessage, streaming], { revisionAnchors }));
  assert.equal(index.events.find(event => event.eventId === "m0")?.parts[0]?.text, "");
  assert.equal(index.messageById.get("m0")?.parts[0]?.text, "");

  const update = appendUpdate([anchoredMessage, streaming], "m1", 0, textPart("p1", " x"), 1);
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events, { revisionAnchors }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(index.events.find(event => event.eventId === "m0")?.parts[0]?.text, "");
  assert.equal(index.messageById.get("m0")?.parts[0]?.text, "");
  const firstM0 = index.events.find(event => event.eventId === "m0");
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { revisionAnchors }));
  for (const id of ["m0", "m1"]) assert.deepEqual(groupShape(index, id), groupShape(fresh, id));

  const second = appendUpdate(update.events, "m1", 0, textPart("p1", " y"), 1);
  assert.equal(second.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(second.events, { revisionAnchors }));
  assert.equal(presentationWorkMetrics.conversions, 1);
  assert.equal(index.events.find(event => event.eventId === "m0"), firstM0);
  assert.equal(index.messageById.get("m0"), firstM0);
});

test("a truncated message is re-projected without rebuilding other owners", () => {
  const history = Array.from({ length: 20 }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, `body ${position}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history));
  const stable = history.slice(0, -1).map(event => index.messageById.get(event.eventId));
  const truncated = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, history, {
    streamSessionId: "session", sessionId: "session", eventId: "m19", sequence: 19, revision: 1,
    partCount: 0, historySnapshotGeneration: 1, parts: [],
  });
  assert.equal(truncated.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(truncated.events));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 1);
  for (let position = 0; position < stable.length; position += 1) {
    assert.equal(next.messageById.get(history[position]!.eventId), stable[position]);
  }
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(truncated.events));
  assert.deepEqual(groupShape(next, "m19"), groupShape(fresh, "m19"));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
});

test("a replaced Part identity only re-projects its own owner", () => {
  const history = Array.from({ length: 20 }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, `body ${position}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history));
  const stable = history.filter((_, position) => position !== 10).map(event => index.messageById.get(event.eventId));
  const replaced = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, history, {
    streamSessionId: "session", sessionId: "session", eventId: "m10", sequence: 10, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: textPart("p10-replaced", "replaced body"), appendText: false }],
  });
  assert.equal(replaced.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(replaced.events));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 1);
  const stableById = new Map(stable.map((event, position) => [history[position >= 10 ? position + 1 : position]!.eventId, event]));
  for (const [id, event] of stableById) assert.equal(next.messageById.get(id), event);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(replaced.events));
  assert.deepEqual(groupShape(next, "m10"), groupShape(fresh, "m10"));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
});

test("a prepended earlier page keeps every loaded owner's identity", () => {
  const history = Array.from({ length: 20 }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, `body ${position}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history));
  const stable = history.map(event => index.messageById.get(event.eventId));
  const earlier = Array.from({ length: 5 }, (_, position) => message(`m-${5 - position}`, -5 + position,
    [textPart(`p-${5 - position}`, `earlier ${5 - position}`)]));
  resetPresentationWorkMetrics();
  const next = index.update(inputs([...earlier, ...history]));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, earlier.length);
  assert.equal(presentationWorkMetrics.conversions, earlier.length);
  assert.equal(presentationWorkMetrics.reconcileVisits, earlier.length);
  assert.deepEqual(next.events.slice(0, earlier.length).map(event => event.eventId),
    earlier.map(event => event.eventId));
  for (let position = 0; position < history.length; position += 1) {
    assert.equal(next.messageById.get(history[position]!.eventId), stable[position]);
  }
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([...earlier, ...history]));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const event of earlier) assert.deepEqual(groupShape(next, event.eventId), groupShape(fresh, event.eventId));
});

test("a new Steering event re-splits only its target message", () => {
  const first = message("m0", 0, [textPart("before", "before"), textPart("after", "after")]);
  const second = message("m1", 1, [textPart("p1", "other")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([first, second], { runningEventId: "m0" }));
  const stableSecond = index.messageById.get("m1");
  const steering: SessionEvent = { eventId: "steer", sequence: 2, kind: "userMessage", content: "steer",
    parts: [], steeringBoundary: { userEventId: "steer", assistantEventId: "m0",
      parts: [{ partId: "before", textOffsetUtf16: 6 }] } };
  resetPresentationWorkMetrics();
  const next = index.update(inputs([first, second, steering], { runningEventId: "m0" }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 3);
  assert.equal(next.messageById.get("m1"), stableSecond);
  assert.equal(next.events.filter(event => event.eventId === "steer").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([first, second, steering], { runningEventId: "m0" }));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) {
    assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
  }
});

test("a new display boundary re-splits only the anchored owner", () => {
  const first = message("m0", 0, [textPart("before", "before"), textPart("after", "after")]);
  const second = message("m1", 1, [textPart("p1", "other")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([first, second]));
  const stableSecond = index.messageById.get("m1");
  const boundary = [{ assistantEventId: "m0", afterPartId: "before", isolateProcess: true }];
  resetPresentationWorkMetrics();
  const next = index.update(inputs([first, second], { boundaries: boundary }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 2);
  assert.equal(next.messageById.get("m1"), stableSecond);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([first, second], { boundaries: boundary }));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) {
    assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
  }
});

test("a prepended page keeps an inline interaction response inside its owner", () => {
  const earlier = message("earlier", 0, [textPart("a", "before"), textPart("b", "after")]);
  const response: SessionEvent = { eventId: "user-input:earlier", sequence: 1, kind: "systemNotice", source: "sdable",
    content: "answer", parts: [{ ...textPart("answer", "answer"), arguments: JSON.stringify({ assistantEventId: "earlier", afterPartId: "b" }) }] };
  const current = message("m0", 2, [textPart("p0", "current")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([current]));
  const stable = index.messageById.get("m0");
  resetPresentationWorkMetrics();
  const next = index.update(inputs([earlier, response, current]));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 2);
  assert.equal(next.messageById.get("m0"), stable);
  assert.equal(next.events.filter(event => event.eventId === "user-input:earlier").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([earlier, response, current]));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) {
    assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
  }
});

test("an invalid Steering boundary renders once as its own row", () => {
  const target = message("m0", 0, [textPart("p0", "body")]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([target], { runningEventId: "m0" }));
  const steering: SessionEvent = { eventId: "steer", sequence: 1, kind: "userMessage", content: "steer",
    parts: [], steeringBoundary: { userEventId: "steer", assistantEventId: "m0",
      parts: [{ partId: "missing", textOffsetUtf16: 1 }] } };
  resetPresentationWorkMetrics();
  const next = index.update(inputs([target, steering], { runningEventId: "m0" }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(next.events.filter(event => event.eventId === "steer").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([target, steering], { runningEventId: "m0" }));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
});

test("a trailing activity status update applies its summary delta without a full scan", () => {
  const parts = Array.from({ length: 16_000 }, (_, position) => messagePartFixture({
    id: `tool:${position}`, kind: "toolCall", status: position === 15_999 ? "running" : "complete",
    text: "", toolName: "Read", arguments: "{}", result: position === 15_999 ? null : "ok",
  }));
  const event = message("m0", 0, parts);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event], { runningEventId: "m0" }));
  const before = index.projection("m0")!.groups[0]!;
  assert.equal(before.kind, "agentActivity");
  const firstItem = before.items[0];

  const changed = messagePartFixture({ id: "tool:15999", kind: "toolCall", status: "complete",
    text: "", toolName: "Read", arguments: "{}", result: "finished" });
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [event], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 16_000, historySnapshotGeneration: 1,
    parts: [{ index: 15_999, part: changed, appendText: false }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events, { runningEventId: "m0" }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileIncremental, 1);
  assert.equal(presentationWorkMetrics.conversions, 1);
  assert.equal(presentationWorkMetrics.summaryScanItems, 0);
  assert.ok(presentationWorkMetrics.groupItemsCopied > 0 && presentationWorkMetrics.groupItemsCopied <= 128);
  const updated = index.projection("m0")!.groups[0]!;
  assert.equal(updated.kind, "agentActivity");
  assert.equal(updated.items[0], firstItem);
  assert.equal(updated.items.length, 16_000);
  assert.equal(updated.items.at(-1)?.status, "complete");
  assert.equal(updated.cover?.id, "tool:15999");
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { runningEventId: "m0" }));
  assert.deepEqual(groupShape(index, "m0"), groupShape(fresh, "m0"));
});

function projectionShape(index: SessionPresentationIndex<unknown>, eventId: string) {
  const projection = index.projection(eventId);
  return {
    processIds: [...(projection?.processIds ?? [])].sort(),
    groups: (projection?.groups ?? []).map(group => group.kind === "agentActivity"
      ? { kind: group.kind, id: group.id, status: group.status, cover: group.cover?.id ?? null,
        items: group.items.map(item => item.id) }
      : group.kind === "part" ? { kind: group.kind, id: group.part.id, text: group.part.text }
        : { kind: group.kind, id: group.part.id }),
  };
}

test("a codex region split stays identical to the full projection", () => {
  const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "m0", model: null,
    reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null,
    inputFingerprint: null, status: "running", phase: "streaming", outcome: null, providerTurnId: null,
    startedAtMs: 1, finishedAtMs: null, error: null, revision: 1 };
  const toolA = messagePartFixture({ id: "a", kind: "toolCall", status: "complete", text: "",
    toolName: "Read", arguments: "{}", result: "ok" });
  const toolB = messagePartFixture({ id: "b", kind: "toolCall", status: "complete", text: "",
    toolName: "Read", arguments: "{}", result: "ok" });
  const final: SessionMessagePart = { ...textPart("final", "answer", "complete"), messagePhase: "finalAnswer" };
  const event = message("m0", 0, [toolA, toolB, final]);
  const boundary = [{ assistantEventId: "m0", afterPartId: "a", isolateProcess: true }];
  const base = { adapter: "codex", runningEventId: "m0", boundaries: boundary, turns: [turn], turn };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event], base));
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [event], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 3, historySnapshotGeneration: 1,
    parts: [{ index: 2, part: { ...final, text: "answer!" }, appendText: true }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(update.events, base));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, base));
  assert.deepEqual(next.events.map(item => item.eventId), fresh.events.map(item => item.eventId));
  for (const id of next.events.map(item => item.eventId)) {
    assert.deepEqual(projectionShape(next, id), projectionShape(fresh, id));
  }
});

test("a replacement of an interaction-anchored message stays scoped", () => {
  const target = message("m0", 0, [textPart("before", "before"), textPart("request", "question"), textPart("after", "after")]);
  const other = message("m1", 1, [textPart("p1", "other")]);
  const response: SessionEvent = { eventId: "user-input:one", sequence: 0, kind: "systemNotice", source: "sdable",
    content: "answer", parts: [{ ...textPart("answer", "answer"),
      arguments: JSON.stringify({ assistantEventId: "m0", afterPartId: "request" }) }] };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([target, other, response]));
  const stableOther = index.messageById.get("m1");
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [target, other, response], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 3, historySnapshotGeneration: 1,
    parts: [{ index: 1, part: textPart("request-replaced", "question"), appendText: false }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(update.events));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.ok(presentationWorkMetrics.reconcileVisits <= 2);
  assert.equal(next.messageById.get("m1"), stableOther);
  assert.equal(next.events.filter(event => event.eventId === "user-input:one").length, 0, "失效锚点只保留交互详情，不生成未定位结果消息");
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
});

test("prepending a page that makes an existing anchor valid stays scoped", () => {
  const earlier = message("m0", 0, [textPart("request", "question")]);
  const current = message("m1", 1, [textPart("p1", "other")]);
  const response: SessionEvent = { eventId: "user-input:one", sequence: 2, kind: "systemNotice", source: "sdable",
    content: "answer", parts: [{ ...textPart("answer", "answer"),
      arguments: JSON.stringify({ assistantEventId: "m0", afterPartId: "request" }) }] };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([current, response]));
  const stableOther = index.messageById.get("m1");
  resetPresentationWorkMetrics();
  const next = index.update(inputs([earlier, current, response]));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.ok(presentationWorkMetrics.reconcileVisits <= 2);
  assert.equal(next.messageById.get("m1"), stableOther);
  assert.equal(next.events.filter(event => event.eventId === "user-input:one").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([earlier, current, response]));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
});

test("a first assistant append and a new governance event stay scoped", () => {
  const history = Array.from({ length: 300 }, (_, index) => message(`m${index}`, index, [textPart(`p${index}`, `text ${index}`)]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history, { runningEventId: null }));
  const stable = history.map(event => index.messageById.get(event.eventId));
  const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "m300", model: null, reasoningEffort: null,
    serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
    phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1, finishedAtMs: null, error: null, revision: 1 };
  const created = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, history, {
    streamSessionId: "session", sessionId: "session", eventId: "m300", sequence: 300, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: textPart("p300", "new answer", "running"), appendText: false }],
  });
  assert.equal(created.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(created.events, { runningEventId: "m300", turns: [turn], turn }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.equal(presentationWorkMetrics.conversions, 1);
  for (let position = 0; position < history.length; position += 1) {
    assert.equal(next.messageById.get(history[position]!.eventId), stable[position]);
  }
  assert.equal(next.events.at(-1)?.eventId, "m300");

  const response: SessionEvent = { eventId: "user-input:one", sequence: 301, kind: "systemNotice", source: "sdable",
    content: "answer", parts: [{ ...textPart("answer", "answer"),
      arguments: JSON.stringify({ assistantEventId: "m300", afterPartId: "p300" }) }] };
  resetPresentationWorkMetrics();
  const withGovernance = index.update(inputs(created.events,
    { runningEventId: "m300", turns: [turn], turn, governanceEvents: [response] }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.equal(presentationWorkMetrics.conversions, 2);
  assert.equal(withGovernance.events.filter(event => event.eventId === "user-input:one").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(created.events, { runningEventId: "m300", turns: [turn], turn, governanceEvents: [response] }));
  assert.deepEqual(withGovernance.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of withGovernance.events.map(event => event.eventId)) {
    assert.deepEqual(groupShape(withGovernance, id), groupShape(fresh, id));
  }
});

test("execution records refresh without re-projecting an unchanged owner", () => {
  const execPart: SessionMessagePart = { ...textPart("exec", ""), kind: "actionExecution", actionExecutionId: "exec1" };
  const event = message("m0", 0, [execPart]);
  const other = message("m1", 1, [textPart("p1", "current")]);
  const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "m1", model: null, reasoningEffort: null,
    serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
    phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1, finishedAtMs: null, error: null, revision: 1 };
  const running = { id: "exec1", status: "running" } as unknown as ActionExecution;
  const base = { turns: [turn], turn, runningEventId: "m1" };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event, other], { ...base, actionExecutions: [running] }));
  assert.equal(index.executions.get("exec"), running);
  const completed = { ...running, status: "completed" } as ActionExecution;
  resetPresentationWorkMetrics();
  const next = index.update(inputs([event, other], { ...base, actionExecutions: [completed] }));
  assert.equal(next.executions.get("exec"), completed);
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.equal(presentationWorkMetrics.conversions, 0);
  assert.equal(presentationWorkMetrics.executionPartVisits, 1);
  assert.equal(presentationWorkMetrics.governanceBuilds, 0);
  assert.equal(presentationWorkMetrics.placementBuilds, 0);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs([event, other], { ...base, actionExecutions: [completed] }));
  assert.equal(fresh.executions.get("exec"), completed);
  for (const id of next.events.map(item => item.eventId)) assert.deepEqual(projectionShape(next, id), projectionShape(fresh, id));
});

test("a text append that validates a Steering boundary removes its standalone row", () => {
  const target = message("m0", 0, [textPart("p0", "abcd")]);
  const steering: SessionEvent = { eventId: "steer", sequence: 1, kind: "userMessage", content: "steer",
    parts: [], steeringBoundary: { userEventId: "steer", assistantEventId: "m0",
      parts: [{ partId: "p0", textOffsetUtf16: 10 }] } };
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([target, steering], { runningEventId: "m0" }));
  assert.equal(index.events.filter(event => event.eventId === "steer").length, 1);
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [target, steering], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: textPart("p0", "xxxxxx"), appendText: true }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  const next = index.update(inputs(update.events, { runningEventId: "m0" }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(next.events.filter(event => event.eventId === "steer").length, 1);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { runningEventId: "m0" }));
  assert.deepEqual(next.events.map(event => event.eventId), fresh.events.map(event => event.eventId));
  for (const id of next.events.map(event => event.eventId)) assert.deepEqual(groupShape(next, id), groupShape(fresh, id));
  resetPresentationWorkMetrics();
  const append = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, update.events, {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 2,
    partCount: 1, historySnapshotGeneration: 1, providerTurns: [], providerDurationMs: null,
    parts: [{ index: 0, part: textPart("p0", " response"), appendText: true }],
  });
  assert.equal(append.status, "applied");
  next.update(inputs(append.events, { runningEventId: "m0" }));
  assert.equal(next.events.filter(event => event.eventId === "steer").length, 1);
  assert.equal(presentationWorkMetrics.governanceBuilds, 0);
  assert.equal(presentationWorkMetrics.placementBuilds, 0);
});

test("appending after a running current item keeps the summary delta", () => {
  const parts = Array.from({ length: 16_000 }, (_, position) => messagePartFixture({
    id: `tool:${position}`, kind: "toolCall", status: position === 15_999 ? "running" : "complete",
    text: "", toolName: "Read", arguments: "{}", result: position === 15_999 ? null : "ok",
  }));
  const event = message("m0", 0, parts);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([event], { runningEventId: "m0" }));
  const nextPart = messagePartFixture({ id: "tool:16000", kind: "toolCall", status: "running",
    text: "", toolName: "Read", arguments: "{}", result: null });
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [event], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 16_001, historySnapshotGeneration: 1,
    parts: [{ index: 16_000, part: nextPart, appendText: false }],
  });
  assert.equal(update.status, "applied");
  resetPresentationWorkMetrics();
  index.update(inputs(update.events, { runningEventId: "m0" }));
  assert.equal(presentationWorkMetrics.timelineBuilds, 0);
  assert.equal(presentationWorkMetrics.conversions, 1);
  assert.equal(presentationWorkMetrics.summaryScanItems, 0);
  assert.ok(presentationWorkMetrics.groupItemsCopied > 0 && presentationWorkMetrics.groupItemsCopied <= 128);
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { runningEventId: "m0" }));
  assert.deepEqual(groupShape(index, "m0"), groupShape(fresh, "m0"));
});

test("a settled activity append matches the full group cover", () => {
  const first = message("m0", 0, [messagePartFixture({ id: "t1", kind: "toolCall", status: "complete",
    text: "", toolName: "Read", arguments: "{}", result: "ok" })]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([first], { runningEventId: null }));
  const nextPart = messagePartFixture({ id: "t2", kind: "toolCall", status: "complete",
    text: "", toolName: "Read", arguments: "{}", result: "ok" });
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [first], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 2, historySnapshotGeneration: 1,
    parts: [{ index: 1, part: nextPart, appendText: false }],
  });
  assert.equal(update.status, "applied");
  const next = index.update(inputs(update.events, { runningEventId: null }));
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { runningEventId: null }));
  assert.deepEqual(groupShape(next, "m0"), groupShape(fresh, "m0"));
  const group = next.projection("m0")!.groups[0]!;
  assert.equal(group.kind === "agentActivity" ? group.cover?.id : null, "t2");
});

test("replacing a running tail and appending another member matches the full group", () => {
  const start = message("m0", 0, [messagePartFixture({ id: "t1", kind: "toolCall", status: "running",
    text: "", toolName: "Read", arguments: "{}", result: null })]);
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs([start], { runningEventId: "m0" }));
  assert.ok(index.firstMessageId("m0"));
  const done = messagePartFixture({ id: "t1", kind: "toolCall", status: "complete",
    text: "", toolName: "Read", arguments: "{}", result: "ok" });
  const next = messagePartFixture({ id: "t2", kind: "toolCall", status: "running",
    text: "", toolName: "Read", arguments: "{}", result: null });
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [start], {
    streamSessionId: "session", sessionId: "session", eventId: "m0", sequence: 0, revision: 1,
    partCount: 2, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: done, appendText: false }, { index: 1, part: next, appendText: false }],
  });
  assert.equal(update.status, "applied");
  const updated = index.update(inputs(update.events, { runningEventId: "m0" }));
  const fresh = new SessionPresentationIndex<unknown>(() => undefined);
  fresh.update(inputs(update.events, { runningEventId: "m0" }));
  assert.deepEqual(groupShape(updated, "m0"), groupShape(fresh, "m0"));
});


test("100 vs 1000 real tail updates count lookup, owner and timeline work", () => {
  const samples = [100, 1000].map(length => {
    const events = Array.from({ length }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, "body")]));
    const index = new SessionPresentationIndex<unknown>(() => undefined);
    index.update(inputs(events));
    const stable = index.events[0];
    const oldSnapshot = index.events;
    const oldTail = oldSnapshot.at(-1);
    const result = appendUpdate(events, `m${length - 1}`, 0, textPart(`p${length - 1}`, " next"), 1);
    resetPresentationWorkMetrics();
    index.update(inputs(result.events));
    const sample = { length, lookups: presentationWorkMetrics.presentationLookupVisits,
      revisionChecks: presentationWorkMetrics.presentationRevisionChecks, owners: presentationWorkMetrics.presentationOwnerVisits, copies: presentationWorkMetrics.timelineEntriesCopied,
      writes: presentationWorkMetrics.timelineSlotWrites, conversions: presentationWorkMetrics.conversions };
    assert.equal(index.events[0], stable);
    assert.equal(oldSnapshot.at(-1), oldTail);
    assert.equal(oldSnapshot.at(-1)?.parts[0]?.text, "body");
    assert.equal(index.events.at(-1)?.parts[0]?.text, "body next");
    return sample;
  });
  console.log("presentation tail work", JSON.stringify(samples));
  assert.equal(samples[0]!.lookups, samples[1]!.lookups);
  assert.ok(samples.every(sample => sample.copies <= 64));
  assert.equal(samples[0]!.owners, 1);
  assert.equal(samples[0]!.writes, 1);
});


test.each([100, 1000])("new Assistant message appends without revisiting %i prior owners", length => {
  const history = Array.from({ length }, (_, position) => message(`m${position}`, position, [textPart(`p${position}`, "body")]));
  const index = new SessionPresentationIndex<unknown>(() => undefined);
  index.update(inputs(history, { runningEventId: "next" }));
  const snapshot = index.events;
  const first = snapshot[0];
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, history, {
    streamSessionId: "session", sessionId: "session", eventId: "next", sequence: length, revision: 1,
    partCount: 1, historySnapshotGeneration: 1, parts: [{ index: 0, part: textPart("pnext", "answer"), appendText: false }],
  });
  resetPresentationWorkMetrics();
  index.update(inputs(update.events, { runningEventId: "next" }));
  assert.equal(index.events[0], first);
  assert.equal(snapshot.length, length);
  assert.equal(index.events.at(-1)?.eventId, "next");
  assert.equal(presentationWorkMetrics.reconcileFull, 0);
  assert.equal(presentationWorkMetrics.presentationOwnerVisits, 1);
  assert.ok(presentationWorkMetrics.timelineEntriesCopied <= 128);
});

test.each(["boundaries", "revisionAnchors", "insertions"] as const)(
  "continuous deltas with changing %s keep immutable snapshots and match a fresh projection", field => {
    let events = [message("settled", 0, [textPart("old", "kept")]),
      message("live", 1, [textPart("before", "before"), textPart("after", "after", "running")])];
    const index = new SessionPresentationIndex(() => undefined);
    const display = (value: typeof index) => value.events.map(event => {
      if (!event.presentationOwnerEventId) return event;
      const { liveRevision: _sourceRevision, ...segment } = event;
      return segment;
    });
    index.update(inputs(events));
    const append = () => {
      const update = appendUpdate(events, "live", 1, textPart("after", " more", "running"), 2);
      assert.equal(update.status, "applied");
      events = update.events;
    };
    append();
    index.update(inputs(events));
    const oldTimeline = index.events;
    const oldGovernance = index.governanceTimeline.events;
    const oldDirectory = index.messageDirectory;
    const oldTimelineValue = JSON.stringify(oldTimeline);
    const oldGovernanceValue = JSON.stringify(oldGovernance);
    const stableMessage = index.events[0];
    for (const afterPartId of ["before", "after"]) {
      append();
      const anchor = { assistantEventId: "live", afterPartId, isolateProcess: true };
      const extra: Partial<SessionPresentationInputs> = field === "insertions"
        ? { insertions: [{ id: "insertion", anchor }], boundaries: [anchor] }
        : { [field]: [anchor] };
      const current = inputs(events, extra);
      assert.doesNotThrow(() => index.update(current));
      const fresh = new SessionPresentationIndex(() => undefined).update(current);
      assert.deepEqual(display(index), display(fresh));
      assert.deepEqual(index.governanceTimeline.events, fresh.governanceTimeline.events);
      assert.deepEqual([...index.messageDirectory.ids], [...fresh.messageDirectory.ids]);
      assert.deepEqual([...index.insertionsForMessage], [...fresh.insertionsForMessage]);
      assert.equal(index.events[0], stableMessage);
      append();
      index.update(inputs(events, extra));
      const continued = new SessionPresentationIndex(() => undefined).update(inputs(events, extra));
      assert.deepEqual(display(index), display(continued));
      assert.equal(index.sourceEvent("live"), events[1]);
      assert.deepEqual(index.governanceTimeline.events, continued.governanceTimeline.events);
    }
    assert.equal(JSON.stringify(oldTimeline), oldTimelineValue);
    assert.equal(JSON.stringify(oldGovernance), oldGovernanceValue);
    assert.deepEqual([...oldDirectory.ids], ["settled", "live"]);
  });
