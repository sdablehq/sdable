import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll, beforeEach } from "vitest";
import { test, type UiFixtures } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/agent-intents/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
const revision = (value: number) => value.toString(16).padStart(48, "0");
beforeEach<UiFixtures>(async ({ page }) => { await page.goto(url); await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible(); });
test("Cursor intent rows show the same base models and per-model options", async ({ page }) => {
  await page.goto(`${url}?agent=cursor`);
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  const row = page.locator(".agent-intents__default-row").first();
  const trigger = row.getByRole("button", { name: "Model", exact: true });
  await expect(trigger).toContainText("Grok 4.7 · high");
  await expect(
    row.getByRole("img", { name: "Speed: Fast", exact: false }),
  ).toBeVisible();
  await trigger.click();
  const modelRow = page
    .locator(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await modelRow.focus();
  await page.keyboard.press("ArrowRight");
  await expect(
    page.getByRole("menuitem", { name: "DeepSeek V4.1 Flash 1017", exact: true }),
  ).toBeVisible();
  await page
    .getByRole("menuitem", { name: "DeepSeek V4.1 Flash 1017", exact: true })
    .click();
  await expect(trigger).toContainText("DeepSeek V4.1 Flash 1017");
  await expect(row.getByRole("img", { name: /Speed:/ })).toHaveCount(0);
  await page.keyboard.press("ArrowLeft");
  const reasoningRow = page
    .locator(".agent-model-selection__row")
    .filter({ hasText: "Reasoning" });
  await reasoningRow.focus();
  await page.keyboard.press("ArrowRight");
  await expect(
    page.getByRole("menuitem", { name: "none", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("menuitem", { name: "max", exact: true }),
  ).toBeVisible();
  await page.getByRole("menuitem", { name: "max", exact: true }).click();
  await expect(trigger).toContainText("DeepSeek V4.1 Flash 1017 · max");
});

test("empty tiers do not replace the last saved complete default", async ({ page }) => {
  await expect(page.getByRole("img", { name: "Configuration unavailable" })).toBeVisible();
  await page.getByRole("button", { name: "Add configuration", exact: true }).click();
  const rows = page.locator(".agent-intents__default-row");
  await expect(rows).toHaveCount(3);
  await expect(rows.last()).toContainText("Select Agent");
  await expect(rows.last().locator(".agent-model-selection")).toHaveCount(0);
  await rows.first().getByRole("button", { name: "Remove configuration" }).click();
  await expect(rows.first().getByRole("button", { name: "Remove configuration" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Save" })).toBeDisabled();
  await rows.last().getByRole("button", { name: "Remove configuration" }).click();
  await expect(page.getByRole("button", { name: "Save" })).toBeEnabled();
});
test("in-place editors preserve each prompt DOM, cursor and scroll across intents", async ({ page }) => {
  await page.getByRole("tab", { name: "Draft Use default", exact: true }).click();
  const prompt = page.locator("#intent-prompt-draft");
  const text = Array.from({ length: 60 }, (_, index) => `Guidance ${index}`).join("\n");
  await prompt.fill(text);
  await prompt.evaluate((element: HTMLTextAreaElement) => { element.setSelectionRange(25, 30); element.scrollTop = 120; });
  await page.locator(".agent-intents__node").filter({ hasText: "Review" }).click();
  await expect(page.locator("#intent-prompt-review")).toBeEditable();
  await page.locator(".agent-intents__node").filter({ hasText: "Draft" }).click();
  await expect(prompt).toHaveValue(text);
  expect(await prompt.evaluate((element: HTMLTextAreaElement) => [element.selectionStart, element.selectionEnd, element.scrollTop])).toEqual([25, 30, 120]);
  await expect(page.locator(".agent-intents__node")).toHaveCount(5);
  await expect(page.getByRole("button", { name: "Save", exact: true })).toHaveCount(1);
  const tops = await page.locator(".agent-intents__node").evaluateAll(elements => elements.map(element => element.getBoundingClientRect().top));
  expect(new Set(tops).size).toBe(1);
});
test("failed saves retain drafts and later save publishes with the original revision", async ({ page }) => {
  await page.getByRole("tab", { name: "Review Use default", exact: true }).click();
  const prompt = page.getByRole("textbox", { name: "Custom prompt" });
  await expect(prompt).toHaveValue("");
  await prompt.fill("Keep this guidance");
  await page.evaluate(() => { (window as any).failSave = true; });
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.locator(".error-notification")).toContainText("save failed");
  await expect(page.locator(".agent-intents").getByRole("alert")).toContainText("save failed");
  await expect(prompt).toHaveValue("Keep this guidance");
  await page.evaluate(() => { (window as any).failSave = false; });
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Unsaved", { exact: true })).toHaveCount(0);
  const calls = await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents"));
  expect(calls.map((call: any) => call.args.expectedRevision)).toEqual([revision(1), revision(1)]);
  expect(calls[1].args.configuration.intents.review.prompt).toBe("Keep this guidance");
  await expect(prompt).toHaveValue("Keep this guidance");
  await prompt.fill("");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Unsaved", { exact: true })).toHaveCount(0);
  await expect(prompt).toHaveValue("");
  expect(calls[1].args.configuration.defaultSelections[0]).not.toHaveProperty("runtimeFingerprint");
});
test("subagent preference uses the same revision save and survives a failed write", async ({ page }) => {
  const slider = page.getByRole("slider", { name: "Subagent model preference" });
  await expect(slider).toHaveAttribute("aria-valuetext", "Balanced");
  await page.evaluate(() => { (window as any).failSave = true; });
  await slider.focus();
  await slider.press("ArrowRight");
  await expect(slider).toHaveAttribute("aria-valuetext", "Capability");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.locator(".error-notification")).toContainText("save failed");
  await expect(slider).toHaveValue("2");
  await page.evaluate(() => { (window as any).failSave = false; });
  await page.getByRole("button", { name: "Save" }).click();
  const calls = await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents"));
  expect(calls.map((call: any) => [call.args.expectedRevision, call.args.configuration.subagentModelPreference])).toEqual([[revision(1), "capability"], [revision(1), "capability"]]);
});
test("Execute worker continuation defaults to reuse on the left and restores saved choices", async ({ page }) => {
  await page.getByRole("tab", { name: "Execute Use default", exact: true }).click();
  const reuse = page.getByRole("radio", { name: "Prefer reusing the original worker" });
  const fresh = page.getByRole("radio", { name: "Open a new worker each round" });
  await expect(reuse).toBeChecked();
  await expect(fresh).not.toBeChecked();
  const reuseBox = (await reuse.boundingBox())!;
  const freshBox = (await fresh.boundingBox())!;
  expect(Math.abs(reuseBox.y - freshBox.y)).toBeLessThan(2);
  expect(reuseBox.x).toBeLessThan(freshBox.x);
  await fresh.check();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  const calls = await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents"));
  expect(calls).toHaveLength(1);
  expect(calls[0].args.configuration.intents.execute.reuseWorker).toBe(false);
  expect(calls[0].args.configuration.intents.draft.reuseWorker).toBe(false);
  await page.evaluate(() => (window as any).refresh());
  await expect(fresh).toBeChecked();
  await expect(reuse).not.toBeChecked();
  await reuse.check();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  const next = await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents"));
  expect(next[1].args.configuration.intents.execute.reuseWorker).toBe(true);
  await page.evaluate(() => (window as any).refresh());
  await expect(reuse).toBeChecked();
  await expect(fresh).not.toBeChecked();
});
test("executable choices declare a permission from their own Agent capabilities", async ({ page }) => {
  const claudeRow = page.locator(".agent-intents__default-row").nth(1);
  const control = claudeRow.locator(".agent-permission-selection");
  await expect(control).toBeVisible();
  await control.getByRole("combobox").click();
  await expect(page.getByRole("option", { name: "Ask for approval", exact: true })).toBeVisible();
  await expect(page.getByRole("option", { name: "Approve for me", exact: true })).toBeVisible();
  await expect(page.getByRole("option", { name: "Full access", exact: true })).toHaveCount(0);
  await page.getByRole("option", { name: "Approve for me", exact: true }).click();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  const calls = await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents"));
  expect(calls).toHaveLength(1);
  expect(calls[0].args.configuration.defaultSelections[1].managedExecutionPermission).toBe("approveForMe");
  expect(calls[0].args.configuration.defaultSelections[0].managedExecutionPermission).toBe("requestApproval");
  expect("managedExecutionPermission" in calls[0].args.configuration).toBe(false);
});
test("missing execution capability shows no fabricated options and blocks a new declaration", async ({ page }) => {
  await page.evaluate(() => { (window as any).clearPermissionModes(); return (window as any).refresh(); });
  const row = page.locator(".agent-intents__default-row").first();
  await expect(row.getByRole("status")).toContainText("declares no available permission");
  await expect(row.locator(".agent-permission-selection")).toHaveCount(0);
  await page.getByRole("tab", { name: "Discuss Use default", exact: true }).click();
  await page.locator("#intent-prompt-discuss").fill("Unrelated guidance");
  await expect(page.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
});
test("non-executable choices never render a managed execution permission", async ({ page }) => {
  await page.getByRole("tab", { name: "Draft Use default", exact: true }).click();
  await page.locator("#intent-editor-draft").getByRole("checkbox", { name: "Use default", exact: true }).uncheck();
  await expect(page.locator("#intent-editor-draft .agent-permission-selection")).toHaveCount(0);
  await page.locator("#intent-editor-draft").getByRole("combobox").first().click();
  await page.getByRole("option", { name: "Second Agent", exact: true }).click();
  await expect(page.locator("#intent-editor-draft .agent-permission-selection")).toHaveCount(0);
});
test("reduced motion keeps all five titles and the editor reachable", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.getByRole("tab", { name: "Execute Use default", exact: true }).click();
  for (const title of ["Discuss", "Draft", "Execute", "Review", "Observe"]) await expect(page.locator(".agent-intents__node").filter({ hasText: title })).toBeVisible();
  await expect(page.locator("#intent-prompt-execute")).toBeVisible();
  expect(await page.locator(".agent-intents__workspace").evaluate(element => getComputedStyle(element).transitionDuration)).toBe("0s");
});
for (const fail of [false, true]) test(`late ${fail ? "error" : "read"} cannot overwrite a successful save`, async ({ page }) => {
  await page.evaluate(() => { (window as any).deferNextRead = true; void (window as any).refresh(); });
  await expect.poll(() => page.evaluate(() => Boolean((window as any).finishRead))).toBe(true);
  await page.getByRole("tab", { name: "Discuss Use default", exact: true }).click();
  await page.locator("#intent-prompt-discuss").fill("Published guidance");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Unsaved", { exact: true })).toHaveCount(0);
  await page.evaluate(fail => (window as any).finishRead(fail), fail);
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("Published guidance");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await page.locator("#intent-prompt-discuss").fill("Next revision");
  await page.getByRole("button", { name: "Save" }).click();
  await expect.poll(() => page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "save_agent_intents").map((call: any) => call.args.expectedRevision))).toEqual([revision(1), revision(2)]);
});
test("action preview uses the effective complete choice without triggering IPC or the action", async ({ page }) => {
  const before = await page.evaluate(() => (window as any).calls.length);
  const trigger = page.getByRole("button", {name:"Run fixture",exact:true});
  await trigger.focus();
  await expect(page.locator(".tooltip-icon__popup")).toHaveText("claude · model · high · Standard");
  expect(await page.evaluate(() => (window as any).calls.length)).toBe(before);
  expect(await page.evaluate(() => (window as any).actionCount ?? 0)).toBe(0);
  await page.getByRole("button", {name:"Run fixture",exact:true}).click();
  expect(await page.evaluate(() => (window as any).actionCount)).toBe(1);
});
test("touch preview is available without executing the wrapped action", async ({ browser }) => {
  const context = await browser.newContext({ isMobile:true,hasTouch:true });
  const page = await context.newPage();
  try {
    await page.goto(url);
    await page.getByRole("button", {name:"Preview Agent configuration"}).tap();
    await expect(page.locator(".tooltip-icon__popup")).toHaveText("claude · model · high · Standard");
    expect(await page.evaluate(() => (window as any).actionCount ?? 0)).toBe(0);
  } finally { await context.close(); }
});
test("configured conversational Agents remain selectable while disconnected", async ({ page }) => {
  await page.getByRole("button", { name: "Add configuration", exact: true }).click();
  await page.locator(".agent-intents__default-row").last().getByRole("combobox").click();
  await expect(page.getByRole("option", { name: "Second Agent", exact: true })).toBeVisible();
  await expect(page.getByRole("option", { name: "First Agent", exact: true })).toBeVisible();
  await expect(page.getByRole("option", { name: "Unsupported", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: "Draft Use default", exact: true }).click();
  await page.locator("#intent-editor-draft").getByRole("checkbox", { name: "Use default", exact: true }).uncheck();
  await page.locator("#intent-editor-draft").getByRole("combobox").click();
  await expect(page.getByRole("option", { name: "Second Agent", exact: true })).toBeVisible();
  await expect(page.getByRole("option", { name: "First Agent", exact: true })).toBeVisible();
});
test("默认档与五个职责的关系图区分沿用和覆盖，改默认只更新沿用项展示并保留提示词", async ({ page }) => {
  await page.goto(`${url}?agent=cursor`);
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  const branches = page.locator(".agent-intents__branches path");
  await expect(branches).toHaveCount(5);
  await expect(page.locator(".agent-intents__branches path[data-inherit='true']")).toHaveCount(5);
  const anchor = page.locator(".agent-intents__default-anchor");
  await expect(anchor).toContainText("default");
  await expect(anchor).toContainText("Grok 4.7");
  const draftNode = page.locator(".agent-intents__node").filter({ hasText: "Draft" });
  await expect(draftNode).toContainText("Use default");
  await expect(draftNode).toContainText("Grok 4.7");
  const row = page.locator(".agent-intents__default-row").first();
  async function chooseModel(trigger: import("@playwright/test").Locator, name: string) {
    await trigger.click();
    const modelRow = page.locator(".agent-model-selection__row").filter({ hasText: "Model" }).first();
    await modelRow.focus();
    await page.keyboard.press("ArrowRight");
    await page.locator(".agent-model-selection__option").filter({ hasText: name }).first().click();
  }
  await chooseModel(row.getByRole("button", { name: "Model", exact: true }), "DeepSeek V4.1 Flash 1017");
  await expect(anchor).toContainText("DeepSeek V4.1 Flash 1017");
  await expect(draftNode).toContainText("DeepSeek V4.1 Flash 1017");
  await draftNode.click();
  const prompt = page.locator("#intent-prompt-draft");
  await prompt.fill("保留这份提示");
  const editor = page.locator("#intent-editor-draft");
  await editor.getByRole("checkbox", { name: "Use default", exact: true }).uncheck();
  await expect(draftNode).toHaveAttribute("data-inherit", "false");
  await expect(draftNode).toContainText("Custom");
  await expect(page.locator(".agent-intents__branches path[data-inherit='false']")).toHaveCount(1);
  await expect(page.locator(".agent-intents__branches path[data-inherit='false']")).toHaveAttribute("stroke-dasharray", "4 3");
  await editor.getByRole("combobox").first().click();
  await page.getByRole("option", { name: "Second Agent", exact: true }).click();
  await chooseModel(editor.getByRole("button", { name: "Model", exact: true }), "Model");
  await expect(draftNode).toContainText("Second Agent");
  const draftSummary = await draftNode.locator(".agent-intents__summary").textContent();
  await chooseModel(row.getByRole("button", { name: "Model", exact: true }), "Grok 4.7");
  await expect(anchor).toContainText("Grok 4.7");
  await expect(draftNode.locator(".agent-intents__summary")).toHaveText(draftSummary!);
  expect(await prompt.inputValue()).toBe("保留这份提示");
  await editor.getByRole("checkbox", { name: "Use default", exact: true }).check();
  await expect(draftNode).toHaveAttribute("data-inherit", "true");
  await expect(draftNode).toContainText("Grok 4.7");
  expect(await prompt.inputValue()).toBe("保留这份提示");
});

test("narrow intent diagram reads linearly and keeps keyboard tabs usable", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 800 });
  await page.goto(url);
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  await expect(page.locator(".agent-intents__branches")).toBeHidden();
  await expect(page.locator(".agent-intents__default-anchor")).toBeVisible();
  const tops = await page.locator(".agent-intents__node").evaluateAll(nodes => nodes.map(node => node.getBoundingClientRect().top));
  expect(tops).toHaveLength(5);
  expect(new Set(tops).size).toBe(5);
  expect(tops).toEqual([...tops].sort((left, right) => left - right));
  await page.locator("#intent-tab-discuss").focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator("#intent-tab-draft")).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.locator("#intent-tab-observe")).toBeFocused();
  await page.keyboard.press("Home");
  await expect(page.locator("#intent-tab-discuss")).toBeFocused();
});

