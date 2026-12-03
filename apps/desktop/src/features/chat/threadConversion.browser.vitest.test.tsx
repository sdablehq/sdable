import { afterEach, expect, test, vi } from "vitest";
import { toThreadMessage } from "./AssistantThread";
import type { PresentedGroup } from "./presentation/contract";
import type { SessionEvent, SessionMessagePart } from "../../types/session";

afterEach(() => vi.restoreAllMocks());

const argumentsText = JSON.stringify({ command: "x".repeat(100_000), end: "ENDMARK" });
const event: SessionEvent = {
  eventId: "assistant", sequence: 0, kind: "assistantMessage", content: "", parts: [],
};

function toolPart(): SessionMessagePart {
  return {
    id: "tool:1", kind: "toolCall", text: "", toolName: "Shell",
    arguments: argumentsText, argumentsTruncated: false,
    result: "done", resultTruncated: false, actionExecutionId: null, status: "running",
  };
}

function converted(group: PresentedGroup) {
  const message = toThreadMessage({ ...event, parts: [toolPart()] }, [group]);
  return message.content[0] as unknown as { type: string; args: unknown; argsText: string; result?: unknown };
}

test("a large tool payload stays raw until its card is expanded", () => {
  const parse = vi.spyOn(JSON, "parse");
  const part = toolPart();
  const output = converted({ kind: "part", part });
  expect(output.type).toBe("tool-call");
  expect(output.argsText).toBe(argumentsText);
  expect(output.args).toEqual({});
  expect(parse.mock.calls.some(([value]) => value === argumentsText)).toBe(false);
});

test("an activity group projects live Parts by reference instead of serializing them", () => {
  const part = toolPart();
  const output = converted({ kind: "agentActivity", id: "activity:tool", items: [part], status: "running",
    cover: part, staticCover: part, genericCover: part, lastTool: part, lastReasoning: null, activeTool: part,
    activeCount: 1, runningCount: 1, detailCount: 0, coverActive: true });
  expect(output.argsText).toBe("");
  const args = output.args as { items: SessionMessagePart[]; status: string };
  expect(args.items[0]).toBe(part);
});
