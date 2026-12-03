import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent } from "../../types/session";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  });
test("无 Part 的结果不进入聊天流，原 Part 加载后只出现一次", async () => {
  const result: SessionEvent = { eventId: "user-input:historical", sequence: 1, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [{ id: "response", kind: "text", text: "历史答案", status: "complete", toolName: null, arguments: JSON.stringify({ assistantEventId: "missing", afterPartId: "missing" }), argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
  host = document.body.appendChild(document.createElement("div"));
  const render = async (events: SessionEvent[]) => await renderReact(<AssistantThread {...assistantThreadFixtureProps({ projectId: "history", sessionId: "history", readOnly: true, events })}/>, { container: host! });
  await render([result]);
  expect(host.querySelector(".assistant-thread")?.getAttribute("data-empty")).toBe("true");
  expect(host.textContent).not.toContain("历史答案");
  const origin: SessionEvent = { eventId: "missing", sequence: 0, kind: "assistantMessage", content: "", parts: [{ ...result.parts[0]!, id: "missing", kind: "toolCall", text: "", toolName: "provider-tool", arguments: "{}", result: "done" }] };
  await render([origin, result]);
  await vi.waitFor(() => expect(host!.querySelectorAll(".interaction-result-surface")).toHaveLength(1));
  expect(host.querySelector<HTMLElement>(".interaction-result-surface")!.checkVisibility()).toBe(true);
  await render([origin, result]);
  await vi.waitFor(() => expect(host!.querySelectorAll(".interaction-result-surface")).toHaveLength(1));
});
