import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { AgentTurn, SessionEvent, SessionMessagePartStatus } from "../../types/session";
import { MarkdownView } from "../../components/ui/MarkdownView";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });

test("聊天在片段生成结束后绘图并显示中断错误", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const render = async (status: SessionMessagePartStatus, text: string, running: boolean, interrupted = false, turn: AgentTurn | null = null) => {
    const event: SessionEvent = { eventId: "message", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "part", kind: "text", text: text, status, toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
    event.interrupted = interrupted;
    await renderReact(<AssistantThread {...assistantThreadFixtureProps({ events: [event], isRunning: running, turn })} />, { container: host! });
  };
  await render("running", "```mermaid\nflowchart LR\nA -->", true);
  await vi.waitFor(() => expect(host!.textContent).toContain("内容生成中"));
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await render("complete", "```mermaid\nflowchart LR\nA --> B\n```", true);
  await vi.waitFor(() => expect(host!.querySelector('[aria-label="图形滚动区域"] svg')).not.toBeNull(), { timeout: 10000 });
  expect(host!.querySelector('[aria-label="图形滚动区域"]')?.textContent).toContain("B");
  await render("running", "```mermaid\nflowchart LR\nA -->", false, true);
  await vi.waitFor(() => expect(host!.querySelector('[role="alert"]')).not.toBeNull());
  expect(host!.textContent).not.toContain("内容生成中");
  const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "message", model: null, reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "completed", phase: "terminal", outcome: "completed", providerTurnId: null, startedAtMs: 1000, finishedAtMs: 2000, error: null, revision: 1 };
  await render("running", "```mermaid\nflowchart LR\nA -->", true, false, turn);
  await vi.waitFor(() => expect(host!.querySelector('[role="alert"]')).not.toBeNull());
  expect(host!.textContent).not.toContain("内容生成中");
});

test("聊天只将准确的 mermaid 标记作为图形", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const text = ["mermaid", "mermaid-example", "mermaid.js", "js"].map(language => `\`\`\`${language}\nflowchart LR\nA --> B\n\`\`\``).join("\n\n");
  const event: SessionEvent = { eventId: "message", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "part", kind: "text", text, status: "complete", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ events: [event] })} />, { container: host! });
  await vi.waitFor(() => expect(host!.querySelectorAll('section[aria-label="Mermaid 图形"]')).toHaveLength(1));
  expect(host!.querySelectorAll("pre code").length).toBe(3);
  for (const code of host!.querySelectorAll("pre code")) expect(code.textContent).toContain("A --> B");
  await renderReact(<MarkdownView content={text} />, { container: host! });
  await vi.waitFor(() => expect(host!.querySelectorAll('section[aria-label="Mermaid 图形"]')).toHaveLength(1));
  expect(host!.querySelectorAll("pre code").length).toBe(3);
});
