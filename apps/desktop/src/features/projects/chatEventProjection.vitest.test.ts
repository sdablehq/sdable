import assert from "node:assert/strict";
import { test } from "vitest";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { AgentMessageUpdate, SessionEvent } from "../../types/session";
import { projectChatMessageUpdate } from "./chatEventProjection";

test("text order stays exact through tool-only changes, earlier and tail appends, replacement and truncation", () => {
  const surface = { kind: "established", sessionId: "session" } as const;
  const parts = [
    messagePartFixture({ id: "first", kind: "text", status: "running", text: "开头" }),
    messagePartFixture({ id: "tool", kind: "toolCall", status: "running", text: "工具输出" }),
    messagePartFixture({ id: "last", kind: "text", status: "running", text: "结尾" }),
  ];
  let events: SessionEvent[] = [];
  let revision = 0;
  const apply = (changes: AgentMessageUpdate["parts"], partCount = 3) => {
    const result = projectChatMessageUpdate(surface, null, events, {
      sessionId: "session", streamSessionId: "session", eventId: "assistant", historySnapshotGeneration: 1,
 revision: ++revision, sequence: 0, partCount, parts: changes,
    });
    assert.equal(result.status, "applied");
    events = result.events;
    assert.equal(events[0]!.content, events[0]!.parts.filter(part => part.kind === "text").map(part => part.text).join(""));
  };
  apply(parts.map((part, index) => ({ index, part, appendText: false })));
  apply([{ index: 1, part: { ...parts[1]!, status: "incomplete", text: "失败细节" }, appendText: false }]);
  assert.equal(events[0]!.content, "开头结尾");
  apply([{ index: 0, part: { ...parts[0]!, text: "🌿" }, appendText: true }]);
  apply([{ index: 2, part: { ...parts[2]!, text: "追加" }, appendText: true }]);
  assert.equal(events[0]!.content, "开头🌿结尾追加");
  apply([{ index: 0, part: { ...parts[0]!, text: "替换" }, appendText: false }]);
  apply([], 2);
  assert.equal(events[0]!.content, "替换");
  apply([{ index: 0, part: { ...parts[0]!, kind: "reasoning", text: "思考" }, appendText: false }], 2);
  assert.equal(events[0]!.content, "");
});

test("a display window accepts adjacent changes, ignores earlier ones and never appends behind a partial prefix", () => {
  const surface = { kind: "established", sessionId: "session" } as const;
  const ranged = messagePartFixture({ id: "p100", kind: "text", status: "running", text: "前 32K" });
  ranged.displayRanges = { text: { eventId: "assistant", partId: "p100", field: "text", inlineBytes: 5, totalBytes: 8_000_000, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } };
  let events: SessionEvent[] = [{
    eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "",
    parts: [ranged, messagePartFixture({ id: "p101", kind: "text", status: "running", text: "尾部" })],
    liveRevision: 1, partWindow: { eventId: "assistant", start: 100, total: 102 },
  }];
  const apply = (changes: AgentMessageUpdate["parts"], partCount: number, contentRanges: AgentMessageUpdate["contentRanges"] = []) => {
    const result = projectChatMessageUpdate(surface, null, events, {
      sessionId: "session", streamSessionId: "session", eventId: "assistant", historySnapshotGeneration: 1,
 revision: (events[0]!.liveRevision ?? 0) + 1, sequence: 0, partCount, parts: changes, contentRanges,
    });
    if (result.status === "applied") events = result.events;
    return result.status;
  };
  const added = messagePartFixture({ id: "p102", kind: "text", status: "running", text: "新活动" });
  assert.equal(apply([{ index: 102, part: added, appendText: false }], 103), "applied");
  assert.deepEqual(events[0]!.partWindow, { eventId: "assistant", start: 100, total: 103 });
  assert.deepEqual(events[0]!.parts.map(part => part.id), ["p100", "p101", "p102"]);

  const earlier = messagePartFixture({ id: "p000", kind: "text", status: "complete", text: "更早" });
  assert.equal(apply([{ index: 0, part: earlier, appendText: false }], 103), "applied");
  assert.deepEqual(events[0]!.parts.map(part => part.id), ["p100", "p101", "p102"]);

  const range = { eventId: "assistant", partId: "p100", field: "text" as const, inlineBytes: 5, totalBytes: 8_000_100, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 };
  assert.equal(apply([{ index: 100, part: { ...ranged, text: "追加" }, appendText: true }], 103, [range]), "applied");
  assert.equal(events[0]!.parts[0]!.text, "前 32K");
  assert.equal(events[0]!.parts[0]!.displayRanges?.text?.totalBytes, 8_000_100);

  assert.equal(apply([{ index: 106, part: added, appendText: false }], 107), "ignored");
  assert.equal(apply([], 50), "ignored");
});

