import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/session-feedback/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]! + "?scenario=evidence-long";
});
afterAll(() => server?.close());
test.override("actionTimeout", 5000);
test("approval stays with its project and owning parent", async ({
  page, outputPath }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(() =>
    localStorage.setItem("sdable.locale", "en-US"),
  );
  await page.goto(`${url}&attention&projects`);
  const project = page.getByRole("button", { name: "Evidence relationship audit. 1 pending approval" });
  await expect(project).toBeVisible();
  await project.click();
  const conversations = page.locator("[data-conversations-trigger]");
  await expect(conversations).toHaveAccessibleName(/1 pending approval/);
  await conversations.click();
  const parent = page.locator("button.global-work-item").filter({ hasText: "Creation conversation", has: page.locator(".global-work-item__approval") });
  await expect(parent).toBeVisible();
  const workspace = page.locator(".app-shell > .projects-shell");
  const position = await workspace.boundingBox();
  await page.evaluate(() => {
    (window as any).failAttention = true;
    window.dispatchEvent(new Event("focus"));
  });
  await expect.poll(() => page.evaluate(() => (window as any).attentionReads)).toBeGreaterThan(1);
  await expect(parent).toBeVisible();
  await expect(page.locator(".app-shell").locator(":scope > *")).toHaveCount(1);
  expect((await workspace.boundingBox())?.y).toBe(position?.y);
  await page.evaluate(() => { (window as any).failAttention = false; });
  await parent.click();
  await expect(page.locator(".chat-workspace")).toBeVisible();
  await expect(page.getByText("Subagent · Source child")).toBeVisible();
  await expect(page.getByText("cat source.txt", { exact: true })).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Allow this turn" }),
  ).toBeVisible();
  await expect(page.locator(".global-work-item__approval")).toContainText(
    "1 pending approval",
  );
  await page
    .locator(".permission-panel")
    .screenshot({ path: outputPath("permission-light.png") });
  await page.evaluate(() => {
    localStorage.setItem("sdable.theme", "dark");
    window.dispatchEvent(
      new StorageEvent("storage", {
        key: "sdable.theme",
        newValue: "dark",
        storageArea: localStorage }),
    );
  });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(
    page.getByRole("button", { name: "Deny", exact: true }),
  ).toBeEnabled();
  await page
    .locator(".permission-panel")
    .screenshot({ path: outputPath("permission-dark.png") });
  await page.getByRole("button", { name: "Deny", exact: true }).click();
  await expect(page.locator(".global-work-item__approval")).toHaveCount(0);
  await expect(conversations).not.toHaveAccessibleName(/pending approval/);
  expect(
    await page.evaluate(() => (window as any).requests.find(({ command }: { command: string }) => command === "process_session_interaction")?.args),
  ).toMatchObject({ projectId: "project:evidence-long", requestId: "approval:child", response: { outcome: "selected", optionId: "deny:child" } });
  await page.goto(`${url}&attention&projects`);
  await expect(page.getByRole("button", { name: "Evidence relationship audit", exact: true })).toBeVisible();
  await expect(page.locator(".project-item__approval")).toHaveCount(0);
  expect(errors).toEqual([]);
});
test("Settings Session archive returns both main panel and active navigation to Settings", async ({
  page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(() =>
    localStorage.setItem("sdable.locale", "en-US"),
  );
  await page.goto(url);
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.locator("[data-conversations-trigger]").click();
  await page
    .getByRole("button", { name: "Settings conversation", exact: true })
    .click();
  await expect(page.locator(".chat-workspace")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Summarize as Change", exact: true }),
  ).toHaveCount(0);
  await page
    .getByRole("button", { name: "Archive conversation", exact: true })
    .click();
  await expect(
    page.getByRole("region", { name: "Settings", exact: true }),
  ).toBeVisible();
  await expect(page.locator(".chat-workspace")).toBeHidden();
  expect(errors).toEqual([]);
});
test("Settings discussion keeps a route back to the selected settings page", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("sdable.locale", "en-US"));
  await page.goto(url);
  await page.locator(".desk-rail").getByRole("button", {name: "Settings", exact: true}).click();
  await page.locator("[data-conversations-trigger]").click();
  await page.getByRole("button", { name: "Settings conversation", exact: true }).click();
  await expect(page.locator(".chat-workspace")).toBeVisible();
  const directory = page.locator(".desk-level .settings-frame__tabs");
  await expect(directory.locator("[aria-current]")).toHaveCount(0);
  await directory.getByRole("button", {name: "Appearance", exact: true}).click();
  await expect(page.locator(".settings-pane--appearance")).toBeVisible();
  await expect(page.locator(".chat-workspace")).toBeHidden();
});

