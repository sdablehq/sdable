import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(
    browserFixtureConfig(new URL("./fixtures/project-opening/entry.tsx", import.meta.url)),
  );
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
const fixture = (page: import("@playwright/test").Page, operation: string, ...args: unknown[]) => page.evaluate(
  ([name, values]) => (window as any).fixture[name](...values), [operation, args] as const,
);
type FixtureCall = { command: string; args: Record<string, unknown> };
const calls = (page: import("@playwright/test").Page, command: string) => page.evaluate(
  (name) => (window as unknown as { fixture: { calls: FixtureCall[] } }).fixture.calls.filter(call => call.command === name), command,
);
async function showConversations(page: import("@playwright/test").Page) {
  const trigger = page.locator("[data-conversations-trigger]");
  if (await trigger.getAttribute("aria-expanded") !== "true") await trigger.click();
  await expect(page.locator(".desk-drawer")).toBeVisible();
}
async function closeConversations(page: import("@playwright/test").Page) {
  await page.keyboard.press("Escape");
  await expect(page.locator(".desk-drawer")).toBeHidden();
}
async function inspectHandbook(page: import("@playwright/test").Page) {
  // Preview the section without entering its default Principles page.
  await page.getByRole("button", { name: "手册", exact: true }).press("ArrowRight");
}
test("全局讨论冷启显示根错误，已结束子会话可展开并只读打开", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url + "?global-child");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await showConversations(page);
  const group = page.locator(".chat-change-group--project");
  await expect(group.getByText("Session fact A")).toBeVisible();
  await expect(group.locator(".global-work-item__attention")).toBeVisible();
  await group.locator(".subagent-rail-group__toggle").click();
  const child = group.getByRole("button", { name: /核对已完成的清单/ });
  await expect(child).toBeVisible();
  expect(await calls(page, "get_session_navigation_projection")).toHaveLength(0);
  expect(await calls(page, "list_agent_turns")).toHaveLength(0);
  expect(await calls(page, "list_agent_events")).toHaveLength(0);
  await child.click();
  await showConversations(page);
  await expect(child).toHaveAttribute("aria-current", "page");
  await expect(page.locator(".subagent-detail__meta [role=status]")).toHaveText("已完成");
  await expect(page.locator(".subagent-detail__thread")).toContainText("清单已核对完毕。");
  await expect(page.locator(".subagent-conversation-switch :is(textarea, [contenteditable=true]):visible")).toHaveCount(0);
});
const navigationCommand = "get_session_navigation_projection";
const childId = "finished:A";
async function openChildWithPendingNavigation(page: import("@playwright/test").Page) {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url + "?global-child");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await showConversations(page);
  const group = page.locator(".chat-change-group--project");
  const root = group.getByRole("button", { name: /Session fact A/ });
  const reminder = root.locator(".global-work-item__completion-pending");
  await expect(root).toBeVisible();
  await fixture(page, "completeParent");
  await expect(reminder).toBeVisible();
  await group.locator(".subagent-rail-group__toggle").click();
  const child = group.getByRole("button", { name: /核对已完成的清单/ });
  await fixture(page, "hold", navigationCommand, childId);
  await child.evaluate(button => {
    const frames = { count: 0, rootCurrent: 0, rootText: 0, composer: 0, lostReminder: 0 };
    let id = 0;
    const sample = () => {
      frames.count++;
      const root = document.querySelector(".subagent-rail-group__parent .global-work-item");
      if (root?.getAttribute("aria-current") === "page") frames.rootCurrent++;
      if (!root?.querySelector(".global-work-item__completion-pending")) frames.lostReminder++;
      if (document.body.innerText.includes("父会话独有正文")) frames.rootText++;
      if (document.querySelector(".assistant-composer")?.getClientRects().length) frames.composer++;
      id = requestAnimationFrame(sample);
    };
    button.addEventListener("click", () => { id = requestAnimationFrame(sample); }, { once: true });
    Object.assign((window as any).fixture, { frames(stop: boolean) {
      if (stop) cancelAnimationFrame(id);
      return frames;
    } });
  });
  await child.click();
  await expect.poll(() => fixture(page, "pending", navigationCommand, childId)).toBe(1);
  await expect.poll(() => fixture(page, "navigationResults")).toEqual(["session:A"]);
  await expect.poll(async () => (await fixture(page, "frames")).count).toBeGreaterThan(3);
  const expectOnlyChild = async (stop = false) => {
    const frames = await fixture(page, "frames", stop);
    if (stop) console.log("子会话逐帧检查", frames, "导航返回", await fixture(page, "navigationResults"));
    expect(frames).toMatchObject({ rootCurrent: 0, rootText: 0, composer: 0, lostReminder: 0 });
  await showConversations(page);
    await expect(child).toHaveAttribute("aria-current", "page");
    await expect(reminder).toBeVisible();
    await expect(page.locator(".subagent-detail__thread")).toContainText("清单已核对完毕。");
    await expect(page.locator(".assistant-composer:visible")).toHaveCount(0);
    await expect(page.getByText("父会话独有正文")).not.toBeVisible();
  };
  await expectOnlyChild();
  return { root, reminder, expectOnlyChild };
}

