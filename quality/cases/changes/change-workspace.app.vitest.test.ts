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

async function checkCreationHint(page: Page, name: string) {
  const button = page.locator(".board-column--draft .board-column__header").getByRole("button", { name, exact: true });
  await button.focus();
  await page.keyboard.press("Shift+Tab");
  await expect(button).not.toBeFocused();
  await page.keyboard.press("Tab");
  await expect(button).toBeFocused();
  const hint = page.getByRole("tooltip").filter({ hasText: name });
  await expect(hint).toBeVisible();
  await page.keyboard.press("Shift+Tab");
  await expect(hint).toBeHidden();
  await button.hover();
  await expect(hint).toBeVisible();
}

test("Draft header owns the only manual New Change, Vision preserves the draft and ordinary New Session stays neutral", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, (intents) => {
    localStorage.setItem("sdable.locale", "en-US");
    (window as any).commands = [];
    let reads = 0;
    Object.defineProperty(navigator, "clipboard", { value: {
      writeText: async (text: string) => { (window as any).copied = text; },
    } });
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      (window as any).commands.push({ command, args });
      if (command === "get_change_projection") {
        if (args.changeId === "change:linked") return {
          change: { projectId: args.projectId, id: args.changeId, title: "Linked context", description: "", stage: "Draft", revision: 1 },
        };
        const projection = await fallback(command, args) as { change: { contextChangeIds: string[] } };
        return { ...projection, change: { ...projection.change, contextChangeIds: ["change:linked"] } };
      }
      if (command === "read_project_vision") return {
        path: "/preview/evidence-long/VISION.md",
        content: ++reads === 1 ? "# Direction\n\n[Plan](./plan.md)  \n" : "# Revised",
      };
      if (command === "open_local_document") return null;
      if (command === "read_empty_initiatives" || command === "get_change_summary_sync_revisions") return [];
      if (command === "query_change_counts") return Promise.all(args.queries.map(async (query: unknown) => {
        const { matchedCount, totalCount } = await fallback("query_changes", { projectId: args.projectId, query }) as { matchedCount: number; totalCount: number };
        return { matchedCount, totalCount, hasStoppableChanges: false };
      }));
      if (command === "get_agent_catalog") return {
        entries: { codex: { adapter: "codex", needsRefresh: false, models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null }, supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }], probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } },
        definitions: [], permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"] }, configurationTests: { codex: { state: "passed" } }, modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true },
      };
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [] };
      if (command === "start_and_send_agent_message") return new Promise(() => {});
      return fallback(command, args);
    });
  }, intentFixture());
  await page.goto(url);
  const composer = page.locator(".assistant-composer textarea");
  await page.getByRole("tab", { name: "Definition", exact: true }).click();
  await expect(page.getByText("Linked context", { exact: true })).toBeVisible();
  await page.locator(".detail-workspace__footer").getByRole("button", { name: "New session", exact: true }).click();
  await expect(page.getByRole("region", { name: "Chat", exact: true })).toContainText("Evidence 与 Requirement 关系展示");
  await composer.fill("Subject draft");
  await page.locator(".desk-create .chat-rail-new-session").click();
  await expect(composer).toBeFocused();
  await expect(composer).toHaveValue("");
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "Board", exact: true }).click();
  const pageHeader = page.locator(".workspace-page-header:visible");
  const checkTitle = async (name: string) => {
    await expect(pageHeader.locator("h1")).toHaveText(name);
    await expect(page.getByRole("heading", { name, exact: true })).toHaveCount(1);
  };
  await checkTitle("Board");
  await expect(page.getByRole("button", { name: "New session", exact: true })).toBeEnabled();
  const header = page.locator(".board-column--draft .board-column__header");
  await expect(pageHeader.locator(".board-time-filter__trigger")).toBeVisible();
  await expect(pageHeader.getByRole("button", { name: "New Change" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "New Change", exact: true })).toHaveCount(1);
  const newChange = header.getByRole("button", { name: "New Change", exact: true });
  await expect(newChange).toBeVisible();
  await checkCreationHint(page, "New Change");
  await newChange.focus();
  await page.keyboard.press("Enter");
  const drawer = page.getByRole("region", { name: "New Change", exact: true });
  await expect(drawer).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
  const emptyPrompt = page.locator(".assistant-thread__empty h2");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toBeFocused();
  await expect(composer).toHaveValue("");
  const draft = "Discuss a possible change\n".repeat(35);
  await composer.fill(draft);
  const position = await composer.evaluate(input => { input.scrollTop = 100; return input.scrollTop; });
  expect(position).toBeGreaterThan(0);
  await verifyVisionFromDraft(page);
  await expect(composer).toHaveValue(draft);
  expect(await composer.evaluate(input => input.scrollTop)).toBe(position);
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toBeFocused();
  await expect(composer).toHaveValue("");
  expect(await page.evaluate(() => (window as any).commands.filter(({ command }: any) => /^(start_agent_session|start_and_send_agent_message|send_agent_message|create_change)$/.test(command)))).toEqual([]);
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "Cancelled", exact: true }).click();
  await checkTitle("Cancelled");
  const count = pageHeader.locator(".board-main__count");
  await expect(count).toHaveText("0 / 0");
  await expect(pageHeader.getByRole("button")).toHaveCount(0);
  await page.locator('[data-section="book"]').press("ArrowRight");
  await page.getByRole("button", { name: "Specs", exact: true }).click();
  await checkTitle("Specs");
  await expect(count).toHaveText("0");
  await expect(pageHeader.getByRole("button")).toHaveCount(1);
  await page.locator(".workspace-page-header").getByRole("button", { name: "Propose New Spec" }).click();
  await expect(drawer.getByLabel("Title", { exact: true })).toHaveValue("Propose New Spec");
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
  await page.locator('[data-section="book"]').press("ArrowRight");
  await page.getByRole("button", { name: "Principles", exact: true }).click();
  await checkTitle("Principles");
  await expect(count).toHaveText("0");
  await expect(pageHeader.getByRole("button")).toHaveCount(3);
  const direct = page.getByRole("button", { name: "New Principle", exact: true });
  const discuss = page.getByRole("button", { name: "Create through Discussion", exact: true });
  await expect(direct.locator("svg")).toBeVisible();
  await expect(discuss).toBeEnabled();
  const icons = await Promise.all([direct, discuss, page.locator(".desk-create .chat-rail-new-session")].map(button => button.locator("svg").innerHTML()));
  expect(new Set(icons).size).toBe(3);
  await direct.click();
  const editor = page.getByRole("dialog", { name: "New Principle" });
  await expect(editor.getByLabel("Principle title")).toBeVisible();
  await expect(direct).toBeDisabled();
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(direct).toBeEnabled();
  await expect(page.locator(".error-notification")).toHaveCount(0);
  await page.getByRole("button", { name: "Create through Discussion", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Let's create a Principle.");
  await expect(composer).toHaveValue("");
  await page.getByRole("button", { name: "New session", exact: true }).click();
  await expect(emptyPrompt).toHaveText("Share an idea and we’ll shape it into a plan together.");
  await expect(composer).toHaveValue("");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await checkTitle("Settings");
  await page.getByRole("button", { name: "General", exact: true }).click();
  await page.getByRole("button", { name: "中文", exact: true }).click();
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "看板", exact: true }).click();
  const localizedNewChange = page.locator(".board-column--draft .board-column__header").getByRole("button", { name: "新建变更", exact: true });
  await expect(localizedNewChange).toBeVisible();
  await checkCreationHint(page, "新建变更");
  await localizedNewChange.click();
  await expect(page.getByRole("region", { name: "新建变更", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.locator('[data-section="book"]').press("ArrowRight");
  await page.getByRole("button", { name: "原则", exact: true }).click();
  await page.getByRole("button", { name: "通过讨论创建", exact: true }).click();
  await expect(emptyPrompt).toHaveText("让我们创建一个 Principle 吧。");
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "看板", exact: true }).click();
  await page.getByRole("button", { name: "新建会话", exact: true }).click();
  await expect(emptyPrompt).toHaveText("从一个想法开始，共同拟定方案");
  await composer.fill("Only discuss this idea");
  expect(await page.evaluate(() => (window as any).commands.filter(({ command }: any) => /^(start_agent_session|start_and_send_agent_message|send_agent_message|create_change)$/.test(command)))).toEqual([]);
  await composer.press("Enter");
  await expect.poll(() => page.evaluate(() => (window as any).commands.filter(({ command }: any) => command === "start_and_send_agent_message").length)).toBe(1);
  expect(await page.evaluate(() => (window as any).commands.find(({ command }: any) => command === "start_and_send_agent_message").args)).toMatchObject({ sessionSpace: "changes", subject: null, contextChangeIds: [], trigger: "changesNewSession", content: "Only discuss this idea" });
});

