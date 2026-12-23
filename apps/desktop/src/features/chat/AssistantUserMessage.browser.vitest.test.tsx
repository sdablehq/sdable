import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent } from "../../types/session";
import { markdownViewMetrics, resetMarkdownViewMetrics } from "./presentation/markdownView";
import { renderMarkdown } from "./presentation/markdownResult";
import { executeMarkdown } from "./presentation/markdownExecution";
import "../../styles/app.scss";
import "../../styles/appearance.scss";
import "../../styles/button-surfaces.scss";
import "./assistantMessage.scss";

vi.mock("./presentation/markdownExecution", () => ({ executeMarkdown: vi.fn() }));

const source = "请先核对以下两个文件：\n\n1. [会话状态](/project/src/state/session.ts:12)\n2. [阅读窗口](/project/src/features/chat/AssistantThreadWindow.tsx:45:3)";
const fileLabels = ["session.ts:12", "AssistantThreadWindow.tsx:45:3"];
const executedMarkdown = vi.mocked(executeMarkdown);
let host: HTMLDivElement | undefined;

beforeEach(() => {
  executedMarkdown.mockReset();
  executedMarkdown.mockImplementation(async text => renderMarkdown(text));
  resetMarkdownViewMetrics();
});

afterEach(async () => {
  await cleanupReact();
  host = undefined;
  clearMocks();
});

function message(eventId: string, content: string): SessionEvent {
  return { eventId, sequence: 1, kind: "userMessage", content, parts: [] };
}

async function renderThread(events: SessionEvent[], sessionId = "user-preview") {
  host = document.body.appendChild(document.createElement("div"));
  host.style.width = "760px";
  mockIPC(async command => {
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_session_realtime_snapshot") return {
      epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [], interactions: [], permissionAttention: [], connectionStates: {},
    };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const props = assistantThreadFixtureProps({ projectId: `${sessionId}-project`, sessionId, readOnly: true, events, locale: "zh-CN" });
  await renderReact(<AssistantThread {...props} />, { container: host });
}

async function renderedBubble(eventId: string) {
  return await vi.waitFor(() => {
    const bubble = host!.querySelector<HTMLElement>(`[data-reading-message="${eventId}"] .assistant-message__user-bubble`);
    expect(bubble).not.toBeNull();
    return bubble!;
  });
}

function previewButton(bubble: HTMLElement) {
  return bubble.querySelector<HTMLButtonElement>(".assistant-message__user-preview-action button")!;
}

function renderedLabels(bubble: HTMLElement) {
  return [...bubble.querySelectorAll(".markdown-reference__file-label")].map(label => label.textContent);
}

test("普通用户气泡默认原文，悬停或键盘聚焦后显示同风格入口", async () => {
  await renderThread([message("user:preview", source)]);
  const bubble = await renderedBubble("user:preview");
  await vi.waitFor(() => expect(bubble.textContent).toContain("请先核对"));
  expect(bubble.querySelector(".assistant-markdown")).toBeNull();
  expect(bubble.querySelector(".markdown-reference")).toBeNull();
  expect(markdownViewMetrics.parseCalls).toBe(0);

  const action = bubble.querySelector<HTMLElement>(".assistant-message__user-preview-action")!;
  const button = previewButton(bubble);
  expect(button.getAttribute("aria-label")).toBe("预览 Markdown");
  expect(button.classList.contains("button-cmp--purpose-assist")).toBe(true);
  expect(button.classList.contains("button-cmp--icon")).toBe(true);
  const bubbleRect = bubble.getBoundingClientRect();
  const style = getComputedStyle(bubble);
  const firstLineCenter = bubbleRect.top + parseFloat(style.paddingTop) + parseFloat(style.lineHeight) / 2;
  const iconRect = button.getBoundingClientRect();
  expect(iconRect.width).toBe(28);
  expect(iconRect.height).toBe(28);
  expect(Math.abs(iconRect.top + iconRect.height / 2 - firstLineCenter)).toBeLessThanOrEqual(2);
  expect(iconRect.right).toBeLessThanOrEqual(bubbleRect.left + 0.5);
  // Browser contexts can retain a pointer over the bubble from a previous file.
  await userEvent.hover(host!, { position: { x: 1, y: 1 } });
  await vi.waitFor(() => expect(getComputedStyle(action).opacity).toBe("0"));

  button.focus();
  await vi.waitFor(() => expect(getComputedStyle(action).opacity).toBe("1"));
  expect(document.activeElement).toBe(button);
  button.blur();
  await vi.waitFor(() => expect(getComputedStyle(action).opacity).toBe("0"));

  const layout = () => ({ left: bubble.offsetLeft, top: bubble.offsetTop, width: bubble.offsetWidth, height: bubble.offsetHeight });
  const beforeHover = layout();
  await userEvent.hover(bubble);
  await vi.waitFor(() => expect(getComputedStyle(action).opacity).toBe("1"));
  expect(layout()).toEqual(beforeHover);
  await userEvent.hover(action);
  expect(getComputedStyle(action).opacity).toBe("1");
  expect(markdownViewMetrics.parseCalls).toBe(0);
});

test("点击预览原位显示引用列表，查看原文逐字返回", async () => {
  await renderThread([message("user:preview", source)]);
  const bubble = await renderedBubble("user:preview");
  await vi.waitFor(() => expect(bubble.textContent).toContain("请先核对"));
  const button = previewButton(bubble);

  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-message__user-preview")).not.toBeNull());
  expect(bubble.querySelectorAll("ol > li")).toHaveLength(2);
  expect(renderedLabels(bubble)).toEqual(fileLabels);
  const targets = [...bubble.querySelectorAll<HTMLElement>(".markdown-reference__file")];
  expect(targets.map(target => target.title)).toEqual([
    "/project/src/state/session.ts:12",
    "/project/src/features/chat/AssistantThreadWindow.tsx:45:3",
  ]);
  expect(targets.map(target => target.querySelector(".sr-only")?.textContent?.trim())).toEqual([
    "/project/src/state/session.ts:12",
    "/project/src/features/chat/AssistantThreadWindow.tsx:45:3",
  ]);
  expect(button.getAttribute("aria-label")).toBe("查看原文");
  expect(markdownViewMetrics.parseCalls).toBeGreaterThan(0);

  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-message__user-preview")).toBeNull());
  expect(bubble.querySelector(".assistant-message__user-source")?.textContent).toBe(source);
  expect(button.getAttribute("aria-label")).toBe("预览 Markdown");
});

test("预览准备失败保留原文并可经同一入口重试", async () => {
  executedMarkdown.mockRejectedValueOnce(new Error("parse failed"));
  await renderThread([message("user:preview", source)]);
  const bubble = await renderedBubble("user:preview");
  await vi.waitFor(() => expect(bubble.textContent).toContain("请先核对"));
  const button = previewButton(bubble);

  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.textContent).toContain("正文处理失败"));
  expect(bubble.querySelector(".assistant-message__user-preview")).toBeNull();
  expect(bubble.querySelector(".assistant-message__user-source")?.textContent).toBe(source);
  expect(button.getAttribute("aria-label")).toBe("预览 Markdown");

  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-message__user-preview")).not.toBeNull());
  expect(renderedLabels(bubble)).toEqual(fileLabels);
  expect(button.getAttribute("aria-label")).toBe("查看原文");
});

