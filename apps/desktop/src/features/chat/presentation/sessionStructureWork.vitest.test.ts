import { agentTurnFixture } from "../../../../../../quality/fixtures/data/domain-data";
import { projectChatMessageUpdate } from "../../projects/chatEventProjection";
import { turnMetadataFrame, turnMetadataOwners } from "./sessionTurnMetadata";
import { expect, test } from "vitest";
import { SessionPresentationIndex } from "./sessionIndex";
import { MessageRows } from "./messageRows";
import { presentationWorkMetrics as work, resetPresentationWorkMetrics } from "./workMetrics";
import { historyWorkMetrics as history, resetHistoryWorkMetrics } from "../../projects/history/historyWorkMetrics";
import { structureDelta, structureDisplay, structureExtra, structureFields, structureHistory, structureInputs } from "../../../../../../quality/fixtures/data/session-structure-work";

for (const field of structureFields) test.each([100, 1000])(
  `%i messages: ${field} updates only its tail owner, directory and row suffix`, length => {
    let events = structureHistory(length);
    const index = new SessionPresentationIndex(() => undefined);
    const rows = new MessageRows<{ id: string }>();
    const build = (id: string) => { work.rowBuildVisits++; return { id }; };
    index.update(structureInputs(events));
    rows.update(index.messageDirectory.ids, "structure", build);
    events = structureDelta(events); index.update(structureInputs(events));
    const oldTimeline = index.events, oldDirectory = index.messageDirectory;
    const oldRows = rows.update(oldDirectory.ids, "structure", build);
    const oldValue = JSON.stringify(oldTimeline);
    const stable = index.events[0];
    let extra = structureExtra(field, events.at(-1)!.eventId);
    for (const phase of ["same-frame", "continued", "metadata", "continued-metadata"] as const) {
      if (phase === "metadata") extra = structureExtra(field, events.at(-1)!.eventId, true);
      const priorDirectory = index.messageDirectory;
      const priorRows = rows.update(priorDirectory.ids, "structure", build);
      resetPresentationWorkMetrics(); resetHistoryWorkMetrics();
      if (phase !== "metadata") events = structureDelta(events);
      const current = structureInputs(events, extra);
      index.update(current);
      const projected = rows.update(index.messageDirectory.ids, "structure", build);
      const sample = { owners: work.presentationOwnerVisits, copies: work.timelineEntriesCopied,
        directory: work.displayIdentityVisits, rows: work.rowBuildVisits, sourceReads: history.slotsRead, sourceCopies: history.slotsCopied };
      console.log("Node structure work", length, field, phase, JSON.stringify(sample));
      expect(sample.owners).toBeLessThanOrEqual(4);
      expect(sample.copies).toBeLessThanOrEqual(160);
      expect(sample.directory).toBeLessThanOrEqual(4);
      expect(sample.rows).toBeLessThanOrEqual(2);
      expect(sample.sourceReads).toBeLessThanOrEqual(1024);
      expect(sample.sourceCopies).toBeLessThanOrEqual(1024);
      if (field === "revisionAnchors" || (field === "insertions" && phase === "metadata") || phase.startsWith("continued")) {
        expect(index.messageDirectory).toBe(priorDirectory);
        expect(projected).toBe(priorRows);
        expect(sample.directory).toBe(0); expect(sample.rows).toBe(0);
      }
      expect(index.events[0]).toBe(stable);
      for (let i = 0; i < length - 1; i++) expect(projected[i]).toBe(oldRows[i]);
      const fresh = new SessionPresentationIndex(() => undefined).update(current);
      expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
      expect(index.governanceTimeline.events).toEqual(fresh.governanceTimeline.events);
      expect([...index.messageDirectory.ids]).toEqual([...fresh.messageDirectory.ids]);
      expect([...index.insertionsForMessage]).toEqual([...fresh.insertionsForMessage]);
      index.events.forEach((event, position) => {
        expect(index.messageDirectory.positions.get(event.eventId)).toBe(position);
        expect(index.ownerByMessage.get(event.eventId)).toBe(fresh.ownerByMessage.get(event.eventId));
        expect(index.projection(event.eventId)?.groups).toEqual(fresh.projection(event.eventId)?.groups);
      });
      for (const id of priorDirectory.ids) if (!index.messageById.has(id)) expect(index.messageDirectory.positions.has(id)).toBe(false);
    }
    expect(JSON.stringify(oldTimeline)).toBe(oldValue);
    expect([...oldDirectory.ids]).toEqual(Array.from({ length }, (_, i) => `m${i}`));
    expect(oldRows).toHaveLength(length);
  });

