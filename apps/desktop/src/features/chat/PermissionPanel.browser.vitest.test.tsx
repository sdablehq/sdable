import { afterEach, expect, test, vi } from "vitest";
import type { ReactNode } from "react";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { PermissionPanel } from "./PermissionPanel";
import { AssistantInputStack } from "./InteractionPanel";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";


let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  container = undefined; document.documentElement.removeAttribute("data-theme"); document.documentElement.style.removeProperty("--appearance-ui-size"); });

const options = ["allow_once", "allow_session", "allow_always", "cancel"].map(optionId => ({ optionId, name: `original ${optionId}`, kind: "native", _meta: { permission: { version: 1, description: `description ${optionId}` } } }));
const sdablePermissionOptions = [
  { optionId: "allow_always", labelZh: "始终允许", labelEn: "Always allow", role: "persistent" },
  { optionId: "allow_once", labelZh: "仅本次允许", labelEn: "Allow once", role: "default" },
  { optionId: "cancel", labelZh: "取消工具调用", labelEn: "Cancel tool call", role: "default" },
  { optionId: "allow_session", labelZh: "允许此对话", labelEn: "Allow for this conversation", role: "session" },
].map(option => ({ ...option, description: `description ${option.optionId}` }));
const sdablePermissionPresentation = { source: "actual server", body: ["Read source"], sections: [["reason", "Actual reason"], ["command", "echo hello"], ["environment", "env-1"], ["read", "/safe"]] };
const payload = { kind: "permission" as const, arguments: { toolCall: { toolCallId: "call", title: "Generic title", content: [{ type: "content", content: { type: "text", text: "Read this request" } }], rawInput: { serverName: "actual server", description: "Read this request", command: "echo hello", environmentId: "env-1", additionalPermissions: { network: null, fileSystem: { read: ["/safe"], write: null, hidden: "extension" } } } }, options, _meta: { sdablePermissionOptions, sdablePermissionPresentation, permission: { description: "Actual reason" } } } };

function draw(node: ReactNode, width?: number) {
  container = document.body.appendChild(document.createElement("div"));
  if (width) container.style.width = `${width}px`;
  return renderReact(node, { container });
}

