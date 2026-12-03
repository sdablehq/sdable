import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";

afterEach(async () => { await cleanup(); clearMocks(); });

import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "m9", model: null, reasoningEffort: null,
  serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
  phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1_000, finishedAtMs: null, error: null, revision: 1 };

function textPart(id: string, text: string, status: SessionMessagePart["status"] = "complete"): SessionMessagePart {
  return { id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}


test.each([100, 1000])("%i messages: streaming tail appends content to the current message", async length => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({sessionId: (args as {sessionId?: string}).sessionId ?? null});
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const host = document.body.appendChild(document.createElement("div"));
  host.className = "turn-reading-test";
  const events = Array.from({ length }, (_, i) => ({ eventId: `m${i}`, sequence: i, kind: "assistantMessage" as const,
    content: "", parts: [textPart(`p${i}`, `message ${i}`, i === length - 1 ? "running" : "complete")] }));
  const current = { ...turn, eventId: `m${length - 1}` };
  const draw = (values: SessionEvent[]) => render(<><style>{".turn-reading-test .assistant-thread { height: 320px; min-height: 0; }"}</style><AssistantThread {...assistantThreadFixtureProps({
    sessionId: "session", events: values, isRunning: true, turn: current })} /></>, { container: host });
  await draw(events);
  const viewport = host.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  viewport.scrollTop = viewport.scrollHeight;
  viewport.dispatchEvent(new Event("scroll"));

  await vi.waitFor(() => expect(host.textContent).toContain(`message ${length - 1}`));
  await vi.waitFor(() => expect(host.querySelector(
    "[data-restoring-reading], [data-window-placeholder], [data-markdown-waiting]",
  )).toBeNull());
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
    streamSessionId: "session", sessionId: "session", eventId: current.eventId, sequence: length - 1,
 revision: 1, partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: textPart(`p${length - 1}`, " tail", "running"), appendText: true }],
  });
  await draw(update.events);
  await vi.waitFor(() => expect(host.textContent).toContain(`message ${length - 1} tail`));
});
