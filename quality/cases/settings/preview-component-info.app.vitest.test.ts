import { expect, type Locator } from "@playwright/test";
import { inject } from "vitest";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance";
import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";

test.override("actionTimeout", 5_000);
test.override("contextOptions", { viewport: { width: 1280, height: 800 } });

async function measure(card: Locator) {
  return card.evaluate(element => {
    const surface = element.getBoundingClientRect();
    const button = element.querySelector("button")!;
    const close = button.getBoundingClientRect();
    const title = document.createRange();
    title.selectNodeContents(element.querySelector("h2")!);
    const body = element.querySelector("p")!.parentElement!;
    const hit = document.elementFromPoint(close.x + close.width / 2, close.y + close.height / 2);
    return {
      top: close.top - surface.top, right: surface.right - close.right, hit: button.contains(hit),
      titleTop: title.getBoundingClientRect().top,
      titleClear: Array.from(title.getClientRects()).every(line => line.right <= close.left || line.top >= close.bottom),
      scroll: body.scrollTop, maxScroll: body.scrollHeight - body.clientHeight, cardScroll: element.scrollTop,
      withinWindow: surface.left >= 0 && surface.top >= 0 && surface.bottom <= innerHeight && surface.right <= innerWidth,
    };
  });
}

test("Settings keeps the named Preview component close action reachable at 24px after reading to the end", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, appearance => {
    localStorage.setItem("sdable.locale", "en-US");
    localStorage.setItem("sdable.appearance.v1", JSON.stringify(appearance));
    const status = { sourceKind: "release", installed: true, installedVersion: "1.0", version: "1.0", inUse: false,
      cleanupPending: false, updateAvailable: false, ready: true, checks: [], checked: true, requirements: [] };
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      if (command === "get_application_configuration") return { ...await fallback(command, args) as object, previewEnabled: true };
      if (command === "list_tilt") return { ...status, id: "tilt", name: "Tilt", group: "base" };
      if (command === "list_preview_bundles") return ["tauri", "web"].map(id => ({ ...status, id, name: id, group: "preview" }));
      if (command === "get_native_preview_permissions") return { accessibility: true, screenRecording: true, checks: [] };
      if (/^(install|upgrade|uninstall|retry|check|request|reveal)_.*(preview|tilt)/.test(command)) {
        sessionStorage.setItem("previewOperation", command);
      }
      return fallback(command, args);
    });
  }, { ...defaultAppearance(), uiSize: 24 });
  await page.goto(`${inject("uiApplicationUrl")}?scenario=evidence-long`);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("Settings").click();
  await page.locator(".settings-frame__tabs").getByRole("button", { name: "Preview", exact: true }).click();
  await button("tauri Component details").click();
  const trigger = button("About this component");
  await trigger.click();
  await page.setViewportSize({ width: 450, height: 312 });
  const card = page.locator(".preview-component-info");
  const dialog = page.getByRole("dialog", { name: "tauri · About this component" });
  const close = dialog.getByRole("button", { name: "Close", exact: true });
  await expect(dialog).toHaveCount(1);
  await expect(dialog.getByRole("button")).toHaveCount(1);
  await expect(close).toBeVisible();
  await expect(card.locator("p")).toHaveCount(3);
  await expect(card.locator("p").first()).toHaveCSS("font-size", "24px");
  const start = await measure(card);
  expect(start).toMatchObject({ top: 12, right: 12, hit: true, titleClear: true, scroll: 0, withinWindow: true });
  expect(start.maxScroll).toBeGreaterThan(0);
  await card.locator(".dialog-reading-body").hover();
  await page.mouse.wheel(0, start.maxScroll + 100);
  await expect.poll(async () => (await measure(card)).scroll).toBeGreaterThanOrEqual(start.maxScroll - 1);
  const end = await measure(card);
  console.log("Tauri 450x312 at UI 24", { start, end });
  expect(end).toMatchObject({ top: 12, right: 12, hit: true, titleTop: start.titleTop, cardScroll: 0, withinWindow: true });
  await expect(card.locator(".dialog-reading-body p")).toHaveCount(3);
  await close.click();
  await expect(page.locator(".dialog-layer")).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await trigger.press("Enter");
  await expect(page.locator(".dialog-layer")).toHaveCount(1);
  await expect(close).toBeFocused();
  expect((await measure(card)).scroll).toBe(0);
  await page.keyboard.press("Tab");
  await page.keyboard.press("End");
  await expect.poll(async () => (await measure(card)).scroll).toBeGreaterThanOrEqual(start.maxScroll - 1);
  const keyboardEnd = await measure(card);
  console.log("Reopened, keyboard End", keyboardEnd);
  expect(keyboardEnd).toMatchObject({ top: 12, right: 12, hit: true, titleTop: start.titleTop, cardScroll: 0 });
  await page.keyboard.press("Shift+Tab");
  await expect(close).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(trigger).toBeFocused();
  console.log("Restored focus", await trigger.innerText());
  await page.setViewportSize({ width: 1280, height: 800 });
  await button("Uninstall").click();
  const confirm = page.getByRole("dialog", { name: "Uninstall Preview Bundle?" });
  const actions = confirm.locator(".confirmation-actions").getByRole("button");
  await expect(actions).toHaveCount(2);
  await expect(actions.first()).toHaveAccessibleName("Cancel");
  await expect(actions.last()).toHaveAccessibleName("Uninstall");
  await actions.first().click();
  await page.locator(".preview-bundle-back").click();
  await button("web Component details").click();
  await trigger.click();
  await expect(card.locator(".dialog-reading-body p")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dialog-layer")).toHaveCount(0);
  await expect(trigger).toBeFocused();
  const operation = await page.evaluate(() => sessionStorage.getItem("previewOperation"));
  console.log("Preview operation after closing both descriptions and cancelling uninstall", operation);
  expect(operation).toBeNull();
});