test("known MCP options preserve responses and readable original material", async () => {
  const respond = vi.fn(async () => {});
  await draw(<PermissionPanel payload={payload} locale="zh-CN" onRespond={respond} />);

  expect(container!.querySelector(".permission-header h2")?.textContent).toBe("待批准");
  expect(container!.querySelector(".permission-neutral-icon")).toBeTruthy();
  expect(container!.querySelector(".permission-source")?.textContent).toBe("actual server");
  expect(container!.querySelector(".permission-title")?.textContent).toBe("Read source");
  expect(container!.querySelector(".permission-reason")?.textContent).toBe("Actual reason");
  expect(container!.querySelector(".permission-body")).toBeNull();
  expect(container!.querySelector("details")?.open).toBe(false);
  expect(container!.querySelector("details pre")?.textContent).toContain("extension");
  const detail = container!.querySelector("dl")!.textContent;
  expect(detail).toContain("echo hello");
  expect(detail).toContain("/safe");
  expect(detail).toContain("env-1");
  expect(detail).not.toContain("extension");
  expect(detail).not.toContain("Actual reason");
  expect(container!.querySelector(".permission-options")?.textContent).toContain("description allow_once");
  const buttons = [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  expect(buttons.map(button => button.textContent)).toEqual(["始终允许", "仅本次允许", "取消工具调用", "允许此对话"]);
  expect(document.activeElement).not.toBe(buttons[3]);
  flushSync(() => buttons[2]!.click());
  await vi.waitFor(() => expect(respond).toHaveBeenCalledWith({ outcome: "selected", optionId: "cancel" }));
  await vi.waitFor(() => expect(buttons[0]!.disabled).toBe(false));
  flushSync(() => container!.querySelector(".permission-panel")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  await vi.waitFor(() => expect(respond).toHaveBeenCalledWith({ outcome: "cancelled" }));
});

test("a request without source keeps the neutral header without extra copy", async () => {
  await draw(<PermissionPanel payload={{ ...payload, arguments: { ...payload.arguments, _meta: {} } }} locale="en-US" onRespond={async () => {}} />);
  expect(container!.querySelector(".permission-neutral-icon")).toBeTruthy();
  expect(container!.querySelector(".permission-source")).toBeNull();
  expect(container!.textContent).not.toContain("Source not provided");
  expect(container!.textContent).not.toContain("Request text not provided");
});

test.each(["zh-CN", "en-US"] as const)("keyboard and response identities in %s", async locale => {
  const respond = vi.fn(async () => {});
  await draw(<PermissionPanel payload={payload} locale={locale} onRespond={respond} />);
  document.documentElement.style.setProperty("--appearance-ui-size", "20px");
  const buttons = [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  const ids = ["allow_always", "allow_once", "cancel", "allow_session"];
  expect(parseFloat(getComputedStyle(buttons[0]!).fontSize)).toBe(20);
  buttons[0]!.focus();
  for (const node of buttons.slice(1)) { await userEvent.tab(); expect(document.activeElement).toBe(node); }
  expect(respond).not.toHaveBeenCalled();
  for (const theme of ["light", "dark"]) {
    document.documentElement.dataset.theme = theme;
    if (theme === "dark") {
      const primary = buttons[3]!;
      expect(primary.disabled).toBe(false);
      await userEvent.unhover(primary);
      expect(primary.matches(":hover")).toBe(false);
      getComputedStyle(primary).backgroundColor;
      await Promise.allSettled(primary.getAnimations().map(animation => animation.finished));
      if (locale === "zh-CN" && import.meta.env.VITE_APPROVAL_CAPTURE === "1") {
        await page.viewport(900, 900);
        const panel = container!.querySelector<HTMLElement>(".permission-panel")!;
        panel.scrollTop = 0;
        await page.screenshot({ element: container!, path: "../../../../../.runtime/verification/native-approval/dark-stable-top.png" });
        panel.scrollTop = panel.scrollHeight;
        await page.screenshot({ element: container!, path: "../../../../../.runtime/verification/native-approval/dark-stable-actions.png" });
      }
    }
  }
  for (const [index, button] of buttons.entries()) {
    await userEvent.click(button);
    await vi.waitFor(() => expect(button.disabled).toBe(false));
    expect(respond).toHaveBeenNthCalledWith(index + 1, { outcome: "selected", optionId: ids[index] });
  }
});

test("busy admission, failure retry and keyed request replacement", async () => {
  let reject!: (error: Error) => void;
  const pending = new Promise<void>((_, fail) => { reject = fail; });
  const respond = vi.fn().mockReturnValueOnce(pending).mockResolvedValue(undefined);
  container = document.body.appendChild(document.createElement("div"));
  const drawKeyed = async (key: string) => await renderReact(<PermissionPanel key={key} payload={payload} locale="zh-CN" onRespond={respond} />, { container: container! });
  await drawKeyed("first");
  let once = container.querySelectorAll<HTMLButtonElement>(".permission-options button")[1]!;
  flushSync(() => { once.click(); once.click(); });
  expect(respond).toHaveBeenCalledTimes(1);
  expect(once.disabled).toBe(true);
  reject(new Error("save failed"));
  await vi.waitFor(() => expect(once.disabled).toBe(false));
  await userEvent.click(once);
  await vi.waitFor(() => expect(respond).toHaveBeenCalledTimes(2));
  expect(respond).toHaveBeenNthCalledWith(1, { outcome: "selected", optionId: "allow_once" });
  expect(respond).toHaveBeenNthCalledWith(2, { outcome: "selected", optionId: "allow_once" });
  await drawKeyed("next");
  expect(respond).toHaveBeenCalledTimes(2);
  once = container.querySelectorAll<HTMLButtonElement>(".permission-options button")[1]!;
  expect(once.disabled).toBe(false);
  expect(document.activeElement).not.toBe(once);
});

test("an unrecognized option set without Host projection retains native labels, notes and order", async () => {
  const native = [...options, { optionId: "unknown", name: "Unknown action", kind: "allow_once" }].map(option => ({ ...option, description: `note ${option.optionId}` }));
  const unknown = { ...payload, arguments: { ...payload.arguments, _meta: {}, options: native } };
  await draw(<PermissionPanel payload={unknown} locale="en-US" onRespond={async () => {}} />);
  expect([...container!.querySelectorAll(".permission-options button")].map(button => button.textContent)).toEqual(native.map(option => option.name));
  expect([...container!.querySelectorAll(".permission-option small")].map(note => note.textContent)).toEqual(native.map(option => option.description));
});

test("Enter only activates the focused native option", async () => {
  const respond = vi.fn(async () => {});
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<><input aria-label="outside" /><PermissionPanel payload={payload} locale="zh-CN" onRespond={respond} /></>, { container: container! });
  const outside = container.querySelector<HTMLInputElement>("input")!;
  outside.focus();
  await userEvent.keyboard("{Enter}");
  expect(respond).not.toHaveBeenCalled();
  const buttons = [...container.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  const ids = ["allow_always", "allow_once", "cancel", "allow_session"];
  for (const [index, button] of buttons.entries()) {
    button.focus();
    await userEvent.keyboard("{Enter}");
    await vi.waitFor(() => expect(button.disabled).toBe(false));
    expect(respond).toHaveBeenNthCalledWith(index + 1, { outcome: "selected", optionId: ids[index] });
  }
});

test("长权限请求在共用扩展面板内滚动，操作保持在输入框上方", async () => {
  await draw(<AssistantInputStack extension={<div data-interaction-id="permission">
    <PermissionPanel payload={payload} locale="zh-CN" onRespond={async () => {}} />
  </div>}><form className="assistant-composer" /></AssistantInputStack>, 620);
  const extension = container!.querySelector<HTMLElement>(".assistant-input-stack__extension")!;
  const panel = extension.querySelector<HTMLElement>(".permission-panel")!;
  const content = panel.querySelector<HTMLElement>(".permission-content")!;
  const actions = panel.querySelector<HTMLElement>(".permission-actions")!;
  const composer = container!.querySelector(".assistant-composer")!;
  content.querySelector("details")!.open = true;
  await Promise.all(extension.getAnimations().map(animation => animation.finished));
  expect(getComputedStyle(panel).boxShadow).toBe("none");
  expect(content.scrollHeight).toBeGreaterThan(content.clientHeight);
  const bottom = actions.getBoundingClientRect().bottom;
  expect(bottom).toBeLessThanOrEqual(composer.getBoundingClientRect().top + 1);
  content.scrollTop = content.scrollHeight;
  expect(actions.getBoundingClientRect().bottom).toBe(bottom);
});

test("a long command scrolls inside its own block above the actions", async () => {
  const long = { ...payload, arguments: { ...payload.arguments, _meta: { sdablePermissionOptions, sdablePermissionPresentation: { ...sdablePermissionPresentation, sections: [["reason", "Reason: runs rm"], ["command", "cd /project && bash -c '\nrm -rf build\nnpm test\n'"]] } } } };
  await draw(<PermissionPanel payload={long} locale="zh-CN" onRespond={async () => {}} />, 310);
  const command = container!.querySelector<HTMLElement>(".permission-command")!;
  expect(command.textContent).toContain("rm -rf build");
  expect(command.querySelector("button")).toBeNull();
  expect(container!.querySelector("dl")).toBeNull();
  expect(getComputedStyle(command).overflow).toBe("auto");
  expect(getComputedStyle(command).whiteSpace).toBe("pre-wrap");
  const footer = container!.querySelector<HTMLElement>(".permission-actions")!;
  const panel = container!.querySelector<HTMLElement>(".permission-panel")!;
  expect(footer.getBoundingClientRect().bottom).toBeLessThanOrEqual(panel.getBoundingClientRect().bottom + 0.5);
});

test("width and label length decide how real options group", async () => {
  const respond = vi.fn(async () => {});
  const layout = { ...payload, arguments: { ...payload.arguments, _meta: { sdablePermissionOptions: sdablePermissionOptions.map(({ description: _description, ...option }) => option), sdablePermissionPresentation } } };
  await draw(<PermissionPanel payload={layout} locale="zh-CN" onRespond={respond} />, 610);
  let buttons = [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  const tops = (nodes: HTMLButtonElement[]) => [...new Set(nodes.map(node => Math.round(node.getBoundingClientRect().top)))];
  expect(tops(buttons)).toHaveLength(1);
  expect(container!.querySelector<HTMLElement>(".permission-actions")!.scrollWidth).toBeLessThanOrEqual(container!.querySelector<HTMLElement>(".permission-actions")!.clientWidth + 1);
  await cleanupReact();
  await draw(<PermissionPanel payload={layout} locale="zh-CN" onRespond={respond} />, 310);
  buttons = [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  expect(tops(buttons.slice(0, 2))).toHaveLength(1);
  expect(tops(buttons.slice(2))).toHaveLength(1);
  expect(buttons[2]!.getBoundingClientRect().top).toBeGreaterThan(buttons[0]!.getBoundingClientRect().top);
  const actions = container!.querySelector<HTMLElement>(".permission-actions")!;
  expect(actions.scrollWidth).toBeLessThanOrEqual(actions.clientWidth + 1);
  await cleanupReact();
  const short = { ...payload, arguments: { ...payload.arguments, options: [{ optionId: "yes", name: "Yes", kind: "allow_once" }, { optionId: "no", name: "No", kind: "reject_once" }], _meta: {} } };
  await draw(<PermissionPanel payload={short} locale="en-US" onRespond={respond} />, 310);
  buttons = [...container!.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  expect(buttons.map(button => button.textContent)).toEqual(["Yes", "No"]);
  expect(tops(buttons)).toHaveLength(1);
});

test("details stay readable in dark narrow layouts without moving the actions", async () => {
  const layout = { ...payload, arguments: { ...payload.arguments, _meta: { sdablePermissionOptions: sdablePermissionOptions.map(({ description: _description, ...option }) => option), sdablePermissionPresentation } } };
  await draw(<PermissionPanel payload={layout} locale="zh-CN" onRespond={async () => {}} />, 310);
  document.documentElement.dataset.theme = "dark";
  const panel = container!.querySelector<HTMLElement>(".permission-panel")!;
  panel.style.maxHeight = "300px";
  const content = container!.querySelector<HTMLElement>(".permission-content")!;
  const footer = container!.querySelector<HTMLElement>(".permission-actions")!;
  const details = container!.querySelector<HTMLDetailsElement>("details")!;
  details.open = true;
  await vi.waitFor(() => expect(content.scrollHeight).toBeGreaterThan(content.clientHeight));
  content.scrollTop = content.scrollHeight;
  const panelRect = panel.getBoundingClientRect();
  const footerRect = footer.getBoundingClientRect();
  expect(footerRect.top).toBeGreaterThanOrEqual(panelRect.top);
  expect(footerRect.bottom).toBeLessThanOrEqual(panelRect.bottom + 0.5);
  expect(getComputedStyle(panel).backgroundColor).toBe("rgb(24, 24, 24)");
  expect(content.scrollWidth).toBeLessThanOrEqual(content.clientWidth + 1);
});

test("long labels and larger UI sizes keep every label and note inside its option", async () => {
  await draw(<PermissionPanel payload={payload} locale="en-US" onRespond={async () => {}} />, 310);
  const options = container!.querySelector<HTMLElement>(".permission-options")!;
  function expectContained() {
    expect(options.scrollWidth).toBeLessThanOrEqual(options.clientWidth + 1);
    const items = [...container!.querySelectorAll<HTMLElement>(".permission-option")];
    expect(items).toHaveLength(4);
    for (const item of items) {
      const button = item.querySelector<HTMLButtonElement>("button")!;
      const note = item.querySelector<HTMLElement>("small")!;
      const rect = button.getBoundingClientRect();
      expect(button.scrollHeight).toBeLessThanOrEqual(button.clientHeight + 1);
      const range = document.createRange();
      range.selectNodeContents(button);
      const label = range.getBoundingClientRect();
      expect(label.top).toBeGreaterThanOrEqual(rect.top - 0.5);
      expect(label.bottom).toBeLessThanOrEqual(rect.bottom + 0.5);
      expect(label.left).toBeGreaterThanOrEqual(rect.left - 0.5);
      expect(label.right).toBeLessThanOrEqual(rect.right + 0.5);
      expect(note.getBoundingClientRect().top).toBeGreaterThanOrEqual(rect.bottom - 0.5);
      expect(note.scrollHeight).toBeLessThanOrEqual(note.clientHeight + 1);
      expect(note.scrollWidth).toBeLessThanOrEqual(note.clientWidth + 1);
    }
  }
  await vi.waitFor(expectContained);
  document.documentElement.style.setProperty("--appearance-ui-size", "24px");
  await vi.waitFor(expectContained);
});
