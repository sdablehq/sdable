import { beforeAll } from "vitest";
import type { Page } from "@playwright/test";
import { intentFixture } from "../../fixtures/data/intent";
import { test, type InstallScenarioPageIpc } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect } from "@playwright/test";
import { inject } from "vitest";

test.override("actionTimeout", 5_000);

const server = { url: inject("uiApplicationUrl") };
let url: string;
beforeAll(async () => {
  url = `${server.url}?scenario=evidence-long`;
});

test("Board header exposes only manual New Change and ordinary New Session stays neutral", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, (intents) => {
    localStorage.setItem("sdable.locale", "en-US");
    (window as any).commands = [];
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      (window as any).commands.push({ command, args });
      if (command === "get_agent_catalog") return {
        entries: { codex: { adapter: "codex", needsRefresh: false, models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null }, supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }], probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } },
        definitions: [], permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"] }, configurationTests: { codex: { state: "passed" } }, modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true },
      };
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [], preferredAgents: ["codex"] };
      if (command === "start_and_send_agent_message") return new Promise(() => {});
      return fallback(command, args);
    });
  }, intentFixture());
  await page.goto(url);
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await expect(page.getByRole("button", { name: "New session", exact: true })).toBeEnabled();
  const header = page.locator(".board-main__header-actions--changes");
  await expect(header.getByRole("button")).toHaveCount(1);
  const newChange = header.getByRole("button", { name: "New Change", exact: true });
  await expect(newChange).toBeVisible();
  await expect(newChange).toHaveAttribute("title", "New Change");
  await newChange.focus();
  await page.keyboard.press("Enter");
  const drawer = page.getByRole("region", { name: "New Change", exact: true });
  await expect(drawer).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
  const composer = page.locator(".assistant-composer textarea");
  const emptyPrompt = page.locator(".assistant-thread__empty h2");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toBeFocused();
  await expect(composer).toHaveValue("");
  await composer.fill("Discuss a possible change");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toBeFocused();
  await expect(composer).toHaveValue("");
  expect(await page.evaluate(() => (window as any).commands.filter(({ command }: any) => /^(start_agent_session|start_and_send_agent_message|send_agent_message|create_change)$/.test(command)))).toEqual([]);
  await page.getByRole("button", { name: "Principles", exact: true }).click();
  await page.getByRole("button", { name: "Create through Discussion", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Let's create a Principle.");
  await expect(composer).toHaveValue("");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toHaveValue("");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByRole("button", { name: "General", exact: true }).click();
  await page.getByRole("button", { name: "中文", exact: true }).click();
  await page.getByRole("button", { name: "看板", exact: true }).click();
  const localizedNewChange = page.locator(".board-main__header-actions--changes").getByRole("button", { name: "新建 Change", exact: true });
  await expect(localizedNewChange).toBeVisible();
  await expect(localizedNewChange).toHaveAttribute("title", "新建 Change");
  await page.getByRole("button", { name: "原则", exact: true }).click();
  await page.getByRole("button", { name: "通过讨论创建", exact: true }).click();
  await expect(emptyPrompt).toHaveText("让我们创建一个 Principle 吧。");
  await page.getByRole("button", { name: "看板", exact: true }).click();
  await page.getByRole("button", { name: "新建会话", exact: true }).click();
  await expect(emptyPrompt).toHaveText("从一个想法开始，共同拟定方案");
  await composer.fill("Only discuss this idea");
  await composer.press("Enter");
  await expect.poll(() => page.evaluate(() => (window as any).commands.filter(({ command }: any) => command === "start_and_send_agent_message").length)).toBe(1);
  expect(await page.evaluate(() => (window as any).commands.find(({ command }: any) => command === "start_and_send_agent_message").args)).toMatchObject({ sessionSpace: "changes", subject: null, contextChangeIds: [], trigger: "changesNewSession", content: "Only discuss this idea" });
});