test("failed save keeps the draft and names the saved configuration still in effect", async ({ page }) => {
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  await page.locator("#intent-prompt-discuss").fill("仍在草稿中的说明");
  await page.evaluate(() => { (window as any).failSave = true; });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".agent-intents__effective")).toContainText("still in effect");
  // The saved first choice is unavailable. The host resolved the second choice.
  await expect(page.locator(".agent-intents__effective")).not.toContainText("First Agent");
  await expect(page.locator(".agent-intents__effective")).toContainText("Second Agent");
  await expect(page.locator(".agent-intents__effective")).toContainText("Model");
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("仍在草稿中的说明");
  await page.evaluate(() => { (window as any).failSave = false; });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".agent-intents__effective")).toHaveCount(0);
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("仍在草稿中的说明");
});

test("读取失败仅显示读取诊断且不误报保存失败，重试保留草稿", async ({ page }) => {
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  await page.locator("#intent-prompt-discuss").fill("仍在草稿中的说明");
  await page.evaluate(() => { (window as any).deferNextRead = true; void (window as any).refresh(); });
  await expect.poll(() => page.evaluate(() => Boolean((window as any).finishRead))).toBe(true);
  await page.evaluate(() => (window as any).finishRead(true));
  await expect(page.locator(".agent-intents").getByRole("alert")).toContainText("late read failure");
  await expect(page.locator(".agent-intents__effective")).toHaveCount(0);
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("仍在草稿中的说明");
  await page.locator(".agent-intents__read-error").getByRole("button", { name: "Retry", exact: true }).click();
  await expect(page.locator(".agent-intents__read-error")).toHaveCount(0);
  await expect(page.locator(".agent-intents").getByRole("alert")).toHaveCount(0);
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("仍在草稿中的说明");
});