async function verifyVisionFromDraft(page: Page) {
  await page.locator('[data-section="book"]').press("ArrowRight");
  const behavior = page.locator(".desk-level");
  const entry = behavior.getByRole("button", {name: "Vision"});
  await expect(behavior.getByRole("button")).toHaveText(["Vision", "Principles", "Specs", "Guides"]);
  await expect(entry).toBeFocused();
  await entry.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Vision" });
  await expect(dialog.getByRole("heading", { name: "Direction" })).toBeVisible();
  await dialog.getByRole("button", { name: "Copy original" }).click();
  await expect.poll(() => page.evaluate(() => (window as any).copied)).toBe("# Direction\n\n[Plan](./plan.md)  \n");
  await dialog.getByRole("button", { name: "Open plan.md with the default app" }).click();
  await dialog.getByRole("button", { name: "Open with default app", exact: true }).click();
  expect(await page.evaluate(() => (window as any).commands.filter(({ command }: any) => command === "open_local_document"))).toEqual([
    { command: "open_local_document", args: { target: "./plan.md", source: { kind: "document", path: "/preview/evidence-long/VISION.md" } } },
    { command: "open_local_document", args: { target: "/preview/evidence-long/VISION.md", source: null } },
  ]);
  await page.keyboard.press("Escape");
  await expect(entry).toBeFocused();
  await entry.click();
  await expect(dialog.getByRole("heading", { name: "Revised" })).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(page.locator('.desk-rail [data-section="ship"]')).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("region", { name: "Chat", exact: true })).toBeVisible();
}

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
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [] };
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
  await page.locator('[data-section="ship"]').press("ArrowRight");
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
  await drawer.locator("summary").filter({ hasText: "Principles" }).click();
  await drawer.locator("summary").filter({ hasText: "Related Changes" }).click();
  await principle.check();
  await context.check();

  if (workspace === "Chat") {
    await page.getByRole("button", { name: "New session", exact: true }).click();
  } else {
    await page.locator('[data-section="ship"]').press("ArrowRight");
    await page.getByRole("button", { name: "Board", exact: true }).click();
    await page.getByText("Existing draft", { exact: true }).click();
    await expect(page.getByText("Change detail", { exact: true })).toBeVisible();
  }
  await expect(drawer).toBeHidden();
  await openCreationDraft(page);
  await expect(title).toHaveValue("Preserved title");
  await expect(description).toHaveValue("## Kept description");
  await drawer.locator("summary").filter({ hasText: "Principles" }).click();
  await drawer.locator("summary").filter({ hasText: "Related Changes" }).click();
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
  if (action === "Specs") await page.locator('[data-section="book"]').press("ArrowRight");
  await owner.getByRole("button", { name: action, exact: true }).click();
  await openCreationDraft(page);
  await expect(title).toHaveValue("");
  expect(await page.evaluate(() => (window as any).commands.includes("create_change"))).toBe(false);
});