async function loadCreationWorkspace(page: Page, installScenarioPageIpc: InstallScenarioPageIpc) {
  await installScenarioPageIpc(page, (intents) => {
    localStorage.setItem("sdable.locale", "en-US");
    (window as any).commands = [];
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback, invoke) => {
      (window as any).commands.push(command);
      if (command === "get_agent_catalog") return {
        entries: { codex: { adapter: "codex", needsRefresh: false, models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null }, supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }], probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } },
        definitions: [], permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"] }, configurationTests: { codex: { state: "passed" } }, modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true },
      };
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [], preferredAgents: ["codex"] };
      if (command === "list_project_principles") return [{ key: "principle:test", title: "Test principle", content: "fixture", application: "optional" }];
      if (command === "query_changes") {
        const projection = await invoke("get_change_projection", { projectId: args.projectId, changeId: "change:evidence-long" }) as any;
        const items = !args.query.stage || args.query.stage === "Draft" ? [{ change: projection.change, workRound: null }] : [];
        return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: "fixture:1" };
      }
      const result = await fallback(command, args);
      if (command === "get_change_projection") {
        const item = result as any;
        item.change.stage = "Draft"; item.change.title = "Existing draft";
        item.change.attemptId = null; item.attempt = null;
        item.capabilities.editDraft = { status: "allowed" };
      }
      return result;
    });
  }, intentFixture());
  await page.goto(url);
}

async function openCreationDraft(page: Page) {
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.getByRole("button", { name: "New Change", exact: true }).click();
  return page.getByRole("region", { name: "New Change", exact: true });
}

test.for(["Chat", "existing Change Detail"])("creation draft survives a visit to %s", async (workspace, { page, installScenarioPageIpc }) => {
  await loadCreationWorkspace(page, installScenarioPageIpc);
  const drawer = await openCreationDraft(page);
  const title = drawer.getByLabel("Title", { exact: true });
  const description = drawer.locator("textarea");
  const principle = drawer.getByLabel("Test principle", { exact: false });
  const context = drawer.getByRole("checkbox", { name: /Existing draft/ });
  const target = drawer.getByRole("combobox");
  const selectedRef = await target.inputValue();
  await title.fill("Preserved title");
  await description.fill("## Kept description");
  await principle.check();
  await context.check();

  if (workspace === "Chat") {
    await page.getByRole("button", { name: "New session", exact: true }).click();
  } else {
    await page.getByRole("button", { name: "Board", exact: true }).click();
    await page.getByText("Existing draft", { exact: true }).click();
    await expect(page.getByText("Change detail", { exact: true })).toBeVisible();
  }
  await expect(drawer).toBeHidden();
  await openCreationDraft(page);
  await expect(title).toHaveValue("Preserved title");
  await expect(description).toHaveValue("## Kept description");
  await expect(principle).toBeChecked();
  await expect(context).toBeChecked();
  await expect(target).toHaveValue(selectedRef);
});

test.for(["Cancel", "Specs"])("%s discards the creation draft without saving", async (action, { page, installScenarioPageIpc }) => {
  await loadCreationWorkspace(page, installScenarioPageIpc);
  const drawer = await openCreationDraft(page);
  const title = drawer.getByLabel("Title", { exact: true });
  await title.fill("Discard this draft");
  const owner = action === "Cancel" ? drawer : page;
  await owner.getByRole("button", { name: action, exact: true }).click();
  await openCreationDraft(page);
  await expect(title).toHaveValue("");
  expect(await page.evaluate(() => (window as any).commands.includes("create_change"))).toBe(false);
});

test("ordinary New session resets the previous unsent message", async ({ page, installScenarioPageIpc }) => {
  await loadCreationWorkspace(page, installScenarioPageIpc);
  const newSession = page.getByLabel("Discussion", { exact: true }).getByRole("button", { name: "New session", exact: true });
  await newSession.click();
  await page.locator(".assistant-composer textarea").fill("Unsent message");
  await newSession.click();
  await expect(page.locator(".assistant-composer textarea")).toHaveValue("");
});


test("project-wide list stays mounted under the real Change detail workspace", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, () => {
    localStorage.setItem("sdable.locale", "en-US");
  }, null);
  await page.goto(url);
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.getByRole("button", { name: "Expand list", exact: true }).click();
  const panel = page.locator(".project-change-list__panel");
  const row = panel.locator(".project-change-list__row").first();
  await expect(row).toBeVisible();
  const title = await row.locator(".project-change-list__title").innerText();
  await panel.getByRole("searchbox").fill(title);
  await expect(panel.locator(".project-change-list__rows")).toHaveAttribute("aria-busy", "false");
  await row.click();
  await expect(page.locator(".detail-workspace__header .workspace-entity-title")).toHaveText(title);
  await expect(panel).toBeHidden();
  await expect(panel.locator(".project-change-list__row")).toHaveCount(1);
  await page.locator(".detail-workspace__header .workspace-view-back").click();
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("searchbox")).toHaveValue(title);
  await expect(row.locator("button")).toBeFocused();
});
