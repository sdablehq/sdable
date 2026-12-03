import { hooks, harness, assistant, page } from "../useAgentHistory.fixture.test";
import { assert } from "vitest";
import { test } from "vitest";
import { historyWorkMetrics as work, resetHistoryWorkMetrics } from "./historyWorkMetrics";

test("real history hook tail frames visit and copy bounded slots with 100/1000 messages and Parts", async () => {
  const results: unknown[] = [];
  for (const size of [100, 1000]) {
    const h = harness();
    h.args.session = { ...h.args.session, sessionSpace: "principles" };
    try {
      await h.render(); await h.act(() => {});
      const messages = Array.from({ length: size }, (_, i) => ({ ...assistant(String(i)), eventId: `m${i}`, sequence: i }));
      const tail = messages.at(-1)!;
      tail.parts = Array.from({ length: size }, (_, i) => ({ ...tail.parts[0]!, id: `p${i}`, text: i === size - 1 ? "tail" : "", kind: i === size - 1 ? "text" as const : "toolCall" as const }));
      tail.content = "tail";
      h.requests.shift()!({ ...page(""), messages, steeringBoundaries: [] }); await h.act(() => {});
      const old = (await h.read()).events;
      const first = old[0]; const oldTail = old.at(-1)!;
      resetHistoryWorkMetrics();
      for (let revision = 0; revision < 3; revision++) {
        await hooks.update({ sessionId: "session", streamSessionId: "stream", eventId: tail.eventId, sequence: size - 1,
          historySnapshotGeneration: 1, revision: revision + 1, partCount: size,
          parts: [{ index: size - 1, part: { ...tail.parts.at(-1)!, text: "+" }, appendText: true }] });
        h.frame();
      }
      const measured = { size, ...work }; results.push(measured);
      assert.ok(measured.slotsRead < 350, JSON.stringify(measured));
      assert.ok(measured.slotsCopied < 350, JSON.stringify(measured));
      assert.ok(measured.indexVisits <= 200, JSON.stringify(measured));
      assert.equal((await h.read()).events[0], first);
      assert.equal(old.at(-1), oldTail);
      assert.equal(oldTail.content, "tail");
      assert.equal((await h.read()).events.at(-1)!.content, "tail+++");
      assert.equal(h.calls.filter(call => call[5] === false).length, 1);
    } finally { await h.dispose(); }
  }
  console.info("history incremental work", JSON.stringify(results));
});

test("real hook appends a new text Part after 100/1000 tools without rescanning them", async () => {
  const results: unknown[] = [];
  for (const size of [100, 1000]) {
    const h = harness();
    h.args.session = { ...h.args.session, sessionSpace: "principles" };
    try {
      await h.render(); await h.act(() => {});
      const event = assistant("");
      event.parts = Array.from({ length: size }, (_, i) => ({ ...event.parts[0]!, id: `tool${i}`, text: "tool output", kind: "toolCall" as const }));
      h.requests.shift()!({ ...page(""), messages: [event], steeringBoundaries: [] }); await h.act(() => {});
      const before = (await h.read()).events[0]!;
      resetHistoryWorkMetrics();
      await hooks.update({ sessionId: "session", streamSessionId: "stream", eventId: "assistant", sequence: 1,
        historySnapshotGeneration: 1, revision: 1, partCount: size + 1,
        parts: [{ index: size, part: { ...assistant("+").parts[0]!, id: "new-text" }, appendText: false }] }); h.frame();
      const measured = { size, ...work }; results.push(measured);
      assert.ok(measured.slotsRead < 120, JSON.stringify(measured));
      assert.ok(measured.slotsCopied < 80, JSON.stringify(measured));
      assert.equal((await h.read()).events[0]!.content, "+");
      assert.equal((await h.read()).events[0]!.parts[0], before.parts[0]);
      assert.equal(before.parts.length, size);
      assert.equal(before.content, "");
      assert.equal(h.calls.filter(call => call[5] === false).length, 1);
    } finally { await h.dispose(); }
  }
  console.info("history new text Part work", JSON.stringify(results));
});