test("a middle split shifts only its suffix and preserves rows and user-body snapshots", () => {
  const events = structureHistory(6);
  events[1] = { ...events[1]!, parts: [events.at(-1)!.parts[0]!, events.at(-1)!.parts[1]!] };
  events[3] = { eventId: "user:middle", sequence: 3, kind: "userMessage", content: "kept input", parts: [] };
  const index = new SessionPresentationIndex(() => undefined).update(structureInputs(events));
  const rows = new MessageRows<{ id: string }>();
  const before = index.messageDirectory;
  const oldRows = rows.update(before.ids, "structure", id => ({ id }));
  const oldById = new Map(oldRows.map(row => [row.id, row]));
  const saved = JSON.stringify(index.events);
  const oldTimeline = index.events;
  const split = { boundaries: [{ assistantEventId: "m1", afterPartId: "before" }] };
  index.update(structureInputs(events, split));
  const nextRows = rows.update(index.messageDirectory.ids, "structure", id => ({ id }));
  nextRows.forEach(row => { if (oldById.has(row.id)) expect(row).toBe(oldById.get(row.id)); });
  expect(index.messageDirectory.displayedBodyIds.has("user:middle")).toBe(true);
  expect([...index.messageDirectory.displayedBodyIds]).toEqual(["user:middle"]);
  expect(before.positions.get("user:middle")).toBe(3);
  expect(index.messageDirectory.positions.get("user:middle")).toBe(4);
  expect(JSON.stringify(oldTimeline)).toBe(saved);
  index.update(structureInputs(events));
  expect([...index.messageDirectory.ids]).toEqual([...before.ids]);
  expect(index.messageDirectory.positions.get("user:middle")).toBe(3);
  const removed = nextRows.find(row => !oldById.has(row.id))!;
  expect(index.messageDirectory.positions.has(removed.id)).toBe(false);
  expect(nextRows).toHaveLength(7);
});

test("inline Steering and a later append keep owner positions and continuation behavior aligned", () => {
  const events = structureHistory(5);
  const steering = { eventId: "steering", sequence: 5, kind: "userMessage" as const, content: "steer", parts: [],
    steeringBoundary: { userEventId: "steering", assistantEventId: "m4", parts: [{ partId: "before", textOffsetUtf16: 3 }] } };
  const index = new SessionPresentationIndex(() => undefined).update(structureInputs(events));
  const before = index.events;
  const nextEvents = [...events, steering];
  const current = structureInputs(nextEvents, { runningEventId: "m4" });
  index.update(current);
  const fresh = new SessionPresentationIndex(() => undefined).update(current);
  expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
  expect([...index.messageDirectory.ids]).toEqual([...fresh.messageDirectory.ids]);
  expect([...index.messageDirectory.displayedBodyIds]).toEqual(["steering"]);
  expect(index.events[0]).toBe(before[0]);
  const appended = { ...structureHistory(1)[0]!, eventId: "later", sequence: 6 };
  const more = structureInputs([...nextEvents, appended], { runningEventId: "m4" });
  index.update(more);
  const complete = new SessionPresentationIndex(() => undefined).update(more);
  expect(structureDisplay(index.events)).toEqual(structureDisplay(complete.events));
  index.events.forEach((event, position) => {
    expect(index.messageDirectory.positions.get(event.eventId)).toBe(position);
    expect(index.ownerByMessage.get(event.eventId)).toBe(complete.ownerByMessage.get(event.eventId));
  });
});

for (const phase of ["start", "end"] as const) test.each([100, 1000])(
  `%i messages: same-frame body and Turn ${phase} update only their owner`, async length => {
    let events = structureHistory(length);
    const owner = events.at(-1)!.eventId;
    const active = agentTurnFixture({ id: "turn", sessionId: "structure", eventId: owner, status: "running", phase: "streaming", revision: 1 });
    const terminal = { ...active, status: "completed" as const, phase: "terminal" as const, outcome: "completed" as const, revision: 2 };
    const index = new SessionPresentationIndex(() => undefined);
    const before = phase === "start" ? { turn: null, runningEventId: null } : { turn: active, runningEventId: owner };
    index.update(structureInputs(events, before));
    events = structureDelta(events); index.update(structureInputs(events, before));
    const stable = index.events[0], directory = index.messageDirectory;
    events = structureDelta(events);
    const current = structureInputs(events, phase === "start" ? { turn: active, runningEventId: owner } : { turn: terminal, runningEventId: null });
    resetPresentationWorkMetrics();
    index.update(current);
    console.log("same-frame Turn work", length, phase, work.presentationOwnerVisits, work.displayIdentityVisits);
    expect(work.presentationOwnerVisits).toBeLessThanOrEqual(4);
    expect(work.displayIdentityVisits).toBe(0);
    expect(index.messageDirectory).toBe(directory);
    expect(index.events[0]).toBe(stable);
    expect(index.isMessageRunning(owner)).toBe(phase === "start");
    const fresh = new SessionPresentationIndex(() => undefined).update(current);
    expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
  });

