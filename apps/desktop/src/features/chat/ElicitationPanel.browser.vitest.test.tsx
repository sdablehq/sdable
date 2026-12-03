import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { ElicitationPanel } from "./ElicitationPanel";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  });

test("临时原生表单拒绝无效输入、保留纠正界面，Escape只取消原请求", async () => {
  host = document.body.appendChild(document.createElement("div"));
  const respond = vi.fn(async () => {});
  const render = async () => await renderReact(<ElicitationPanel locale="zh-CN" onRespond={respond} onOpenUrl={async () => {}}
    payload={{ kind: "form", arguments: { message: "填写名称", requestedSchema: { type: "object", properties: { name: { type: "string", title: "名称", minLength: 2 } }, required: ["name"] } } }} />, { container: host! });
  await render();
  const input = host.querySelector<HTMLInputElement>("input")!;
  const form = host.querySelector<HTMLFormElement>("form")!;
  flushSync(() => form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })));
  expect(respond).not.toHaveBeenCalled();
  expect(host.contains(input)).toBe(true);
  await userEvent.type(input, "有效名称");
  flushSync(() => form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })));
  await vi.waitFor(() => expect(respond).toHaveBeenCalledWith({ action: "accept", content: { name: "有效名称" } }, false));
  await vi.waitFor(() => expect(form.closest("section")!.getAttribute("aria-busy")).toBe("false"));
  input.focus(); await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(respond).toHaveBeenLastCalledWith({ action: "cancel", content: null }, false));
  expect(host.textContent).not.toContain("处理并继续");
});