test("冷启子项导航失败后原位重试，逐帧保留父提醒，显式返回根才显示输入", async ({ page }) => {
  const { root, reminder, expectOnlyChild } = await openChildWithPendingNavigation(page);
  await fixture(page, "fail", navigationCommand, childId, "子项视图读取失败");
  await fixture(page, "release", navigationCommand, childId);
  await closeConversations(page);
  const retry = page.getByRole("button", { name: "重试读取会话视图" });
  await expect(retry).toBeVisible();
  await expectOnlyChild();
  await fixture(page, "clearFailure", navigationCommand, childId);
  await fixture(page, "hold", navigationCommand, childId);
  await closeConversations(page);
  await retry.click();
  await expect.poll(() => fixture(page, "pending", navigationCommand, childId)).toBe(1);
  await expect(retry).toBeDisabled();
  await expectOnlyChild();
  await fixture(page, "release", navigationCommand, childId);
  await expect.poll(() => fixture(page, "navigationResults")).toEqual(["session:A", childId]);
  await expect(retry).toHaveCount(0);
  expect((await calls(page, navigationCommand)).filter(call => call.args.sessionId === childId)).toHaveLength(2);
  expect((await calls(page, "list_agent_events")).map(call => call.args.sessionId)).not.toContain("session:A");
  for (const command of ["mark_agent_session_read", "send_agent_message", "start_and_send_agent_message"]) {
    expect(await calls(page, command)).toHaveLength(0);
  }
  await expectOnlyChild(true);
  await root.click();
  await showConversations(page);
  await expect(root).toHaveAttribute("aria-current", "page");
  await expect(reminder).toHaveCount(0);
  await expect(page.getByText("父会话独有正文")).toBeVisible();
  const input = page.locator(".assistant-composer :is(textarea, [contenteditable=true]):visible").first();
  await closeConversations(page);
  await expect(input).toBeEditable();
  await input.fill("父会话草稿");
  await expect(page.locator(".assistant-composer__send")).toBeEnabled();
});

