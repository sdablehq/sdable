import { expect, test } from "vitest";
import {
  correlate,
  findPersistentPosition,
  parameterDimension,
  resolveModelSelection,
  type Session,
  type SdkRunEvent,
} from "../../../apps/desktop/sidecars/cursor-sdk/sdable-cursor-sdk.ts";

function userEvent(seq: number, text: string): SdkRunEvent {
  return {
    runId: "run-1",
    seq,
    offset: `offset-${seq}`,
    eventType: "run_stream_event",
    payload: {
      schemaVersion: 1,
      type: "sdk_message",
      message: {
        type: "user",
        agent_id: "agent-1",
        run_id: "run-1",
        message: { role: "user", content: [{ type: "text", text }] },
      },
    },
  };
}

function sessionWith(events: SdkRunEvent[], claims: Array<{ text: string; afterSeq: number | null }>): {
  session: Session;
  settled: Array<{ text: string; position: unknown }>;
} {
  const settled: Array<{ text: string; position: unknown }> = [];
  const session = {
    agent: { agentId: "agent-1", send: async () => ({}), close: () => {} },
    store: {
      runEvents: {
        list: async () => ({ items: events }),
      },
    },
    attributed: new Set<number>(),
    initialPending: true,
    steerClaims: claims.map(claim => ({
      text: claim.text,
      afterSeq: claim.afterSeq,
      settle: (position: unknown) => settled.push({ text: claim.text, position }),
      fail: () => {},
    })),
  } as unknown as Session;
  return { session, settled };
}

test("initial input is skipped and same-text appends settle in persistent order", async () => {
  const events = [
    userEvent(1, "first prompt"),
    userEvent(2, "same text"),
    userEvent(3, "same text"),
  ];
  const { session, settled } = sessionWith(events, [
    { text: "same text", afterSeq: 1 },
    { text: "same text", afterSeq: 2 },
  ]);
  await correlate(session, "run-1");
  expect(settled.map(item => (item.position as { seq: number }).seq)).toEqual([2, 3]);
  expect(session.attributed.has(1)).toBe(true);
});

test("an event that arrives before the receipt is kept for the later claim", async () => {
  const events = [userEvent(1, "first prompt"), userEvent(2, "late ack")];
  const { session, settled } = sessionWith(events, []);
  await correlate(session, "run-1");
  expect(settled).toEqual([]);
  session.steerClaims.push({
    text: "late ack",
    afterSeq: 1,
    settle: position => settled.push({ text: "late ack", position }),
    fail: () => {},
  });
  await correlate(session, "run-1");
  expect(settled).toEqual([
    { text: "late ack", position: { outcome: "complete_delivered", runId: "run-1", seq: 2, offset: "offset-2" } },
  ]);
});

test("a repeated notification settles the claim once", async () => {
  const events = [userEvent(1, "first prompt"), userEvent(2, "appended")];
  const { session, settled } = sessionWith(events, [{ text: "appended", afterSeq: 1 }]);
  await correlate(session, "run-1");
  await correlate(session, "run-1");
  expect(settled).toHaveLength(1);
});

test("an event with different text is not attributed to the current claim", async () => {
  const events = [userEvent(1, "first prompt"), userEvent(2, "other")];
  const { session, settled } = sessionWith(events, [{ text: "expected", afterSeq: 1 }]);
  await correlate(session, "run-1");
  expect(settled).toEqual([]);
  expect(session.attributed.has(2)).toBe(false);
});

test("raw SDK catalog values resolve to native params before send", () => {
  const catalog = [
    {
      id: "composer-2-fast",
      displayName: "Composer 2 Fast",
      parameters: [
        { id: "effort", displayName: "Reasoning", values: [{ value: "low" }, { value: "high" }] },
        { id: "request-context", displayName: "Context", values: [{ value: "large" }] },
        { id: "tier", displayName: "Speed", values: [{ value: "standard" }, { value: "fast" }] },
      ],
    },
  ];
  expect(
    resolveModelSelection(catalog, {
      model: "composer-2-fast",
      reasoningEffort: "high",
      serviceTier: "fast",
    }),
  ).toEqual({
    id: "composer-2-fast",
    params: [
      { id: "effort", value: "high" },
      { id: "tier", value: "fast" },
    ],
  });
  expect(parameterDimension({ id: "request-context", displayName: "Context" })).toBe("other");
  expect(() =>
    resolveModelSelection(catalog, {
      model: "composer-2-fast",
      reasoningEffort: "max",
    }),
  ).toThrow("does not support reasoning value max");
  expect(() =>
    resolveModelSelection([{ id: "composer-2-fast", displayName: "Fast" }], {
      model: "composer-2-fast",
      serviceTier: "fast",
    }),
  ).toThrow("does not declare a speed parameter");
});

test("a persisted claim skips the initial input and events at or before its cursor", async () => {
  const events = [
    userEvent(1, "same text"),
    userEvent(2, "same text"),
    userEvent(3, "same text"),
  ];
  const first = await findPersistentPosition(sessionWith(events, []).session, "run-1", "same text", null);
  expect(first?.seq).toBe(2);

  const afterCursor = await findPersistentPosition(
    sessionWith(events, []).session,
    "run-1",
    "same text",
    2,
  );
  expect(afterCursor?.seq).toBe(3);

  const atCursor = await findPersistentPosition(
    sessionWith([userEvent(1, "same text"), userEvent(2, "same text")], []).session,
    "run-1",
    "same text",
    2,
  );
  expect(atCursor).toBeUndefined();

  const consumed = sessionWith(events, []).session;
  await findPersistentPosition(consumed, "run-1", "same text", 2);
  expect(await findPersistentPosition(consumed, "run-1", "same text", 2)).toBeUndefined();
});
