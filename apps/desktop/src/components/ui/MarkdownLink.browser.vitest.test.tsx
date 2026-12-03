import { afterEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import type { ReactNode } from "react";
import { MarkdownView } from "./MarkdownView";
import { AssistantThread } from "../../features/chat/AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => {
  await cleanupReact();
  clearMocks();
});

async function render(node: ReactNode, width?: number) {
  const host = document.createElement("div");
  if (width) {
    host.style.width = `${width}px`;
    host.style.maxWidth = `${width}px`;
    host.style.minWidth = "0";
  }
  document.body.append(host);
  await renderReact(node, { container: host });
  return host;
}

function labels(host: HTMLElement) {
  return [...host.querySelectorAll(".markdown-reference__file-label")].map(element => element.textContent);
}

function references(host: HTMLElement) {
  return [...host.querySelectorAll<HTMLElement>(".markdown-reference")];
}

test("本地文件链接保留说明并以文件名和原有位置显示只读标签", async () => {
  const host = await render(<MarkdownView content={[
    "[摘要渲染](/project/src/ProjectSessionRail.tsx:303)",
    "[打开源码](./src/App.tsx)",
    "[定位到列](src/App.tsx:12:5)",
    "[无位置](/project/src/App.tsx)",
  ].join("\n\n")} />);

  expect(labels(host)).toEqual(["ProjectSessionRail.tsx:303", "App.tsx", "App.tsx:12:5", "App.tsx"]);
  const first = references(host)[0]!;
  expect(first.firstChild?.nodeType).toBe(Node.TEXT_NODE);
  expect(first.textContent?.startsWith("摘要渲染 ")).toBe(true);
  expect(first.querySelector<HTMLElement>(".markdown-reference__file")?.title).toBe("/project/src/ProjectSessionRail.tsx:303");
  expect(first.querySelector(".sr-only")?.textContent?.trim()).toBe("/project/src/ProjectSessionRail.tsx:303");
  expect(host.querySelector("a")).toBeNull();
});

test("说明已完整表达同一文件位置时合并显示", async () => {
  const host = await render(<MarkdownView content={[
    "[ProjectSessionRail.tsx:303](/project/src/ProjectSessionRail.tsx:303)",
    "[src/App.tsx:12](/project/src/App.tsx:12)",
    "[App.tsx](/project/src/App.tsx)",
    "[App.tsx](/project/src/App.tsx:303)",
  ].join("\n\n")} />);

  const wrappers = references(host);
  expect(labels(host)).toEqual(["ProjectSessionRail.tsx:303", "App.tsx:12", "App.tsx", "App.tsx:303"]);
  for (const wrapper of wrappers.slice(0, 3)) {
    expect(wrapper.childNodes).toHaveLength(1);
    expect(wrapper.firstElementChild?.classList.contains("markdown-reference__file")).toBe(true);
  }
  expect(wrappers[3]!.firstChild?.nodeType).toBe(Node.TEXT_NODE);
  expect(wrappers[3]!.firstChild?.textContent?.trim()).toBe("App.tsx");
});

test("网页链接、未知协议与其他正文路径保持既有阅读语义", async () => {
  const host = await render(<MarkdownView content={[
    "[文档](https://example.com/docs)",
    "[邮件](mailto:someone@example.com)",
    "[锚点](#section)",
    "[协议相对](//example.com/x)",
    "[页面](docs/guide)",
    "普通正文 /project/src/App.tsx:12",
    "`[代码中的链接](/project/src/App.tsx:12)`",
  ].join("\n\n")} />);

  expect(host.querySelectorAll(".markdown-reference__file")).toHaveLength(0);
  expect(host.querySelector('a[href="https://example.com/docs"]')).not.toBeNull();
  expect(host.querySelectorAll("a")).toHaveLength(1);
  expect(host.querySelector("[title='mailto:someone@example.com']")).not.toBeNull();
  expect(host.querySelector("[title='#section']")).not.toBeNull();
  expect(host.querySelector("[title='//example.com/x']")).not.toBeNull();
  expect(host.querySelector("[title='docs/guide']")).not.toBeNull();
  expect(host.querySelector("code")?.textContent).toBe("[代码中的链接](/project/src/App.tsx:12)");
  expect(host.textContent).toContain("普通正文 /project/src/App.tsx:12");
});

test("助手消息与共享文档对同一引用呈现相同标签且不触发打开", async () => {
  const commands: string[] = [];
  mockIPC(async command => {
    commands.push(command);
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const content = "[摘要渲染](/project/src/ProjectSessionRail.tsx:303)";
  const event: SessionEvent = {
    eventId: "message", sequence: 1, kind: "assistantMessage", content: "",
    parts: [{
      id: "part", kind: "text", text: content, status: "complete", toolName: null,
      arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
    }],
  };
  const host = await render(<>
    <div data-case="document"><MarkdownView content={content} /></div>
    <div data-case="settled" style={{ height: 400 }}><AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [event], isRunning: false, turn: null })} /></div>
    <div data-case="history" style={{ height: 400 }}><AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", events: [event], readOnly: true })} /></div>
  </>, 640);
  for (const node of host.querySelectorAll<HTMLElement>("[data-case]")) {
    await vi.waitFor(() => expect(labels(node)).toEqual(["ProjectSessionRail.tsx:303"]));
  }
  expect(labels(host)).toEqual(["ProjectSessionRail.tsx:303", "ProjectSessionRail.tsx:303", "ProjectSessionRail.tsx:303"]);

  const location = window.location.href;
  const tag = host.querySelector<HTMLElement>(".markdown-reference__file")!;
  tag.click();
  await new Promise<void>(resolve => requestAnimationFrame(() => resolve()));
  expect(window.location.href).toBe(location);
  expect(host.querySelector(".markdown-reference a")).toBeNull();
  expect(tag.closest("a")).toBeNull();
  expect(tag.getAttribute("tabindex")).toBeNull();
  expect(commands).not.toContain("open_external_url");
});

test("窄栏中标签随正文换行且不撑宽阅读区域", async () => {
  const content = "[摘要渲染](/project/src/features/projects/ProjectSessionRail.tsx:303:5)";
  const host = await render(<MarkdownView className="assistant-markdown" content={content} />, 240);
  const contentBox = host.querySelector<HTMLElement>(".markdown-content")!;
  const tag = host.querySelector<HTMLElement>(".markdown-reference__file")!;

  expect(tag.offsetWidth).toBeGreaterThan(0);
  expect(tag.offsetWidth).toBeLessThanOrEqual(240);
  expect(contentBox.scrollWidth).toBeLessThanOrEqual(contentBox.clientWidth + 1);
  expect(host.textContent).toContain("摘要渲染");
});
