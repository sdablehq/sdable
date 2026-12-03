import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import { CodexReasoning } from "../../../sidecars/acp/codex-reasoning.ts";
import { partBoundary } from "./textBoundaries.ts";

let host: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  host = undefined; clearMocks();
});

test("原生顺序增量及完成补文不改变 Steering 前缀、过程选择或唯一计时", async () => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const native = new CodexReasoning();
  let summary = makePart("summary", { kind: "reasoning", text: "", activityKind: "reasoningSummary", status: "running" });
  const apply = (frames: any[]) => {
    for (const frame of frames) summary = { ...summary,
      text: summary.text + frame.content.text };
  };
  apply(native.delta("i", "summary", 0, "One🌿"));
  apply(native.delta("i", "summary", 1, "Two"));
  const steering: SessionEvent = { eventId: "steer", sequence: 2, kind: "userMessage", content: "Steering S", parts: [],
    steeringBoundary: { assistantEventId: "answer", userEventId: "steer", parts: [partBoundary(summary)] } };
  const final = makePart("final", { kind: "text", text: "Final answer", status: "running", messagePhase: "finalAnswer" });
  const commentary = makePart("commentary", { kind: "text", text: "After steering", status: "complete", messagePhase: "commentary" });
  const draw = async (settled = false) => await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    sessionId: "reasoning-steering", agent: "custom:any", readOnly: true, isRunning: !settled,
    turn: settled ? { ...core, phase: "terminal", status: "failed", outcome: "failed" } : core,
    events: [{ eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts: [summary, commentary, final],
      providerTurns: [{ providerTurnId: "native", startedAtMs: null, completedAtMs: null, durationMs: 65_000 }] }, steering],
  })} />, { container: host! });
  apply(native.delta("i", "summary", 0, " extended"));
  await draw();
  const order = async (suffix: string) => vi.waitFor(() => {
    const nodes = [...host!.querySelectorAll<HTMLElement>(".assistant-reasoning")];
    expect(nodes.map(node => node.querySelector(".assistant-markdown")?.textContent)).toEqual(["One🌿\nTwo", suffix]);
    const input = [...host!.querySelectorAll<HTMLElement>(".assistant-message--user")].find(node => node.textContent?.includes("Steering S"))!;
    expect(nodes[0]!.compareDocumentPosition(input) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(input.compareDocumentPosition(nodes[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
  });
  const control = await processControl();
  await userEvent.click(control);
  await openSummaries();
  await order("extended");
  apply(native.complete({ id: "i", summary: ["One🌿 extended full", "Two full"], content: [] }));
  summary = { ...summary, status: "complete" };
  await draw();
  await order("extended full\nfull");
  expect(host!.querySelector(".assistant-process-control")!.getAttribute("aria-expanded")).toBe("true");
  await draw(true);
  await openSummaries();
  await order("extended full\nfull");
  expect(host!.querySelector(".assistant-process-control")).toBeNull();
  expect(host!.textContent).toContain("After steering");
  expect(summary.text).toBe("One🌿\n\nTwo\n\n extended full\n\n full");
});
const core = agentTurnFixture({ id: "core", sessionId: "reasoning-steering", eventId: "answer", phase: "streaming", status: "running", outcome: null });
const makePart = (id: string, fields: Pick<SessionMessagePart, "kind" | "status"> & Partial<SessionMessagePart>) => messagePartFixture({ id, providerTurnId: "native", ...fields });

test.each([false, true])("同摘要 Part 类别晚到与无文本完成保持 A/S/B，输入锚点=%s", async anchored => {
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const prefix = "**Current title**\n\nPublished **A**", suffix = "\n\n**Appended B**";
  const before = makePart("before", { kind: "text", text: "Before steering", status: "complete", messagePhase: "commentary" });
  const summary = makePart("summary", { kind: "reasoning", text: prefix, activityKind: null, status: "running" });
  const steering: SessionEvent = { eventId: "steer", sequence: 2, kind: "userMessage", content: "Steering S", parts: [],
    steeringBoundary: { assistantEventId: "answer", userEventId: "steer", parts: [
      { partId: "before", textOffsetUtf16: before.text!.length }, { partId: "summary", textOffsetUtf16: prefix.length },
    ] } };
  const draw = async (parts: SessionMessagePart[], current: AgentTurn = core) => {
    const source: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts,
      providerTurns: [{ providerTurnId: "native", startedAtMs: null, completedAtMs: null, durationMs: 65_000 }] };
    const events = [...(anchored ? [{ eventId: "user:core", sequence: 0, kind: "userMessage" as const, content: "Initial input", parts: [] }] : []), source, steering];
    await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "reasoning-steering", agent: "custom:any",
      events, turn: current, isRunning: current.phase !== "terminal", readOnly: true })} />, { container: host! });
  };
  await draw([before, summary]);
  await vi.waitFor(() => expect(host!.textContent).toContain("Steering S"));
  const top = host!.querySelector(".assistant-turn-time")!.getBoundingClientRect().top;
  const tool = makePart("tool", { kind: "toolCall", toolName: "Read", status: "complete", result: "Actual result" });
  const commentary = makePart("commentary", { kind: "text", text: "After steering", status: "complete", messagePhase: "commentary" });
  const final = makePart("final", { kind: "text", text: "Final answer", status: "running", messagePhase: "finalAnswer" });
  const appended = { ...summary, text: prefix + suffix };
  await draw([before, appended, tool, commentary, final]);
  await vi.waitFor(() => expect(host!.textContent).toContain("Final answer"));
  const classified = { ...appended, activityKind: "reasoningSummary" as const };
  await draw([before, classified, tool, commentary, final]);
  const assertOrder = async () => vi.waitFor(() => {
    const summaries = host!.querySelectorAll<HTMLElement>(".assistant-reasoning");
    expect([...summaries].map(node => node.querySelector(".assistant-markdown")?.textContent))
      .toEqual(["Current title\nPublished A", "Appended B"]);
    const steer = [...host!.querySelectorAll<HTMLElement>(".assistant-message--user")].find(node => node.textContent?.includes("Steering S"))!;
    expect(summaries[0]!.compareDocumentPosition(steer) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(steer.compareDocumentPosition(summaries[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
    expect(host!.querySelector(".assistant-turn-time__value")!.textContent).toBe("用时 1m 5s");
    expect(host!.querySelector(".assistant-turn-time")!.getBoundingClientRect().top).toBeCloseTo(top, 0);
  });
  const process = await processControl();
  expect(process.getAttribute("aria-expanded")).toBe("false");
  await userEvent.click(process);
  await vi.waitFor(() => expect(process.getAttribute("aria-expanded")).toBe("true"));
  await openSummaries();
  await assertOrder();
  await draw([before, { ...classified, status: "complete" }, tool, commentary, final]);
  await openSummaries();
  await assertOrder();
  await draw([before, { ...classified, status: "complete" }, tool, commentary, final],
    { ...core, phase: "terminal", status: "failed", outcome: "failed" });
  await vi.waitFor(() => expect(host!.querySelector(".assistant-process-control")).toBeNull());
  await openSummaries();
  await assertOrder();
  expect(host!.textContent).toContain("Before steering");
  await vi.waitFor(() => expect(host!.textContent).toContain("After steering"));
});

async function openSummaries() {
  await vi.waitFor(() => expect(host!.querySelectorAll("details.assistant-activity > summary")).not.toHaveLength(0));
  for (const disclosure of host!.querySelectorAll("details.assistant-activity:not([open]) > summary")) {
    await userEvent.click(disclosure);
  }
}

async function processControl() {
  return vi.waitFor(() => {
    const control = host!.querySelector<HTMLButtonElement>(".assistant-process-control");
    expect(control).not.toBeNull();
    return control!;
  });
}