test("冷启子项导航在切页后迟到，不改页面、连接或父完成提醒", async ({ page }) => {
  const { root, reminder, expectOnlyChild } = await openChildWithPendingNavigation(page);
  await expectOnlyChild(true);
  await closeConversations(page);
  await inspectHandbook(page);
  await page.getByRole("button", { name: "原则", exact: true }).click();
  const heading = page.getByRole("heading", { name: "原则", exact: true });
  await expect(heading).toBeVisible();
  await fixture(page, "release", navigationCommand, childId);
  await expect.poll(() => fixture(page, "navigationResults")).toEqual(["session:A", childId]);
  await expect(heading).toBeVisible();
  await expect(page.locator(".subagent-conversation-switch:visible")).toHaveCount(0);
  await page.getByRole("button", { name: "交付", exact: true }).click();
  await page.getByRole("button", { name: "看板", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await showConversations(page);
  await expect(root).toBeVisible();
  await expect(reminder).toBeVisible();
  await expect(page.locator(".global-work-item[aria-current=page]")).toHaveCount(0);
});
test("Board and Session Rail complete independently after opening", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  expect(await calls(page, "query_changes")).toHaveLength(0);
  await fixture(page, "publish", "B", "blocked", "Verify", 2, false);
  await fixture(page, "hold", "get_session_rail_changes", "A");
  await fixture(page, "hold", "get_project_session_page", "A");
  await fixture(page, "hold", "query_changes", "A");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect.poll(() => calls(page, "query_changes").then(items => items.length)).toBeGreaterThan(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await fixture(page, "release", "query_changes", "A");
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await showConversations(page);
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toHaveCount(0);
  const railRequests = await calls(page, "get_session_rail_changes");
  expect(railRequests).toHaveLength(1);
  expect(railRequests[0]?.args).toMatchObject({ projectId: "A", cursor: null });
  await fixture(page, "release", "get_session_rail_changes", "A");
  await fixture(page, "release", "get_project_session_page", "A");
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toBeVisible();
  const boardRequests = await calls(page, "query_changes");
  expect(boardRequests.every(call => call.args.projectId === "A" && call.args.deferCounts === true)).toBe(true);
  expect(boardRequests.every(call => (call.args.query as { stage?: string }).stage && !(call.args.query as { cursor?: string }).cursor)).toBe(true);
  expect(boardRequests.length).toBeLessThanOrEqual(4);
  expect(await calls(page, "inspect_project_openspec")).toHaveLength(0);
  expect(await calls(page, "list_project_principles")).toHaveLength(0);
  expect(await calls(page, "get_global_session_projection")).toHaveLength(0);
});
test("governance navigation reads only its own catalog", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  expect(await calls(page, "inspect_project_openspec")).toHaveLength(0);
  expect(await calls(page, "list_project_principles")).toHaveLength(0);

  await fixture(page, "hold", "inspect_project_openspec", "A");
  await inspectHandbook(page);
  await page.getByRole("button", { name: "规范", exact: true }).click();
  await expect.poll(() => fixture(page, "pending", "inspect_project_openspec", "A")).toBe(1);
  expect(await calls(page, "list_project_principles")).toHaveLength(0);

  await page.getByRole("button", { name: "原则", exact: true }).click();
  await expect.poll(() => calls(page, "list_project_principles")).toEqual([{ command: "list_project_principles", args: { projectId: "A" } }]);
  await expect(page.getByRole("heading", { name: "原则", exact: true })).toBeVisible();
  expect(await calls(page, "inspect_project_openspec")).toHaveLength(1);
  await fixture(page, "release", "inspect_project_openspec", "A");
  await expect(page.getByRole("heading", { name: "原则", exact: true })).toBeVisible();
  expect(await calls(page, "list_project_principles")).toHaveLength(1);
});
test("Specs navigation lists directories without projection and reads the selected file on demand", async ({ page }) => {
  const approval = "payments/refunds/approval";
  const other = "orders/refunds/approval";
  for (const keys of [["billing", "release"], [approval], ["payments", approval, other]]) {
    await page.goto(url);
    await page.getByRole("button", { name: "Project A", exact: true }).click();
    await fixture(page, "specCatalog", keys);
    await inspectHandbook(page);
    const enter = page.getByRole("button", { name: "规范", exact: true });
    await enter.click();
    await expect.poll(() => calls(page, "inspect_project_openspec").then(items => items.length)).toBe(1);
    expect(await calls(page, "read_project_openspec_document")).toHaveLength(0);
    for (const key of keys) {
      const readsBeforeExpand = await calls(page, "read_project_openspec_document");
      const segments = key.split("/");
      for (let depth = 1; depth < segments.length; depth++) {
        const prefix = segments.slice(0, depth).join("/");
        const directory = page.getByRole("button", { name: `${prefix} 的子目录`, exact: true });
        if (await directory.getAttribute("aria-expanded") !== "true") await directory.press("Enter");
      }
      expect(await calls(page, "read_project_openspec_document")).toHaveLength(readsBeforeExpand.length);
      const file = page.locator(`article[data-session-drop-behavior-key="${key}/spec"]`);
      await file.locator(".spec-card__toggle").press("Enter");
      if (key === "payments" && keys.includes(approval)) {
        const children = file.getByRole("button", { name: "payments 的子目录" });
        await expect(children).toHaveAttribute("aria-expanded", "false");
        await children.press("Space");
        await expect(page.getByRole("button", { name: "payments/refunds 的子目录" })).toBeVisible();
      }
      await expect.poll(() => calls(page, "read_project_openspec_document")).toHaveLength(readsBeforeExpand.length + 1);
      expect((await calls(page, "read_project_openspec_document")).at(-1)).toEqual({
        command: "read_project_openspec_document", args: { projectId: "A", key: key + "/spec" },
      });
      await file.locator(".spec-requirement__toggle").press("Enter");
      await file.locator(".spec-scenario__toggle").press("Space");
      await expect(file.locator(".spec-scenario__content")).toHaveText("A:" + key);
      expect(await calls(page, "read_project_openspec_document")).toHaveLength(readsBeforeExpand.length + 1);
      await file.getByRole("button", { name: "提议修改", exact: true }).click();
      await expect.poll(() => fixture(page, "proposedSpecs")).toEqual([key + "/spec"]);
      await inspectHandbook(page);
      await enter.click();
    }
  }
});

test("Specs file read failure stays on that file and retries without touching others", async ({ page }) => {
  const target = "payments/refunds/approval";
  const other = "orders/refunds/approval";
  await page.goto(url);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await fixture(page, "specCatalog", [target, other]);
  await inspectHandbook(page);
  await page.getByRole("button", { name: "规范", exact: true }).click();
  for (const prefix of ["payments", "payments/refunds", "orders", "orders/refunds"]) {
    await page.getByRole("button", { name: `${prefix} 的子目录`, exact: true }).press("Enter");
  }
  await fixture(page, "fail", "read_project_openspec_document", "A:" + target + "/spec", "Spec projection failed");
  const failed = page.locator(`article[data-session-drop-behavior-key="${target}/spec"]`);
  await failed.locator(".spec-card__toggle").press("Enter");
  await expect(failed.getByRole("button", { name: "重试", exact: true })).toBeVisible();
  await expect(failed.locator(".spec-requirement__toggle")).toHaveCount(0);

  const readable = page.locator(`article[data-session-drop-behavior-key="${other}/spec"]`);
  await readable.locator(".spec-card__toggle").press("Enter");
  await readable.locator(".spec-requirement__toggle").press("Enter");
  await readable.locator(".spec-scenario__toggle").press("Space");
  await expect(readable.locator(".spec-scenario__content")).toHaveText("A:" + other);

  await fixture(page, "clearFailure", "read_project_openspec_document", "A:" + target + "/spec");
  await failed.getByRole("button", { name: "重试", exact: true }).click();
  await failed.locator(".spec-requirement__toggle").press("Enter");
  await failed.locator(".spec-scenario__toggle").press("Space");
  await expect(failed.locator(".spec-scenario__content")).toHaveText("A:" + target);
});

test("Specs read results and failures stay with the originating project", async ({ page }) => {
  const key = "billing";
  await page.goto(url);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await fixture(page, "specCatalog", [key], "A");
  await fixture(page, "specCatalog", [key], "B");
  await inspectHandbook(page);
  await page.getByRole("button", { name: "规范", exact: true }).click();
  await fixture(page, "hold", "read_project_openspec_document", "A:" + key + "/spec");
  const file = page.locator(`article[data-session-drop-behavior-key="${key}/spec"]`);
  await file.locator(".spec-card__toggle").press("Enter");
  await expect.poll(() => fixture(page, "pending", "read_project_openspec_document", "A:" + key + "/spec")).toBe(1);

  await fixture(page, "selectProject", "B");
  await inspectHandbook(page);
  await page.getByRole("button", { name: "规范", exact: true }).click();
  const other = page.locator(`article[data-session-drop-behavior-key="${key}/spec"]`);
  await other.locator(".spec-card__toggle").press("Enter");
  await other.locator(".spec-requirement__toggle").press("Enter");
  await other.locator(".spec-scenario__toggle").press("Space");
  await expect(other.locator(".spec-scenario__content")).toHaveText("B:" + key);
  await fixture(page, "fail", "read_project_openspec_document", "A:" + key + "/spec", "Project A read failed");
  await fixture(page, "release", "read_project_openspec_document", "A:" + key + "/spec");
  await expect(other.locator(".spec-scenario__content")).toHaveText("B:" + key);
  await expect(other.getByRole("button", { name: "重试", exact: true })).toHaveCount(0);
});

test("Board reads nothing for a Session update or delivered card, then recovers a dropped card in visible windows", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await showConversations(page);
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toBeVisible();
  const card = page.locator(".board-column--running");
  await expect(card.getByText("Board fact A")).toBeVisible();
  await expect.poll(async () => (await calls(page, "query_changes")).length).toBe(4);
  await expect.poll(async () => (await calls(page, "query_change_counts")).length).toBeGreaterThan(0);
  await expect.poll(async () => (await calls(page, "get_change_summary_sync_revisions")).length).toBeGreaterThan(0);
  const counts = async () => ({
    windows: (await calls(page, "query_changes")).length,
    counts: (await calls(page, "query_change_counts")).length,
    summaries: (await calls(page, "read_change_summaries")).length });
  const initial = await counts();
  const railReads = (await calls(page, "get_session_rail_changes")).length;
  await fixture(page, "updateSession", "A", "Ordinary Session update");
  await expect(page.getByRole("button", { name: "Ordinary Session update", exact: true })).toBeVisible();
  expect(await counts()).toEqual(initial);

  expect(await calls(page, "get_session_rail_changes")).toHaveLength(railReads);
  await fixture(page, "publishBoardActivity", "A", "Card after activity", 1);
  await expect(card.getByText("Card after activity")).toBeVisible();
  await fixture(page, "publishBoardActivity", "A", "Card after activity", 1);
  expect(await counts()).toEqual(initial);
  expect(await calls(page, "get_change_projection")).toHaveLength(0);

  await fixture(page, "publishBoardActivity", "A", "Recovered card", 2, false);
  const syncs = (await calls(page, "get_change_summary_sync_revisions")).length;
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await expect(card.getByText("Recovered card")).toBeVisible();
  const recovered = await counts();
  expect(recovered.windows - initial.windows).toBe(4);
  expect(recovered.summaries - initial.summaries).toBe(0);
  expect(recovered.counts - initial.counts).toBeLessThanOrEqual(2);
  expect((await calls(page, "get_change_summary_sync_revisions")).length - syncs).toBe(1);
  const windows = (await calls(page, "query_changes")).slice(initial.windows);
  expect(windows.every(({ args }) => args.projectId === "A" && !(args.query as { cursor?: string }).cursor)).toBe(true);
  console.log("board IPC", { initial, recovered });
});
test("an older Project gates on Host preparation and Rail can finish before Board", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "publish", "A", "preparing", "Backup", 2, false);
  await fixture(page, "hold", "start_workspace_agent_discovery", "workspace");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toHaveCount(0);
  expect(await calls(page, "query_changes")).toHaveLength(0);
  const library = page.locator(".project-library");
  await expect(library.locator(".project-library__brand")).toBeVisible();
  const backgroundProject = library.getByRole("button", { name: "Project B", exact: true, includeHidden: true });
  await expect(backgroundProject).toBeVisible();
  await backgroundProject.focus();
  await expect(page.getByRole("dialog").locator(":focus")).toHaveCount(1);
  expect(await calls(page, "start_workspace_agent_discovery")).toHaveLength(0);
  await fixture(page, "hold", "query_changes", "A");
  await fixture(page, "publish", "A", "ready", "Open", 3);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(library).toHaveCount(0);
  await expect.poll(() => fixture(page, "pending", "start_workspace_agent_discovery", "workspace")).toBe(1);
  await showConversations(page);
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toBeVisible();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toHaveCount(0);
  await fixture(page, "release", "query_changes", "A");
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await fixture(page, "release", "start_workspace_agent_discovery", "workspace");
});
test("known receipt events advance the current Change without admitting an unknown execution", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await fixture(page, "rememberDetail", "A", "change:A");
  await fixture(page, "publishExecution", "A", { revision: 1 }, false);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Restored Change A", exact: true })).toBeVisible();
  await showConversations(page);
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toBeVisible();
  await expect.poll(() => fixture(page, "executionRevision", "A", "execution:known")).toBe(1);
  const reads = async () => (await calls(page, "get_change_projection")).length;
  const initial = await reads();

  await fixture(page, "publishExecution", "A", { revision: 2, steps: [{ key: "implement", status: "active", detail: "Working" }] });
  await expect.poll(() => fixture(page, "executionRevision", "A", "execution:known")).toBe(2);
  await fixture(page, "publishExecution", "A", { revision: 2 });
  await fixture(page, "publishExecution", "A", { revision: 1 });
  expect(await reads()).toBe(initial);

  await fixture(page, "publishExecution", "A", { revision: 3, status: "completed", steps: [{ key: "implement", status: "completed" }] });
  await expect.poll(() => fixture(page, "executionRevision", "A", "execution:known")).toBe(3);
  expect(await reads()).toBe(initial);

  await fixture(page, "publishExecution", "A", { id: "execution:new", revision: 1 });
  expect(await fixture(page, "executionRevision", "A", "execution:new")).toBeNull();
  expect(await reads()).toBe(initial);
});
test("a remembered Change opens by identity without a Board page", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await fixture(page, "rememberDetail", "A", "change:A");
  await fixture(page, "hold", "query_changes", "A");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Restored Change A" })).toBeVisible();
  expect((await calls(page, "get_change_projection")).some(({ args }) =>
    args.projectId === "A" && args.changeId === "change:A")).toBe(true);
  expect(await calls(page, "query_changes")).toHaveLength(0);
  await fixture(page, "release", "query_changes", "A");
});
test("a remembered Session opens by identity without a Board page", async ({ page }) => {
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  await fixture(page, "rememberSession", "A", "session:A");
  await fixture(page, "hold", "get_project_session_page", "A");
  await fixture(page, "hold", "query_changes", "A");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Session fact A" })).toBeVisible();
  expect((await calls(page, "get_session_navigation_projection")).some(({ args }) =>
    args.projectId === "A" && args.sessionId === "session:A")).toBe(true);
  expect(await calls(page, "query_changes")).toHaveLength(0);
  await fixture(page, "release", "get_project_session_page", "A");
  await fixture(page, "release", "query_changes", "A");
});
test("missed Host completion notification reconciles by snapshot", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "publish", "A", "preparing", "Verify", 2, false);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await expect.poll(async () => (await calls(page, "get_project_preparation")).length).toBeGreaterThan(0);
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await fixture(page, "publish", "A", "ready", "Open", 3, false);
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible({ timeout: 10_000 });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await calls(page, "prepare_project")).toEqual([{ command: "prepare_project", args: { projectId: "A" } }]);
  expect(await calls(page, "retry_project_preparation")).toHaveLength(0);
});
test("late A read cannot complete or overwrite B opening", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "hold", "query_changes", "A");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect.poll(() => calls(page, "query_changes").then(items => items.length)).toBeGreaterThan(0);
  await fixture(page, "publish", "A", "preparing", "Inspect", 2, true, "request:A:reopen");
  await page.getByRole("button", { name: "返回项目列表" }).click();
  await fixture(page, "hold", "query_changes", "B");
  await page.getByRole("button", { name: "Project B", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await fixture(page, "release", "query_changes", "A");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await fixture(page, "release", "query_changes", "B");
  await expect(page.locator(".board-column--running").getByText("Board fact B")).toBeVisible();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toHaveCount(0);
});
test("rejected Project preparation with old ready facts stops busy state and explicitly retries", async ({ page }) => {
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  await fixture(page, "publish", "A", "ready", "Open", 1);
  await fixture(page, "fail", "prepare_project", "A", "Project preparation command failed");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Project preparation command failed");
  await expect(dialog).toHaveAttribute("aria-busy", "false");
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toHaveCount(0);
  expect(await calls(page, "retry_project_preparation")).toHaveLength(0);
  await fixture(page, "clearFailure", "prepare_project", "A");
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  await expect.poll(() => calls(page, "retry_project_preparation").then(items => items.length)).toBe(1);
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await expect(dialog).not.toContainText("Project preparation command failed");
  await fixture(page, "publish", "A", "ready", "Open", 4);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "prepare_project")).toHaveLength(1);
  expect(await calls(page, "retry_project_preparation")).toEqual([{ command: "retry_project_preparation", args: { projectId: "A" } }]);
});
for (const outcome of ["success", "failure"] as const) test(`reopened Project keeps current failure and retry after disposed preparation ${outcome}`, async ({ page }) => {
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  await fixture(page, "hold", "prepare_project", "A");
  await fixture(page, "publish", "B", "preparing", "Inspect", 2, false);
  const open = (id: string) => page.getByRole("button", { name: `Project ${id}`, exact: true }).click();
  const back = () => page.getByRole("button", { name: "返回项目列表" }).click();
  await open("A");
  await expect.poll(() => fixture(page, "pending", "prepare_project", "A")).toBe(1);
  await back(); await open("B");
  await expect(page.getByRole("dialog")).toBeVisible();
  await back(); await open("A");
  await expect.poll(() => fixture(page, "pending", "prepare_project", "A")).toBe(2);
  if (outcome === "success") await fixture(page, "publish", "A", "ready", "Open", 1, false);
  else await fixture(page, "fail", "prepare_project", "A", "Disposed opening rejected");
  await fixture(page, "releaseAt", "prepare_project", "A", 0);
  const dialog = page.getByRole("dialog");
  await expect(dialog).not.toContainText("Disposed opening rejected");
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await fixture(page, "fail", "prepare_project", "A", "Current opening rejected");
  await fixture(page, "releaseAt", "prepare_project", "A", 0);
  await expect(dialog).toContainText("Current opening rejected");
  await expect(dialog).toHaveAttribute("aria-busy", "false");
  await expect(dialog.getByRole("button", { name: "重试", exact: true })).toBeEnabled();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toHaveCount(0);
  expect(await calls(page, "retry_project_preparation")).toHaveLength(0);
  await fixture(page, "clearFailure", "prepare_project", "A");
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  await expect.poll(() => calls(page, "retry_project_preparation").then(items => items.length)).toBe(1);
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await expect(dialog).not.toContainText("Current opening rejected");
  await fixture(page, "publish", "A", "ready", "Open", 4);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await expect(page.locator(".board-column--running").getByText("Board fact B")).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  expect((await calls(page, "prepare_project")).filter(item => item.args.projectId === "A")).toHaveLength(2);
  expect(await calls(page, "retry_project_preparation")).toEqual([{ command: "retry_project_preparation", args: { projectId: "A" } }]);
});
test("a first Board page failure stays in its column and retries without reopening the Project", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "fail", "query_changes", "A", "Initial Board query failed");
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await showConversations(page);
  await expect(page.getByRole("button", { name: "Session fact A", exact: true })).toBeVisible();
  await closeConversations(page);
  const column = page.locator(".board-column--running");
  await column.getByText("查看详情", { exact: true }).click();
  await expect(column.locator(".error-projection__details")).toContainText("Initial Board query failed");
  const prepareCount = (await calls(page, "prepare_project")).length;
  await fixture(page, "clearFailure", "query_changes", "A");
  await column.getByRole("button", { name: "重试", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  expect(await calls(page, "prepare_project")).toHaveLength(prepareCount);
  expect(await calls(page, "retry_project_preparation")).toHaveLength(0);
});
test("a later Board filter failure does not reopen the initial opening progress", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(url);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await fixture(page, "fail", "query_changes", "A", "Later Board filter failed");
  await page.locator(".board-time-filter__trigger").click();
  await page.getByRole("button", { name: "最近 30 天", exact: true }).click();
  await page.getByRole("button", { name: "应用", exact: true }).click();
  await page.locator(".board-column--running").getByText("查看详情", { exact: true }).click();
  await expect(page.locator(".board-column--running .error-projection__details")).toContainText("Later Board filter failed");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
test("normal Projects page omits Store maintenance and failed project keeps diagnostics", async ({ page }) => {
  await page.goto(url);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: /数据维护|Data maintenance/ })).toHaveCount(0);
  await fixture(page, "publish", "A", "blocked", "Verify", 2, false);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Project integrity check failed");
  await expect(page.locator(".project-library__brand")).toBeVisible();
  await expect(page.locator(".project-library").getByText("Project B", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "返回项目列表" }).click();
  await page.getByRole("button", { name: "Project B", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact B")).toBeVisible();
});
for (const entry of ["settings", "application failure", "project failure"]) test(`formal storage diagnostics from ${entry}`, async ({ page }) => {
  const address = new URL(url);
  if (entry === "application failure") address.searchParams.set("blockedApplication", "1");
  await page.goto(address.toString());
  if (entry === "settings") {
    await page.getByRole("button", { name: "Project B", exact: true }).click();
    await page.getByRole("button", { name: "设置", exact: true }).click();
    await page.getByRole("button", { name: "关于", exact: true }).click();
  } else if (entry === "project failure") {
    await fixture(page, "publish", "A", "blocked", "Verify", 2, false);
    await page.getByRole("button", { name: "Project A", exact: true }).click();
  } else {
    await expect(page.getByRole("dialog", { name: "数据准备未完成" })).toBeVisible();
  }
  await page.getByRole("button", { name: "诊断详情", exact: true }).click({ timeout: 3000 });
  const dialog = page.getByRole("dialog", { name: "数据维护" });
  await expect(dialog.getByRole("heading", { name: "应用数据", exact: true })).toBeVisible();
  const application = dialog.getByRole("article").filter({ has: page.getByRole("heading", { name: "应用数据", exact: true }) });
  await expect(application).toContainText(entry === "application failure" ? "无法完成检查" : "当前格式");
  const removal = dialog.getByRole("article").filter({ has: page.getByRole("heading", { name: "项目移除回执" }) });
  await expect(removal).toContainText("请求待完成");
  await expect(removal).toContainText("继续原请求");
  const failed = dialog.getByRole("article").filter({ has: page.getByRole("heading", { name: "Project A" }) });
  await expect(failed).toContainText("校验失败");
  await expect(failed).toContainText("保留原件");
  await expect(dialog.getByRole("article").filter({ has: page.getByRole("heading", { name: "Project B" }) })).toContainText("当前格式");
  await failed.getByText("技术详情", { exact: true }).click();
  await expect(failed).toContainText("/managed/A");
  await expect(dialog.getByText("Preview 运行数据")).toBeVisible();
  if (entry === "settings") {
    const runtime = dialog.getByRole("region", { name: "Preview 运行数据", exact: true });
    await runtime.getByRole("button", { name: "Preview 运行数据", exact: true }).click();
    await runtime.getByRole("button", { name: "重新检查 · Preview 运行数据", exact: true }).click();
    await expect(runtime).toContainText("当前格式");
    expect(await calls(page, "inspect_runtime_storage")).toHaveLength(1);
  }
  expect(await calls(page, "inspect_storage_status")).toHaveLength(1);
});

