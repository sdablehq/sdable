import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { TurnErrorCard } from "./TurnErrorCard";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  document.getElementById("focus-target")?.remove();  host = undefined; localStorage.clear(); vi.restoreAllMocks(); });
test("关闭原始字符串后同轮次恢复关闭，新轮次仍展示", async () => {
  host = document.body.appendChild(document.createElement("div")); const target = document.createElement("button"); target.id = "focus-target"; document.body.appendChild(target);
  const render = async (turn: string) => await renderReact(<TurnErrorCard key={turn} projectId="p" sessionId="s" turnId={turn} error="unknown original" locale="zh-CN" onDismissFocus={() => document.getElementById("focus-target")?.focus()} />, { container: host! });
  await render("t1");
  const close = host.querySelector<HTMLButtonElement>('[aria-label="关闭错误提示"]')!;
  expect(host.querySelector(".error-projection__summary")?.textContent).toBe("unknown original");
  expect(host.querySelector(".error-projection button")).toBeTruthy();
  await userEvent.click(close);
  expect(host.querySelector(".error-projection")).toBeNull();
  expect(document.activeElement).toBe(document.getElementById("focus-target"));
  expect(host.querySelector(".assistant-turn-error")).toBeNull();
  await render("t2"); expect(host.querySelector(".error-projection")).toBeTruthy();
  await render("t1"); expect(host.querySelector(".error-projection")).toBeNull();
});
test("写入失败仍关闭并明确提示", async () => {
  host = document.body.appendChild(document.createElement("div")); const target = document.createElement("button"); target.id = "focus-target"; document.body.appendChild(target);
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => { throw new Error("quota"); });
  await renderReact(<TurnErrorCard projectId="p" sessionId="s" turnId="t" error="unknown" locale="zh-CN" onDismissFocus={() => document.getElementById("focus-target")?.focus()} />, { container: host! });
  await userEvent.click(host.querySelector<HTMLButtonElement>('[aria-label="关闭错误提示"]')!);
  expect(host.querySelector(".error-projection")).toBeNull();
  expect(host.querySelector('[role="alert"]')?.textContent).toContain("未保存");
});
test("读取关闭记忆失败时明确提示且不删除旧记录", async () => {
  host = document.body.appendChild(document.createElement("div"));
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => { throw new Error("read unavailable"); });
  const remove = vi.spyOn(Storage.prototype, "removeItem");
  await renderReact(<TurnErrorCard projectId="p" sessionId="s" turnId="t" error="unknown" locale="zh-CN" onDismissFocus={() => {}} />, { container: host! });
  expect([...host.querySelectorAll('[role="alert"]')].some(item => item.textContent?.includes("无法读取"))).toBe(true);
  expect(host.querySelector('[aria-label="关闭错误提示"]')).toBeTruthy();
  expect(remove).not.toHaveBeenCalled();
});
