import { expect, test } from "vitest";
import { CodexFacts } from "./codex-facts.ts";
import { FACTS } from "./input.ts";
test("official item pages retain the enclosing Turn across steering", () => {
  const facts = new CodexFacts(() => {});
  const user = (id: string, text: string) => ({ type: "userMessage", id, content: [{ type: "text", text }] });
  facts.observe({ request: { method: "thread/items/list", params: { threadId: "native" } }, message: { result: { data: [
    { turnId: "turn", item: user("u1", "initial") },
    { turnId: "turn", item: { id: "before", type: "agentMessage" } },
    { turnId: "turn", item: user("u2", "steered") },
    { turnId: "turn", item: { id: "after", type: "agentMessage" } },
  ] } } });
  for (const id of ["before", "after"]) {
    const update = facts.decorate("native", { sessionUpdate: "agent_message_chunk", messageId: id });
    expect(update._meta[FACTS].turn.id).toBe("turn");
  }
  expect(facts.decorate("other", { messageId: "after" })._meta).toBeUndefined();
});

test("live Turn timestamps use milliseconds and keep the reported duration", () => {
  const messages: any[] = [];
  const facts = new CodexFacts(message => messages.push(message));
  facts.begin({ sessionId: "native", prompt: [] });
  facts.observe({ message: { method: "turn/started", params: { threadId: "native",
    turn: { id: "turn", startedAt: 1795573067, completedAt: null, durationMs: null } } } });
  facts.observe({ message: { method: "turn/completed", params: { threadId: "native",
    turn: { id: "turn", completedAt: 1795573229, durationMs: 161793 } } } });
  expect(messages.map(message => message.params.update._meta[FACTS].turn)).toEqual([
    { id: "turn", startedAtMs: 1795573067000, completedAtMs: null, durationMs: null },
    { id: "turn", startedAtMs: 1795573067000, completedAtMs: 1795573229000, durationMs: 161793 },
  ]);
});

test.each([
  { timestamps: { startedAt: 10, completedAt: 12 }, start: 10000, end: 12000 },
  { timestamps: { startedAtMs: 10025, completedAtMs: 12008 }, start: 10025, end: 12008 },
])("history items recover the enclosing Turn timestamps for $timestamps", ({ timestamps, start, end }) => {
  const facts = new CodexFacts(() => {});
  facts.observe({ request: { method: "thread/turns/list", params: { threadId: "native" } },
    message: { result: { data: [{ id: "turn", ...timestamps }] } } });
  facts.observe({ request: { method: "thread/items/list", params: { threadId: "native" } },
    message: { result: { data: [{ turnId: "turn", item: { id: "reply", type: "agentMessage" } }] } } });
  const update = facts.decorate("native", { sessionUpdate: "agent_message_chunk", messageId: "reply" });
  expect(update._meta[FACTS].turn).toMatchObject({ id: "turn", startedAtMs: start, completedAtMs: end });
});

test("live binding uses the existing ACP control update and native-facts contract", () => {
  const messages: any[] = [];
  const facts = new CodexFacts(message => messages.push(message));
  facts.begin({ sessionId: "native", prompt: [], _meta: { [FACTS]: { requestId: "prompt-1" } } });
  facts.observe({ message: { method: "turn/started", params: { threadId: "native", turn: { id: "turn" } } } });
  expect(messages[0].params.update).toEqual({ sessionUpdate: "session_info_update", _meta: {
    [FACTS]: { version: 1, sessionId: "native", turn: { id: "turn", startedAtMs: undefined, completedAtMs: undefined, durationMs: undefined }, requestId: "prompt-1", binding: true },
  } });
});

test("a prompt claim follows its native Turn and opening item across replay", () => {
  const claim = { version: 1, sessionId: "core", turnId: "turn", userEventId: "user:turn",
    display: { kind: "userMessage", source: "composer", displayText: null, imageCount: 0 } };
  const facts = new CodexFacts(() => {});
  facts.begin({ sessionId: "native", prompt: [], _meta: { [FACTS]: { requestId: "prompt-1" } } }, claim);
  facts.observe({ message: { method: "turn/started", params: { threadId: "native", turn: { id: "turn" } } } });
  facts.observe({ message: { method: "item/started", params: { threadId: "native", turnId: "turn",
    item: { id: "opening", type: "userMessage", clientId: null } } } });
  facts.observe({ message: { method: "item/started", params: { threadId: "native", turnId: "turn",
    item: { id: "steered", type: "userMessage", clientId: "client-2" } } } });
  facts.observe({ message: { method: "item/completed", params: { threadId: "native", turnId: "turn",
    item: { id: "reply", type: "agentMessage" } } } });

  const opening = facts.decorate("native", { sessionUpdate: "user_message_chunk", messageId: "opening" });
  const steered = facts.decorate("native", { sessionUpdate: "user_message_chunk", messageId: "steered" });
  const reply = facts.decorate("native", { sessionUpdate: "agent_message_chunk", messageId: "reply" });
  expect(facts.claimFor("native", opening)).toEqual(claim);
  expect(facts.claimFor("native", steered)).toBeUndefined();
  expect(facts.claimFor("native", reply)).toEqual(claim);

  facts.forget("native");
  expect(facts.claimFor("native", opening)).toBeUndefined();
});

