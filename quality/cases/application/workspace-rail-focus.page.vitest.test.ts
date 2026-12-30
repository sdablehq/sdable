import { expect, type Locator, type Page } from "@playwright/test";
import { afterAll, beforeAll } from "vitest";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { test } from "../../fixtures/browser/ui-test.ts";
import { appearanceVariables, defaultAppearance, type ColorMode } from "../../../apps/desktop/src/preferences/appearance";

let workspace: PreparedBrowserFixture;
let rail: PreparedBrowserFixture;
beforeAll(async () => {
  workspace = await prepareBrowserFixture(browserFixtureConfig(new URL("./fixtures/project-opening/entry.tsx", import.meta.url)));
  rail = await prepareBrowserFixture(browserFixtureConfig(new URL("./fixtures/project-session-rail/entry.tsx", import.meta.url)));
});
afterAll(async () => {
  await rail?.close();
  await workspace?.close();
});
test.override("contextOptions", { viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });

async function checkAppearance(page: Page, theme: ColorMode, ui: number) {
  await expect(page.locator("body")).toHaveCSS("font-size", ui + "px");
  await expect(page.locator("body")).toHaveCSS("color", theme === "dark" ? "rgb(240, 240, 240)" : "rgb(31, 35, 40)");
}

async function openRail(page: Page, scenario: string, theme: ColorMode, ui: number) {
  await page.goto(rail.resolvedUrls!.local[0]! + "?" + scenario);
  const variables = appearanceVariables({ ...defaultAppearance(), uiSize: ui }, theme);
  await page.evaluate(({ theme, variables }) => {
    document.documentElement.dataset.theme = theme;
    for (const [key, value] of Object.entries(variables)) document.documentElement.style.setProperty(key, value);
  }, { theme, variables });
  await checkAppearance(page, theme, ui);
}

async function tabBack(page: Page, target: Locator) {
  await page.mouse.move(800, 800);
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(target).toBeFocused();
}

async function observe(page: Page, target: Locator, label: string) {
  await expect(target).toBeFocused();
  const { x, y, width, height, color, outline, offset } = await target.evaluate(el => {
    const { x, y, width, height } = el.getBoundingClientRect();
    const css = getComputedStyle(el);
    return { x, y, width, height, color: css.outlineColor, outline: css.outlineWidth + " " + css.outlineStyle, offset: css.outlineOffset };
  });
  const left = Math.round(x), top = Math.round(y), right = Math.round(x + width), bottom = Math.round(y + height);
  const clip = { x: Math.max(0, left - 4), y: Math.max(0, top - 4),
    width: Math.min(1440, right + 4) - Math.max(0, left - 4), height: Math.min(900, bottom + 4) - Math.max(0, top - 4) };
  const png = await page.screenshot({ clip, scale: "css" });
  const { sides, joined } = await page.evaluate(async ({ png, color, left, top, right, bottom }) => {
    const image = new Image();
    image.src = "data:image/png;base64," + png;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d")!;
    context.fillStyle = color;
    context.fillRect(0, 0, 1, 1);
    const rgb = context.getImageData(0, 0, 1, 1).data;
    context.drawImage(image, 0, 0);
    function sample(x: number, y: number) {
      const pixel = context.getImageData(x, y, 1, 1).data;
      return rgb.every((value, channel) => Math.abs(pixel[channel]! - value) <= 12) ? "1" : "0";
    }
    const cx = Math.floor((left + right) / 2), cy = Math.floor((top + bottom) / 2);
    const steps = [0, 1, 2, 3];
    const sides = [steps.map(i => sample(cx, top - i - 1)), steps.map(i => sample(right + i, cy)),
      steps.map(i => sample(cx, bottom + i)), steps.map(i => sample(left - i - 1, cy))].map(side => side.join(""));
    const seam = context.getImageData(left - 2, cy, 4, 1).data;
    return { sides, joined: seam.every((value, i) => value === seam[i % 4]) };
  }, { png: png.toString("base64"), color, left: left - clip.x, top: top - clip.y, right: right - clip.x, bottom: bottom - clip.y });
  console.log(label, color, [left, top, right, bottom], "top/right/bottom/left", sides);
  return { label, outline, offset, sides, joined };
}

function check(samples: Awaited<ReturnType<typeof observe>>[]) {
  for (const sample of samples) expect(sample, sample.label).toMatchObject({
    outline: "2px solid", offset: "2px", sides: ["0011", "0011", "0011", "0011"],
  });
}

async function selected(page: Page, row: Locator, label: string) {
  await row.click();
  await expect(row).toHaveAttribute("aria-current", "page");
  const content = row.locator(".global-work-item__title, [data-work-round-column=activity]");
  const x = (await content.boundingBox())!.x;
  const panel = page.locator(".session-rail-panel");
  const edge = (await panel.boundingBox())!.x;
  expect((await row.boundingBox())!.x).toBeCloseTo(edge, 1);
  if (edge > 0) {
    const main = (await page.locator(".board-main").boundingBox())!;
    expect(main.x + main.width).toBeCloseTo(edge, 1);
  }
  await tabBack(page, row);
  expect((await content.boundingBox())!.x).toBeCloseTo(x, 1);
  expect(await row.evaluate((el, x) => {
    const rect = el.getBoundingClientRect();
    return el.contains(document.elementFromPoint(x + 1, rect.y + rect.height / 2));
  }, edge)).toBe(true);
  const sample = await observe(page, row, label);
  expect(sample.joined, label + " surface across left edge").toBe(true);
  return sample;
}

