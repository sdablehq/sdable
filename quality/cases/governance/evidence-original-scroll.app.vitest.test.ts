import { expect, type Locator } from "@playwright/test";
import { inject } from "vitest";
import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { evidenceLongVerification } from "../../../apps/desktop/src/fixtures/evidence-long";

async function measure(dialog: Locator) {
  return dialog.evaluate(element => {
    const surface = element.getBoundingClientRect();
    const button = element.querySelector(".dialog-close-button")!;
    const close = button.getBoundingClientRect();
    const hit = document.elementFromPoint(close.x + close.width / 2, close.y + close.height / 2);
    const body = element.querySelector(".evidence-dialog__body")!;
    return {
      top: close.top - surface.top, right: surface.right - close.right, hit: button.contains(hit),
      titleTop: element.querySelector("h3")!.getBoundingClientRect().top,
      scroll: body.scrollTop, maxScroll: body.scrollHeight - body.clientHeight, dialogScroll: element.scrollTop,
      inWindow: surface.left >= 0 && surface.top >= 0 && surface.bottom <= innerHeight && surface.right <= innerWidth,
    };
  });
}

for (const retry of [false, true]) test(`Change verification keeps the original heading and close control fixed ${retry ? "after dismissing the error and retrying" : "on first read"}`, async ({ page, installScenarioPageIpc }) => {
  const projection = structuredClone(evidenceLongVerification);
  const record = projection.evidence[0]!;
  record.kind = "text";
  record.summary = "Long verification notes";
  const binding = projection.evidenceBindings[0]!;
  projection.requirementEvidence[0]!.bindingIds = [binding.id];
  projection.requirementEvidence[0]!.evidenceIds = [record.id];
  await installScenarioPageIpc(page, ({ projection, retry }) => {
    localStorage.setItem("sdable.locale", "en-US");
    let failNextRead = retry;
    window.scenarioPageIpc.respond("scenario", (command, args, fallback) => {
      if (command === "get_change_verification") return { projection, diagnostic: null };
      if (command === "get_evidence_original" && args.evidenceId === projection.evidence[0]!.id) {
        if (failNextRead) {
          failNextRead = false;
          return { code: 70112, message: "Get evidence original failed.", data: null };
        }
        return "First observation\n\n" + "Verification detail.\n\n".repeat(80) + "Final observation";
      }
      return fallback(command, args);
    });
  }, { projection, retry });
  await page.goto(`${inject("uiApplicationUrl")}?scenario=evidence-long`);
  await page.getByRole("tab", { name: "Requirements & review" }).click();
  const trigger = page.getByRole("button", { name: "View original material", exact: true });
  await trigger.click();
  await page.setViewportSize({ width: 450, height: 312 });
  const dialog = page.getByRole("dialog", { name: "Long verification notes" });
  const close = dialog.getByRole("button", { name: "Close", exact: true });
  await expect(close).toHaveCount(1);
  if (retry) {
    await expect(dialog.getByRole("alert").locator(".error-projection__code")).toHaveText("70112");
    await expect(dialog.locator(".error-notification")).toBeVisible();
    await expect.poll(async () => (await measure(dialog)).hit).toBe(true);
    await dialog.locator(".error-notification__close").click();
    await expect(dialog.locator(".error-notification")).toHaveCount(0);
    await dialog.getByRole("button", { name: "Retry", exact: true }).click();
  }
  await expect(dialog.locator(".text-view")).toContainText("Final observation");
  const start = await measure(dialog);
  expect(start.maxScroll).toBeGreaterThan(312);
  await page.mouse.move(225, 172);
  await page.mouse.wheel(0, start.maxScroll + 312);
  await expect.poll(async () => (await measure(dialog)).scroll).toBeGreaterThanOrEqual(start.maxScroll - 1);
  const end = await measure(dialog);
  console.log("450x312 original, wheel", { start, end });
  const fixed = { top: 12, right: 12, hit: true, titleTop: start.titleTop, dialogScroll: 0, inWindow: true };
  expect(start).toMatchObject(fixed);
  expect(end).toMatchObject(fixed);
  await expect(dialog.getByText("Final observation", { exact: true })).toBeInViewport();
  await close.click();
  await expect(trigger).toBeFocused();
  await trigger.press("Enter");
  await expect(dialog).toHaveCount(1);
  await expect(close).toBeFocused();
  await expect(dialog.locator(".text-view")).toContainText("First observation");
  expect((await measure(dialog)).scroll).toBe(0);
  await page.keyboard.press("Tab");
  await expect(dialog.locator(".evidence-dialog__body")).toBeFocused();
  await page.keyboard.press("End");
  await expect.poll(async () => (await measure(dialog)).scroll).toBeGreaterThanOrEqual(start.maxScroll - 1);
  const keyboard = await measure(dialog);
  expect(keyboard).toMatchObject(fixed);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
  console.log("Reopened, End, Escape, focus returned", keyboard, await trigger.innerText());
});