for (const storageCase of ["unknown", "replacement", "app-restore", "object-prepared", "object-completed"]) test(`formal storage diagnostics distinguish ${storageCase}`, async ({ page }) => {
  const address = new URL(url);
  address.searchParams.set("storageCase", storageCase);
  const blockedProject = storageCase === "replacement";
  if (!blockedProject) address.searchParams.set("blockedApplication", "1");
  await page.goto(address.toString());
  if (blockedProject) {
    await fixture(page, "publish", "A", "blocked", "Inspect", 2, false);
    await page.getByRole("button", { name: "Project A", exact: true }).click();
  }
  const opening = page.getByRole("dialog", { name: blockedProject ? "项目打开未完成" : "数据准备未完成" });
  const failure = opening.getByRole("alert").first();
  await failure.locator("summary").first().click();
  const objectPhase = storageCase.startsWith("object-") ? storageCase.slice("object-".length) : null;
  const reason = objectPhase ?? (storageCase === "replacement" ? "original-A (Sealed)"
    : storageCase === "app-restore" ? "restoreStarted" : "Unsupported application database layout 6");
  await expect(failure).toContainText(reason);
  await page.getByRole("button", { name: "诊断详情", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "数据维护" });
  const row = (name: string) => dialog.getByRole("article").filter({ has: page.getByRole("heading", { name, exact: true }) });
  if (objectPhase) {
    const action = row("应用数据").locator(":scope > p").first();
    await expect(action).toContainText("json-upgrade-" + "b".repeat(64));
    await expect(action).toContainText(objectPhase);
    await expect(action).toContainText(objectPhase === "completed" ? "该维护请求已完成" : "回到原开发环境继续这项维护请求");
  } else if (storageCase === "app-restore") {
    const app = row("应用数据");
    const action = app.locator(":scope > p").first();
    await expect(action).toContainText("回到原环境完成此请求");
    await expect(action).toContainText("a".repeat(48));
    await expect(action).toContainText("restoreStarted");
    await app.getByText("技术详情", { exact: true }).click();
    await expect(app.locator(":scope > details")).toContainText("格式未识别");
    await expect(app.locator(":scope > details")).toContainText("数据库版本 6");
  } else if (storageCase === "replacement") {
    await expect(row("Project A")).toContainText("原环境");
    await expect(row("Project A").getByText(/original-A.*Sealed/).first()).toBeVisible();
    await expect(row("Project B")).toContainText("当前格式");
  } else {
    await expect(row("应用数据")).toContainText("格式未识别");
    await expect(row("应用数据")).not.toContainText("离线转换");
    await row("应用数据").getByText("技术详情", { exact: true }).click();
    await expect(row("应用数据")).toContainText("数据库版本 6");
    await expect(row("应用数据")).toContainText("Unsupported application database layout 6");
  }
});

