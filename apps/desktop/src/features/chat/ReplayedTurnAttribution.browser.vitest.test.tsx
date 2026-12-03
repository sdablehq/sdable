import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentTurn, SessionEvent } from "../../types/session";
import "../../styles/app.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact(); host = undefined; clearMocks(); });

const settledTurn = agentTurnFixture({
  id: "turn", sessionId: "replayed-attribution", eventId: "assistant:turn",
  phase: "terminal", status: "completed", outcome: "completed",
  startedAtMs: 1_000, finishedAtMs: 66_000,
});

function replayedEvents(): SessionEvent[] {
  const question: SessionEvent = {
    eventId: "provider-history:1", sequence: 0, kind: "userMessage", content: "question",
    parts: [], source: null, providerTurnId: null,
  };
  const answer: SessionEvent = {
    eventId: "assistant:turn", sequence: 1, kind: "assistantMessage", content: "Answer",
    providerDurationMs: 65_000,
    parts: [messagePartFixture({ id: "part", kind: "text", text: "Answer", messagePhase: "finalAnswer", status: "complete" })],
    providerTurnId: null,
  };
  return [question, answer];
}

test("同轮追加输入后轮次能力仍只挂在最后一个助手段", async () => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const capabilities: Array<AgentTurn | undefined> = [];
  const part = (id: string, text: string) => messagePartFixture({
    id, kind: "text", text, messagePhase: "finalAnswer", status: "complete", providerTurnId: "native",
  });
  const events: SessionEvent[] = [
    { eventId: "provider-history:1", sequence: 0, kind: "userMessage", content: "question", parts: [], source: null, providerTurnId: null },
    { eventId: "assistant:turn", sequence: 1, kind: "assistantMessage", content: "BeforeAfter", providerDurationMs: 65_000,
      parts: [part("before", "Before"), part("after", "After")], providerTurnId: null },
    { eventId: "provider-history:3", sequence: 2, kind: "userMessage", content: "appended", parts: [],
      steeringBoundary: { userEventId: "provider-history:3", assistantEventId: "assistant:turn",
        parts: [{ partId: "before", textOffsetUtf16: "Before".length }] } },
  ];
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    sessionId: "replayed-attribution",
    events,
    turn: settledTurn,
    turns: [settledTurn],
    readOnly: true,
    renderTurnCapabilities: turn => {
      capabilities.push(turn);
      return <span data-turn-capabilities={turn?.id}>capabilities</span>;
    },
  })} />, { container: host });
  await vi.waitFor(() => expect(host!.textContent).toContain("After"));
  const segments = [...host!.querySelectorAll('[data-turn-output="assistant:turn"]')];
  expect(segments).toHaveLength(2);
  expect(segments[0]!.textContent).toContain("Before");
  expect(segments[1]!.textContent).toContain("After");
  expect(segments[0]!.querySelector("[data-turn-capabilities]")).toBeNull();
  expect(segments[1]!.querySelector("[data-turn-capabilities]")).not.toBeNull();
  expect(segments[1]!.querySelector(".assistant-message__completion")?.getAttribute("datetime")).toBe(new Date(66_000).toISOString());
  expect(segments[0]!.querySelector(".assistant-message__copy")).toBeNull();
  expect(segments[1]!.querySelector(".assistant-message__copy")).not.toBeNull();
  const body = host!.textContent ?? "";
  expect(body.indexOf("Before")).toBeLessThan(body.indexOf("appended"));
  expect(body.indexOf("appended")).toBeLessThan(body.indexOf("After"));
  expect(capabilities.some(turn => turn?.id === "turn")).toBe(true);
});

test("回放助手输出按已核对输入归属后恢复用时、完成时刻与操作资格", async () => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const capabilities: Array<AgentTurn | undefined> = [];
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    sessionId: "replayed-attribution",
    events: replayedEvents(),
    turn: settledTurn,
    turns: [settledTurn],
    readOnly: true,
    renderTurnCapabilities: turn => {
      capabilities.push(turn);
      return <span data-turn-capabilities={turn?.id}>capabilities</span>;
    },
  })} />, { container: host });
  await vi.waitFor(() => expect(host!.textContent).toContain("Answer"));
  expect(host!.querySelector(".assistant-turn-time__value")?.textContent).toBe("用时 1m 5s");
  const completion = host!.querySelector(".assistant-message__completion");
  expect(completion?.getAttribute("datetime")).toBe(new Date(66_000).toISOString());
  expect(host!.querySelector("[data-turn-capabilities='turn']")).not.toBeNull();
  expect(host!.querySelector("button[aria-label='copyLabel']")).not.toBeNull();
  expect(capabilities.some(turn => turn?.id === "turn")).toBe(true);
});