for (const ui of [12, 14]) for (const theme of ["light", "dark"] as const) {
  test(`wide workspace handles, selected parent and child at ${ui} ${theme}`, async ({ page }) => {
    await page.addInitScript(({ theme, settings }) => {
      localStorage.setItem("sdable.theme", theme);
      localStorage.setItem("sdable.appearance.v1", JSON.stringify(settings));
    }, { theme, settings: { ...defaultAppearance(), uiSize: ui } });
    await page.goto(workspace.resolvedUrls!.local[0]! + "?global-child");
    await page.getByRole("button", { name: "Project A", exact: true }).click();
    const group = page.locator(".chat-change-group--project");
    const root = group.locator(".subagent-rail-group__parent .global-work-item");
    await expect(root).toBeHidden();
    await checkAppearance(page, theme, ui);
    const samples = [];
    await expect(page.locator(".desk-level")).toHaveCount(0);
    await page.locator('[data-section="space"]').click();
    const handle = page.locator(".desk-rail .desk-toggle");
    await handle.focus();
    await tabBack(page, handle);
    await page.keyboard.press("Space");
    await expect(handle).toHaveAttribute("aria-expanded", "false");
    await tabBack(page, handle);
    samples.push(await observe(page, handle, "restore sidebar"));
    await page.keyboard.press("Enter");
    await expect(handle).toHaveAttribute("aria-expanded", "true");
    await page.locator('[data-section="home"]').click();
    const conversations = page.locator("[data-conversations-trigger]");
    await conversations.focus();
    await tabBack(page, conversations);
    samples.push(await observe(page, conversations, "open conversations"));
    await page.keyboard.press("Enter");
    await expect(conversations).toHaveAttribute("aria-expanded", "true");
    await expect(root).toBeVisible();
    const toggle = group.locator(".subagent-rail-group__toggle");
    await toggle.click();
    await root.click();
    await expect(root).toHaveAttribute("aria-current", "page");
    await expect(conversations).toHaveAttribute("aria-expanded", "true");
    await expect(root).toBeVisible();
    await root.focus();
    await tabBack(page, root);
    samples.push(await observe(page, root, "selected root"));
    await page.keyboard.press("Tab");
    samples.push(await observe(page, toggle, "children toggle"));
    const child = group.locator(".global-work-item--subagent");
    await child.click();
    await expect(child).toHaveAttribute("aria-current", "page");
    await expect(conversations).toHaveAttribute("aria-expanded", "true");
    await child.focus();
    await tabBack(page, child);
    samples.push(await observe(page, child, "selected child"));
    await expect(page.locator(".subagent-detail__thread")).toBeVisible();
    check(samples);
  });

  test(`current work, summary and scrolling discussions at ${ui} ${theme}`, async ({ page }) => {
    await openRail(page, "mixed", theme, ui);
    const area = page.locator(".chat-change-running");
    const title = area.locator(".chat-change-group__project-toggle");
    await expect(title).toBeVisible();
    const samples = [];
    await page.locator(".chat-rail-new-session").focus();
    await page.keyboard.press("Tab");
    samples.push(await observe(page, title, "current work"));
    await page.keyboard.press("Enter");
    await expect(title).toHaveAttribute("aria-expanded", "false");
    samples.push(await observe(page, title, "collapsed current work"));
    await page.keyboard.press("Space");
    const box = (await area.boundingBox())!;
    const text = (await title.locator(".chat-change-group__title").boundingBox())!;
    expect(text.x + text.width / 2).toBeCloseTo(box.x + box.width / 2, 0);
    for (const x of [box.x + 1, box.x + box.width - 1]) {
      await page.mouse.click(x, text.y + text.height / 2);
      await expect(title).toHaveAttribute("aria-expanded", String(x > box.x + box.width / 2));
    }
    const first = area.locator(".chat-change-group").first();
    const summary = first.locator(".chat-change-group__work-round");
    const row = first.locator(".global-work-item");
    samples.push(await selected(page, summary, "summary"));
    samples.push(await selected(page, row, "discussion"));
    const global = page.locator(".chat-change-group--project");
    const last = global.locator(".global-work-item").last();
    samples.push(await selected(page, last, "scrolled global session"));
    expect(await page.locator(".chat-session-scroll").evaluate(el => el.scrollTop)).toBeGreaterThan(0);
    await openRail(page, "many-running", theme, ui);
    const list = area.locator(".chat-change-running__list");
    const rounds = list.locator(".chat-change-group__work-round");
    await expect(rounds).toHaveCount(12);
    samples.push(await selected(page, rounds.last(), "last current summary"));
    expect(await list.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
    await title.focus();
    await page.keyboard.press("Tab");
    samples.push(await observe(page, list.locator(".chat-change-group__title").first(), "first current group"));
    check(samples);
  });
}
