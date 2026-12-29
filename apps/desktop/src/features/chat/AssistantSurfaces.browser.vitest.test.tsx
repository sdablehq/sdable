import { useState } from "react";
import { returnToSource } from "../ideas/sourceNavigation";
import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

function message(eventId: string): SessionEvent {
  const part: SessionMessagePart = {
    id: `${eventId}:text`, kind: "text", text: "前", toolName: null, arguments: null,
    argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
    status: "complete",
    displayRanges: { text: { eventId, partId: `${eventId}:text`, field: "text", inlineBytes: 1,
      totalBytes: 30, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } },
  };
  return { eventId, sequence: 0, kind: "assistantMessage", content: "前", parts: [part] };
}

function mount(sessionId: string, eventId: string, overrides: Parameters<typeof assistantThreadFixtureProps>[0] = {}) {
  return render(<AssistantThread {...assistantThreadFixtureProps({
    projectId: "shared-project", sessionId, composerIdentity: `surface:${sessionId}`,
    readOnly: true, events: [message(eventId)], ...overrides,
  })} />);
}

function earlierMessage(eventId: string): SessionEvent {
  return {
    eventId, sequence: 0, kind: "assistantMessage", content: "尾部",
    parts: [{
      id: `${eventId}:tail`, kind: "text", text: "尾部", toolName: null, arguments: null,
      argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
      status: "complete",
    }],
    partWindow: { eventId, start: 1, total: 2 },
  };
}

test("main, subagent and reviewer surfaces keep automatic reads independent", async () => {
  mockIPC(async (command, payload) => {
    if (command !== "read_agent_content") throw new Error(`Unexpected IPC: ${command}`);
    const request = payload as { sessionId: string; eventId: string; partId?: string | null;
      field: string; index?: number | null; offset: number };
    const value = `内容-${request.sessionId}`;
    return { ...request, index: request.index ?? null, nextOffset: null,
      totalBytes: value.length, value, upstreamTruncated: false,
      historySnapshotGeneration: 1, revision: 0 };
  }, { shouldMockEvents: true });

  const { container: first, unmount } = await mount("parent", "assistant:parent");
  const { container: second } = await mount("reviewer", "assistant:reviewer");

  await expect.poll(() => first.textContent).toContain("前内容-parent");
  await expect.poll(() => second.textContent).toContain("前内容-reviewer");
  expect(first.textContent).not.toContain("前内容-reviewer");
  expect(second.textContent).not.toContain("前内容-parent");

  await unmount();
  expect(second.textContent).toContain("前内容-reviewer");
  expect(second.querySelector(".assistant-long-content__error")).toBeNull();
});

test("earlier-Part auto reads are isolated between Sessions with the same event id", async () => {
  const loads = { parent: vi.fn(async () => false), reviewer: vi.fn(async () => false) };
  const eventId = "provider-history:1:0";
  await mount("parent", eventId, { events: [earlierMessage(eventId)], onLoadMessageParts: loads.parent });
  await mount("reviewer", eventId, { events: [earlierMessage(eventId)], onLoadMessageParts: loads.reviewer });
  await expect.poll(() => loads.parent.mock.calls.length).toBeGreaterThan(0);
  await expect.poll(() => loads.reviewer.mock.calls.length).toBeGreaterThan(0);
  expect(loads.parent).toHaveBeenCalledWith(eventId);
  expect(loads.reviewer).toHaveBeenCalledWith(eventId);
});

test("a Point returns to the original Session message across history pages, only at the recorded revision", async () => {
  const source = { event: "original", speaker: "user", revision: 1 } as const;
  mockIPC(async (command) => {
    if (command === "read_project_ideas") return { messages: [{ ...source, text: "原文" }], next: null };
    throw new Error(command);
  }, { shouldMockEvents: true });
  const load = vi.fn();
  const events: SessionEvent[] = Array.from({length: 100}, (_, i) => ({
    eventId: i ? "recent-" + i : "original", sequence: i, kind: "userMessage",
    content: i ? "后续讨论" + i : "原文", parts: [], source: "composer",
  }));
  function Surface() {
    const [earlier, setEarlier] = useState(false);
    return <div style={{height: "360px", display: "grid"}}>
      <AssistantThread {...assistantThreadFixtureProps({
        projectId: "project", sessionId: "session", readOnly: true,
        events: earlier ? events : events.slice(1), hasEarlier: !earlier,
        onLoadEarlier: async () => { load(); setEarlier(true); return true; },
      })} />
    </div>;
  }
  const { container } = await render(<Surface />);
  expect(await returnToSource("project", "session", { ...source, revision: 2 })).toBe(false);
  expect(load).not.toHaveBeenCalled();
  expect(await returnToSource("project", "session", source)).toBe(true);
  expect(load).toHaveBeenCalledTimes(1);
  expect(container.querySelector("[data-idea-source]")?.getAttribute("data-reading-message")).toBe("original");
});