async function confirmNewProject(page: import("@playwright/test").Page) {
  await page.getByRole("button", { name: "添加项目" }).click();
  const consent = page.getByRole("dialog", { name: "确认项目管理" });
  await expect(consent).toBeVisible();
  await expect(consent).toContainText("/source/C");
  await expect(consent).toContainText("初始化方案配置");
  await expect(calls(page, "register_project")).resolves.toHaveLength(0);
  await expect(consent.getByLabel("方案 schema")).toHaveValue("sdable");
  await consent.getByRole("button", { name: "确认并接管" }).click();
  return consent;
}
test("first project offers explicit Node discovery before registering and initializing the plan", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 720 });
  await page.goto(url + "?no-node");
  await page.getByRole("button", { name: "添加项目" }).click();
  const consent = page.getByRole("dialog", { name: "确认项目管理" });
  await expect(consent.getByLabel("方案 schema")).toHaveValue("sdable");
  const confirm = consent.getByRole("button", { name: "确认并接管" });
  await expect(confirm).toBeDisabled();
  expect(await calls(page, "probe_openspec_runtime")).toHaveLength(0);
  expect(await calls(page, "register_project")).toHaveLength(0);
  await consent.getByRole("button", { name: "检测 Node.js" }).click();
  await expect(confirm).toBeEnabled();
  expect(await calls(page, "probe_openspec_runtime")).toHaveLength(1);
  expect(await calls(page, "initialize_project_openspec")).toHaveLength(0);
  await confirm.click();
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  expect((await calls(page, "initialize_project_openspec")).map(call => call.args.schema)).toEqual(["sdable-schema-v1"]);
});

