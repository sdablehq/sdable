import { expect, test } from "vitest";
import { projectClaudeHistory, mergeClaudeReplay } from "./claude-history.ts";
import { INPUT_MATCH, ITEM } from "./input.ts";
const attachment = (uuid: string, parentUuid: string, text: string) => ({ uuid, parentUuid, type: "attachment", attachment: { type: "hook_additional_context", hookEvent: "Stop", content: [text] } });
const supplement = (sessionId: string, turnId: string, eventId: string) => `instructions\n\n${JSON.stringify({
  toolContext: { target: { sessionId, turnId }, sources: { currentInput: { sessionId, turnId, eventId } } },
})}`;
const submitAttachment = (uuid: string, parentUuid: string, text: string, overrides: Record<string, unknown> = {}) => ({
  uuid, parentUuid, type: "attachment", sessionId: "session",
  attachment: { type: "hook_additional_context", hookEvent: "UserPromptSubmit", content: [text] }, ...overrides,
});
const userChunk = (messageId: string) => ({ sessionUpdate: "user_message_chunk", messageId, content: { type: "text", text: messageId } });

test("the native branch annotates completed messages and never invents user input", () => {
  const history = projectClaudeHistory([
    { uuid: "first", type: "user", message: { content: "initial" } },
    { uuid: "before", parentUuid: "first", type: "assistant", message: { id: "api-before", content: [] } },
    attachment("hook", "before", "steering body"),
    { uuid: "summary", parentUuid: "hook", type: "system", subtype: "stop_hook_summary", hookAdditionalContext: "steering body" },
    { uuid: "after", parentUuid: "summary", type: "assistant", message: { id: "api-after", content: [] } },
  ], "after", "session");
  const updates = mergeClaudeReplay(["api-before", "api-after"].map(messageId => ({ sessionUpdate: "agent_message_chunk", messageId, content: { type: "text", text: messageId } })), history);
  expect(updates.map(u => u.messageId)).toEqual(["api-before", "api-after"]);
  expect(updates.every(u => u._meta[ITEM] === "completed")).toBe(true);
  expect(updates.some(u => u.sessionUpdate === "user_message_chunk")).toBe(false);
});

test("a missing or cyclic parent is rejected", () => {
  expect(() => projectClaudeHistory([attachment("a", "missing", "context")], "a", "session")).toThrow("omitted parent");
  expect(() => projectClaudeHistory([attachment("a", "a", "context")], "a", "session")).toThrow("cycle");
});

test("a direct UserPromptSubmit attachment matches only its own native user message", () => {
  const history = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook-1", "user-1", supplement("s", "turn-1", "user:turn-1")),
    { uuid: "api", parentUuid: "hook-1", type: "assistant", message: { id: "api", content: [] } },
    { uuid: "user-2", parentUuid: "api", type: "user", message: { content: "other" } },
  ], "user-2", "session");
  const updates = mergeClaudeReplay([userChunk("user-1"), userChunk("user-2")], history);
  expect(updates[0]!._meta[INPUT_MATCH]).toEqual({ version: 1, sessionId: "s", turnId: "turn-1", eventId: "user:turn-1" });
  expect(updates[1]!._meta?.[INPUT_MATCH]).toBeUndefined();
});

test("cross-session, sidechain, wrong-hook and malformed attachments are ignored", () => {
  const crossSession = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook", "user-1", supplement("s", "turn-1", "user:turn-1"), { sessionId: "elsewhere" }),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  expect(crossSession.inputs.size).toBe(0);
  const sidechain = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook", "user-1", supplement("s", "turn-1", "user:turn-1"), { isSidechain: true }),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  expect(sidechain.inputs.size).toBe(0);
  const wrongHook = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    { ...submitAttachment("hook", "user-1", supplement("s", "turn-1", "user:turn-1")), attachment: { type: "hook_additional_context", hookEvent: "Stop", content: ["context"] } },
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  expect(wrongHook.inputs.size).toBe(0);
  const malformed = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook", "user-1", "instructions without a tool context"),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  expect(malformed.inputs.size).toBe(0);
  const mismatched = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook", "user-1", `instructions\n\n${JSON.stringify({
      toolContext: { target: { sessionId: "s", turnId: "other" }, sources: { currentInput: { sessionId: "s", turnId: "turn-1", eventId: "user:turn-1" } } },
    })}`),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  expect(mismatched.inputs.size).toBe(0);
});

test("a UserPromptSubmit attachment belongs to its user message through the direct attachment chain", () => {
  const history = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    { uuid: "environment", parentUuid: "user-1", type: "attachment", sessionId: "session", attachment: { type: "environment", content: [] } },
    { uuid: "skills", parentUuid: "environment", type: "attachment", sessionId: "session", attachment: { type: "skill_listing", content: [] } },
    submitAttachment("hook", "skills", supplement("s", "turn-1", "user:turn-1")),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  const updates = mergeClaudeReplay([userChunk("user-1")], history);
  expect(updates[0]!._meta[INPUT_MATCH]).toEqual({ version: 1, sessionId: "s", turnId: "turn-1", eventId: "user:turn-1" });
});

test("an attachment separated from the user message by a non-attachment stays unmatched", () => {
  const history = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    { uuid: "api", parentUuid: "user-1", type: "assistant", message: { id: "api", content: [] } },
    submitAttachment("hook", "api", supplement("s", "turn-1", "user:turn-1")),
  ], "hook", "session");
  expect(history.inputs.size).toBe(0);
});

test("all content blocks of one native message share its match", () => {
  const history = projectClaudeHistory([
    { uuid: "user-1", type: "user", message: { content: "body" } },
    submitAttachment("hook", "user-1", supplement("s", "turn-1", "user:turn-1")),
    { uuid: "api", parentUuid: "hook", type: "assistant", message: { id: "api", content: [] } },
  ], "api", "session");
  const updates = mergeClaudeReplay([
    userChunk("user-1"),
    { sessionUpdate: "user_message_chunk", messageId: "user-1", content: { type: "text", text: "second block" } },
  ], history);
  expect(updates.every(update => update._meta[INPUT_MATCH]?.turnId === "turn-1")).toBe(true);
});
