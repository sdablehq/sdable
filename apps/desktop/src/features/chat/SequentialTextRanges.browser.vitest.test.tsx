import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { SessionEvent } from "../../types/session";
import { locales } from "../../i18n/locales";
import "../../styles/app.scss";

let host: HTMLDivElement | undefined;
beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(async () => {
  vi.useRealTimers(); await cleanupReact();   host = undefined; clearMocks(); });

for (const kind of ["summary", "raw", "text"] as const) test(`${kind}: 原Part共享补读跨32KiB与两次Steering，失败重试不丢不重`, async () => {
  const full = "甲😀".repeat(12000);
  const bytes = new TextEncoder().encode(full);
  let inline = 32768;
  while ((bytes[inline]! & 0xc0) === 0x80) inline--;
  const prefix = new TextDecoder().decode(bytes.slice(0, inline));
  const part = messagePartFixture({ id: "p", kind: kind === "text" ? "text" : "reasoning", text: prefix, status: "complete",
    providerTurnId: "native", activityKind: kind === "summary" ? "reasoningSummary" : kind === "raw" ? "thinking" : null,
    displayRanges: { text: { eventId: "answer", partId: "p", field: "text", inlineBytes: inline, totalBytes: bytes.length,
      historySnapshotGeneration: 1, revision: 2, upstreamTruncated: false } } });
  const steering = (id: string, offset: number, sequence: number): SessionEvent => ({
    eventId: id, sequence, kind: "userMessage", content: id, parts: [],
    steeringBoundary: { assistantEventId: "answer", userEventId: id, parts: [{ partId: "p", textOffsetUtf16: offset }] },
  });
  let failed = false, allowRetry = false, failures = 0;
  const reads: number[] = [];
  mockIPC(async (command, payload) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: "ranges" });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command !== "read_agent_content") throw new Error(`Unexpected IPC: ${command}`);
    const request = payload as { offset: number; partId: string; eventId: string; field: string };
    expect([request.eventId, request.partId, request.field]).toEqual(["answer", "p", "text"]);
    reads.push(request.offset);
    if (request.offset > inline && !allowRetry) { failed = true; failures++; throw new Error("observed range failure"); }
    let next = Math.min(request.offset + 16384, bytes.length);
    while (next < bytes.length && (bytes[next]! & 0xc0) === 0x80) next--;
    return { sessionId: "ranges", eventId: "answer", partId: "p", field: "text", index: null, offset: request.offset,
      nextOffset: next < bytes.length ? next : null, totalBytes: bytes.length,
      value: new TextDecoder().decode(bytes.slice(request.offset, next)), historySnapshotGeneration: 1, revision: 2, upstreamTruncated: false };
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const core = agentTurnFixture({ id: "core", sessionId: "ranges", eventId: "answer", phase: "terminal", status: "completed", outcome: "completed" });
  const draw = async () => await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    sessionId: "ranges", agent: "custom:any", readOnly: true, turn: core,
    events: [{ eventId: "answer", sequence: 1, kind: "assistantMessage", content: "", parts: [part],
      providerTurns: [{ providerTurnId: "native", startedAtMs: null, completedAtMs: null, durationMs: 65000 }] },
      steering("S1", 3, 2), steering("S2", 33000, 3)],
  })} />, { container: host! });
  const openProcessRows = async () => {
    if (kind === "text") return;
    await vi.waitFor(() => expect(host!.querySelectorAll("details.assistant-activity > summary")).not.toHaveLength(0));
    for (const summary of [...host!.querySelectorAll("details.assistant-activity:not([open]) > summary")]) {
      await userEvent.click(summary);
    }
  };
  await draw();
  await openProcessRows();
  await vi.waitFor(() => expect(host!.querySelector(".assistant-long-content__error")?.textContent).toBe(locales["zh-CN"].desktopCommandFailed));
  expect(host!.querySelectorAll(".assistant-long-content .assistant-markdown")).toHaveLength(3);
  expect(host!.querySelector(".assistant-long-content__prefix")).toBeNull();
  expect(failed).toBe(true);
  expect(reads.at(-1)).toBeGreaterThan(inline);
  expect(host!.textContent).toContain("S1"); expect(host!.textContent).toContain("S2");
  allowRetry = true;
  vi.advanceTimersByTime(350);
  document.dispatchEvent(new Event("visibilitychange"));
  console.info("range-observation", JSON.stringify({ kind, reads, rows: [...host!.querySelectorAll("[data-reading-message]")].map(node => ({ id: node.getAttribute("data-reading-message"),
    ranges: node.querySelectorAll(".assistant-long-content").length, reasoning: node.querySelectorAll(".assistant-reasoning").length,
    parts: [...node.querySelectorAll("[data-reading-part]")].map(part => part.getAttribute("data-reading-part")) })) }));
  const assertSlices = async () => vi.waitFor(() => {
    const nodes = [...host!.querySelectorAll<HTMLElement>(".assistant-long-content .assistant-markdown")];
    expect(nodes.map(node => node.textContent)).toEqual([full.slice(0, 3), full.slice(3, 33000), full.slice(33000)]);
    const inputs = [...host!.querySelectorAll(".assistant-message--user")];
    expect(nodes[0]!.compareDocumentPosition(inputs[0]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(inputs[0]!.compareDocumentPosition(nodes[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(inputs[1]!.compareDocumentPosition(nodes[2]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(host!.querySelectorAll(".assistant-turn-time__value")).toHaveLength(1);
    expect(host!.querySelector(".assistant-long-content__error")).toBeNull();
  });
  await assertSlices();
  expect(reads.filter(offset => offset === inline)).toHaveLength(1);
  expect(reads).not.toContain(0);
  expect(new Set(reads).size).toBe(reads.length - failures);
  const before = [...reads];
  await draw(); await openProcessRows(); await assertSlices();
  expect(reads).toEqual(before);
});