test("new Project can override the Sdable default with pure OpenSpec", async ({ page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "添加项目" }).click();
  const consent = page.getByRole("dialog", { name: "确认项目管理" });
  await consent.getByLabel("方案 schema").selectOption("pure");
  await consent.getByRole("button", { name: "确认并接管" }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  expect((await calls(page, "initialize_project_openspec")).map(call => call.args.schema)).toEqual(["spec-driven"]);
});

test("adding an existing plan allows manual Node selection without discovery or changing the schema", async ({ page }) => {
  await page.goto(url + "?no-node&intake-existing");
  await page.getByRole("button", { name: "添加项目" }).click();
  const consent = page.getByRole("dialog", { name: "确认项目管理" });
  await expect(consent.getByLabel("方案 schema")).toHaveCount(0);
  const confirm = consent.getByRole("button", { name: "确认并接管" });
  await expect(confirm).toBeDisabled();
  await consent.getByRole("button", { name: "选择 Node 可执行文件…" }).click();
  await expect(confirm).toBeEnabled();
  await confirm.click();
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  expect(await calls(page, "probe_openspec_runtime")).toHaveLength(0);
  expect(await calls(page, "choose_node_runtime")).toHaveLength(1);
  expect((await calls(page, "initialize_project_openspec")).map(call => call.args.schema)).toEqual(["schema-a"]);
});

