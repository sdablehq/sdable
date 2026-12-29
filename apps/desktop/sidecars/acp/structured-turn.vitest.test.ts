import { expect, test } from "vitest";
import { StructuredTurn } from "./structured-turn.ts";
import type { Wire } from "./wire.ts";

const schema = { type: "object", properties: { count: { type: "integer" } } };
const key = "sdable.com/structured-output";

test("Codex binds one schema and one final result to the original thread and turn", () => {
  const turn = new StructuredTurn(schema);
  turn.opened("main");
  expect(turn.codexSchema("main")).toBeUndefined();
  expect(() => turn.begin("other")).toThrow();
  turn.begin("main");
  expect(turn.codexSchema("title")).toBeUndefined();
  expect(turn.codexSchema("main")).toEqual(schema);
  expect(() => turn.codexSchema("main")).toThrow();
  const reply = (threadId: string, turnId: string, text: string, phase = "final_answer") =>
    turn.observeCodex({ message: { method: "item/completed", params: {
      threadId, turnId, item: { type: "agentMessage", phase, text },
    } } });
  reply("main", "one", '{"count":1}');
  reply("title", "one", "a title");
  reply("main", "one", "progress", "commentary");
  reply("main", "other", "unrelated");
  turn.observeCodex({ request: { method: "turn/start", params: { threadId: "main" } },
    message: { result: { turn: { id: "one" } } } });
  const result: Wire = { stopReason: "end_turn", _meta: { usage: 3 } };
  turn.finish("codex", result);
  expect(result._meta).toEqual({ usage: 3, [key]: { version: 1, text: '{"count":1}' } });
  expect(() => turn.begin("main")).toThrow();
});

test("Claude preserves connector options and accepts only a top-level SDK success", () => {
  const turn = new StructuredTurn(schema);
  const params: Wire = { _meta: { claudeCode: { options: { model: "existing" }, emitRawSDKMessages: [{ type: "system" }] } } };
  turn.prepareClaude(params);
  turn.prepareClaude(params);
  expect(params._meta.claudeCode).toEqual({
    options: { model: "existing", outputFormat: { type: "json_schema", schema } },
    emitRawSDKMessages: [{ type: "system" }, { type: "result" }],
  });
  turn.opened("s");
  turn.begin("s");
  const message = { type: "result", subtype: "success", structured_output: { count: 2 } };
  turn.observeClaude({ sessionId: "other", message });
  turn.observeClaude({ sessionId: "s", message: { ...message, is_error: true } });
  turn.observeClaude({ sessionId: "s", message: { ...message, parent_tool_use_id: "nested" } });
  expect(() => turn.finish("claude", { stopReason: "end_turn" })).toThrow(/omitted/);
  turn.observeClaude({ sessionId: "s", message });
  const result: Wire = { stopReason: "end_turn" };
  turn.finish("claude", result);
  expect(result._meta[key]).toEqual({ version: 1, text: '{"count":2}' });
});

test("cancellations never return partial structured responses", () => {
  const turn = new StructuredTurn(schema);
  turn.opened("s");
  turn.begin("s");
  const result = { stopReason: "cancelled" };
  turn.finish("codex", result);
  expect(result).toEqual({ stopReason: "cancelled" });
  expect(() => turn.finish("codex", { stopReason: "end_turn" })).toThrow(/omitted/);
});
