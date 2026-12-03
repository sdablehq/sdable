import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";


let container: HTMLDivElement | undefined;
beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(async () => {
  vi.useRealTimers(); await cleanupReact();   container = undefined; clearMocks(); });

function textPart(id: string, text: string): SessionMessagePart {
  return { id, kind: "text", text, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null, status: "complete" };
}

async function render(
  events: SessionEvent[],
  extra: Parameters<typeof assistantThreadFixtureProps>[0] = {},
  readOverride?: (request: { partId?: string | null; field?: string; index?: number | null; offset?: number }, base: Record<string, unknown>) => unknown,
) {
  mockIPC(async (command, payload) => {
    if (command === "read_agent_content") {
      const request = payload as { partId?: string | null; field?: string; index?: number | null; offset?: number };
      const base = { sessionId: "parent", eventId: "assistant:long", partId: request.partId ?? null,
        field: request.field ?? "text", index: request.index ?? null, offset: request.offset ?? 0, nextOffset: null,
        upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 };
      if (readOverride) return readOverride(request, base);
      if (request.field === "content") {
        const value = "完整输入正文";
        return { ...base, totalBytes: value.length, value };
      }
      if (request.field === "toolData") {
        const value = JSON.stringify({ content: [{ type: "text", text: "结构化内容" }] });
        return { ...base, totalBytes: value.length, value };
      }
      if (request.field === "image") {
        const value = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
        return { ...base, totalBytes: value.length, value };
      }
      if (request.field === "arguments") {
        const value = '{"entries":[],"toolCallIds":[],"closed":true}';
        const offset = request.offset ?? 0;
        return { ...base, offset, totalBytes: value.length, value: value.slice(offset) };
      }
      return { ...base, offset: 6, totalBytes: 21, value: "，完整正文" };
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    projectId: "long-project", sessionId: "parent", readOnly: true, events, ...extra,
  })} />, { container: container! });
}

function noLoadButtons() {
  for (const name of ["加载更早活动", "继续读取下一段", "读取全部", "加载图片", "格式化全文", "读取完整内容"]) {
    expect(container!.querySelector(`button[aria-label="${name}"]`) ?? [...container!.querySelectorAll("button")].find(button => button.textContent?.trim() === name))
      .toBeUndefined();
  }
}

test("a message with an unloaded Part window loads earlier Parts automatically", async () => {
  const load = vi.fn(async () => true);
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "尾部正文",
    parts: [textPart("p8", "尾部正文")], partWindow: { eventId: "assistant:long", start: 8, total: 10 },
  };
  await render([event], { onLoadMessageParts: load });
  await vi.waitFor(() => expect(container!.textContent).toContain("较早的 8 个活动尚未加载"));
  await vi.waitFor(() => expect(load).toHaveBeenCalledWith("assistant:long"));
  await vi.waitFor(() => expect(container!.textContent).toContain("尾部正文"));
  noLoadButtons();
});

test("an earlier-Part read failure keeps the suffix and retries at the next natural touchpoint", async () => {
  let attempts = 0;
  const load = vi.fn(async () => {
    attempts += 1;
    if (attempts === 1) throw new Error("消息版本已变化");
    return true;
  });
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "尾部正文",
    parts: [textPart("p8", "尾部正文")], partWindow: { eventId: "assistant:long", start: 8, total: 10 },
  };
  await render([event], { onLoadMessageParts: load });
  await vi.waitFor(() => expect(container!.querySelector(".assistant-earlier-parts__error")?.textContent).toContain("消息版本已变化"));
  await vi.waitFor(() => expect(container!.textContent).toContain("尾部正文"));
  expect(container!.textContent).toContain("较早的 8 个活动尚未加载");
  noLoadButtons();
  await vi.waitFor(() => expect(load).toHaveBeenCalledTimes(1));
  vi.advanceTimersByTime(350);
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  flushSync(() => {
    viewport.scrollTop = Math.max(0, viewport.scrollTop - 1);
    viewport.dispatchEvent(new Event("scroll"));
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await vi.waitFor(() => expect(load.mock.calls.length).toBeGreaterThan(1));
});

test("a 16,000-Part window mounts only its bounded 128-Part suffix and keeps the rest reachable", async () => {
  const parts = Array.from({ length: 128 }, (_, index) => ({
    ...textPart(`tool:${index + 15_872}`, ""),
    kind: "toolCall" as const, toolName: "Read", status: "complete" as const,
  }));
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "",
    parts, partWindow: { eventId: "assistant:long", start: 15_872, total: 16_000 },
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain("较早的 15,872 个活动尚未加载"));
  expect(container!.textContent).toContain("状态未定");
  const summary = container!.querySelector(".assistant-activity summary");
  expect(summary).not.toBeNull();
  await userEvent.click(summary as Element);
  await vi.waitFor(() => expect(container!.querySelectorAll(".assistant-activity__item").length).toBe(128));
  expect(container!.querySelectorAll(".assistant-activity__item").length).toBeLessThan(16_000);
});

test("a user message body outside the display budget fills in automatically", async () => {
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "userMessage", content: "",
    parts: [], partWindow: { eventId: "assistant:long", start: 5, total: 5 },
    contentRange: { eventId: "assistant:long", field: "content", inlineBytes: 0, totalBytes: 30, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 },
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain("较早的 5 个活动尚未加载"));
  await vi.waitFor(() => expect(container!.textContent).toContain("完整输入正文"));
  noLoadButtons();
});

test("a user message image outside the display budget fills in automatically", async () => {
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "userMessage", content: "看图",
    parts: [], imageRanges: [{ eventId: "assistant:long", field: "image", index: 0, inlineBytes: 0, totalBytes: 26, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 }],
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.querySelector(".assistant-long-content__images img")).not.toBeNull());
  noLoadButtons();
});