test("new Project entry preserves a typed preparation refusal and its store cause", async ({ page }) => {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto(url);
  await fixture(page, "publish", "C", "blocked", "Verify", 2, false);
  await confirmNewProject(page);
  const opening = page.getByRole("dialog", { name: "项目打开未完成" });
  const setupFailure = opening.getByRole("alert").filter({ has: page.getByLabel("错误码: 24117") }).first();
  await expect(setupFailure.getByLabel("错误码: 24117")).toBeVisible();
  await setupFailure.getByRole("button", { name: "复制报错信息" }).click();
  const copied = JSON.parse(await page.evaluate(() => navigator.clipboard.readText()));
  expect(copied.code).toBe(24117);
  expect(copied.module).toBe("project_storage");
  expect(copied.diagnosticData).toContain("data/project.sqlite3");
  expect(copied.causes[0].message).toBe("Invalid checksum");
  expect((await calls(page, "initialize_project_openspec")).filter(call => call.args.projectId === "C")).toHaveLength(0);
});
test("new Project keeps management consent and waits for setup before Board reads", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "hold", "initialize_project_openspec", "C");
  await confirmNewProject(page);
  await expect.poll(() => calls(page, "initialize_project_openspec").then(items => items.length)).toBe(1);
  expect(await calls(page, "probe_openspec_runtime")).toHaveLength(0);
  await expect(page.getByRole("dialog", { name: "正在打开项目" })).toBeVisible();
  expect((await calls(page, "query_changes")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  expect((await calls(page, "get_project_session_page")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  await fixture(page, "release", "initialize_project_openspec", "C");
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await calls(page, "register_project")).filter(call => call.args.sourcePath === "/source/C")).toHaveLength(1);
});
test("new Project setup failure stays in opening progress and retries without re-registration", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "removeSelectedNode");
  await confirmNewProject(page);
  const progress = page.getByRole("dialog", { name: "项目打开未完成" });
  await expect(progress).toContainText("Cannot start /removed/node");
  await expect(progress).toHaveAttribute("aria-busy", "false");
  expect((await calls(page, "query_changes")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  await progress.locator("summary").filter({ hasText: "Node 运行时" }).click();
  await progress.getByRole("button", { name: "选择 Node 可执行文件…", exact: true }).click();
  await expect(progress.getByText("/selected/node", { exact: true })).toBeVisible();
  await progress.getByRole("button", { name: "重试", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await calls(page, "register_project")).filter(call => call.args.sourcePath === "/source/C")).toHaveLength(1);
  expect((await calls(page, "initialize_project_openspec")).filter(call => call.args.projectId === "C")).toHaveLength(2);
});
test("returning after new Project setup failure cannot bypass setup on reopen", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "fail", "initialize_project_openspec", "C", "OpenSpec setup failed");
  await confirmNewProject(page);
  const progress = page.getByRole("dialog", { name: "项目打开未完成" });
  await expect(progress).toContainText("OpenSpec setup failed");
  await progress.getByRole("button", { name: "返回项目列表" }).click();
  await expect(page.getByRole("button", { name: "Project C", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Project C", exact: true }).click();
  await expect(progress).toContainText("OpenSpec setup failed");
  expect((await calls(page, "query_changes")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  expect((await calls(page, "get_project_session_page")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  await fixture(page, "clearFailure", "initialize_project_openspec", "C");
  await progress.getByRole("button", { name: "重试", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact C")).toBeVisible();
  expect((await calls(page, "register_project")).filter(call => call.args.sourcePath === "/source/C")).toHaveLength(1);
});
test("registration failure remains in the original management consent", async ({ page }) => {
  await page.goto(url);
  await fixture(page, "fail", "register_project", "C", "Registration refused");
  const consent = await confirmNewProject(page);
  await expect(consent).toContainText("Registration refused");
  await expect(page.getByRole("dialog")).toHaveCount(1);
  expect((await calls(page, "initialize_project_openspec")).filter(call => call.args.projectId === "C")).toHaveLength(0);
  expect((await calls(page, "query_changes")).filter(call => call.args.projectId === "C")).toHaveLength(0);
});
