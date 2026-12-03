import assert from "node:assert/strict";
import { test, vi } from "vitest";
import type { AgentContentRange, AgentEventPage, AgentPartPage, SessionEvent } from "../../../types/session";

const transport = vi.hoisted(() => ({
  parts: (_sessionId: string, _eventId: string, _before: number | null, _limit?: number): Promise<AgentPartPage> => Promise.reject(new Error("unconfigured")),
  content: (_sessionId: string, _eventId: string, _range: unknown, _offset: number, _max: number): Promise<AgentContentRange> => Promise.reject(new Error("unconfigured")),
}));
vi.mock("../../../lib/desktop", () => ({
  readAgentMessageParts: (...args: [string, string, number | null, number?]) => transport.parts(...args),
  readAgentContent: (...args: [string, string, unknown, number, number]) => transport.content(...args),
}));
import { attachPageDisplay, mergePartPage, readFullMessageText } from "./messageRanges";

function part(id: string, text: string) {
  return { id, kind: "text" as const, text, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null, status: "complete" as const };
}

test("page windows and content references attach without changing the owner body", () => {
  const page: AgentEventPage = {
    messages: [{ eventId: "a", sequence: 0, kind: "assistantMessage", content: "前", parts: [part("p1", "前缀")] }],
    messageRevisions: { a: 3 },
    historySnapshotGeneration: 7,
    hasMore: false,
    beforeCursor: null,
    history: { kind: "loaded" },
    governanceEvents: [],
    governanceReadThroughSequence: null,

    definitionSaveCommands: [],
    definitionSaveResults: [],
    partWindows: [{ eventId: "a", start: 90, total: 100 }],
    contentRanges: [{ eventId: "a", partId: "p1", field: "text", inlineBytes: 6, totalBytes: 10_000_000, upstreamTruncated: false, historySnapshotGeneration: 7, revision: 4 }],
  };
  const [event] = attachPageDisplay(page.messages, page);
  assert.deepEqual(event!.partWindow, { eventId: "a", start: 90, total: 100 });
  assert.equal(event!.parts[0]!.displayRanges?.text?.totalBytes, 10_000_000);
  assert.equal(event!.parts[0]!.text, "前缀");
});

test("an earlier Part page prepends only a continuous window and keeps version identity", () => {
  const event: SessionEvent = {
    eventId: "a", sequence: 0, kind: "assistantMessage", content: "",
    parts: [part("p5", "五")], partWindow: { eventId: "a", start: 5, total: 8 }, liveRevision: 2,
  };
  const page: AgentPartPage = {
    sessionId: "s", eventId: "a", historySnapshotGeneration: 7, revision: 2, start: 3, total: 8,
    hasMoreBefore: true, parts: [part("p3", "三"), part("p4", "四")], contentRanges: [],
  };
  const merged = mergePartPage(event, page);
  assert.ok(merged);
  assert.deepEqual(merged.parts.map(item => item.id), ["p3", "p4", "p5"]);
  assert.deepEqual(merged.partWindow, { eventId: "a", start: 3, total: 8 });
  const older = mergePartPage({ ...event, partWindow: { eventId: "a", start: 4, total: 8 } }, page);
  assert.equal(older, null);
});

test("a page snapshot from before the tail grew keeps the current message total", () => {
  const event: SessionEvent = {
    eventId: "a", sequence: 0, kind: "assistantMessage", content: "",
    parts: [part("p5", "五")], partWindow: { eventId: "a", start: 5, total: 6 }, liveRevision: 9,
  };
  const page: AgentPartPage = {
    sessionId: "s", eventId: "a", historySnapshotGeneration: 7, revision: 2, start: 3, total: 5,
    hasMoreBefore: true, parts: [part("p3", "三"), part("p4", "四")], contentRanges: [],
  };
  const merged = mergePartPage(event, page);
  assert.ok(merged);
  assert.deepEqual(merged.parts.map(item => item.id), ["p3", "p4", "p5"]);
  assert.deepEqual(merged.partWindow, { eventId: "a", start: 3, total: 6 });
  const ahead = mergePartPage(event, { ...page, total: 8 });
  assert.equal(ahead?.partWindow?.total, 8);
});

test("full copy reads every Part and each ranged text from one consistent version", async () => {
  const ranged = { ...part("p2", "后"), displayRanges: { text: { eventId: "a", partId: "p2", field: "text" as const, inlineBytes: 3, totalBytes: 6, upstreamTruncated: false, historySnapshotGeneration: 7, revision: 4 } } };
  transport.parts = async (_session, _event, before) => before === 1
    ? { sessionId: "s", eventId: "a", historySnapshotGeneration: 7, revision: 4, start: 0, total: 3, hasMoreBefore: false, parts: [part("p1", "前")], contentRanges: [] }
    : { sessionId: "s", eventId: "a", historySnapshotGeneration: 7, revision: 4, start: 1, total: 3, hasMoreBefore: true, parts: [part("p2p", "中"), ranged], contentRanges: [] };
  transport.content = async (_session, _event, _range, offset) => ({
    sessionId: "s", eventId: "a", partId: "p2", field: "text", index: null, offset,
    nextOffset: null, totalBytes: 6, value: "续文", upstreamTruncated: false, historySnapshotGeneration: 7, revision: 4,
  });
  const event: SessionEvent = {
    eventId: "a", sequence: 0, kind: "assistantMessage", content: "",
    parts: [part("p2p", "中"), ranged], partWindow: { eventId: "a", start: 1, total: 3 }, liveRevision: 4,
  };
  assert.equal(await readFullMessageText("s", event), "前\n\n中\n\n后续文");
});

test("a changed revision fails instead of mixing copied versions", async () => {
  transport.parts = async (_session, _event, _before) => ({
    sessionId: "s", eventId: "a", historySnapshotGeneration: 7, revision: 5,
    start: 0, total: 1, hasMoreBefore: false, parts: [part("p1", "新")], contentRanges: [],
  });
  const event: SessionEvent = {
    eventId: "a", sequence: 0, kind: "assistantMessage", content: "",
    parts: [part("p1", "旧")], liveRevision: 4,
  };
  await assert.rejects(() => readFullMessageText("s", event), /changed/);
});