test("ordinary New session resets the previous unsent message", async ({ page, installScenarioPageIpc }) => {
  await loadCreationWorkspace(page, installScenarioPageIpc);
  const newSession = page.locator(".desk-create").getByRole("button", { name: "New session", exact: true });
  await newSession.click();
  await expect(page.locator(".assistant-composer textarea")).toBeFocused();
  await page.locator(".assistant-composer textarea").fill("Unsent message");
  await newSession.click();
  await expect(page.locator(".assistant-composer textarea")).toHaveValue("");
});


test("project-wide list restores the filtered row and focus after returning from Change detail", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, () => {
    localStorage.setItem("sdable.locale", "en-US");
  }, null);
  await page.goto(url);
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.getByRole("button", { name: "All changes", exact: true }).click();
  const panel = page.locator(".project-change-list__panel");
  const row = panel.locator(".project-change-list__row").first();
  await expect(row).toBeVisible();
  const title = await row.locator(".project-change-list__title").innerText();
  await panel.getByRole("searchbox").fill(title);
  await expect(panel.locator(".project-change-list__rows")).toHaveAttribute("aria-busy", "false");
  await row.click();
  await expect(page.locator(".detail-workspace__header .workspace-entity-title")).toHaveText(title);
  await expect(panel).toHaveCount(0);
  await page.locator(".detail-workspace__header .workspace-view-back").click();
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("searchbox")).toHaveValue(title);
  await expect(panel.locator(".project-change-list__row")).toHaveCount(1);
  await expect(row.locator("button")).toHaveText(title);
  await expect(row.locator("button")).toBeFocused();
});