test.each([100, 1000])("%i messages: a new Turn and its first body share one owner append", length => {
  const events = structureHistory(length);
  const before = structureInputs(events, { turn: null, runningEventId: null });
  const index = new SessionPresentationIndex(() => undefined).update(before);
  const directory = index.messageDirectory, timeline = index.events;
  const owner = "first-body";
  const active = agentTurnFixture({ id: "first-turn", sessionId: "structure", eventId: owner, status: "running", phase: "streaming", revision: 1 });
  const result = projectChatMessageUpdate({ kind: "established", sessionId: "structure" }, null, events, {
    streamSessionId: "structure", sessionId: "structure", eventId: owner, sequence: length,
 revision: 1, partCount: 2, historySnapshotGeneration: 1,
    parts: events.at(-1)!.parts.map((part, position) => ({ index: position, part, appendText: false })),
  });
  expect(result.status).toBe("applied");
  const current = structureInputs(result.events, { turn: active, runningEventId: owner });
  resetPresentationWorkMetrics(); index.update(current);
  const sample = { owner: work.presentationOwnerVisits, directory: work.displayIdentityVisits, copies: work.timelineEntriesCopied };
  console.log("first-body Turn work", length, JSON.stringify(sample));
  expect(sample.owner).toBe(1); expect(sample.directory).toBe(1); expect(sample.copies).toBeLessThanOrEqual(64);
  expect(index.isMessageRunning(owner)).toBe(true);
  expect(index.events[0]).toBe(timeline[0]); expect(directory.positions.has(owner)).toBe(false);
  const fresh = new SessionPresentationIndex(() => undefined).update(current);
  expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
  expect(index.projection(owner)?.groups).toEqual(fresh.projection(owner)?.groups);
  const next = structureInputs(structureDelta(result.events), { turn: active, runningEventId: owner });
  resetPresentationWorkMetrics(); index.update(next);
  expect(work.presentationOwnerVisits).toBe(1); expect(work.displayIdentityVisits).toBe(0);
  expect(structureDisplay(index.events)).toEqual(structureDisplay(new SessionPresentationIndex(() => undefined).update(next).events));
});

for (const field of ["revisionAnchors"] as const) test(`Turn start and end compose with body plus ${field} in one publish`, () => {
  let events = structureHistory(100);
  const owner = events.at(-1)!.eventId;
  const active = agentTurnFixture({ id: "turn", sessionId: "structure", eventId: owner, status: "running", phase: "streaming", revision: 1 });
  const terminal = { ...active, status: "completed" as const, phase: "terminal" as const, outcome: "completed" as const, revision: 2 };
  const index = new SessionPresentationIndex(() => undefined).update(structureInputs(events, { turn: null, runningEventId: null }));
  const stable = index.events[0];
  for (const settled of [false, true]) {
    events = structureDelta(events);
    const current = structureInputs(events, { ...structureExtra(field, owner, settled), turn: settled ? terminal : active,
      runningEventId: settled ? null : owner });
    resetPresentationWorkMetrics(); index.update(current);
    expect(work.presentationOwnerVisits).toBeLessThanOrEqual(4);
    expect(work.displayIdentityVisits).toBeLessThanOrEqual(1);
    expect(index.events[0]).toBe(stable);
    const fresh = new SessionPresentationIndex(() => undefined).update(current);
    expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
    expect([...index.messageDirectory.ids]).toEqual([...fresh.messageDirectory.ids]);
    expect([...index.insertionsForMessage]).toEqual([...fresh.insertionsForMessage]);
    index.events.filter(event => index.ownerByMessage.get(event.eventId) === owner).forEach(event =>
      expect(index.projection(event.eventId)?.groups).toEqual(fresh.projection(event.eventId)?.groups));
  }
});

test("a Turn identity referenced by an interaction still uses the original structural validation with a body delta", () => {
  let events = structureHistory(3);
  const owner = events.at(-1)!.eventId;
  const active = agentTurnFixture({ id: "continuation", sessionId: "structure", eventId: owner, status: "running", phase: "streaming" });
  const requests = [{ requestId: "question", sessionId: "structure", turnId: "origin", revision: 1, processed: true,
    presentation: "blocker" as const, continuation: { commandId: "command", turnId: active.id, error: null },
    payload: { kind: "questions" as const, arguments: { questions: [] } } }];
  const before = structureInputs(events, { turn: null, runningEventId: null, requests });
  const index = new SessionPresentationIndex(() => undefined).update(before), directory = index.messageDirectory;
  events = structureDelta(events);
  const current = structureInputs(events, { turn: active, runningEventId: owner, requests });
  const turns = new Map();
  expect(turnMetadataOwners(before, turnMetadataFrame(before, current)!, turns)).toBeNull();
  expect(turns.size).toBe(0);
  index.update(current);
  expect(index.messageDirectory).not.toBe(directory);
  const fresh = new SessionPresentationIndex(() => undefined).update(current);
  expect(structureDisplay(index.events)).toEqual(structureDisplay(fresh.events));
  expect([...index.placementMap]).toEqual([...fresh.placementMap]);
  expect([...index.continuationIds]).toEqual([...fresh.continuationIds]);
});
