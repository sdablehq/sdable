import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { appearanceVariables, defaultAppearance, validateThemeColors, type ColorMode, type ThemeAppearance } from "../../../apps/desktop/src/preferences/appearance";
import { computedContrast } from "./fixtures/appearance-assertions";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/domain-content-appearance/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("reduced motion and the selected font size apply to domain content", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto(url);
  await page.evaluate(() => (window as any).updateAppearance({ locale: "zh-CN", theme: "dark", size: 18 }));
  await expect(page.getByRole("region", { name: "Evidence image error" }).getByRole("alert")).toBeVisible();
  await expect(page.getByRole("region", { name: "Execution content" }).locator(".error-projection")).toBeVisible();
  expect(await page.evaluate(() => parseFloat(getComputedStyle(document.body).fontSize))).toBe(18);
  expect(await page.evaluate(() => matchMedia("(prefers-reduced-motion: reduce)").matches && document.documentElement.dataset.reducedMotion === "true")).toBe(true);
});

for (const mode of ["light", "dark"] as const) {
  for (const variant of ["default", "custom"] as const) {
    test(`${variant} ${mode} projection keeps shared domain content and focus readable`, async ({ page }) => {
      const custom: Record<ColorMode, ThemeAppearance> = {
        light: { accent: "#000000", background: "#f5f1e9", foreground: "#152331", contrast: 0 },
        dark: { accent: "#000000", background: "#15191e", foreground: "#eeeeee", contrast: 0 } };
      const appearance = defaultAppearance();
      if (variant === "custom") appearance[mode] = custom[mode];
      expect(validateThemeColors(appearance[mode], mode)).toBeNull();
      await page.goto(url);
      await page.evaluate(({ mode, variables }) => {
        document.documentElement.dataset.theme = mode;
        for (const [key, value] of Object.entries(variables)) document.documentElement.style.setProperty(key, value);
      }, { mode, variables: appearanceVariables(appearance, mode) });
      const execution = page.getByRole("region", { name: "Execution content" });
      const evidence = page.getByRole("region", { name: "Evidence code" });
      const evidenceText = page.getByRole("region", { name: "Evidence text" });
      const step = execution.getByRole("button", { name: /Prepare/ });
      await expect(step).toBeVisible();
      expect(await computedContrast(execution.locator('.status-list li[data-status="success"] strong'), execution)).toBeGreaterThanOrEqual(4.5);
      expect(await computedContrast(execution.locator(".execution-content__duration"), execution)).toBeGreaterThanOrEqual(4.5);
      expect(await computedContrast(evidence.locator(".code-view__code"))).toBeGreaterThanOrEqual(4.5);
      expect(await computedContrast(evidenceText.locator(".text-view p").first(), evidenceText)).toBeGreaterThanOrEqual(4.5);
      const error = page.getByRole("region", { name: "Evidence image error" }).locator(".error-projection");
      await expect(error).toBeVisible();
      expect(await computedContrast(error.locator(".error-projection__summary"), error)).toBeGreaterThanOrEqual(4.5);
      await step.focus();
      await expect(step).toBeFocused();
    });
  }
}
test("keyboard controls and reading choices survive locale, theme and execution refresh", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto(url);
  const execution = page.getByRole("region", { name: "Execution content" });
  const definition = page.getByRole("region", { name: "Definition content" });
  const evidence = page.getByRole("region", { name: "Evidence text" });
  const image = page.getByRole("region", { name: "Evidence image" });
  await execution.getByRole("button", { name: "Progress details", exact: true }).click();
  const step = execution.getByRole("button", { name: /Run service/ });
  await step.focus(); await page.keyboard.press("Enter");
  await expect(step).toHaveAttribute("aria-pressed", "true");
  const detail = execution.locator(".progress-drawer__content");
  await expect(detail).toContainText("Recorded output 44");
  expect(await detail.evaluate(el => el.scrollHeight > el.clientHeight)).toBe(true);
  const tasks = definition.getByRole("tab", { name: "Tasks" });
  await tasks.focus(); await page.keyboard.press("Enter");
  await expect(tasks).toHaveAttribute("aria-selected", "true");
  await page.evaluate(() => Object.defineProperty(navigator.clipboard, "writeText", {
    configurable: true,
    value: async (text: string) => { document.body.dataset.copied = text; },
  }));
  const source = evidence.getByRole("button", { name: "Copy original" });
  await source.focus(); await page.keyboard.press("Enter");
  await expect(evidence.getByRole("heading", { name: "Evidence" })).toBeVisible();
  await expect.poll(() => page.evaluate(() => document.body.dataset.copied)).toContain("# Evidence");
  const expand = image.getByRole("button", { name: "Expand evidence image" });
  await expand.focus(); await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Expanded evidence image" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Expanded evidence image" })).toHaveCount(0);
  await expect(expand).toBeFocused();
  const retry = page.getByRole("region", { name: "Evidence image error" }).getByRole("button", { name: "Retry image" });
  await retry.focus(); await page.keyboard.press("Enter");
  await expect(page.getByRole("region", { name: "Evidence image error" }).getByRole("alert")).toBeVisible();
  await page.evaluate(() => (window as any).updateAppearance({ locale: "zh-CN", theme: "dark", size: 18, revision: 2 }));
  await expect(definition.getByRole("tab", { name: "Tasks" })).toHaveAttribute("aria-selected", "true");
  await expect(execution.getByRole("button", { name: /Run service/ })).toHaveAttribute("aria-pressed", "true");
  await expect(evidence.getByRole("heading", { name: "Evidence" })).toBeVisible();
  await expect(execution.locator(".error-projection")).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1)).toBe(true);
});
