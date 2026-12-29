import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance";
import { computedContrast, expectFlatInputFocus } from "../presentation/fixtures/appearance-assertions";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/appearance/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("appearance targets actual Agent chat, persists fonts and restores defaults", async ({ page , outputPath }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto(url);
  await page.getByLabel("Content font", { exact: true }).selectOption("serif");
  await page.getByLabel("Content font weight", { exact: true }).selectOption("600");
  const input = page.locator("#real-chat textarea");
  await expect(input).not.toHaveCSS("font-family", /Georgia/);
  await input.fill("Human request");
  await input.press("Enter");
  const prose = page.locator("#real-chat .assistant-markdown");
  await expect(prose).toContainText("Agent reply");
  await expect(prose).toHaveCSS("font-size", "14px");
  await expect(page.locator("#real-chat .assistant-message__user-bubble")).toHaveCSS("font-size", "14px");
  await expect(prose).toHaveCSS("font-family", /Georgia/);
  await expect(page.locator("#real-chat .assistant-message__user-bubble")).toHaveCSS("font-weight", "600");
  await expect(page.locator("#navigation")).not.toHaveCSS("font-family", /Georgia/);
  await expect(page.locator("#business-document")).not.toHaveCSS("font-family", /Georgia/);
  await expect(page.locator("#real-chat .assistant-code-header")).not.toHaveCSS("font-family", /Georgia/);
  await page.getByLabel("Code font size", { exact: true }).fill("20");
  await page.getByLabel("Code font size", { exact: true }).press("Enter");
  await expect(prose.locator("code").first()).toHaveCSS("font-size", "20px");
  await expect(prose.locator("pre code")).toHaveCSS("font-size", "20px");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "12px");
  await page.getByLabel("UI font size", { exact: true }).fill("18");
  await page.getByLabel("UI font size", { exact: true }).press("Enter");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "18px");
  await expect(prose).toHaveCSS("font-size", "21px");
  await expect(prose.locator("pre code")).toHaveCSS("font-size", "20px");
  await page.reload();
  await expect(page.getByLabel("Code font size", { exact: true })).toHaveValue("20");
  await expect(input).not.toHaveCSS("font-family", /Georgia/);
  await page.getByRole("button", { name: "Reset all appearance settings" }).click();
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "12px");
  await expect(input).not.toHaveCSS("font-family", /Georgia/);
  await page.locator(".appearance-settings").screenshot({ path: outputPath("appearance-light.png") });
});
test("invalid sizes/imports and storage failures are visible and recoverable", async ({ page , outputPath }) => {
  await page.goto(url);
  const size = page.getByLabel("UI font size", { exact: true });
  await size.fill("30"); await size.press("Enter");
  await expect(size).toHaveAttribute("aria-invalid", "true");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "12px");
  await size.fill("16"); await size.press("Enter");
  const light = page.getByRole("region", { name: "Light theme", exact: true });
  await light.getByRole("button", { name: "Import", exact: true }).click();
  await light.getByLabel("Light theme JSON").fill('{"accent":"red"}');
  await light.getByRole("button", { name: "Apply theme" }).click();
  await expect(light.getByRole("alert")).toContainText("Invalid theme");
  const source = await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!).light);
  await light.getByLabel("Light theme JSON").fill(JSON.stringify({ ...source, foreground: "#123456", background: "#f0eeee" }));
  await light.getByRole("button", { name: "Apply theme" }).click();
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(18, 52, 86)");
  await page.evaluate(() => { (window as any).originalSet = Storage.prototype.setItem; Storage.prototype.setItem = () => { throw Error("storage unavailable"); }; });
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("Could not save");
  await page.evaluate(() => { Storage.prototype.setItem = (window as any).originalSet; });
  await page.getByRole("button", { name: "Retry saving" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await page.getByLabel("Reduce motion", { exact: true }).selectOption("on");
  await expect(page.locator("html")).toHaveAttribute("data-reduced-motion", "true");
  await page.getByLabel("Use pointer cursors", { exact: true }).uncheck();
  await expect(page.getByRole("button", { name: "Dark", exact: true })).toHaveCSS("cursor", "default");
  await page.locator(".appearance-settings").screenshot({ path: outputPath("appearance-dark.png") });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
test("storage read failure preserves data until reset", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(() => localStorage.setItem("sdable.appearance.v1", "broken JSON"));
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("Could not fully read");
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  expect(await page.evaluate(() => localStorage.getItem("sdable.appearance.v1"))).toBe("broken JSON");
  await page.getByRole("button", { name: "Retry reading", exact: true }).click();
  expect(await page.evaluate(() => localStorage.getItem("sdable.appearance.v1"))).toBe("broken JSON");
  await page.getByRole("button", { name: "Reset all appearance settings" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.locator(".error-notification")).toHaveCount(2);
  for (let i = 0; i < 2; i++) {
    await page.locator(".error-notification").first().getByRole("button", { name: /Dismiss (?:error|warning)|关闭(?:错误|警告)提示/ }).click();
    await expect(page.locator(".error-notification")).toHaveCount(1 - i);
  }
});
test("existing valid v4 appearance hands off to the formal v1 key and restores from it", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  const saved = defaultAppearance();
  saved.light.foreground = "#123456";
  saved.uiSize = 16;
  await page.goto(url);
  await page.evaluate(value => { localStorage.removeItem("sdable.appearance.v1"); localStorage.setItem("sdable.appearance.v4", JSON.stringify(value)); }, saved);
  await page.reload();
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(18, 52, 86)");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "16px");
  expect(await page.evaluate(() => localStorage.getItem("sdable.appearance.v4"))).toBeNull();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!))).toEqual(saved);
  await page.getByLabel("UI font size", { exact: true }).fill("18");
  await page.getByLabel("UI font size", { exact: true }).press("Enter");
  expect(await page.evaluate(() => localStorage.getItem("sdable.appearance.v4"))).toBeNull();
  await page.reload();
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "18px");
});
test("clipboard failure exposes diagnostics and can be retried", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(() => Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async () => { throw Error("denied"); } } }));
  const light = page.getByRole("region", { name: "Light theme", exact: true });
  await light.getByRole("button", { name: "Copy theme" }).click();
  const notification = page.locator(".error-notification");
  await expect(notification).toContainText("Could not write");
  await expect(light.getByRole("alert")).toHaveCount(0);
  await notification.getByText("View details", { exact: true }).click();
  await expect(notification.locator(".error-projection__detail-body")).toContainText("denied");
  await page.evaluate(() => Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (value: string) => { (window as any).copiedTheme = value; } } }));
  await light.getByRole("button", { name: "Copy theme" }).click();
  await expect(notification).toHaveCount(1);
  await notification.getByRole("button", { name: /Dismiss (?:error|warning)|关闭(?:错误|警告)提示/ }).click();
  await expect(notification).toHaveCount(0);
  await expect(light.locator("p[role=status]")).toHaveText("Copied");
  expect(await page.evaluate(() => Object.keys(JSON.parse((window as any).copiedTheme)).sort())).toEqual(["accent", "background", "contrast", "foreground"]);
});
test("system accessibility preferences allow an explicit override", async ({ page }) => {
  await page.goto(url);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(page.locator("html")).toHaveAttribute("data-reduced-motion", "true");
  await page.getByLabel("Reduce motion", { exact: true }).selectOption("off");
  await expect(page.locator("html")).toHaveAttribute("data-reduced-motion", "false");
  await page.getByLabel("Reduce motion", { exact: true }).selectOption("system");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(page.locator("html")).toHaveAttribute("data-reduced-motion", "false");
  await page.getByRole("switch", { name: "Translucent sidebar" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-translucent-sidebar", "true");
});
test("application and chat share configuration through reload and old scope is rejected", async ({page}) => {
  await page.goto(url);
  await expect(page.getByRole("button",{name:"Chat",exact:true})).toHaveCount(0);
  await page.getByLabel("Light theme Foreground",{exact:true}).fill("#123456");
  await page.getByLabel("Light theme Foreground",{exact:true}).press("Enter");
  await page.getByLabel("UI font size",{exact:true}).fill("18");
  await page.getByLabel("UI font size",{exact:true}).press("Enter");
  await page.reload();
  for(const selector of ["#navigation", "#real-chat .assistant-thread__viewport"]) {
    await expect(page.locator(selector)).toHaveCSS("color","rgb(18, 52, 86)");
    await expect(page.locator(selector)).toHaveCSS("font-size","18px");
  }
  expect(await page.evaluate(()=>"assistant" in JSON.parse(localStorage.getItem("sdable.appearance.v1")!))).toBe(false);
  await page.evaluate(()=>{localStorage.setItem("sdable.appearance.v3",localStorage.getItem("sdable.appearance.v1")!);localStorage.removeItem("sdable.appearance.v1");});
  await page.reload();await expect(page.locator("#navigation")).toHaveCSS("font-size","12px");
  const input=page.getByLabel("Type a message…",{exact:true});await input.focus();
  await expect(input).toHaveCSS("outline-style","none");await expect(input).toHaveCSS("border-top-width","0px");
  await expect(page.locator(".appearance-theme-section")).toHaveCSS("border-top-width","0px");
});
test("chat input and editing share UI appearance while content fonts keep semantic roles", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto(url);
  const input = page.locator("#real-chat .assistant-composer textarea");
  const previewInput = page.getByLabel("Type a message…", { exact: true });
  await page.getByLabel("UI font", { exact: true }).selectOption("serif");
  await page.getByLabel("UI font weight", { exact: true }).selectOption("600");
  await page.getByLabel("UI font size", { exact: true }).fill("18");
  await page.getByLabel("UI font size", { exact: true }).press("Enter");
  await page.getByLabel("Light theme Foreground", { exact: true }).fill("#123456");
  await page.getByLabel("Light theme Foreground", { exact: true }).press("Enter");
  await page.getByLabel("Content font", { exact: true }).selectOption("mono");
  await input.fill("Editable request");
  await input.press("Enter");
  await page.locator("#real-chat .assistant-message--user").hover();
  await page.getByRole("button", { name: "editLabel", exact: true }).click();
  const editor = page.locator("#real-chat .assistant-message__edit textarea");
  for (const target of [input, previewInput, editor]) {
    await expect(target).toHaveCSS("font-family", /Georgia/);
    await expect(target).toHaveCSS("font-weight", "600");
    await expect(target).toHaveCSS("font-size", target === editor ? "18px" : "22px");
    await expect(target).toHaveCSS("color", "rgb(18, 52, 86)");
  }
  await expect(page.locator("#real-chat .assistant-markdown")).toHaveCSS("font-family", /SFMono-Regular/);
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(editor).toHaveCSS("font-family", /Georgia/);
  await page.getByRole("button", { name: "Light", exact: true }).click();
  await expect(editor).toHaveCSS("font-family", /Georgia/);
  await page.reload();
  await expect(input).toHaveCSS("font-family", /Georgia/);
  await expect(previewInput).toHaveCSS("font-size", "22px");
  await page.getByRole("button", { name: "Reset all appearance settings" }).click();
  await expect(input).not.toHaveCSS("font-family", /Georgia/);
  await expect(input).toHaveCSS("font-size", "16px");
});
test("composer keeps its resting surface when the text input receives focus", async ({ page }) => {
  await page.goto(url);
  const composer = page.locator("#real-chat .assistant-composer");
  const input = composer.locator("textarea");
  await input.evaluate((element: HTMLTextAreaElement) => element.blur());
  const resting = await composer.evaluate(element => ({
    border: getComputedStyle(element).borderColor,
    shadow: getComputedStyle(element).boxShadow,
  }));
  await input.focus();
  await expect(composer).toHaveCSS("border-color", resting.border);
  await expect(composer).toHaveCSS("box-shadow", resting.shadow);
});
test("theme imports reject legacy fonts and resets preserve shared preferences", async ({ page }) => {
  await page.goto(url);
  await page.getByLabel("UI font", { exact: true }).selectOption("serif");
  await page.getByRole("switch", { name: "Translucent sidebar", exact: true }).check();
  const light = page.getByRole("region", { name: "Light theme", exact: true });
  await light.getByRole("button", { name: "Import", exact: true }).click();
  const source = await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!).light);
  await light.getByLabel("Light theme JSON").fill(JSON.stringify({ ...source, uiFont: "mono" }));
  await light.getByRole("button", { name: "Apply theme" }).click();
  await expect(light.getByRole("alert")).toContainText("Invalid theme");
  await light.getByRole("button", { name: "Reset this theme" }).click();
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await page.reload();
  await expect(page.locator("#navigation")).toHaveCSS("font-family", /Georgia/);
  await expect(page.locator("html")).toHaveAttribute("data-translucent-sidebar", "true");
  await page.evaluate(() => { localStorage.removeItem("sdable.appearance.v1"); localStorage.setItem("sdable.appearance.v2", JSON.stringify({light:{uiFont:"serif"}})); });
  await page.reload();
  await expect(page.locator("#navigation")).not.toHaveCSS("font-family", /Georgia/);
});
test("settings group exposes UI and code font sizes", async ({page }) => {
  await page.goto(url);
  const fonts = page.getByRole("region", {name:"Preferences", exact:true});
  await expect(fonts.getByLabel("UI font size", {exact:true})).toBeVisible();
  await expect(fonts.getByLabel("Code font size", {exact:true})).toBeVisible();
});
test("saved 14 px UI remains independent from the new default and resets to 12 px", async ({ page }) => {
  await page.goto(url);
  const ui = page.getByLabel("UI font size", { exact: true });
  const code = page.getByLabel("Code font size", { exact: true });
  await expect(ui).toHaveValue("12");
  await expect(code).toHaveValue("12");
  const layout = () => page.evaluate(() => {
    const root = getComputedStyle(document.documentElement);
    return [root.fontSize, root.getPropertyValue("--control-height-md").trim(), root.getPropertyValue("--space-3").trim()];
  });
  const captionSize = () => page.evaluate(() => {
    const caption = document.createElement("span");
    caption.style.fontSize = "var(--font-size-caption)";
    document.body.append(caption);
    const size = getComputedStyle(caption).fontSize;
    caption.remove();
    return size;
  });
  expect(await captionSize()).toBe("10px");
  const initial = await layout();
  expect(initial).toEqual(["16px", "32px", "12px"]);
  await ui.fill("14");
  await ui.press("Enter");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "14px");
  await page.reload();
  await expect(ui).toHaveValue("14");
  await expect(code).toHaveValue("12");
  expect(await layout()).toEqual(initial);
  expect(await captionSize()).toBe("12px");
  await page.getByRole("button", { name: "Reset all appearance settings" }).click();
  await expect(ui).toHaveValue("12");
  await expect(page.locator("#real-chat textarea")).toHaveCSS("font-size", "16px");
  expect(await layout()).toEqual(initial);
  expect(await captionSize()).toBe("10px");
});
test("changing the UI font to either size limit preserves the code font size", async ({ page }) => {
  await page.goto(url);
  const uiSize = page.getByLabel("UI font size", { exact: true });
  for (const size of [10, 24]) {
    await uiSize.fill(String(size));
    await uiSize.press("Enter");
    await expect(page.locator("#navigation")).toHaveCSS("font-size", `${size}px`);
    await expect(page.getByLabel("Code font size", { exact: true })).toHaveValue("12");
  }
});
function contrastRatio(a: number[], b: number[]) {
  const luminance = (channels: number[]) => channels.slice(0, 3).map(channel => channel / 255)
    .map(channel => channel <= .04045 ? channel / 12.92 : ((channel + .055) / 1.055) ** 2.4)
    .reduce((sum, channel, index) => sum + channel * ([.2126, .7152, .0722] as const)[index as 0 | 1 | 2], 0);
  const values: [number, number] = [luminance(a), luminance(b)];
  values.sort((left, right) => right - left);
  return (values[0] + .05) / (values[1] + .05);
}
async function surfaceColors(page: import("@playwright/test").Page, selector: string) {
  return page.locator(selector).evaluate(element => {
    const canvas = document.createElement("canvas"); canvas.width = canvas.height = 1;
    const context = canvas.getContext("2d")!;
    const pixels = (value: string) => {
      context.clearRect(0, 0, 1, 1); context.fillStyle = value; context.fillRect(0, 0, 1, 1);
      return Array.from(context.getImageData(0, 0, 1, 1).data);
    };
    const style = getComputedStyle(element);
    return { text: pixels(style.color), background: pixels(style.backgroundColor), caret: pixels(style.caretColor) };
  });
}
test("default themes preserve card and menu roles, readable text, neutral caret and focus return", async ({ page }) => {
  await page.goto(url);
  const input = page.locator("#real-chat .assistant-composer textarea");
  await input.fill("Retain this draft across theme and menu changes");
  const card = page.locator("#theme-probes .settings-group__content");
  const trigger = page.getByRole("button", { name: "Theme menu", exact: true });
  for (const theme of ["Light", "Dark"] as const) {
    await page.getByRole("button", { name: theme, exact: true }).click();
    const dark = theme === "Dark";
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.toLowerCase());
    await expect(card).toHaveCSS("background-color", dark ? "rgb(44, 44, 44)" : "rgb(255, 255, 255)");
    if (dark) await expect(card).toHaveCSS("box-shadow", "none");
    else await expect(card).not.toHaveCSS("box-shadow", "none");
    const before = await input.locator("..").evaluate(element => ({ border: getComputedStyle(element).borderColor, shadow: getComputedStyle(element).boxShadow }));
    await input.focus();
    await expect(input).toHaveCSS("caret-color", dark ? "rgb(240, 240, 240)" : "rgb(31, 35, 40)");
    await expect(input.locator("..")).toHaveCSS("border-color", before.border);
    await expect(input.locator("..")).toHaveCSS("box-shadow", before.shadow);
    await trigger.click();
    const menu = page.getByRole("menu", { name: "Theme menu", exact: true });
    await expect(menu).toBeVisible();
    await expect(menu).toHaveCSS("background-color", dark ? "rgb(54, 54, 54)" : "rgb(255, 255, 255)");
    if (dark) await expect(menu).toHaveCSS("box-shadow", "none");
    else await expect(menu).not.toHaveCSS("box-shadow", "none");
    const cardColor = await surfaceColors(page, "#theme-probes .settings-group__content");
    const menuColor = await surfaceColors(page, ".preview-bundle-menu");
    expect(contrastRatio(cardColor.text, cardColor.background)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(menuColor.text, menuColor.background)).toBeGreaterThanOrEqual(4.5);
    if (dark) expect(contrastRatio(cardColor.background, menuColor.background)).toBeGreaterThanOrEqual(1.15);
    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);
    await expect(trigger).toBeFocused();
    await expect(input).toHaveValue("Retain this draft across theme and menu changes");
  }
});
test("Appearance selectors retain visible neutral focus while its text and select controls stay flat", async ({ page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  const range = page.getByLabel("Dark theme Contrast", { exact: true });
  const checkbox = page.getByRole("switch", { name: "Translucent sidebar", exact: true });
  for (const control of [range, checkbox]) {
    await control.focus();
    await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Tab");
    await expect(control).toBeFocused();
    expect(await control.evaluate(element => element.matches(":focus-visible"))).toBe(true);
    await expect(control).toHaveCSS("outline-style", "solid");
    await expect(control).toHaveCSS("outline-width", "2px");
    const surface = control.locator("xpath=ancestor::*[contains(@class,'settings-group__content')][1]");
    expect(await computedContrast(control, surface, "outlineColor")).toBeGreaterThanOrEqual(3);
  }
  await expectFlatInputFocus(page.getByLabel("UI font", { exact: true }));
  await expectFlatInputFocus(page.getByLabel("UI font size", { exact: true }));
});
test("invalid complete theme candidates are rejected for inactive modes without losing correction input", async ({ page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Light", exact: true }).click();
  const oldValue = await page.evaluate(() => localStorage.getItem("sdable.appearance.v1"));
  const dark = page.getByRole("region", { name: "Dark theme", exact: true });
  await dark.getByRole("button", { name: "Import", exact: true }).click();
  const invalid = JSON.stringify({ accent: "#55c9c0", background: "#181818", foreground: "#181818", contrast: 50 });
  const source = dark.getByLabel("Dark theme JSON");
  await source.fill(invalid);
  await dark.getByRole("button", { name: "Apply theme", exact: true }).click();
  await expect(dark.getByRole("alert").first()).toBeVisible();
  await expect(source).toHaveValue(invalid);
  expect(await page.evaluate(() => localStorage.getItem("sdable.appearance.v1"))).toBe(oldValue);
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await source.fill(JSON.stringify({ accent: "#55c9c0", background: "#15191e", foreground: "#eeeeee", contrast: 100 }));
  await dark.getByRole("button", { name: "Apply theme", exact: true }).click();
  await expect(source).toHaveCount(0);
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(238, 238, 238)");
});
test("semantically invalid saved v1 colors remain copyable across theme changes, retry and explicit correction", async ({ page }) => {
  const saved = defaultAppearance();
  saved.dark = { accent: "#55c9c0", background: "#181818", foreground: "#191919", contrast: 50 };
  saved.uiSize = 18; saved.uiFont = "serif";
  await page.goto(url);
  await page.evaluate(value => { localStorage.setItem("sdable.appearance.v1", JSON.stringify(value)); localStorage.setItem("sdable.theme", "dark"); }, saved);
  await page.reload();
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(240, 240, 240)");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "18px");
  const dark = page.getByRole("region", { name: "Dark theme", exact: true });
  await expect(dark.getByRole("alert").first()).toBeVisible();
  await expect(dark.getByLabel("Dark theme Foreground", { exact: true })).toHaveValue("#191919");
  await page.evaluate(() => Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (value: string) => { (window as any).copiedInvalidTheme = value; } } }));
  await dark.getByRole("button", { name: "Copy theme", exact: true }).click();
  expect(await page.evaluate(() => JSON.parse((window as any).copiedInvalidTheme))).toEqual(saved.dark);
  await page.getByRole("button", { name: "Light", exact: true }).click();
  await page.evaluate(() => { (window as any).originalSet = Storage.prototype.setItem; Storage.prototype.setItem = () => { throw Error("temporary failure"); }; });
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await page.evaluate(() => { Storage.prototype.setItem = (window as any).originalSet; });
  await page.getByRole("button", { name: "Retry saving", exact: true }).click();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!))).toEqual(saved);
  const foreground = dark.getByLabel("Dark theme Foreground", { exact: true });
  await foreground.fill("#ededed"); await foreground.press("Enter");
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(237, 237, 237)");
  await expect(dark.getByRole("alert")).toHaveCount(0);
  const corrected = await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!));
  expect(corrected.dark.foreground).toBe("#ededed");
  expect(corrected.light).toEqual(saved.light);
  expect(corrected.uiFont).toBe("serif"); expect(corrected.uiSize).toBe(18);
});
test("system and cross-window preference changes preserve live drafts and menu selection", async ({ page, context }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto(url);
  const input = page.locator("#real-chat .assistant-composer textarea");
  await input.fill("Unsaved local draft");
  const other = await context.newPage();
  await other.goto(url);
  await other.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(input).toHaveValue("Unsaved local draft");
  await other.getByRole("button", { name: "Light", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await other.getByLabel("UI font size", { exact: true }).fill("18");
  await other.getByLabel("UI font size", { exact: true }).press("Enter");
  await expect(page.locator("#navigation")).toHaveCSS("font-size", "18px");
  await expect(input).toHaveValue("Unsaved local draft");
  await other.close();
  await page.getByRole("button", { name: "Theme menu", exact: true }).click();
  const item = page.getByRole("menuitemcheckbox", { name: "Codex", exact: true });
  await item.click(); await expect(item).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "System", exact: true }).click();
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(input).toHaveValue("Unsaved local draft");
  await page.getByRole("button", { name: "Theme menu", exact: true }).click();
  await expect(item).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
});
test("custom contrast extremes keep distinct surfaces and accent does not recolor the caret", async ({ page }) => {
  await page.goto(url);
  for (const mode of ["Light", "Dark"] as const) {
    await page.getByRole("button", { name: mode, exact: true }).click();
    const region = page.getByRole("region", { name: `${mode} theme`, exact: true });
    for (const contrast of [0, 50, 100]) {
      await region.getByRole("button", { name: "Import", exact: true }).click();
      const dark = mode === "Dark";
      const theme = { accent: contrast === 50 ? "#ffffff" : "#000000", background: dark ? "#15191e" : "#f5f1e9", foreground: dark ? "#eeeeee" : "#152331", contrast };
      await region.getByLabel(`${mode} theme JSON`).fill(JSON.stringify(theme));
      await region.getByRole("button", { name: "Apply theme", exact: true }).click();
      await expect(region.getByLabel(`${mode} theme JSON`)).toHaveCount(0);
      const input = page.locator("#real-chat .assistant-composer textarea");
      await input.focus();
      await expect(input).toHaveCSS("caret-color", dark ? "rgb(238, 238, 238)" : "rgb(21, 35, 49)");
      const card = await surfaceColors(page, "#theme-probes .settings-group__content");
      expect(contrastRatio(card.text, card.background)).toBeGreaterThanOrEqual(4.5);
      await page.getByRole("button", { name: "Theme menu", exact: true }).click();
      const menu = await surfaceColors(page, ".preview-bundle-menu");
      expect(contrastRatio(menu.text, menu.background)).toBeGreaterThanOrEqual(4.5);
      if (dark) expect(contrastRatio(card.background, menu.background)).toBeGreaterThanOrEqual(1.15);
      await page.keyboard.press("Escape");
    }
  }
});
test("reduced transparency changes the effective sidebar while retaining its saved preference", async ({ page, context }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await page.getByRole("switch", { name: "Translucent sidebar", exact: true }).check();
  await expect(page.locator("html")).toHaveAttribute("data-translucent-sidebar", "true");
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-transparency", value: "reduce" }] });
  await expect(page.locator("html")).toHaveAttribute("data-translucent-sidebar", "false");
  await expect(page.getByRole("switch", { name: "Translucent sidebar", exact: true })).toBeChecked();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!).translucentSidebar)).toBe(true);
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-transparency", value: "no-preference" }] });
  await expect(page.locator("html")).toHaveAttribute("data-translucent-sidebar", "true");
  await cdp.detach();
});
test("color blur and immediate mode click persist both decisions", async ({ page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Light", exact: true }).click();
  const foreground = page.getByLabel("Light theme Foreground", { exact: true });
  await foreground.fill("#123456");
  await page.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  expect(await page.evaluate(() => localStorage.getItem("sdable.theme"))).toBe("dark");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!).light.foreground)).toBe("#123456");
  await page.getByRole("button", { name: "Light", exact: true }).click();
  await expect(page.locator("#navigation")).toHaveCSS("color", "rgb(18, 52, 86)");
});
test("external mode events keep a failed appearance write available for retry", async ({ page, context }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Light", exact: true }).click();
  const other = await context.newPage(); await other.goto(url);
  await page.evaluate(() => { (window as any).originalSet = Storage.prototype.setItem; Storage.prototype.setItem = () => { throw Error("quota"); }; });
  const foreground = page.getByLabel("Light theme Foreground", { exact: true });
  await foreground.fill("#123456"); await foreground.press("Enter");
  await expect(page.getByRole("button", { name: "Retry saving", exact: true })).toBeVisible();
  await other.getByRole("button", { name: "Dark", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(foreground).toHaveValue("#123456");
  await expect(page.getByRole("button", { name: "Retry saving", exact: true })).toBeVisible();
  await page.evaluate(() => { Storage.prototype.setItem = (window as any).originalSet; });
  await page.getByRole("button", { name: "Retry saving", exact: true }).click();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("sdable.appearance.v1")!).light.foreground)).toBe("#123456");
  expect(await page.evaluate(() => localStorage.getItem("sdable.theme"))).toBe("dark");
  await expect(page.getByRole("button", { name: "Retry saving", exact: true })).toHaveCount(0);
  await other.close();
});
