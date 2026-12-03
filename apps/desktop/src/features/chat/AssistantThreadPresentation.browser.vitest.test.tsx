import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./presentation/workMetrics";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });

const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "m9", model: null, reasoningEffort: null,
  serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
  phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1_000, finishedAtMs: null, error: null, revision: 1 };

function textPart(id: string, text: string, status: SessionMessagePart["status"] = "complete"): SessionMessagePart {
  return { id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}

function history(): SessionEvent[] {
  return Array.from({ length: 10 }, (_, index) => ({ eventId: `m${index}`, sequence: index, kind: "assistantMessage" as const,
    content: "", parts: [{ ...textPart(`p${index}`, `message ${index}`, index === 9 ? "running" : "complete") }] }));
}

async function render(events: SessionEvent[]) {
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events, isRunning: true, turn })} />, { container: host! });
}


test("copy feedback reaches a message whose body did not otherwise change", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const terminal: AgentTurn = { ...turn, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2_000 };
  const event: SessionEvent = { eventId: "m9", sequence: 9, kind: "assistantMessage", content: "",
    parts: [textPart("p9", "settled answer")] };
  let resolveCopy: ((text: string) => void) | undefined;
  const onCopyMessage = () => new Promise<string>(resolve => { resolveCopy = resolve; });
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [event],
    turn: terminal, onCopyMessage })} />, { container: host! });
  const button = await vi.waitFor(() => {
    const element = host!.querySelector<HTMLButtonElement>(".assistant-message__copy");
    expect(element).not.toBeNull();
    return element!;
  });
  expect(button.disabled).toBe(false);
  button.click();
  await vi.waitFor(() => expect(host!.querySelector<HTMLButtonElement>(".assistant-message__copy")?.disabled).toBe(true));
  resolveCopy!("settled answer");
  await vi.waitFor(() => expect(host!.querySelector<HTMLButtonElement>(".assistant-message__copy")?.disabled).toBe(false));
});

test("one animation frame advances every changed message", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const events = history();
  await render(events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 9"));
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  const first = host!.querySelectorAll(".assistant-message")[0];

  const firstUpdate = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
    streamSessionId: "session", sessionId: "session", eventId: "m8", sequence: 8, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: { ...textPart("p8", " eight"), status: "complete" }, appendText: true }],
  });
  expect(firstUpdate.status).toBe("applied");
  const secondUpdate = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, firstUpdate.events, {
    streamSessionId: "session", sessionId: "session", eventId: "m9", sequence: 9, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: { ...textPart("p9", " nine", "running") }, appendText: true }],
  });
  expect(secondUpdate.status).toBe("applied");
  resetPresentationWorkMetrics();
  await render(secondUpdate.events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 8 eight"));
  await vi.waitFor(() => expect(host!.textContent).toContain("message 9 nine"));
  expect(presentationWorkMetrics.messageRenderIds.every(id => id === "m8" || id === "m9")).toBe(true);
  expect(presentationWorkMetrics.messageRenderIds).toContain("m8");
  expect(presentationWorkMetrics.messageRenderIds).toContain("m9");
  expect(host!.querySelectorAll(".assistant-message")[0]).toBe(first);
});

test("a tail append renders only the changed message and keeps other DOM", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const events = history();
  await render(events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 9"));
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  expect(presentationWorkMetrics.mountedMessages).toBe(10);
  const first = host!.querySelectorAll(".assistant-message")[0];
  const firstText = first?.textContent;
  const middle = host!.querySelectorAll(".assistant-message")[5];
  expect(first).toBeTruthy();

  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
    streamSessionId: "session", sessionId: "session", eventId: "m9", sequence: 9, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: { ...textPart("p9", " continued", "running") }, appendText: true }],
  });
  expect(update.status).toBe("applied");
  resetPresentationWorkMetrics();
  await render(update.events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 9 continued"));
  expect(presentationWorkMetrics.messageRenderIds.every(id => id === "m9")).toBe(true);
  expect(presentationWorkMetrics.messageRenders).toBeLessThan(10);
  expect(presentationWorkMetrics.timelineBuilds).toBe(0);
  expect(presentationWorkMetrics.reconcileIncremental).toBe(1);
  expect(presentationWorkMetrics.conversions).toBe(1);
  expect(host!.querySelectorAll(".assistant-message")[0]).toBe(first);
  expect(host!.querySelectorAll(".assistant-message")[0]?.textContent).toBe(firstText);
  expect(host!.querySelectorAll(".assistant-message")[5]).toBe(middle);

  const tool = messagePartFixture({ id: "tool", kind: "toolCall", status: "running", text: "", toolName: "Read" });
  const appended = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, update.events, {
    streamSessionId: "session", sessionId: "session", eventId: "m9", sequence: 9, revision: 2,
    partCount: 2, historySnapshotGeneration: 1, parts: [{ index: 1, part: tool, appendText: false }],
  });
  expect(appended.status).toBe("applied");
  resetPresentationWorkMetrics();
  await render(appended.events);
  await vi.waitFor(() => expect(host!.textContent).toContain("Read"));
  expect(presentationWorkMetrics.messageRenderIds.every(id => id === "m9")).toBe(true);
  expect(presentationWorkMetrics.messageRenders).toBeLessThan(10);
  expect(presentationWorkMetrics.timelineBuilds).toBe(0);
  expect(presentationWorkMetrics.reconcileIncremental).toBe(1);
  expect(host!.querySelectorAll(".assistant-message")[0]).toBe(first);
});