test("真实保存失败仍显示当前生效配置，读取恢复后错误不串位", async ({ page }) => {
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  await page.locator("#intent-prompt-discuss").fill("保存失败保留");
  await page.evaluate(() => { (window as any).failSave = true; });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".agent-intents__effective")).toContainText("still in effect");
  await expect(page.locator(".agent-intents__read-error")).toHaveCount(0);
  await page.evaluate(() => { (window as any).failSave = false; });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".agent-intents__effective")).toHaveCount(0);
});

test("改默认模型保留各意图的协作偏好与提示词", async ({ page }) => {
  await page.goto(`${url}?agent=cursor`);
  await expect(page.getByRole("heading", { name: "Agent runtime configuration" })).toBeVisible();
  const draftNode = page.locator(".agent-intents__node").filter({ hasText: "Draft" });
  await draftNode.click();
  const draftEditor = page.locator("#intent-editor-draft");
  const preferDraft = draftEditor.getByRole("checkbox", { name: "Prefer subagent collaboration", exact: true });
  await preferDraft.check();
  await draftEditor.locator("#intent-prompt-draft").fill("保留提示词");
  await page.locator(".agent-intents__node").filter({ hasText: "Execute" }).click();
  const executeEditor = page.locator("#intent-editor-execute");
  const freshWorker = executeEditor.getByRole("radio", { name: "Open a new worker each round", exact: true });
  await freshWorker.check();
  const row = page.locator(".agent-intents__default-row").first();
  await row.getByRole("button", { name: "Model", exact: true }).click();
  const modelRow = page.locator(".agent-model-selection__row").filter({ hasText: "Model" }).first();
  await modelRow.focus();
  await page.keyboard.press("ArrowRight");
  await page.locator(".agent-model-selection__option").filter({ hasText: "DeepSeek V4.1 Flash 1017" }).first().click();
  await expect(page.locator(".agent-intents__default-anchor")).toContainText("DeepSeek V4.1 Flash 1017");
  await draftNode.click();
  await expect(preferDraft).toBeChecked();
  await expect(draftEditor.locator("#intent-prompt-draft")).toHaveValue("保留提示词");
  await page.locator(".agent-intents__node").filter({ hasText: "Execute" }).click();
  await expect(freshWorker).toBeChecked();
});

