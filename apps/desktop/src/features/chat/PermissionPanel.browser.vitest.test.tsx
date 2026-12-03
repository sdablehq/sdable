import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { PermissionPanel } from "./PermissionPanel";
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
const sdablePermissionPresentation = { source: "actual server", body: ["Read this request"], sections: [["reason", "Actual reason"], ["command", "echo hello"], ["environment", "env-1"], ["read", "/safe"]] };
const payload = { kind: "permission" as const, arguments: { toolCall: { toolCallId: "call", title: "Generic title", content: [{ type: "content", content: { type: "text", text: "Read this request" } }], rawInput: { serverName: "actual server", description: "Read this request", command: "echo hello", environmentId: "env-1", additionalPermissions: { network: null, fileSystem: { read: ["/safe"], write: null, hidden: "extension" } } } }, options, _meta: { sdablePermissionOptions, sdablePermissionPresentation, permission: { description: "Actual reason" } } } };

test("known MCP options preserve responses and readable original material", async () => {
  const respond = vi.fn(async () => {});
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<PermissionPanel payload={payload} locale="zh-CN" onRespond={respond} />, { container: container! });
  expect(container.querySelectorAll(".permission-body")).toHaveLength(1);
  expect(container.textContent).toContain("actual server");
  expect(container.querySelector("details")?.open).toBe(false);
  expect(container.querySelector("details pre")?.textContent).toContain("extension");
  expect(container.querySelector(".permission-body")?.textContent).toBe("Read this request");
  expect(container.querySelector("dl")?.textContent).toContain("Actual reason");
  expect(container.querySelector("dl")?.textContent).toContain("/safe");
  expect(container.querySelector("dl")?.textContent).toContain("env-1");
  expect(container.querySelector("dl")?.textContent).not.toContain("extension");
  expect(container.querySelector(".permission-options")?.textContent).toContain("description allow_once");
  const buttons = [...container.querySelectorAll<HTMLButtonElement>(".permission-options button")];
  expect(buttons.map(button => button.textContent)).toEqual(["始终允许", "仅本次允许", "取消工具调用", "允许此对话"]);
  expect(document.activeElement).not.toBe(buttons[3]);
  flushSync(() => buttons[2]!.click());
  await vi.waitFor(() => expect(respond).toHaveBeenCalledWith({ outcome: "selected", optionId: "cancel" }));
  await vi.waitFor(() => expect(buttons[0]!.disabled).toBe(false));
  flushSync(() => container!.querySelector(".permission-panel")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  await vi.waitFor(() => expect(respond).toHaveBeenCalledWith({ outcome: "cancelled" }));
});

test.each(["zh-CN", "en-US"] as const)("keyboard and response identities in %s", async locale => {
  const respond = vi.fn(async () => {});
  container = document.body.appendChild(document.createElement("div"));
  document.documentElement.style.setProperty("--appearance-ui-size", "20px");
  await renderReact(<PermissionPanel payload={payload} locale={locale} onRespond={respond} />, { container: container! });
  const buttons = [...container.querySelectorAll<HTMLButtonElement>(".permission-options button")];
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
        const panel = container.querySelector<HTMLElement>(".permission-panel")!;
        panel.scrollTop = 0;
        await page.screenshot({ element: container, path: "../../../../../.runtime/verification/native-approval/dark-stable-top.png" });
        panel.scrollTop = panel.scrollHeight;
        await page.screenshot({ element: container, path: "../../../../../.runtime/verification/native-approval/dark-stable-actions.png" });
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
  const draw = async (key: string) => await renderReact(<PermissionPanel key={key} payload={payload} locale="zh-CN" onRespond={respond} />, { container: container! });
  await draw("first");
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
  await draw("next");
  expect(respond).toHaveBeenCalledTimes(2);
  once = container.querySelectorAll<HTMLButtonElement>(".permission-options button")[1]!;
  expect(once.disabled).toBe(false);
  expect(document.activeElement).not.toBe(once);
});

test("an unrecognized option set without Host projection retains native labels", async () => {
  container = document.body.appendChild(document.createElement("div"));
  const unknown = { ...payload, arguments: { ...payload.arguments, _meta: {}, options: [...options, { optionId: "unknown", name: "Unknown action", kind: "allow_once" }] } };
  await renderReact(<PermissionPanel payload={unknown} locale="en-US" onRespond={async () => {}} />, { container: container! });
  expect([...container.querySelectorAll(".permission-options button")].map(button => button.textContent)).toEqual([...options.map(option => option.name), "Unknown action"]);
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
