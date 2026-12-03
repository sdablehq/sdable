import { structureHistory, structureDelta, structurePart } from "../../../../../quality/fixtures/data/session-structure-work";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import { chatViewState } from "./presentation/viewState";
import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { primeChatEvents } from "../projects/history/projectionIndex";
import type { AgentTurn, SessionEvent } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });
const base: AgentTurn = { id: "turn", sessionId: "metadata", eventId: "m99", model: null, reasoningEffort: null,
  serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
  phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1_000, finishedAtMs: null, error: null, revision: 1 };

for (const mode of ["existing-body", "before-first-body"] as const) test.each([100, 1000])(
  `%i messages: ${mode} Turn start and end touch only affected owners`, async length => {
    mockIPC(async (command, args) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "list_session_messages") return { messages: [], paused: false, error: null };
      throw new Error(`Unexpected IPC: ${command}`);
    }, { shouldMockEvents: true });
    const events: SessionEvent[] = Array.from({ length }, (_, i) => ({ eventId: `m${i}`, sequence: i,
      kind: "assistantMessage", content: `message ${i}`, parts: [{ id: `p${i}`, kind: "text", text: `message ${i}`,
        toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete" }] }));
    primeChatEvents(events);
    const scope = {};
    const readingId = `m${Math.floor(length / 2)}`;
    const view = chatViewState(scope); view.following = false; view.anchor = { messageId: readingId, offset: 0 };
    const active = { ...base, eventId: mode === "existing-body" ? `m${length - 1}` : "not-yet-displayed" };
    const settled: AgentTurn = { ...active, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2_000, revision: 2 };
    host = document.body.appendChild(document.createElement("div")); host.style.height = "320px"; host.classList.add("thread-reading-test");
    const draw = async (turn: AgentTurn | null, running: boolean) => (await renderReact(<><style>{".thread-reading-test .assistant-thread { height: 320px }"}</style><AssistantThread {...assistantThreadFixtureProps({
      sessionId: "metadata", events, turn, presentationStateScope: scope, isRunning: running, composerIdentity: `metadata-${length}-${mode}` })} /></>, { container: host! }));
    await draw(null, false);
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(`message ${Math.floor(length / 2)}`);
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    for (const [state, running] of [[active, true], [settled, false]] as const) {
      const oldNodes = new Map([...host!.querySelectorAll<HTMLElement>("[data-reading-message]")].map(node => [node.dataset.readingMessage!, node]));
      await draw(state, running);
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));

      for (const [id, node] of oldNodes) expect(host!.querySelector(`[data-reading-message="${id}"]`)).toBe(node);
      expect(host!.textContent).toContain(`message ${Math.floor(length / 2)}`);
    }
    if (mode === "existing-body") {
      const viewport = host!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
      viewport.scrollTop = viewport.scrollHeight; viewport.dispatchEvent(new Event("scroll"));
      await vi.waitFor(() => expect(host!.querySelector('button[aria-label="copyLabel"]')).not.toBeNull());
    }
  });

for (const mode of ["existing-body", "first-body"] as const) test.each([100, 1000])(
  `%i messages: ${mode} body and Turn lifecycle in the same frame stay local`, async length => {
    mockIPC(async (command, args) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "list_session_messages") return { messages: [], paused: false, error: null };
      throw new Error(`Unexpected IPC: ${command}`);
    }, { shouldMockEvents: true });
    let events = structureHistory(length);
    const readingPosition = Math.floor(length / 2), readingId = `m${readingPosition}`;
    events[readingPosition]!.parts.push({ ...structurePart("kept-tool", ""), kind: "toolCall", toolName: "Read", arguments: "{}", result: "kept result" });
    primeChatEvents(events);
    const scope = {}, view = chatViewState(scope);
    view.following = false; view.anchor = { messageId: readingId, offset: 0 };
    const active = { ...base, sessionId: "structure", eventId: mode === "first-body" ? "first-body" : `m${length - 1}` };
    const settled: AgentTurn = { ...active, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2_000, revision: 2 };
    host = document.body.appendChild(document.createElement("div")); host.style.height = "320px"; host.classList.add("thread-reading-test");
    const draw = async (turn: AgentTurn | null, running: boolean) => (await renderReact(<><style>{".thread-reading-test .assistant-thread { height: 320px }"}</style><AssistantThread {...assistantThreadFixtureProps({
      sessionId: "structure", events, turn, presentationStateScope: scope, isRunning: running, composerIdentity: `combined-${length}-${mode}` })} /></>, { container: host! }));
    await draw(null, false);
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(`message ${readingPosition}`);
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    const disclosure = host!.querySelector<HTMLDetailsElement>(`[data-reading-message="${readingId}"] details`)!;
    expect(disclosure).not.toBeNull();
    flushSync(() => disclosure.querySelector<HTMLElement>("summary")!.click());
    await vi.waitFor(() => expect(disclosure.open).toBe(true));
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    const viewport = host!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
    const anchor = host!.querySelector<HTMLElement>(`[data-reading-message="${readingId}"]`)!;
    const offset = anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
    const nodes = new Map([...host!.querySelectorAll<HTMLElement>("[data-reading-message]")].map(node => [node.dataset.readingMessage!, node]));
    for (const [turn, running] of [[active, true], [settled, false]] as const) {
      const append = mode === "first-body" && running;
      if (append) {
        const parts = [structurePart("before", "new before"), { ...structurePart("after", "new first body"), status: "running" as const }];
        const update = projectChatMessageUpdate({ kind: "established", sessionId: "structure" }, null, events, {
          streamSessionId: "structure", sessionId: "structure", eventId: active.eventId, sequence: events.length,
 revision: 1, partCount: 2, historySnapshotGeneration: 1,
          parts: parts.map((part, position) => ({ index: position, part, appendText: false })),
        });
        expect(update.status).toBe("applied"); events = update.events;
      } else events = structureDelta(events);
      await draw(turn, running);
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      for (const [id, node] of nodes) expect(host!.querySelector(`[data-reading-message="${id}"]`)).toBe(node);
      expect(disclosure.open).toBe(true);
      expect(Math.abs(anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top - offset)).toBeLessThanOrEqual(2);
    }
    viewport.scrollTop = viewport.scrollHeight; viewport.dispatchEvent(new Event("scroll"));
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(mode === "first-body" ? "new first body more" : "after more more");
    await vi.waitFor(() => expect(host!.querySelector('button[aria-label="copyLabel"]')).not.toBeNull());
  });
