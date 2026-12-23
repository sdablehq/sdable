import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { inspectRuntimeStorage, inspectStorageStatus } from "../../lib/storage";
import { StorageMaintenance } from "./StorageMaintenance";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

vi.mock("../../lib/storage", () => ({ inspectStorageStatus: vi.fn(), inspectRuntimeStorage: vi.fn() }));
afterEach(async () => { await cleanup(); vi.resetAllMocks(); });

test.each(["zh-CN", "en-US"] as const)("运行数据 %s 标题刷新独立于折叠和全局检查，忙碌禁用，失败原处重试", async locale => {
  await page.viewport(360, 480);
  const t = locales[locale];
  const onClose = vi.fn();
  const request = Promise.withResolvers<never>();
  vi.mocked(inspectStorageStatus).mockResolvedValue([]);
  vi.mocked(inspectRuntimeStorage).mockReturnValueOnce(request.promise).mockResolvedValueOnce({
    schemaVersion: 1, planId: "runtime", maintenanceAvailable: true, status: "ready", entries: [], blockers: [],
  });
  await render(<StorageMaintenance locale={locale} t={t} onClose={onClose} />);
  const runtime = document.querySelector<HTMLElement>(".storage-maintenance__runtime")!;
  const refresh = runtime.querySelector<HTMLButtonElement>("button[title]")!;
  const name = refresh.getAttribute("aria-label");
  expect(name).toContain(t.storageRefresh);
  expect(name).toContain(t.storageRuntime);
  expect(refresh.title).toBe(name);
  expect(refresh.querySelector("svg")).not.toBeNull();
  expect(runtime.querySelectorAll("button[title]")).toHaveLength(1);
  const toggle = runtime.querySelector<HTMLButtonElement>("button[aria-expanded]")!;
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  const label = toggle.getBoundingClientRect(), icon = refresh.getBoundingClientRect();
  expect(icon.left).toBeGreaterThanOrEqual(label.right);
  expect(icon.top + icon.height / 2).toBeCloseTo(label.top + label.height / 2, 0);
  await userEvent.click(toggle);
  await userEvent.click(toggle);
  expect(inspectRuntimeStorage).not.toHaveBeenCalled();
  await userEvent.click(refresh);
  expect(refresh.disabled).toBe(true);
  expect(refresh.getAttribute("aria-busy")).toBe("true");
  refresh.click();
  expect(inspectRuntimeStorage).toHaveBeenCalledOnce();
  await userEvent.keyboard("{Escape}");
  expect(onClose).not.toHaveBeenCalled();
  request.reject({ code: 40001, message: "Runtime inspection failed", data: null });
  await expect.poll(() => runtime.querySelector('[role="alert"]')?.textContent).toContain("40001");
  expect(runtime.innerText).toContain("40001");
  expect(refresh.disabled).toBe(false);
  await userEvent.click(refresh);
  await expect.poll(() => runtime.innerText).toContain(t.storageCurrent);
  expect(runtime.querySelector('[role="alert"]')).toBeNull();
  expect(inspectRuntimeStorage).toHaveBeenCalledTimes(2);
  expect(inspectStorageStatus).toHaveBeenCalledOnce();
  await userEvent.click(document.querySelector<HTMLButtonElement>(".dialog-close-button")!);
  expect(onClose).toHaveBeenCalledOnce();
});
