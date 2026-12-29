import { expect, test, vi } from "vitest";
import { NotificationHooks, trustNotificationHook } from "./notifications.ts";
import type { Wire } from "./wire.ts";

const meta = () => ({ "sdable.com/notifications": { version: 1, token: "private" } });
const event = { session_id: "s", hook_event_name: "PostToolUse" };
test("only one live boundary consumes the additional context, without forwarding the token", async () => {
  const sent: Wire[] = [];
  const hooks = new NotificationHooks(m => sent.push(m));
  const input = meta();
  const end = hooks.begin("s", input);
  expect(input).toEqual({});
  expect(await hooks.output({ ...event, session_id: "other" })).toEqual({});
  expect(await hooks.output({ ...event, agent_id: "child" })).toEqual({});
  const pending = hooks.output(event);
  expect(await hooks.output(event)).toEqual({});
  expect(sent).toHaveLength(1);
  expect(sent[0]?.params).toEqual({ sessionId: "s", token: "private", expiresAt: expect.any(Number) });
  expect(hooks.resolve({ id: "connector" })).toBe(false);
  expect(hooks.resolve({ id: sent[0]?.id, result: { instructions: "recheck", context: { version: 2 } } })).toBe(true);
  expect(await pending).toEqual({ hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext: 'recheck\n\n{"version":2}' } });
  end();
  expect(await hooks.output(event)).toEqual({});
});

test("cancel and replacement discard late replies without swallowing connector RPC", async () => {
  const sent: Wire[] = [];
  const hooks = new NotificationHooks(m => sent.push(m));
  const end = hooks.begin("s", meta());
  const pending = hooks.output(event);
  hooks.begin("s", meta());
  end();
  expect(await pending).toEqual({});
  const next = hooks.output(event);
  expect(hooks.resolve({ id: sent[0]?.id, result: { instructions: "stale" } })).toBe(true);
  hooks.end("s");
  expect(await next).toEqual({});
  expect(sent).toHaveLength(2);
});

test("a missing channel or a timeout leaves the task alone and frees the next boundary", async () => {
  vi.useFakeTimers();
  try {
    const sent: Wire[] = [];
    const hooks = new NotificationHooks(m => sent.push(m));
    hooks.begin("s", {});
    expect(await hooks.output(event)).toEqual({});
    expect(sent).toHaveLength(0);
    hooks.begin("s", meta());
    const missed = hooks.output(event);
    await vi.advanceTimersByTimeAsync(1600);
    expect(await missed).toEqual({});
    const retry = hooks.output(event);
    expect(sent).toHaveLength(2);
    hooks.resolve({ id: sent[0]?.id, result: { instructions: "stale" } });
    hooks.resolve({ id: sent[1]?.id, result: { instructions: "current" } });
    expect((await retry).hookSpecificOutput.additionalContext).toBe("current");
  } finally {
    vi.useRealTimers();
  }
});

test("trust only a unique managed hook and tolerate missing optional support", async () => {
  const calls: Wire[] = [];
  const peer = { request: async (_method: string, params: Wire) => { calls.push(params); throw new Error("unsupported"); } };
  const row = { command: "owned", key: "k", currentHash: "hash" };
  await trustNotificationHook(peer, "cwd", [row, row], "owned");
  await trustNotificationHook(peer, "cwd", [{...row, command: "foreign"}], "owned");
  expect(calls).toHaveLength(0);
  await trustNotificationHook(peer, "cwd", [row], "owned");
  expect(calls).toEqual([{ cwd: "cwd", hooks: [{ key: "k", currentHash: "hash" }] }]);
});