test("New Session keeps the creation call in history without an unanchored card", async ({
  page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(() =>
    localStorage.setItem("sdable.locale", "en-US"),
  );
  await page.goto(url);
  await page.locator("[data-conversations-trigger]").click();
  await page
    .getByRole("button", { name: "Creation conversation", exact: true })
    .click();
  const timeline = page.locator(".assistant-thread__viewport");
  await expect(timeline).toContainText("Before creating the Change");
  await expect(timeline).toContainText("After creating the Change");
  await expect(page.locator(".created-change-card")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Open Change", exact: true })).toHaveCount(0);
  expect(errors).toEqual([]);
});
test("Settings Chat receives the same general input tool without a new Change flow", async ({ page, outputPath }) => {
  await page.addInitScript(() =>
    localStorage.setItem("sdable.locale", "en-US"),
  );
  await page.goto(url + "&input=1");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.locator("[data-conversations-trigger]").click();
  await page.getByRole("button", { name: /Settings conversation/ }).click();
  const dialog = page.getByRole("region", { name: "Question" });
  await expect(dialog).toContainText("Which theme do you prefer?");
  const optionFont = await dialog
    .locator(".user-input-question > label")
    .first()
    .evaluate((element) => getComputedStyle(element).fontSize);
  await expect(page.locator(".assistant-markdown").first()).toHaveCSS(
    "font-size",
    optionFont,
  );
  await expect(
    page
      .locator(".assistant-thread__input-area")
      .getByRole("region", { name: "Question" }),
  ).toBeVisible();
  await page.screenshot({ path: outputPath("question-in-chat.png") });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await dialog.getByRole("radio", { name: /Dark/ }).check();
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".assistant-composer")).toBeVisible();
  const answer = page.locator(".user-message-questions");
  await expect(answer).toHaveCount(1);
  await expect(answer).toContainText("Which theme do you prefer?");
  await expect(answer).toContainText("Dark");
  const calls = await page.evaluate(() =>
    (window as any).requests.filter(
      (r: any) => r.command === "respond_agent_interaction",
    ),
  );
  expect(calls).toHaveLength(1);
  expect(calls[0].args).toEqual({
    sessionId: "settings-session",
    requestId: "input:settings",
    response: { cancelled: false, answers: { theme: { answers: ["Dark"] } } } });
  expect(
    await page.evaluate(() =>
      (window as any).requests.filter(
        (r: any) => r.command === "send_agent_message",
      ),
    ),
  ).toEqual([]);
});
test("cancelled history without an anchor adds no chat result", async ({
  page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("sdable.locale", "en-US"),
  );
  await page.goto(url + "&input=1");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.locator("[data-conversations-trigger]").click();
  await page.getByRole("button", { name: /Settings conversation/ }).click();
  await page
    .getByRole("region", { name: "Question" })
    .getByRole("button", { name: "Skip", exact: true })
    .click();
  await expect(page.locator(".agent-history__governance")).toHaveCount(0);
  await expect(page.locator(".assistant-thread__viewport .interaction-result-surface")).toHaveCount(0);
});
