import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { locales } from "../../i18n/locales";
import { CuaComponentPanel } from "./CuaComponentPanel";

afterEach(async () => { await cleanup(); clearMocks(); });
test("CUA is shared, needs explicit installation and removal, and grants no input capability", async () => {
  const actions: string[] = [];
  const t = locales["zh-CN"];
  mockIPC(async (command, args) => {
    expect(command).toBe("manage_cua");
    const { action } = args as { action: string };
    actions.push(action);
    const installed = action === "install";
    return { id: "cua", version: "0.28.2", installed, ready: installed, controlSupported: false };
  }, { shouldMockEvents: true });
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await render(<CuaComponentPanel t={t} />);
  await expect.element(page.getByText(t.cuaUnavailable)).toBeVisible();
  expect(actions).toEqual(["status"]);
  await button(t.download).click();
  await button(t.cuaRemove).click();
  await button(t.cancel).click();
  expect(actions).toEqual(["status", "install"]);
  await button(t.cuaRemove).click();
  await button(t.cuaConfirm).click();
  await expect.element(button(t.download)).toBeVisible();
  expect(actions).toEqual(["status", "install", "remove"]);
});

test("a failed CUA download remains visible and can be retried", async () => {
  const t = locales["zh-CN"];
  let attempts = 0;
  mockIPC(async (_, args) => {
    const { action } = args as { action: string };
    if (action === "install" && ++attempts === 1) throw new Error("CUA download interrupted");
    return { id: "cua", version: "0.28.2", installed: attempts === 2, ready: attempts === 2, controlSupported: true };
  }, { shouldMockEvents: true });
  await render(<CuaComponentPanel t={t} />);
  const download = page.getByRole("button", { name: t.download, exact: true });
  await download.click();
  await expect.element(page.getByText(t.errorTitle, { exact: true })).toBeVisible();
  await userEvent.click(document.querySelector("summary")!);
  await expect.element(page.getByText("CUA download interrupted")).toBeVisible();
  await download.click();
  await expect.element(page.getByRole("button", { name: t.cuaRemove, exact: true })).toBeVisible();
  expect(attempts).toBe(2);
});

test("explicit check shows a compatible update and refuses changes while the driver is leased", async () => {
  const t = locales["zh-CN"];
  const calls: string[] = [];
  mockIPC(async (_, args) => {
    const { action } = args as { action: string };
    calls.push(action);
    return { id: "cua", installed: true, version: "0.28.2", installedVersion: "0.28.1", controlSupported: true,
      ready: action === "install", inUse: action === "status", updateAvailable: action !== "install" };
  }, { shouldMockEvents: true });
  const view = await render(<CuaComponentPanel t={t} />);
  const update = page.getByRole("button", { name: t.cuaUpdate, exact: true });
  await expect.element(update).toBeDisabled();
  await expect.element(page.getByRole("button", { name: t.cuaRemove, exact: true })).toBeDisabled();
  await view.rerender(<CuaComponentPanel t={t} revision={1} />);
  await update.click();
  await expect.element(page.getByText(t.cuaInstalled, { exact: false })).toBeVisible();
  expect(calls).toEqual(["status", "check", "install"]);
});
