import { beforeEach } from "vitest";
import { test, type InstallScenarioPageIpc } from "../../fixtures/tauri/scenario-page-ipc.ts";
import type { UiFixtures } from "../../fixtures/browser/ui-test.ts";
import { expect, type Page } from "@playwright/test";
import { intentFixture } from "../../fixtures/data/intent";
import { inject } from "vitest";

const changeId = "change:evidence-long";
const changeTitle = "Session binding target";
const server = { url: inject("uiApplicationUrl") };
test.override("actionTimeout", 5_000);
test.override("contextOptions", { viewport: { width: 1440, height: 1000 } });

beforeEach<UiFixtures & { installScenarioPageIpc: InstallScenarioPageIpc }>(async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, ({ intents, changeTitle }) => {
    localStorage.setItem("sdable.locale", "en-US");
    const state = window as any;
    state.calls = [];
    state.sessions = [];
    state.failAdmission = false;
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      const projection = async () => {
        const result = structuredClone(await fallback("query_changes", { projectId: "project:evidence-long", query: { activeOnly: true, limit: 50 } })) as any;
        result.items[0].change.title = changeTitle;
        result.items[0].change.contextChangeIds = ["change:context"];
        result.sessions = state.sessions.map((session: any) => ({ session, eventCount: 1, unreadCount: 0, activeTurn: false }));
        return result;
      };
      const transcript = (sessionId: string) => ({
        hasMore: false, beforeCursor: null, historySnapshotGeneration: 1, history: { kind: "loaded" },
        governanceEvents: [], governanceReadThroughSequence: null,
        messages: [{ eventId: `user:${sessionId}`, sequence: 1, kind: "userMessage", source: "human", content: "Check binding", parts: [] }],
      });
      state.calls.push({ command, args: structuredClone(args) });
      if (command === "get_agent_catalog") return {
        entries: { codex: { adapter: "codex", needsRefresh: false, models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null }, supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }], probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } },
        definitions: [], permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"] }, configurationTests: { codex: { state: "passed" } }, modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true },
      };
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [], preferredAgents: ["codex"] };
      if (command === "query_changes") {
        const result = await projection();
        const items = result.items.filter((item: any) => !args.query.stage || item.change.stage === args.query.stage);
        return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: "fixture:binding" };
      }
      if (command === "get_change_projection") {
        const result = structuredClone(await fallback(command, { projectId: "project:evidence-long", changeId: "change:evidence-long" })) as any;
        result.change.id = args.changeId;
        result.change.title = args.changeId === "change:evidence-long" ? changeTitle : "Context Change";
        result.change.contextChangeIds = args.changeId === "change:evidence-long" ? ["change:context"] : [];
        return result;
      }
      if (command === "start_and_send_agent_message") {
        if (state.failAdmission) { state.failAdmission = false; return { kind: "notAdmitted", reason: "applicationClosing" }; }
        const session = { id: "session:binding", projectId: args.projectId, sessionSpace: args.sessionSpace, subject: args.subject, contextChangeIds: args.contextChangeIds, trigger: args.trigger, createdStage: args.subject ? "Running" : null, adapter: "codex", model: "model", status: "connected", title: args.content, revision: 1, lastError: null, providerSessionId: "fixture", providerWorkspace: null };
        state.sessions = [session];
        return { session, turn: { id: args.turnId, sessionId: session.id, phase: "terminal", status: "completed", outcome: "completed", startedAtMs: Date.now(), finishedAtMs: Date.now(), actionExecutionId: null, error: null, revision: 1 }, eventCount: 1, transcript: transcript(session.id) };
      }
      if (command === "list_agent_sessions") return state.sessions;
      if (["list_agent_turns", "list_action_executions", "get_startup_diagnostics"].includes(command)) return [];
      if (command === "list_agent_events") return transcript(args.sessionId);
      if (command === "mark_agent_session_read") return state.sessions.find((session: any) => session.id === args.sessionId);
      if (command === "get_agent_interaction") return null;
      if (command === "get_project_execution_readiness") return {};
      if (command === "get_preview_runtime_status") return { services: [], hasStartTargets: false, configurationChanged: false, operating: false, execution: null };
      return fallback(command, args);
    });
  }, { intents: intentFixture(), changeTitle });
  await page.goto(`${server.url}?scenario=evidence-long`);
  await page.getByRole("button", { name: "Board", exact: true }).click();
});

