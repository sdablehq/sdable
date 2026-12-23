import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import { primeChatEvents } from "../projects/history/projectionIndex";
import { historyWorkMetrics, resetHistoryWorkMetrics } from "../projects/history/historyWorkMetrics";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./presentation/workMetrics";
import { chatViewState } from "./presentation/viewState";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });
const textPart = (id: string, text: string): SessionMessagePart => ({ id, kind: "text", text, status: "complete",
  toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
const active: AgentTurn = { id: "turn", sessionId: "append", eventId: "new-assistant", model: null, reasoningEffort: null,
  serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running", phase: "streaming",
  outcome: null, providerTurnId: null, startedAtMs: 1_000, finishedAtMs: null, error: null, revision: 1 };

for (const mode of ["assistant", "human-and-assistant"] as const) test.each([100, 1000])(
  `%i old messages: ${mode} append keeps directory and rows local`, async length => {
    mockIPC(async (command, args) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "list_session_messages") return { messages: [], paused: false, error: null };
      throw new Error(`Unexpected IPC: ${command}`);
    }, { shouldMockEvents: true });
    let events: SessionEvent[] = Array.from({ length }, (_, i) => ({ eventId: `m${i}`, sequence: i,
      kind: "assistantMessage", content: `message ${i}`, parts: [textPart(`p${i}`, `message ${i}`)] }));
    const anchorPosition = Math.floor(length / 2), anchorId = `m${anchorPosition}`;
    events[anchorPosition]!.parts.push({ ...textPart("read-tool", ""), kind: "toolCall", toolName: "Read", arguments: "{}", result: "kept tool result" });
    primeChatEvents(events);
    const scope = {}, view = chatViewState(scope);
    view.following = false; view.anchor = { messageId: anchorId, offset: 0 };
    host = document.body.appendChild(document.createElement("div")); host.style.height = "320px"; host.classList.add("thread-reading-test");
    const draw = async (readingScope = scope, key = "reading") => (await renderReact(<><style>{".thread-reading-test .assistant-thread { height: 320px }"}</style><AssistantThread key={key} {...assistantThreadFixtureProps({
      sessionId: "append", events, turn: active, isRunning: true, presentationStateScope: readingScope,
      composerIdentity: `append-${length}-${mode}` })} /></>, { container: host! }));
    await draw();
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(`message ${anchorPosition}`);
    await vi.waitFor(() => expect(host!.querySelector(
      "[data-restoring-reading], [data-window-placeholder], [data-markdown-waiting]",
    )).toBeNull());
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    const disclosure = host!.querySelector<HTMLDetailsElement>(`[data-reading-message="${anchorId}"] details`)!;
    expect(disclosure).not.toBeNull();
    flushSync(() => disclosure.querySelector<HTMLElement>("summary")!.click());
    // The native open flag changes before React handles the toggle. Finish that
    // render before counting work caused by appending a different message.
    await vi.waitFor(() => {
      expect(disclosure.open).toBe(true);
      expect(disclosure.querySelector(":scope > :not(summary)")).not.toBeNull();
    });
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    const viewport = host!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
    const anchor = host!.querySelector<HTMLElement>(`[data-reading-message="${anchorId}"]`)!;
    const offset = anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
    const nodes = new Map([...host!.querySelectorAll<HTMLElement>("[data-reading-message]")].map(node => [node.dataset.readingMessage!, node]));
    const phases = mode === "assistant" ? ["assistant"] : ["human", "assistant"];
    for (const phase of phases) {
      resetPresentationWorkMetrics(); resetHistoryWorkMetrics();
      if (phase === "human") {
        events = [...events, { eventId: "user:turn", sequence: length, kind: "userMessage", content: "next input", parts: [] }];
      } else {
        const update = projectChatMessageUpdate({ kind: "established", sessionId: "append" }, null, events, {
          streamSessionId: "append", sessionId: "append", eventId: "new-assistant", sequence: events.length,
 revision: 1, partCount: 1, historySnapshotGeneration: 1,
          parts: [{ index: 0, part: { ...textPart("new-part", "new output"), status: "running" }, appendText: false }],
        });
        expect(update.status).toBe("applied"); events = update.events;
      }
      await draw();
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      console.log("browser message append", length, mode, phase, JSON.stringify({
        directoryVisits: presentationWorkMetrics.displayIdentityVisits, rowBuildVisits: presentationWorkMetrics.rowBuildVisits,
        sdkInput: presentationWorkMetrics.sdkInputSlotsRead, ownerVisits: presentationWorkMetrics.presentationOwnerVisits,
        sourceSlotsRead: historyWorkMetrics.slotsRead, sourceSlotsCopied: historyWorkMetrics.slotsCopied,
        messageRenderIds: presentationWorkMetrics.messageRenderIds,
      }));
      expect(presentationWorkMetrics.displayIdentityVisits).toBe(1);
      expect(presentationWorkMetrics.rowBuildVisits).toBe(1);
      expect(presentationWorkMetrics.sdkInputSlotsRead).toBeGreaterThan(0);
      expect(presentationWorkMetrics.sdkInputSlotsRead).toBeLessThanOrEqual(256);
      expect(presentationWorkMetrics.messageRenderIds.filter(id => nodes.has(id))).toEqual([]);
      expect(presentationWorkMetrics.presentationOwnerVisits).toBe(1);
      expect(presentationWorkMetrics.governanceBuilds).toBe(0);
      for (const [id, node] of nodes) expect(host!.querySelector(`[data-reading-message="${id}"]`)).toBe(node);
      expect(host!.querySelector(`[data-reading-message="${anchorId}"] details`)).toBe(disclosure);
      expect(disclosure.open).toBe(true);
      expect(Math.abs(anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top - offset)).toBeLessThanOrEqual(2);
      expect(view.following).toBe(false);
    }
    await draw({}, "latest");
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("new output");
    if (mode === "human-and-assistant") expect(host!.textContent).toContain("next input");
  });