test("分段长正文默认原文，预览时才解析 Markdown", async () => {
  const bytes = new TextEncoder().encode(source).length;
  const long: SessionEvent = {
    eventId: "user:long", sequence: 1, kind: "userMessage", content: source, parts: [],
    contentRange: { eventId: "user:long", field: "text", inlineBytes: bytes, totalBytes: bytes,
      upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 },
  };
  await renderThread([long], "user-preview-long");
  const bubble = await renderedBubble("user:long");
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-long-content__prefix")?.textContent).toBe(source));
  expect(bubble.querySelector(".assistant-markdown")).toBeNull();
  expect(markdownViewMetrics.parseCalls).toBe(0);

  const button = previewButton(bubble);
  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-message__user-preview")).not.toBeNull());
  expect(renderedLabels(bubble)).toEqual(fileLabels);
  expect(button.getAttribute("aria-label")).toBe("查看原文");

  await userEvent.click(button);
  await vi.waitFor(() => expect(bubble.querySelector(".assistant-message__user-preview")).toBeNull());
  expect(bubble.querySelector(".assistant-long-content__prefix")?.textContent).toBe(source);
});

test("无图文位置时同一气泡先显示图片，再逐块显示文字", async () => {
  const image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLytQAAAABJRU5ErkJggg==";
  await renderThread([{
    eventId: "user:grouped", sequence: 1, kind: "userMessage", content: "A\nB", parts: [], images: [image],
  }], "user-grouped");
  const bubble = await renderedBubble("user:grouped");
  await vi.waitFor(() => expect(bubble.querySelector("img")).not.toBeNull());
  expect(bubble.querySelector(".assistant-message__user-sequence")).toBeNull();
  const imageNode = bubble.querySelector(".ant-image img") ?? bubble.querySelector("img")!;
  const textNode = bubble.querySelector(".assistant-message__user-source")!;
  expect(imageNode.compareDocumentPosition(textNode) & Node.DOCUMENT_POSITION_FOLLOWING)
    .toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  expect(textNode.textContent).toBe("A\nB");
  expect(getComputedStyle(textNode).whiteSpace).toBe("pre-wrap");
});
