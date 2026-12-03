import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { locales } from "../../i18n/locales";
import "../../styles/app.scss";

let host: HTMLDivElement | undefined;
beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(async () => {
  vi.useRealTimers();
  await cleanupReact();
  host = undefined;
  clearMocks(); vi.restoreAllMocks();
});

test("长思考原文运行中直接铺开，终态展开过程后补读，失败与重试保留已读 Markdown", async () => {
  const full = "**public summary** `code`\n\n" + "a".repeat(40000);
  const inline = 32768;
  const prefix = full.slice(0, inline);
  const reads: number[] = [];
  let rejectPending: ((reason: Error) => void) | undefined;
  let allowRetry = false;
  let copied = "";
  vi.spyOn(navigator.clipboard, "writeText").mockImplementation(async text => { copied = text; });
  mockIPC(async (command, payload) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: "long-summary" });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command !== "read_agent_content") throw new Error(`Unexpected IPC: ${command}`);
    const request = payload as { offset: number; partId: string; eventId: string; field: string };
    expect([request.eventId, request.partId, request.field, request.offset]).toEqual(["answer", "summary", "text", inline]);
    reads.push(request.offset);
    if (!allowRetry) return new Promise((_, reject) => { rejectPending = reject; });
    return { sessionId: "long-summary", eventId: "answer", partId: "summary", field: "text", index: null,
      offset: inline, nextOffset: null, totalBytes: full.length, value: full.slice(inline),
      historySnapshotGeneration: 1, revision: 2, upstreamTruncated: false };
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const draw = async (terminal: boolean) => {
    const turn = agentTurnFixture({ id: "core", sessionId: "long-summary", eventId: "answer",
      phase: terminal ? "terminal" : "streaming", status: terminal ? "completed" : "running",
      outcome: terminal ? "completed" : null });
    const summary = messagePartFixture({ id: "summary", kind: "reasoning", activityKind: "reasoningSummary",
      text: prefix, status: terminal ? "complete" : "running",
      displayRanges: { text: { eventId: "answer", partId: "summary", field: "text", inlineBytes: inline,
        totalBytes: full.length, historySnapshotGeneration: 1, revision: 2, upstreamTruncated: false } } });
    await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "long-summary", agent: "custom:any",
      turn, isRunning: !terminal, events: [{ eventId: "answer", sequence: 1, kind: "assistantMessage", content: "",
        parts: terminal ? [summary, messagePartFixture({ id: "final", kind: "text", text: "Answer", messagePhase: "finalAnswer", status: "complete" })] : [summary] }],
    })} />, { container: host! });
  };
  const assertMarkdown = (stage: string, expectedText: string) => {
    const node = host!.querySelector<HTMLElement>(".assistant-reasoning .assistant-markdown");
    expect(node, stage).not.toBeNull();
    expect(node!.textContent, stage).toContain("public summary");
    expect(node!.querySelector("code")?.textContent, stage).toBe("code");
    expect(node!.textContent, stage).toContain(expectedText.slice(expectedText.indexOf("\n\n") + 2, expectedText.indexOf("\n\n") + 42));
    const colorReference = node!.parentElement!.appendChild(document.createElement("span"));
    colorReference.style.color = "var(--chat-secondary-text, var(--color-text-muted))";
    const mutedColor = getComputedStyle(colorReference).color;
    colorReference.remove();
    expect(getComputedStyle(node!).color, stage).toBe(mutedColor);
    expect(host!.querySelector(".assistant-long-content__prefix"), stage).toBeNull();
    expect(host!.querySelectorAll(".assistant-reasoning"), stage).toHaveLength(1);
    console.info("long-summary-markdown", JSON.stringify({ stage, renderedChars: expectedText.length,
      fontStyle: getComputedStyle(node!).fontStyle, color: getComputedStyle(node!).color, reads }));
  };
  await draw(false);
  const tail = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__tail");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(tail.textContent).toContain(prefix.slice(0, 200));
  expect(getComputedStyle(tail).overflowY).toBe("auto");
  expect(tail.scrollHeight).toBeGreaterThan(tail.clientHeight);
  await vi.waitFor(() => expect(tail.scrollTop).toBeGreaterThan(0));
  expect(host!.querySelector(".assistant-reasoning")).toBeNull();
  expect(reads).toEqual([]);
  await draw(true);
  const process = await vi.waitFor(() => {
    const button = host!.querySelector<HTMLButtonElement>(".assistant-process-control");
    expect(button).not.toBeNull();
    return button!;
  });
  expect(process.getAttribute("aria-expanded")).toBe("false");
  expect(host!.querySelector(".assistant-activity__tail")?.closest("[hidden]")).not.toBeNull();
  expect(host!.querySelector(".assistant-long-content")).toBeNull();
  expect(reads).toEqual([]);
  await userEvent.click(process);
  await vi.waitFor(() => expect(rejectPending).toBeTypeOf("function"));
  await vi.waitFor(() => assertMarkdown("terminal pending read", prefix));
  rejectPending!(new Error("observed summary read failure"));
  await vi.waitFor(() => expect(host!.querySelector(".assistant-long-content__error")?.textContent).toBe(locales["zh-CN"].desktopCommandFailed));
  assertMarkdown("failed read keeps prefix", prefix);
  allowRetry = true;
  vi.advanceTimersByTime(350);
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitFor(() => expect(host!.querySelector(".assistant-long-content__notice")).toBeNull());
  assertMarkdown("natural retry complete", full);
  expect(host!.querySelector(".assistant-long-content__error")).toBeNull();
  expect(reads).toEqual([inline, inline]);
  await userEvent.click(host!.querySelector<HTMLButtonElement>('[aria-label="copyLabel"]')!);
  await vi.waitFor(() => expect(copied).toBe("Answer"));
});
