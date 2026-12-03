import { expect, test } from "vitest";
import type { SessionEvent } from "../../../types/session";
import { SessionPresentationIndex, type SessionPresentationInputs } from "./sessionIndex";
import { MessageRows } from "./messageRows";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./workMetrics";
import { projectChatMessageUpdate } from "../../projects/chatEventProjection";

const empty: never[] = [];
const message = (eventId: string, sequence: number, kind: SessionEvent["kind"] = "assistantMessage"): SessionEvent => ({
  eventId, sequence, kind, content: eventId, parts: [0, 1].map(i => ({ id: `${eventId}-p${i}`, kind: "text", text: `${eventId}-${i}`,
    status: "complete", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null })),
});
const inputs = (events: SessionEvent[], extra: Partial<SessionPresentationInputs> = {}): SessionPresentationInputs => ({
  scope: "session", sessionId: "session", events, governanceEvents: empty, turns: empty, turn: null,
  adapter: "standard", runningEventId: null, requests: empty, boundaries: empty, revisionAnchors: empty,
  insertions: empty, actionExecutions: empty, ...extra,
});

test.each([100, 1000])("%i identities: append both roles without copying old directory or row snapshots", length => {
  const events = Array.from({ length }, (_, i) => message(`m${i}`, i));
  const index = new SessionPresentationIndex(() => undefined);
  index.update(inputs(events));
  const rows = new MessageRows<{ id: string }>();
  const build = (id: string) => { presentationWorkMetrics.rowBuildVisits++; return { id }; };
  const before = index.messageDirectory;
  const oldRows = rows.update(before.ids, "session", build);
  const human = message("user:next", length, "userMessage");
  index.update(inputs([...events, human]));
  const middle = index.messageDirectory;
  const middleRows = rows.update(middle.ids, "session", build);
  resetPresentationWorkMetrics();
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, [...events, human], {
    streamSessionId: "session", sessionId: "session", eventId: "assistant:next", sequence: length + 1,
 revision: 1, partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: message("next", length + 1).parts[0]!, appendText: false }],
  });
  expect(update.status).toBe("applied");
  index.update(inputs(update.events));
  const next = index.messageDirectory;
  const newRows = rows.update(next.ids, "session", build);
  expect(presentationWorkMetrics.displayIdentityVisits).toBe(1);
  expect(presentationWorkMetrics.rowBuildVisits).toBe(1);
  expect(before.ids).toHaveLength(length);
  expect(before.positions.has("user:next")).toBe(false);
  expect(before.displayedBodyIds.has("user:next")).toBe(false);
  expect(middle.ids).toHaveLength(length + 1);
  expect(middle.positions.has("assistant:next")).toBe(false);
  expect(middle.displayedBodyIds.has("user:next")).toBe(true);
  expect(next.positions.get("assistant:next")).toBe(length + 1);
  expect([...next.displayedBodyIds]).toEqual(["user:next"]);
  expect(oldRows).toHaveLength(length); expect(middleRows).toHaveLength(length + 1);
  for (let i = 0; i < length; i++) expect(newRows[i]).toBe(oldRows[i]);
});

test("prepend, reorder, split and reset rebuild a directory matching the full projection", () => {
  const a = message("a", 1), b = message("b", 2), earlier = message("earlier", 0);
  const index = new SessionPresentationIndex(() => undefined);
  const rows = new MessageRows<{ id: string }>();
  const states = [inputs([a, b]), inputs([earlier, a, b]), inputs([b, a]),
    inputs([a, b], { boundaries: [{ assistantEventId: "a", afterPartId: "a-p0" }] }),
    inputs([message("reset", 0)], { scope: "another", sessionId: "another" })];
  const snapshots: { ids: string[]; rows: readonly { id: string }[]; expected: string[] }[] = [];
  for (const state of states) {
    index.update(state);
    const directory = index.messageDirectory;
    const projected = rows.update(directory.ids, state.scope, id => ({ id }));
    const fresh = new SessionPresentationIndex(() => undefined); fresh.update(state);
    const expected = fresh.events.map(event => event.eventId);
    expect([...directory.ids]).toEqual(expected);
    expect(projected.map(row => row.id)).toEqual(expected);
    expected.forEach((id, i) => expect(directory.positions.get(id)).toBe(i));
    snapshots.push({ ids: directory.ids, rows: projected, expected });
  }
  for (const snapshot of snapshots) {
    expect([...snapshot.ids]).toEqual(snapshot.expected);
    expect(snapshot.rows.map(row => row.id)).toEqual(snapshot.expected);
  }
});
