import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentEventPage, AgentInternalRetry, SessionEvent } from "../../../types/session";
import { projectPageRetry, type RetryProjection } from "./historyReader";

const retry: AgentInternalRetry = {
  eventId: "assistant", reason: "rate limited", attempt: 2, maxAttempts: 4,
  nextRetryAt: "2026-10-02T12:00:05.000Z",
};

function page(generation: number, revision: number, value: AgentInternalRetry | null): AgentEventPage {
  const messages: SessionEvent[] = [{ eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts: [] }];
  return {
    messages, messageRevisions: { assistant: revision }, internalRetry: value,
    historySnapshotGeneration: generation, hasMore: false, beforeCursor: null,
    history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [],
  };
}

test("a page binds the retry wait to its assistant event so navigation can restore it", () => {
  const observed = projectPageRetry(page(2, 3, retry), [], { value: null, cursor: null });
  assert.deepEqual(observed.value, retry);
  assert.deepEqual(observed.cursor, { historySnapshotGeneration: 2, eventId: "assistant", revision: 3 });
});

test("a live update newer than the page keeps the current wait", () => {
  const current: RetryProjection = {
    value: retry, cursor: { historySnapshotGeneration: 2, eventId: "assistant", revision: 5 },
  };
  const stale = projectPageRetry(page(2, 3, retry), [], current);
  assert.deepEqual(stale.value, retry);
  const newerWithoutWait = projectPageRetry(page(2, 4, null), [], current);
  assert.equal(newerWithoutWait.value, retry);
});

test("an older generation or cleared activation does not resurrect a finished wait", () => {
  const current: RetryProjection = {
    value: retry, cursor: { historySnapshotGeneration: 3, eventId: "assistant", revision: 1 },
  };
  assert.equal(projectPageRetry(page(2, 9, retry), [], current).value, retry);
  const cleared = projectPageRetry(page(4, 1, null), [], { value: retry, cursor: { historySnapshotGeneration: 3, eventId: "assistant", revision: 1 } });
  assert.equal(cleared.value, null);
  assert.deepEqual(cleared.cursor, { historySnapshotGeneration: 4, eventId: "assistant", revision: 1 });
});