async function dragToChange(page: Page) {
  const source = page.locator(".chat-rail-new-session");
  const target = page.locator(`[data-session-drop-change-id="${changeId}"]`).first();
  await expect(target).toBeVisible();
  const start = await source.boundingBox();
  const end = await target.boundingBox();
  expect(start).not.toBeNull();
  expect(end).not.toBeNull();
  await page.mouse.move(start!.x + start!.width / 2, start!.y + start!.height / 2);
  await page.mouse.down();
  await page.mouse.move(end!.x + end!.width / 2, end!.y + 20, { steps: 15 });
  await page.mouse.up();
  await expect(page.locator(".chat-workspace--change")).toBeVisible();
  await expect(page.locator(".assistant-thread__empty")).toContainText(changeTitle);
}

async function submissions(page: Page) {
  return page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "start_and_send_agent_message").map((call: any) => call.args));
}

async function sendMessage(page: Page) {
  const composer = page.locator(".assistant-composer textarea");
  await composer.fill("Check binding");
  await composer.press("Enter");
}

test("dragged Draft displays and submits the same Change binding", async ({ page }) => {
  await dragToChange(page);
  expect(await submissions(page)).toEqual([]);
  await sendMessage(page);
  await expect.poll(async () => (await submissions(page)).length).toBe(1);
  expect((await submissions(page))[0]).toMatchObject({ sessionSpace: "changes", subject: { kind: "change", changeId }, contextChangeIds: ["change:context"], trigger: "changeNewSession" });
});

test("admission failure preserves the displayed binding and draft for retry", async ({ page }) => {
  await dragToChange(page);
  await page.evaluate(() => { (window as any).failAdmission = true; });
  await sendMessage(page);
  await expect(page.locator(".assistant-composer textarea")).toHaveValue("Check binding");
  await expect(page.locator(".chat-workspace--change")).toBeVisible();
  await page.locator(".assistant-composer textarea").press("Enter");
  await expect.poll(async () => (await submissions(page)).length).toBe(2);
  for (const request of await submissions(page)) expect(request).toMatchObject({ subject: { kind: "change", changeId }, contextChangeIds: ["change:context"], trigger: "changeNewSession" });
});

for (const activation of ["pointer", "Enter", "Space"] as const) test(`independent ${activation} after dragging opens and submits an unbound Draft`, async ({ page }) => {
  await dragToChange(page);
  const entry = page.locator(".chat-rail-new-session");
  if (activation === "pointer") await entry.click();
  else await entry.press(activation);
  await expect(page.locator(".chat-workspace--global")).toBeVisible();
  await expect(page.locator(".assistant-thread__empty")).not.toContainText(changeTitle);
  expect(await submissions(page)).toEqual([]);
  await sendMessage(page);
  await expect.poll(async () => (await submissions(page)).length).toBe(1);
  expect((await submissions(page))[0]).toMatchObject({ sessionSpace: "changes", subject: null, contextChangeIds: [], trigger: "changesNewSession" });
});

test("the click derived from a drag cannot replace the displayed Draft binding", async ({ page }) => {
  await page.locator(".chat-rail-new-session").evaluate((button) => {
    button.addEventListener("click", (event) => {
      event.stopImmediatePropagation();
      const detail = (event as MouseEvent).detail;
      (window as any).releaseDragClick = () => button.dispatchEvent(new MouseEvent("click", { bubbles: true, detail }));
    }, { capture: true, once: true });
  });
  await dragToChange(page);
  await page.evaluate(() => (window as any).releaseDragClick());
  await expect(page.locator(".chat-workspace--change")).toBeVisible();
  await expect(page.locator(".assistant-thread__empty")).toContainText(changeTitle);
  await sendMessage(page);
  await expect.poll(async () => (await submissions(page)).length).toBe(1);
  expect((await submissions(page))[0]).toMatchObject({ subject: { kind: "change", changeId }, trigger: "changeNewSession" });
});

test("dropping outside a Change creates nothing and the next click still works", async ({ page }) => {
  const entry = page.locator(".chat-rail-new-session");
  const start = await entry.boundingBox();
  await page.mouse.move(start!.x + start!.width / 2, start!.y + start!.height / 2);
  await page.mouse.down();
  await page.mouse.move(800, 600, { steps: 15 });
  await page.mouse.up();
  await expect(page.locator(".chat-workspace")).toHaveCount(0);
  expect(await submissions(page)).toEqual([]);
  await entry.click();
  await expect(page.locator(".chat-workspace--global")).toBeVisible();
});
