import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import type { ReactNode } from "react";
import { AssistantContentBlock } from "./AssistantContentBlock";
import { AssistantThread } from "./AssistantThread";
import { ToolDetails } from "./ToolDetails";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { toolDetailCopy } from "../../i18n/toolDetailCopy";
import type { SessionEvent, SessionToolData } from "../../types/session";

const png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAFgwJ/lU2mNwAAAABJRU5ErkJggg==";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact(); host = undefined; clearMocks(); });

async function render(node: ReactNode) {
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(node, { container: host });
}

function threadEvent(): SessionEvent {
  return {
    eventId: "assistant-content", sequence: 1, kind: "assistantMessage", content: "前文后文",
    parts: [
      messagePartFixture({ id: "text-before", kind: "text", text: "前文", status: "complete" }),
      messagePartFixture({ id: "image-one", kind: "content", status: "complete", content: { type: "image", source: png } }),
      messagePartFixture({ id: "text-after", kind: "text", text: "后文", status: "complete" }),
      messagePartFixture({ id: "resource-link", kind: "content", status: "complete",
        content: { type: "resourceLink", name: "规范", uri: "https://example.com/spec.md" } }),
      messagePartFixture({ id: "audio-one", kind: "content", status: "complete", content: { type: "audio" } }),
    ],
  };
}

function mockThreadIpc() {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
}

test("an assistant message renders images, resource links and audio in part order", async () => {
  mockThreadIpc();
  await render(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [threadEvent()] })} />);
  await vi.waitFor(() => expect(host!.textContent).toContain("前文"));
  await vi.waitFor(() => expect(host!.querySelector("img")?.getAttribute("src")).toBe(png));
  expect(host!.textContent).toContain("后文");
  expect(host!.textContent).toContain("规范");
  expect(host!.textContent).toContain("https://example.com/spec.md");
  expect(host!.textContent).toContain("暂不支持播放音频");
  const before = Array.from(host!.querySelectorAll(".assistant-markdown")).find(node => node.textContent?.includes("前文"));
  const image = host!.querySelector("img");
  const after = Array.from(host!.querySelectorAll(".assistant-markdown")).find(node => node.textContent?.includes("后文"));
  expect(before).toBeTruthy();
  expect(image).toBeTruthy();
  expect(after).toBeTruthy();
  expect(before!.compareDocumentPosition(image!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(image!.compareDocumentPosition(after!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("an image-only assistant message remains visible", async () => {
  mockThreadIpc();
  const event: SessionEvent = {
    eventId: "assistant-image", sequence: 1, kind: "assistantMessage", content: "",
    parts: [messagePartFixture({ id: "image-only", kind: "content", status: "complete", content: { type: "image", source: png } })],
  };
  await render(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [event] })} />);
  await vi.waitFor(() => expect(host!.querySelector("img")?.getAttribute("src")).toBe(png));
});

test("a tool activity reveals images returned as standard tool content", async () => {
  mockThreadIpc();
  const event: SessionEvent = {
    eventId: "assistant-tool-image", sequence: 1, kind: "assistantMessage", content: "",
    parts: [messagePartFixture({ id: "tool-image", kind: "toolCall", status: "complete", toolName: "Read",
      arguments: "{}", result: "done",
      toolData: { content: [{ type: "image", source: png }] } })],
  };
  await render(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [event] })} />);
  await vi.waitFor(() => expect(host!.textContent).toContain("Read"));
  await userEvent.click(host!.querySelector("summary")!);
  await vi.waitFor(() => expect(host!.querySelector("img")?.getAttribute("src")).toBe(png));
});

test("an image that cannot be decoded shows the local fallback", async () => {
  await render(<AssistantContentBlock block={{ type: "image", source: "data:image/png;base64,broken" }} locale="zh-CN" />);
  await vi.waitFor(() => expect(host!.textContent).toContain("图片无法显示"));
  expect(host!.querySelector("img")).toBeNull();
});

test("resource links keep their name and target and only open supported targets", async () => {
  let opened: string | undefined;
  mockIPC(async (command, payload) => {
    if (command === "open_external_url") {
      opened = (payload as { url?: string } | undefined)?.url;
      return;
    }
    return undefined;
  }, { shouldMockEvents: true });
  await render(<>
    <AssistantContentBlock block={{ type: "resourceLink", name: "远程规范", uri: "https://example.com/spec.md" }} locale="zh-CN" />
    <AssistantContentBlock block={{ type: "resourceLink", name: "本地规范", uri: "file:///tmp/spec.md" }} locale="zh-CN" />
  </>);
  expect(host!.querySelectorAll("a")).toHaveLength(1);
  const link = host!.querySelector("a")!;
  expect(link.getAttribute("href")).toBe("https://example.com/spec.md");
  expect(link.textContent).toContain("远程规范");
  expect(link.textContent).toContain("https://example.com/spec.md");
  expect(host!.textContent).toContain("本地规范");
  expect(host!.textContent).toContain("file:///tmp/spec.md");
  await userEvent.click(link);
  await vi.waitFor(() => expect(opened).toBe("https://example.com/spec.md"));
});

test("embedded resource text, image blobs and other blobs keep their visible form", async () => {
  await render(<>
    <AssistantContentBlock block={{ type: "resource", uri: "file:///tmp/note.md", mimeType: "text/markdown", text: "资源正文" }} locale="zh-CN" />
    <AssistantContentBlock block={{ type: "resource", uri: "file:///tmp/shot.png", mimeType: "image/png", image: png }} locale="zh-CN" />
    <AssistantContentBlock block={{ type: "resource", uri: "file:///tmp/diagram.pdf", mimeType: "application/pdf" }} locale="zh-CN" />
  </>);
  await vi.waitFor(() => expect(host!.textContent).toContain("资源正文"));
  await vi.waitFor(() => expect(host!.querySelector("img")?.getAttribute("src")).toBe(png));
  expect(host!.textContent).toContain("file:///tmp/diagram.pdf");
  expect(host!.textContent).toContain("application/pdf");
});

test("embedded resource content and audio appear in tool activity", async () => {
  const toolData: SessionToolData = {
    content: [
      { type: "image", source: png },
      { type: "resource", uri: "file:///tmp/spec.md", mimeType: "text/markdown", text: "# 资源正文" },
      { type: "audio" },
    ],
  };
  await render(<ToolDetails args={{}} result={null} toolData={toolData} copy={toolDetailCopy["zh-CN"]} locale="zh-CN" />);
  await vi.waitFor(() => expect(host!.querySelector("img")?.getAttribute("src")).toBe(png));
  await vi.waitFor(() => expect(host!.textContent).toContain("资源正文"));
  expect(host!.textContent).toContain("暂不支持播放音频");
});
