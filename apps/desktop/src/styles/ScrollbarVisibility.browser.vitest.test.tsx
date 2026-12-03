import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { Dialog, DialogCloseButton } from "../components/ui/Dialog";
import "../features/projects/previewBrowser/PreviewBrowserPanel.scss";
import "./app.scss";
import "./button-surfaces.scss";


const hosts: HTMLElement[] = [];

afterEach(async () => {
  await cleanupReact();

  for (const host of hosts.splice(0)) host.remove();
  for (const dialog of document.querySelectorAll<HTMLDialogElement>("dialog[open]")) dialog.close();
  document.documentElement.removeAttribute("data-theme");
});

const lines = (count: number) => Array.from({ length: count }, (_, index) => `第 ${index + 1} 行宿主内容`).join("<br>");

function mount(markup: string) {
  const host = document.createElement("div");
  host.innerHTML = markup;
  document.body.append(host);
  hosts.push(host);
  return host;
}

function hiddenScrollbar(element: HTMLElement) {
  expect(getComputedStyle(element).scrollbarWidth).toBe("none");
  expect(getComputedStyle(element, "::-webkit-scrollbar").display).toBe("none");
}

test.each(["light", "dark"] as const)("宿主滚动区域隐藏滚动条，滚轮与键盘仍能到达末端（%s）", async theme => {
  document.documentElement.dataset.theme = theme;
  const host = mount(`
    <div data-role="chat" class="assistant-thread__viewport" style="height:180px">${lines(80)}</div>
    <div data-role="sidebar" class="chat-session-scroll" style="height:120px">${lines(60)}</div>
    <div data-role="page" class="stage-book__page-scroll" style="height:140px">${lines(60)}</div>
    <div data-role="horizontal" class="preview-browser__tabs" style="height:80px;overflow-x:auto;white-space:nowrap">${"横向长内容 ".repeat(400)}</div>
    <div data-role="input" style="height:90px;overflow:auto"><textarea style="height:100%;width:100%">${"输入区滚动内容\n".repeat(30)}</textarea></div>
  `);
  const chat = host.querySelector<HTMLElement>('[data-role="chat"]')!;
  const sidebar = host.querySelector<HTMLElement>('[data-role="sidebar"]')!;
  const page = host.querySelector<HTMLElement>('[data-role="page"]')!;
  const horizontal = host.querySelector<HTMLElement>('[data-role="horizontal"]')!;
  const input = host.querySelector<HTMLTextAreaElement>("textarea")!;

  for (const element of [chat, sidebar, page, horizontal, input]) hiddenScrollbar(element);
  expect(page.offsetWidth - page.clientWidth).toBe(0);

  expect(chat.scrollHeight).toBeGreaterThan(chat.clientHeight);
  await userEvent.hover(chat);
  await userEvent.wheel(chat, { delta: { y: 600 } });
  await vi.waitFor(() => expect(chat.scrollTop).toBeGreaterThan(0));
  hiddenScrollbar(chat);

  chat.scrollTop = 0;
  chat.setAttribute("tabindex", "0");
  chat.focus();
  await userEvent.keyboard("{PageDown}");
  await vi.waitFor(() => expect(chat.scrollTop).toBeGreaterThan(0));
  hiddenScrollbar(chat);
  await userEvent.wheel(chat, { delta: { y: 600 }, times: 20 });
  await vi.waitFor(() => expect(chat.scrollTop + chat.clientHeight).toBeGreaterThanOrEqual(chat.scrollHeight - 1));

  expect(horizontal.scrollWidth).toBeGreaterThan(horizontal.clientWidth);
  await userEvent.hover(horizontal);
  await userEvent.wheel(horizontal, { delta: { x: 500 }, times: 5 });
  await vi.waitFor(() => expect(horizontal.scrollLeft).toBeGreaterThan(0));

  input.focus();
  await userEvent.type(input, "，继续编辑");
  expect(input.value).toContain("继续编辑");
  expect(document.activeElement).toBe(input);
});

test("独立挂载的宿主弹窗继承隐藏规则，恢复入口与关闭操作保持可用", async () => {
  const close = vi.fn();
  const recover = vi.fn();
  const host = document.createElement("div");
  document.body.append(host);
  hosts.push(host);

  await renderReact(<Dialog onClose={close} labelledBy="long-error-title">
      <h2 id="long-error-title">长错误详情</h2>
      <div data-role="dialog-scroll" style={{ height: 140, overflow: "auto" }}>{Array.from({ length: 60 }, (_, index) => <p key={index}>错误详情第 {index + 1} 行</p>)}</div>
      <button type="button" onClick={recover}>重试</button>
      <DialogCloseButton label="关闭" onClick={close} />
    </Dialog>, { container: host! });
  const dialog = await vi.waitFor(() => {
    const element = document.querySelector<HTMLDialogElement>("dialog[open]");
    expect(element).not.toBeNull();
    return element!;
  });
  const scroll = dialog.querySelector<HTMLElement>('[data-role="dialog-scroll"]')!;
  hiddenScrollbar(scroll);
  await userEvent.hover(scroll);
  await userEvent.wheel(scroll, { delta: { y: 500 } });
  await vi.waitFor(() => expect(scroll.scrollTop).toBeGreaterThan(0));
  hiddenScrollbar(scroll);

  const retry = [...dialog.querySelectorAll("button")].find(button => button.textContent === "重试")!;
  retry.focus();
  await userEvent.keyboard("{Enter}");
  expect(recover).toHaveBeenCalledTimes(1);

  const closeButton = dialog.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!;
  closeButton.focus();
  await userEvent.keyboard("{Enter}");
  expect(close).toHaveBeenCalledTimes(1);
});

test("宿主规则不进入独立文档，被测页面保留自己的滚动条", async () => {
  const frame = document.createElement("iframe");
  frame.srcdoc = '<div id="scroll" style="height:80px;overflow:auto">' + "被测页面内容<br>".repeat(40) + "</div>";
  document.body.append(frame);
  hosts.push(frame);
  const frameDocument = await vi.waitFor(() => {
    const documentNode = frame.contentDocument;
    expect(documentNode?.querySelector("#scroll")).not.toBeNull();
    return documentNode!;
  });
  const scroll = frameDocument.querySelector<HTMLElement>("#scroll")!;
  expect(scroll.scrollHeight).toBeGreaterThan(scroll.clientHeight);
  expect(getComputedStyle(scroll).scrollbarWidth).not.toBe("none");
  expect(getComputedStyle(scroll, "::-webkit-scrollbar").display).not.toBe("none");
});