test("structured tool data over the budget reads automatically when its detail is expanded", async () => {
  const part = {
    ...textPart("tool:data", ""),
    kind: "toolCall" as const,
    toolName: "Read",
    arguments: "{}",
    displayRanges: { toolData: { eventId: "assistant:long", partId: "tool:data", field: "toolData" as const,
      inlineBytes: 0, totalBytes: 120, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } },
  };
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "", parts: [part],
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain("Read"));
  await userEvent.click(container!.querySelector(".assistant-activity__item summary") as Element);
  await vi.waitFor(() => expect(container!.textContent).toContain("结构化内容"));
  noLoadButtons();
});

test("a truncated Plan exposes its raw arguments and fills in automatically", async () => {
  const plan = {
    ...textPart("plan:1", ""),
    kind: "plan" as const,
    arguments: '{"entries":[',
    displayRanges: { arguments: { eventId: "assistant:long", partId: "plan:1", field: "arguments" as const,
      inlineBytes: 12, totalBytes: 50, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } },
  };
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "", parts: [plan],
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain('"closed":true'));
  expect(container!.querySelector(".assistant-long-content__prefix")?.textContent).toBe('{"entries":[],"toolCallIds":[],"closed":true}');
  noLoadButtons();
});

test("a failed automatic read keeps the prefix and retries at the next natural touchpoint", async () => {
  let attempts = 0;
  const part = textPart("long", "前缀");
  part.displayRanges = { text: { eventId: "assistant:long", partId: "long", field: "text",
    inlineBytes: 6, totalBytes: 21, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } };
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "前缀",
    parts: [part],
  };
  await render([event], {}, (request, base) => {
    if (request.field !== "text") throw new Error("unexpected field");
    attempts += 1;
    if (attempts === 1) throw new Error("内容读取暂不可用");
    return { ...base, offset: 6, totalBytes: 21, value: "，完整正文" };
  });
  await vi.waitFor(() => expect(container!.querySelector(".assistant-long-content__error")).not.toBeNull());
  expect(container!.textContent).toContain("前缀");
  noLoadButtons();
  vi.advanceTimersByTime(350);
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  flushSync(() => {
    viewport.scrollTop = Math.max(0, viewport.scrollTop - 1);
    viewport.dispatchEvent(new Event("scroll"));
  });
  await vi.waitFor(() => expect(container!.textContent).toContain("完整正文"));
});

test("an upstream-truncated value states that the full value is unavailable", async () => {
  const part = textPart("long", "前缀");
  part.displayRanges = { text: { eventId: "assistant:long", partId: "long", field: "text",
    inlineBytes: 6, totalBytes: 21, upstreamTruncated: true, historySnapshotGeneration: 1, revision: 0 } };
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "前缀", parts: [part],
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain("Provider 已截断该内容"));
});

test("a text value over the display budget fills in and formats automatically", async () => {
  const part = textPart("long", "前缀");
  part.displayRanges = { text: { eventId: "assistant:long", partId: "long", field: "text",
    inlineBytes: 6, totalBytes: 21, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } };
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: "前缀",
    parts: [part],
  };
  await render([event]);
  await vi.waitFor(() => expect(container!.textContent).toContain("完整正文"));
  expect(container!.querySelector(".assistant-markdown")?.textContent).toContain("完整正文");
  noLoadButtons();
});

test("Steering slices share an off-budget text read and keep the original boundary", async () => {
  const prefix = "Before ";
  const suffix = "steering\n\nAfter steering";
  const part = textPart("long", prefix);
  part.displayRanges = { text: { eventId: "assistant:long", partId: part.id, field: "text",
    inlineBytes: prefix.length, totalBytes: prefix.length + suffix.length,
    upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } };
  const assistant: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "assistantMessage", content: prefix, parts: [part],
  };
  const steering: SessionEvent = {
    eventId: "steering", sequence: 1, kind: "userMessage", content: "Steering input", parts: [],
    steeringBoundary: { assistantEventId: assistant.eventId, userEventId: "steering",
      parts: [{ partId: part.id, textOffsetUtf16: "Before steering\n\n".length }] },
  };
  const read = vi.fn<NonNullable<Parameters<typeof render>[2]>>((_request, base) => ({ ...base, totalBytes: prefix.length + suffix.length, value: suffix }));
  render([assistant, steering], {}, read);
  await vi.waitFor(() => {
    const slices = [...container!.querySelectorAll(".assistant-long-content .assistant-markdown")];
    expect(slices.map(slice => slice.textContent?.trim())).toEqual(["Before steering", "After steering"]);
  });
  expect(read).toHaveBeenCalledTimes(1);
  expect(read.mock.calls[0]?.[0].offset).toBe(prefix.length);
});

test("a budgeted user image keeps its text position while loading", async () => {
  const image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
  const event: SessionEvent = {
    eventId: "assistant:long", sequence: 0, kind: "userMessage", content: "AB",
    parts: [], images: [], imageOffsets: [1],
    imageRanges: [{ eventId: "assistant:long", field: "image", index: 0, inlineBytes: 0, totalBytes: 40_000, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 }],
  };
  await render([event], {}, (request, base) => request.field === "image"
    ? { ...base, totalBytes: image.length, value: image }
    : { ...base, totalBytes: 0, value: "" });
  await vi.waitFor(() => expect(container!.querySelector(".assistant-message__user-content img")).not.toBeNull());
  const sequence = container!.querySelector(".assistant-message__user-sequence")!;
  expect([...sequence.querySelectorAll("p, img")].map(node => node.tagName === "IMG" ? "image" : node.textContent)).toEqual(["A", "image", "B"]);
  expect(container!.querySelector(".assistant-long-content__images")).toBeNull();
});
