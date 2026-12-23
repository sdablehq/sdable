import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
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
const turn = agentTurnFixture({ id: "core", sessionId: "segment-time", eventId: "answer", phase: "streaming", status: "running", outcome: null });
const text = (id: string, value: string, phase: "commentary" | "finalAnswer") => messagePartFixture({
  id, kind: "text", text: value, messagePhase: phase, status: "complete", providerTurnId: "native",
});
type Timing = "known" | "missing" | "invalid" | "legacy" | "prompt";
async function draw(boundary: "governance" | "steering" | "steering-offset", timing: Timing, finalText: string, current: AgentTurn = turn, activity = false) {
  if (!host) {
    mockIPC(async (command, args) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "get_projection_invalidation_revision") return 1;
      throw new Error(`Unexpected IPC: ${command}`);
    }, { shouldMockEvents: true });
    host = document.body.appendChild(document.createElement("div"));
  }
  const parts = [...(boundary === "steering-offset" ? [text("c1", "Before boundaryAfter boundary", "commentary")]
    : [text("c1", "Before boundary", "commentary"), text("c2", "After boundary", "commentary")]),
    ...(activity ? [{ ...text("tool", "", "commentary"), kind: "toolCall" as const, toolName: "Read", result: "ok" }] : []),
    ...(finalText ? [text("final", finalText, "finalAnswer")] : [])];
  const event: SessionEvent = { eventId: "answer", sequence: 1, kind: "assistantMessage", content: "",
    parts: timing === "legacy" || timing === "prompt" ? parts.map(part => ({ ...part, providerTurnId: null })) : parts,
    ...(timing === "known" || timing === "missing" || timing === "invalid" ? { providerTurns: [{ providerTurnId: "native", startedAtMs: null,
      completedAtMs: null, durationMs: timing === "known" ? 65_000 : timing === "invalid" ? -1 : null }] } : {}),
    ...(timing === "prompt" ? { providerDurationMs: 65_000 } : {}),
  };
  const events: SessionEvent[] = boundary !== "governance" ? [event, { eventId: "steer", sequence: 2, kind: "userMessage",
    content: "Governed boundary", parts: [], steeringBoundary: { userEventId: "steer", assistantEventId: "answer",
      parts: [{ partId: "c1", textOffsetUtf16: "Before boundary".length }] } }] : [event];
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "segment-time", agent: "custom:any",
    events, turn: current, isRunning: current.phase !== "terminal", readOnly: true,
    insertions: boundary === "governance" ? [{ id: "definition", anchor: { assistantEventId: "answer", afterPartId: "c1", isolateProcess: true },
      content: <div>Governed boundary</div> }] : [],
  })} />, { container: host! });
}

test.each(["governance", "steering", "steering-offset"] as const)("%s 分段后原生65秒只属于首段，过程仍可开合", async boundary => {
  await draw(boundary, "known", "", turn, true);
  await vi.waitFor(() => expect(host!.textContent).toContain("After boundary"));
  const time = host!.querySelector("time[datetime='PT65S']");
  expect(time).not.toBeNull();
  const top = host!.querySelector(".assistant-turn-time")!.getBoundingClientRect().top;
  await draw(boundary, "known", "Answer", turn, true);
  await vi.waitFor(() => expect(host!.textContent).toContain("Answer"));
  const assertTime = () => {
    expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
    expect(host!.querySelectorAll(".assistant-turn-time")).toHaveLength(1);
    const currentTime = host!.querySelector("time[datetime='PT65S']");
    expect(currentTime).not.toBeNull();
    expect(currentTime!.closest("[data-reading-message]")?.getAttribute("data-reading-message")).toBe(boundary === "governance" ? "answer:through:c1" : "answer");
    expect(host!.querySelector(".assistant-turn-time")!.getBoundingClientRect().top).toBeCloseTo(top, 0);
    expect(host!.textContent).not.toContain("用时未知");
    expect(host!.textContent).toContain("Governed boundary");
  };
  assertTime();
  const controls = host!.querySelectorAll<HTMLButtonElement>("button[aria-controls][aria-expanded]");
  expect(controls).toHaveLength(1);
  expect(host!.textContent).toContain("Before boundary");
  for (const control of controls) {
    expect(control.getAttribute("aria-expanded")).toBe("false");
    await userEvent.click(control);
    await vi.waitFor(() => expect(control.getAttribute("aria-expanded")).toBe("true"));
    assertTime();
  }
  await vi.waitFor(() => {
    expect(host!.textContent).toContain("Before boundary");
    expect(host!.textContent).toContain("After boundary");
  });
  await draw(boundary, "known", "Answer appended", turn, true);
  await vi.waitFor(() => expect(host!.textContent).toContain("Answer appended"));
  assertTime();
  await draw(boundary, "known", "Answer appended", { ...turn, phase: "terminal", status: "completed", outcome: "completed" }, true);
  await vi.waitFor(() => expect(host!.querySelectorAll("button[aria-expanded='true']")).toHaveLength(1));
  assertTime();
  await userEvent.click(controls[0]!);
  expect(controls[0]!.getAttribute("aria-expanded")).toBe("false");
  assertTime();
  for (const outcome of ["failed", "interrupted", "unknown"] as const) {
    await draw(boundary, "known", "Answer appended", { ...turn, phase: "terminal", status: outcome === "unknown" ? "failed" : outcome, outcome }, true);
    await vi.waitFor(() => expect(host!.querySelector(".assistant-process-control")).toBeNull());
    await vi.waitFor(() => {
      expect(host!.textContent).toContain("Before boundary");
      expect(host!.textContent).toContain("After boundary");
    });
    assertTime();
  }
  await cleanupReact();
  document.body.append(host!);
  await draw(boundary, "known", "Answer appended", { ...turn, phase: "terminal", status: "completed", outcome: "completed" }, true);
  await vi.waitFor(() => expect(host!.textContent).toContain("Answer appended"));
  assertTime();
});

test.each(["missing", "invalid", "legacy", "prompt"] as const)("分段的 %s 时间只在原所属位置显示一次", async timing => {
  await draw("governance", timing, "Answer", { ...turn, startedAtMs: Number.NaN });
  await vi.waitFor(() => expect(host!.textContent).toContain("Answer"));
  expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
  expect(host!.querySelectorAll(".assistant-turn-time")).toHaveLength(1);
  const value = host!.querySelector(".assistant-turn-time__value")!;
  expect(value.textContent).toBe(timing === "prompt" ? "用时 1m 5s" : "用时未知");
  expect(value.closest("[data-reading-message]")?.getAttribute("data-reading-message"))
    .toBe(timing === "prompt" ? "answer:after:c1" : "answer:through:c1");
});
