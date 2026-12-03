import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { controlledProcessRows, expectProcessExpanded, processToggleSelector } from "./fixtures/process-disclosure.ts";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/chat-surface-interactions/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("global and Change sessions float archive at the conversation's top right without taking a chat row", async ({ page }) => {
  await page.goto(url);
  for (const scope of ["global", "change"]) {
    const workspace = page.locator(`.chat-workspace--${scope}`);
    const conversation = workspace.locator(".chat-workspace__conversation");
    const actions = conversation.locator(".chat-workspace__session-actions");
    const thread = conversation.locator(".assistant-thread");
    await expect(actions.getByRole("button", { name: "Archive" })).toBeVisible();
    await expect(workspace.locator(".chat-workspace__header button", { hasText: "Archive" })).toHaveCount(0);
    const [conversationBox, actionsBox, threadBox] = await Promise.all([conversation.boundingBox(), actions.boundingBox(), thread.boundingBox()]);
    expect(conversationBox && actionsBox && threadBox).toBeTruthy();
    expect(actionsBox!.x).toBeGreaterThan(conversationBox!.x + conversationBox!.width / 2);
    expect(actionsBox!.x + actionsBox!.width).toBeLessThanOrEqual(conversationBox!.x + conversationBox!.width);
    expect(threadBox!.y).toBeCloseTo(conversationBox!.y, 0);
    expect(threadBox!.height).toBeCloseTo(conversationBox!.height, 0);
    await workspace.getByRole("button", { name: "Archive" }).click();
  }
  expect(await page.evaluate(() => (window as any).archived)).toEqual(["global", "change"]);
  await page.getByRole("button", { name: "Toggle busy" }).click();
  for (const scope of ["global", "change"]) await expect(page.locator(`.chat-workspace--${scope}`).getByRole("button", { name: "Archive" })).toBeDisabled();
});
test("activities without details have neither disclosure nor hover affordance", async ({ page }) => {
  await page.goto(url);
  const standalone = page.locator("#activities > .assistant-activity__item--standalone");
  const groups = page.locator("#activities > .assistant-activity");
  const tools = page.locator("#activities .assistant-tool");
  await expect(standalone.nth(0).locator("summary,.disclosure-chevron")).toHaveCount(0);
  await expect(tools.nth(0).locator("summary,.disclosure-chevron")).toHaveCount(0);
  await expect(standalone.nth(1).locator(":scope > summary .disclosure-chevron")).toHaveCSS("opacity", "0");
  await standalone.nth(1).locator(":scope > summary").hover();
  await expect(standalone.nth(1).locator(":scope > summary .disclosure-chevron")).toHaveCSS("opacity", "1");
  await standalone.nth(1).locator(":scope > summary").press("Enter");
  await expect(standalone.nth(1)).toHaveAttribute("open", "");
  await expect(standalone.nth(1).locator(".tool-details")).toBeVisible();
  const summary = standalone.nth(1).locator(':scope > summary');
  const before = await summary.boundingBox();
  await summary.evaluate(element => (element as HTMLElement).blur());
  await page.mouse.move(0, 0);
  await expect(summary.locator('.disclosure-chevron')).toHaveCSS('opacity', '0');
  expect(await summary.boundingBox()).toEqual(before);
  await summary.focus();
  await expect(summary.locator('.disclosure-chevron')).toHaveCSS('opacity', '1');
  await expect(summary).toHaveCSS('list-style-type', 'none');
  const raw = standalone.nth(1).locator('.tool-details__raw > summary');
  await expect(raw).toHaveCSS('list-style-type', 'none');
  await expect(raw.locator('.disclosure-chevron')).toHaveCount(1);
  await expect(groups).toHaveCount(1);
  await groups.locator(":scope > summary").press("Enter");
  await expect(groups.locator(".assistant-activity__item")).toHaveCount(3);
  await expect(tools.nth(1).locator(":scope > summary .disclosure-chevron")).toHaveCount(1);
  const process = page.locator("#activities").locator(processToggleSelector);
  await expect(process.locator(".disclosure-chevron")).toHaveCSS("opacity", "0");
  await process.hover();
  await expect(process.locator(".disclosure-chevron")).toHaveCSS("opacity", "1");
  await expectProcessExpanded(process, false);
  const rows = await controlledProcessRows(process);
  await process.press("Enter");
  await expectProcessExpanded(process, true);
  await expect(rows).toHaveText("Process content");
  await expect(page.getByText("Process content", { exact: true })).toBeVisible();
  await process.evaluate(element => (element as HTMLElement).blur());
  await page.mouse.move(0, 0);
  await expect(process.locator(".disclosure-chevron")).toHaveCSS("opacity", "0");
});
test("persistent disclosures keep trailing line arrows and their original keyboard actions", async ({ page , outputPath }) => {
  await page.goto(url);
  await page.locator(".spec-card__toggle").press("Enter");
  for (const [selector, titleSelector, size] of [
    [".spec-requirement__toggle", "strong", 12],
    [".spec-scenario__toggle", "span", 10],
  ] as const) {
    const toggle = page.locator(selector);
    const arrow = toggle.locator(".disclosure-chevron");
    await expect(arrow).toHaveCSS("opacity", "1");
    await expect(arrow).toHaveCSS("width", `${size}px`);
    const titleBox = await toggle.locator(titleSelector).boundingBox();
    const arrowBox = await arrow.boundingBox();
    expect(arrowBox!.x).toBeGreaterThan(titleBox!.x + titleBox!.width);
    await toggle.press("Enter");
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await page.getByRole("button", { name: "Toggle busy" }).focus();
    await page.mouse.move(0, 0);
    await expect(arrow).toHaveCSS("opacity", "1");
  }
  await expect(page.locator(".spec-scenario__content")).toContainText("WHEN content is opened");
  const summary = page.locator("#persistent-disclosures .error-projection__details > summary");
  await expect(summary).toHaveCSS("list-style-type", "none");
  await expect(summary.locator(".disclosure-chevron")).toHaveCSS("opacity", "1");
  await summary.press("Enter");
  await expect(page.locator("#persistent-disclosures .error-projection__details")).toContainText("Storage request failed");
  await page.locator("#persistent-disclosures").screenshot({ path: outputPath("disclosure-persistent.png") });
});
test("touch and reduced-motion preferences preserve discoverable disclosures", async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: true, isMobile: true, reducedMotion: "reduce" });
  try {
    const page = await context.newPage();
    await page.goto(url);
    const summary = page.locator("#activities > .assistant-activity__item--standalone > summary");
    const arrow = summary.locator(".disclosure-chevron");
    await expect(arrow).toHaveCSS("opacity", "1");
    await expect(arrow).toHaveCSS("transition-duration", "0s");
    const collapsedDirection = await arrow.evaluate(element => getComputedStyle(element).transform);
    await summary.tap();
    await expect(summary.locator("..")).toHaveAttribute("open", "");
    await expect(arrow).not.toHaveCSS("transform", collapsedDirection);
  } finally {
    await context.close();
  }
});
