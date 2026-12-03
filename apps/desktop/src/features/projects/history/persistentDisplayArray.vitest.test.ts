import { assert } from "vitest";
import type { SessionEvent } from "../../../types/session";
import { test } from "vitest";
import { updateDisplayArray, truncateDisplayArray } from "./persistentDisplayArray";
import { historyWorkMetrics, resetHistoryWorkMetrics } from "./historyWorkMetrics";

test("display array views preserve old versions, array protocol, truncation and independent branches", () => {
  const old = Array.from({ length: 1000 }, (_, i) => ({ i }));
  const updated = updateDisplayArray(old, 999, { i: -1 });
  const appended = updateDisplayArray(updated, 1000, { i: 1000 }, 1001);
  const truncated = truncateDisplayArray(appended, 3);
  const branch = updateDisplayArray(truncated, 3, { i: 5000 }, 4);
  assert.equal(old[999]!.i, 999);
  assert.equal(updated[999]!.i, -1);
  assert.equal(updated[0], old[0]);
  assert.equal(Array.isArray(updated), true);
  assert.deepEqual(branch.map(value => value.i), [0, 1, 2, 5000]);
  assert.deepEqual(JSON.parse(JSON.stringify(branch)), [{ i: 0 }, { i: 1 }, { i: 2 }, { i: 5000 }]);
  assert.equal(appended.at(-1)!.i, 1000);
  assert.equal(truncated.length, 3);
  resetHistoryWorkMetrics();
  updateDisplayArray(appended, 1000, { i: -2 });
  assert.ok(historyWorkMetrics.slotsCopied < 64);
});

test("independent append branches preserve message lookup and prior snapshots", async () => {
  const { projectChatMessageUpdate } = await import("../chatEventProjection");
  const { primeChatEvents } = await import("./projectionIndex");
  const assistant = (content: string): SessionEvent => ({ eventId: "assistant", sequence: 1, kind: "assistantMessage", content, parts: [{ id: "p", kind: "text", text: content, status: "running", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] });
  const base = [assistant("base")]; primeChatEvents(base);
  const surface = { kind: "established", sessionId: "session" } as const;
  const append = (events: typeof base, id: string, sequence: number, revision = 1) => projectChatMessageUpdate(surface, null, events,
    { sessionId: "session", streamSessionId: "stream", eventId: id, sequence, historySnapshotGeneration: 1,
 revision, partCount: 1, parts: [{ index: 0, part: assistant(id).parts[0]!, appendText: false }] }).events;
  const first = append(base, "a", 2);
  const second = append(base, "b", 3);
  const updated = append(first, "a", 2, 2);
  assert.deepEqual(updated.map(event => event.eventId), ["assistant", "a"]);
  assert.deepEqual(second.map(event => event.eventId), ["assistant", "b"]);
  assert.equal(first[1]!.liveRevision, 1);
  assert.equal(updated[1]!.liveRevision, 2);
});