test("Observe uses the shared editor, persists the opt-in and leaves execute permissions alone", async ({ page }) => {
  await page.locator("#intent-tab-observe").click();
  const editor = page.locator("#intent-editor-observe");
  const enable = editor.getByRole("checkbox", { name: "Enable independent observation" });
  await expect(enable).not.toBeChecked();
  await enable.check();
  const inherit = editor.getByRole("checkbox", { name: "Use default" });
  await expect(inherit).toBeChecked();
  await inherit.uncheck();
  await expect(editor.locator(".intent-selection")).toBeVisible();
  await expect(editor.locator(".agent-permission-selection")).toHaveCount(0);
  await expect(editor.locator("input[type=password]")).toHaveCount(0);
  await editor.getByRole("combobox").first().click();
  await page.getByRole("option", { name: "Second Agent", exact: true }).click();
  await expect(editor.getByRole("button", { name: "Model", exact: true })).toBeVisible();
  await inherit.check();
  await editor.getByRole("textbox", { name: "Custom prompt" }).fill("Keep conflicting opinions.");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Unsaved", { exact: true })).toHaveCount(0);
  await expect(enable).toBeChecked();
  await expect(page.locator("#intent-prompt-observe")).toHaveValue("Keep conflicting opinions.");
  const saved = await page.evaluate(() => (window as any).calls.find((call: any) => call.command === "save_agent_intents"));
  expect(saved.args.configuration.intents.observe).toMatchObject({
    selection: null, observation: { independent: true, assist: true }, preferSubagents: false,
  });
});
