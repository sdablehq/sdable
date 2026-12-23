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
  vi.restoreAllMocks();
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
  const commands: { command: string; args: unknown }[] = [];
  mockIPC(async (command, args) => {
    commands.push({ command, args });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "open_local_document") return null;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const content = "[摘要渲染](src/ProjectSessionRail.tsx:303)";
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
  expect(tag.closest("a")).toBeNull();
  const settleButton = host.querySelector<HTMLButtonElement>('[data-case="settled"] .markdown-reference__file-open')!;
  expect(settleButton.getAttribute("aria-label")).toContain("用默认应用打开");
  settleButton.click();
  await vi.waitFor(() => expect(commands.some(command => command.command === "open_local_document")).toBe(true));
  expect(window.location.href).toBe(location);
  expect(commands.find(command => command.command === "open_local_document")?.args).toEqual({
    target: "src/ProjectSessionRail.tsx",
    source: { kind: "session", sessionId: "session" },
  });
});

test("桌面端绝对路径交给系统默认应用且只传路径", async () => {
  const opened: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "open_local_document") { opened.push(args); return null; }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const host = await render(<MarkdownView content={"[报告](/tmp/report%20one.html:12)"} />);
  const button = host.querySelector<HTMLButtonElement>(".markdown-reference__file-open")!;
  expect(button).not.toBeNull();
  expect(host.querySelector<HTMLElement>(".markdown-reference__file")?.title).toBe("/tmp/report one.html:12");
  expect(host.querySelector(".sr-only")?.textContent?.trim()).toBe("/tmp/report one.html:12");
  button.click();
  await vi.waitFor(() => expect(opened).toHaveLength(1));
  expect(opened[0]).toEqual({ target: "/tmp/report one.html", source: null });
});

test("共享阅读器按文档来源解析相对引用", async () => {
  const opened: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "open_local_document") { opened.push(args); return null; }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const host = await render(<MarkdownView
    source={{ kind: "document", path: "/workspace/docs/guide.md" }}
    content={"[示意图](assets/diagram.svg)"}
  />);
  host.querySelector<HTMLButtonElement>(".markdown-reference__file-open")!.click();
  await vi.waitFor(() => expect(opened).toHaveLength(1));
  expect(opened[0]).toEqual({
    target: "assets/diagram.svg",
    source: { kind: "document", path: "/workspace/docs/guide.md" },
  });
});

test("浏览器阅读保留文件说明与可复制目标且不打开", async () => {
  delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  const host = await render(<MarkdownView content={"[报告](/tmp/report.html:3)"} />);
  expect(host.querySelector(".markdown-reference__file-open")).toBeNull();
  expect(labels(host)).toEqual(["report.html:3"]);
  expect(host.querySelector(".sr-only")?.textContent?.trim()).toBe("/tmp/report.html:3");
  host.querySelector<HTMLButtonElement>(".markdown-reference__file-copy")!.click();
  await vi.waitFor(() => expect(copied).toHaveBeenCalledWith("/tmp/report.html"));
});

test("没有来源位置时不发起打开，只保留目标与复制", async () => {
  const commands: string[] = [];
  mockIPC(command => {
    commands.push(command);
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  const host = await render(<MarkdownView content={"[源码](src/App.tsx:12)"} />);
  expect(host.querySelector(".markdown-reference__file-open")).toBeNull();
  expect(labels(host)).toEqual(["App.tsx:12"]);
  expect(host.querySelector(".sr-only")?.textContent?.trim()).toBe("src/App.tsx:12");
  host.querySelector<HTMLButtonElement>(".markdown-reference__file-copy")!.click();
  await vi.waitFor(() => expect(copied).toHaveBeenCalledWith("src/App.tsx"));
  expect(commands).not.toContain("open_local_document");
});

test("打开失败在原处说明原因并可从同一标签重试", async () => {
  let attempts = 0;
  const opened: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "open_local_document") {
      opened.push(args);
      attempts += 1;
      if (attempts === 1) throw { code: 90523, data: { context: { reason: "missing", target: "/tmp/report.md" } }, message: "Opening the local file failed." };
      return null;
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const host = await render(<MarkdownView content={"[报告](/tmp/report.md)"} />);
  host.querySelector<HTMLButtonElement>(".markdown-reference__file-open")!.click();
  await vi.waitFor(() => expect(host.querySelector(".markdown-reference__failure")?.textContent).toContain("文件不存在或已被移动"));
  expect(labels(host)).toEqual(["report.md"]);
  host.querySelector<HTMLButtonElement>(".markdown-reference__retry")!.click();
  await vi.waitFor(() => expect(host.querySelector(".markdown-reference__failure")).toBeNull());
  expect(opened).toHaveLength(2);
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