test("streaming updates keep reading position, input and stop/steering eligibility", async () => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({
      sessionId: (args as { sessionId?: string }).sessionId ?? null, interactions: [] });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "320px";

  const cancel = vi.fn(async () => undefined);
  const send = vi.fn(async (_content: string, _images: string[], _selection: unknown) => ({ status: "sent" }));
  const events = history().map(event => ({ ...event,
    parts: event.parts.map(part => ({ ...part, text: `${part.text} `.repeat(8).trimEnd() })) }));
  const renderWith = async (next: SessionEvent[]) => await renderReact(<AssistantThread
    {...assistantThreadFixtureProps({ sessionId: "session", events: next, isRunning: true, turn, onCancel: cancel,
      onSend: send as never, initializationState: "ready", agent: "test", model: "test", modelSelectionEnabled: true,
      permissionModes: ["requestApproval"],
      models: [{ id: "test", name: "Test", inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null }, description: null, isDefault: true,
        defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }] })} />, { container: host! });
  await renderWith(events);
  const viewport = await vi.waitFor(() => {
    const element = host!.querySelector<HTMLElement>(".assistant-thread__viewport");
    expect(element).not.toBeNull();
    return element!;
  });
  host!.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  viewport.style.height = "320px";
  viewport.style.maxHeight = "320px";
  await vi.waitFor(() => expect(viewport.scrollHeight).toBeGreaterThan(viewport.clientHeight));
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  viewport.scrollTop = 0;
  viewport.dispatchEvent(new Event("scroll"));
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  const readingTop = viewport.scrollTop;
  const input = host!.querySelector<HTMLTextAreaElement>("textarea");
  expect(input).not.toBeNull();
  expect(host!.querySelector(".assistant-composer__stop")).not.toBeNull();
  input!.focus();
  await userEvent.keyboard("draft text");
  await vi.waitFor(() => expect(input!.value).toBe("draft text"));
  expect(host!.querySelector(".assistant-composer__stop")).toBeNull();
  expect(host!.querySelector(".assistant-composer__send")).not.toBeNull();

  const update = projectChatMessageUpdate({ kind: "established", sessionId: "session" }, null, events, {
    streamSessionId: "session", sessionId: "session", eventId: "m9", sequence: 9, revision: 1,
    partCount: 1, historySnapshotGeneration: 1,
    parts: [{ index: 0, part: { ...textPart("p9", " continued", "running") }, appendText: true }],
  });
  expect(update.status).toBe("applied");
  await renderWith(update.events);
  await vi.waitFor(() => expect(host!.textContent).toContain("message 9 continued"));
  expect(input!.value).toBe("draft text");
  expect(viewport.scrollTop).toBe(readingTop);
  expect(host!.querySelector(".assistant-composer__send")).not.toBeNull();
  host!.querySelector<HTMLButtonElement>(".assistant-composer__send")!.click();
  await vi.waitFor(() => expect(send).toHaveBeenCalled());
  expect(send.mock.calls[0]?.[0]).toBe("draft text");

  await userEvent.clear(input!);
  await vi.waitFor(() => expect(host!.querySelector(".assistant-composer__stop")).not.toBeNull());
  host!.querySelector<HTMLButtonElement>(".assistant-composer__stop")!.click();
  await vi.waitFor(() => expect(cancel).toHaveBeenCalledTimes(1));
});