test("retry wait binds to the updated assistant event and is cleared only by a newer update", () => {
  const surface = { kind: "established", sessionId: "session" } as const;
  const retry = { reason: "rate limited", attempt: 2, maxAttempts: 4, nextRetryAt: "2026-10-02T12:00:05.000Z" };
  const result = projectChatMessageUpdate(surface, null, [], {
    sessionId: "session", streamSessionId: "session", eventId: "assistant", historySnapshotGeneration: 1,
 revision: 1, sequence: 0, partCount: 0, parts: [], internalRetry: retry,
  });
  assert.equal(result.status, "applied");
  assert.deepEqual(result.internalRetry, { eventId: "assistant", ...retry });

  const stale = projectChatMessageUpdate(surface, null, result.events, {
    sessionId: "session", streamSessionId: "session", eventId: "assistant", historySnapshotGeneration: 1,
 revision: 1, sequence: 0, partCount: 0, parts: [], internalRetry: null,
  }, null, result.internalRetry);
  assert.equal(stale.status, "ignored");
  assert.deepEqual(stale.internalRetry, { eventId: "assistant", ...retry });

  const cleared = projectChatMessageUpdate(surface, null, result.events, {
    sessionId: "session", streamSessionId: "session", eventId: "assistant", historySnapshotGeneration: 1,
 revision: 2, sequence: 0, partCount: 0, parts: [], internalRetry: null,
  }, null, result.internalRetry);
  assert.equal(cleared.status, "applied");
  assert.equal(cleared.internalRetry, null);
});

test("new tail text, middle replacement and truncation share the ordered text summary", async () => {
  const { primeChatEvents } = await import("./history/projectionIndex");
  const { historyWorkMetrics, resetHistoryWorkMetrics } = await import("./history/historyWorkMetrics");
  for (const size of [100, 1000]) {
    let events: SessionEvent[] = [{ eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "",
      parts: Array.from({ length: size }, (_, i) => messagePartFixture({ id: `tool${i}`, kind: "toolCall", status: "complete", text: "tool" })) }];
    primeChatEvents(events);
    let revision = 0;
    const apply = (index: number, part: SessionEvent["parts"][number] | null, partCount: number, appendText = false) => {
      const result = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
        sessionId: "session", streamSessionId: "stream", eventId: "assistant", sequence: 0, historySnapshotGeneration: 1,
 revision: ++revision, partCount, parts: part ? [{ index, part, appendText }] : [],
      });
      assert.equal(result.status, "applied"); events = result.events;
    };
    const text = (id: string, value: string) => messagePartFixture({ id, kind: "text", status: "running", text: value });
    resetHistoryWorkMetrics();
    apply(size, text("tail", "+"), size + 1);
    assert.ok(historyWorkMetrics.slotsRead < 120, JSON.stringify({ size, ...historyWorkMetrics }));
    assert.equal(events[0]!.content, "+");
    apply(Math.floor(size / 2), text("middle", "中"), size + 1);
    assert.equal(events[0]!.content, "中+");
    apply(Math.floor(size / 2), text("middle", "段"), size + 1, true);
    assert.equal(events[0]!.content, "中段+");
    apply(size, text("tail", "尾"), size + 1);
    assert.equal(events[0]!.content, "中段尾");
    apply(0, null, size);
    assert.equal(events[0]!.content, "中段");
    apply(Math.floor(size / 2), messagePartFixture({ id: "middle", kind: "reasoning", status: "complete", text: "隐藏思考" }), size);
    assert.equal(events[0]!.content, "");
    apply(size, text("new-tail", "新"), size + 1);
    assert.equal(events[0]!.content, "新");
    apply(0, null, 0);
    assert.equal(events[0]!.content, "");
  }
});
