import { expect, test } from "vitest";
import { TurnInstructions } from "./turn-instructions.ts";

const supplement = (instructions: string, context?: unknown) => ({ version: 1, instructions, context });
const blocks = [{ type: "text", text: "continue" }, { type: "image", mimeType: "image/png", data: "AA==" }];

function submit(sessionId: string, prompt: string) {
  return { hook_event_name: "UserPromptSubmit", session_id: sessionId, prompt };
}

test("delivers the turn supplement once and matches the exact prompt body while pending", () => {
  const hooks = new TurnInstructions();
  const pending = hooks.prepare("native-session", blocks, supplement("Sdable instruction", { title: "<system-reminder>" }))!;
  expect(pending.segments).toEqual(["continue"]);
  expect(hooks.output(submit("other-session", "continue"))).toEqual({});
  expect(hooks.output(submit("native-session", "something else"))).toMatchObject({ decision: "block" });
  expect(hooks.output(submit("native-session", "continue"))).toEqual({
    hookSpecificOutput: {
      hookEventName: "UserPromptSubmit",
      additionalContext: 'Sdable instruction\n\n{"title":"<system-reminder>"}',
    },
  });
  expect(pending.response).toBe("returned");
});

test("same-turn follow-ups with the same or other text enter the turn without a second delivery", () => {
  const hooks = new TurnInstructions();
  hooks.prepare("native-session", blocks, supplement("Sdable instruction"));
  expect(hooks.output(submit("native-session", "continue")).hookSpecificOutput.additionalContext).toBe("Sdable instruction");
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
  expect(hooks.output(submit("native-session", "a different follow-up"))).toEqual({});
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
});

test("context-only supplements are delivered and an empty supplement is skipped", () => {
  const hooks = new TurnInstructions();
  expect(hooks.prepare("native-session", blocks, supplement("", {}))).toBeUndefined();
  const contextOnly = hooks.prepare("native-session", blocks, supplement("", { humanInteractions: [] }))!;
  expect(JSON.parse(hooks.output(submit("native-session", "continue")).hookSpecificOutput.additionalContext))
    .toEqual({ humanInteractions: [] });
  hooks.finish("native-session", contextOnly);
});

test("cancellation rejects a late callback before or after delivery", () => {
  const hooks = new TurnInstructions();
  const first = hooks.prepare("native-session", blocks, supplement("First"))!;
  hooks.cancel("native-session");
  expect(hooks.output(submit("native-session", "continue"))).toMatchObject({ decision: "block" });
  hooks.finish("native-session", first);
  const second = hooks.prepare("native-session", blocks, supplement("Second"))!;
  hooks.finish("native-session", first);
  expect(hooks.output(submit("native-session", "continue")).hookSpecificOutput.additionalContext).toBe("Second");
  hooks.cancel("native-session");
  expect(hooks.output(submit("native-session", "continue"))).toMatchObject({ decision: "block" });
  expect(hooks.output(submit("native-session", "a follow-up"))).toMatchObject({ decision: "block" });
  hooks.finish("native-session", second);
});

test("a session without a pending first instruction allows input", () => {
  const hooks = new TurnInstructions();
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
  const pending = hooks.prepare("native-session", blocks, supplement("Sdable instruction"))!;
  hooks.finish("native-session", pending);
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
});

test("a steering supplement is delivered for its ordered text and only once", () => {
  const hooks = new TurnInstructions();
  const steering = hooks.prepareSteering("native-session", blocks, supplement("Steering instruction"))!;
  expect(steering.segments).toEqual(["continue"]);
  expect(hooks.output(submit("native-session", "other text"))).toEqual({});
  expect(hooks.output(submit("native-session", "continue"))).toMatchObject({
    hookSpecificOutput: { additionalContext: "Steering instruction" },
  });
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
});

test("an image-only steering supplement matches its empty body and clears explicitly", () => {
  const hooks = new TurnInstructions();
  hooks.prepareSteering("native-session", [{ type: "image", mimeType: "image/png", data: "AA==" }], supplement("Image instruction"));
  expect(hooks.output(submit("native-session", ""))).toMatchObject({
    hookSpecificOutput: { additionalContext: "Image instruction" },
  });
  hooks.prepareSteering("native-session", blocks, supplement("Late instruction"));
  hooks.clearSteering("native-session");
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
});

test("steering and first-turn supplements do not consume each other", () => {
  const hooks = new TurnInstructions();
  hooks.prepare("native-session", blocks, supplement("First instruction"));
  expect(hooks.output(submit("native-session", "continue")).hookSpecificOutput.additionalContext).toBe("First instruction");
  hooks.prepareSteering("native-session", blocks, supplement("Steering instruction"));
  expect(hooks.output(submit("native-session", "continue")).hookSpecificOutput.additionalContext).toBe("Steering instruction");
  expect(hooks.output(submit("native-session", "continue"))).toEqual({});
});

test("sequential steering supplements retain their own submissions", () => {
  const hooks = new TurnInstructions();
  hooks.prepareSteering("native-session", [{ type: "text", text: "first body" }], supplement("First steering"));
  hooks.prepareSteering("native-session", [{ type: "text", text: "second body" }], supplement("Second steering"));
  expect(hooks.output(submit("native-session", "second body")).hookSpecificOutput.additionalContext).toBe("Second steering");
  expect(hooks.output(submit("native-session", "first body")).hookSpecificOutput.additionalContext).toBe("First steering");
  expect(hooks.output(submit("native-session", "first body"))).toEqual({});
});
