import { startProjectScopeServer } from "./fixtures/approve-and-run/scope-server.ts";
import { test, type InstallScenarioPageIpc } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect, type Page } from "@playwright/test";
import { inject } from "vitest";
import { approvedCommit, advancedCommit, calls, delayHostResponse, description, installApproveRunHost, title, type Plan } from "./fixtures/approve-and-run/host.ts";

const scopeTest = test.extend("projectScope", async ({}, { onCleanup }) => {
  const scope = await startProjectScopeServer();
  onCleanup(() => scope.close());
  return scope;
});

test.override("actionTimeout", 5000);
const server = { url: inject("uiApplicationUrl") };
const approvedShort = approvedCommit.slice(0, 8);
const advancedShort = advancedCommit.slice(0, 8);
const dialog = (page: Page) => page.locator(".approve-and-run-dialog__card[role=dialog]");
const approve = (page: Page) => dialog(page).getByRole("button", { name: "Approve & Run", exact: true });
const card = (page: Page) => page.locator(".board-card-shell").filter({ hasText: title });
async function openBoard(page: Page, installScenarioPageIpc: InstallScenarioPageIpc, options: Parameters<typeof installApproveRunHost>[2] = {}) {
  await installApproveRunHost(page, installScenarioPageIpc, options);
  await page.goto(`${server.url}?scenario=evidence-long`);
  await page.getByRole("button", { name: options.locale === "zh-CN" ? "看板" : "Board", exact: true }).click();
  await expect(card(page)).toBeVisible();
}
async function openConfirmation(page: Page) {
  const progress = page.locator(".action-execution-dialog");
  if (await progress.count()) await progress.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await card(page).getByRole("button", { name: "Approve & Run", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
}
async function noWrites(page: Page) {
  const writes = await page.evaluate(() => window.approveRunFixture.calls.filter(call =>
    /^(approve_and_run_change|update_change_draft|record_definition|create_attempt|start_and_send_agent_message|send_agent_message)$/.test(call.command)));
  expect(writes).toEqual([]);
}

for (const entry of ["Board", "detail", "execution card"] as const) {
  test(`${entry} 使用生产链路的一次批准且不依赖详情挂载`, async ({ page, installScenarioPageIpc }) => {
    const errors: string[] = []; page.on("pageerror", error => errors.push(error.stack ?? error.message));
    await openBoard(page, installScenarioPageIpc, { card: entry === "execution card" });
    if (entry === "Board") {
      await expect(page.locator(".detail-workspace")).toHaveCount(0);
      await openConfirmation(page);
    } else if (entry === "detail") {
      await card(page).locator(".board-card").click();
      await page.locator(".detail-workspace__footer").getByRole("button", { name: "Approve & Run", exact: true }).click();
    } else {
      await page.locator("[data-conversations-trigger]").click();
      await page.getByRole("button", { name: /执行恢复会话/ }).click();
      await expect(page.locator(".detail-workspace")).toHaveCount(0);
      await page.locator(".action-execution-card").getByRole("button", { name: "Approve & Run", exact: true }).click();
    }
    await expect(dialog(page)).toContainText(title);
    await expect(dialog(page)).toContainText(description);
    await expect(dialog(page)).toContainText("9");
    await expect(dialog(page)).toContainText("main");
    await expect(dialog(page)).toContainText(approvedShort);
    await expect(dialog(page)).toContainText("展示的执行提交");
    await expect(dialog(page)).toContainText(/confirmed/i);
    await approve(page).click();
    await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
    await expect(dialog(page)).toHaveCount(0);
    const [command] = await calls(page, "approve_and_run_change");
    expect(command?.args).toMatchObject({ projectId: "project:evidence-long", changeId: "change:evidence-long", expectedRevision: 9, expectedCommit: approvedCommit, outputLocale: "en-US" });
    expect(command?.args.commandId).toEqual(expect.any(String));
    await expect.poll(() => calls(page, "list_action_executions").then(items => items.some(item => (item.args.scope as { commandId?: string } | undefined)?.commandId === command?.args.commandId))).toBe(true);
    await expect(page.locator(".action-execution-dialog")).toHaveCount(1);
    await expect(page.locator(".action-execution-dialog [data-execution-id]")).toHaveAttribute("data-execution-id", `action:${command?.args.commandId}`);
    await expect(page.locator(".action-execution-dialog time")).toBeVisible();
    expect(errors).toEqual([]);
  });
}

for (const plan of ["missing", "stale"] satisfies Plan[]) {
  test(plan + " 方案不能批准或启动，即使出现提交漂移和未提交改动", async ({ page, installScenarioPageIpc }) => {
    await openBoard(page, installScenarioPageIpc, { plan, drift: true, dirty: true });
    const button = card(page).getByRole("button", { name: "Approve & Run", exact: true });
    await expect(button).toBeDisabled();
    await expect(button).toHaveAttribute("title", /saved, current plan/);
    await expect(dialog(page)).toHaveCount(0);
    await noWrites(page);
  });
}

test("有效方案与漂移、dirty 风险在同一弹窗展示且仍可批准", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc, { plan: "current", drift: true, dirty: true });
  await openConfirmation(page);
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await expect(dialog(page)).toContainText(/advanced|different/i);
  await expect(dialog(page)).toContainText("草稿观察提交");
  await expect(dialog(page)).toContainText(/Accept will be blocked/i);
  await expect(dialog(page)).toContainText(approvedShort);
  await expect(approve(page)).toBeEnabled();
  await approve(page).click();
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator(".action-execution-dialog")).toHaveCount(1);
});

test("返回检查与取消都只关闭确认且不发写命令", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc);
  await openConfirmation(page);
  await dialog(page).getByRole("button", { name: "Return to review", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await noWrites(page);
  await openConfirmation(page);
  await dialog(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await noWrites(page);
  await expect(page.locator(".detail-workspace__heading")).toContainText(title);
});

test("草稿为空时无法发起执行", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc, { empty: true });
  await expect(card(page).getByRole("button", { name: "Approve & Run", exact: true })).toBeDisabled();
  await expect(dialog(page)).toHaveCount(0);
  await noWrites(page);
});

test("启动依据未就绪时不可批准，重复入口只读取一次 owner", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc);
  const release = await delayHostResponse(page, "get_draft_start_basis");
  const initialGraphReads = (await calls(page, "get_change_git_graph")).length;
  const initialDetailReads = (await calls(page, "get_change_projection")).length;
  await card(page).getByRole("button", { name: "Approve & Run", exact: true }).evaluate((button: HTMLButtonElement) => { button.click(); button.click(); });
  await expect(card(page).getByRole("button", { name: /Approving/ })).toBeDisabled();
  await expect(dialog(page)).toBeVisible();
  await expect(approve(page)).toBeDisabled();
  await expect.poll(() => calls(page, "get_draft_start_basis").then(items => items.length)).toBe(1);
  await noWrites(page);
  await release();
  await expect(approve(page)).toBeEnabled();
  expect(await calls(page, "get_draft_start_basis")).toHaveLength(1);
  expect(await calls(page, "get_change_git_graph")).toHaveLength(initialGraphReads);
  expect(await calls(page, "get_change_projection")).toHaveLength(initialDetailReads);
  await approve(page).click();
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
});

test("读取中取消后迟到结果不复活，再次打开须确认新材料", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc);
  const release = await delayHostResponse(page, "get_draft_start_basis");
  await openConfirmation(page);
  await expect.poll(() => calls(page, "get_draft_start_basis").then(items => items.length)).toBe(1);
  await expect(approve(page)).toBeDisabled();
  await dialog(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await noWrites(page);
  await page.evaluate(commit => {
    window.approveRunFixture.revision = 13;
    window.approveRunFixture.commit = commit;
    return window.approveRunFixture.emit();
  }, advancedCommit);
  await release();
  await expect(dialog(page)).toHaveCount(0);
  await noWrites(page);
  await openConfirmation(page);
  await expect(approve(page)).toBeEnabled();
  await expect(dialog(page)).toContainText("Draft revision 13");
  await expect(dialog(page)).toContainText(advancedShort);
  await approve(page).click();
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
  expect((await calls(page, "approve_and_run_change"))[0]?.args).toMatchObject({ expectedRevision: 13, expectedCommit: advancedCommit });
});

for (const phase of ["draft", "git"] as const) {
  test(`${phase} 读取失败显示所属原因，显式重试取得启动依据`, async ({ page, installScenarioPageIpc }) => {
    await openBoard(page, installScenarioPageIpc);
    await page.evaluate(phase => { window.approveRunFixture.fail = `get_draft_start_basis:${phase}`; }, phase);
    await card(page).getByRole("button", { name: "Approve & Run", exact: true }).click();
    await expect(dialog(page)).toContainText(phase === "draft" ? "Draft 启动依据读取失败" : "Git 材料读取失败");
    await expect(approve(page)).toBeDisabled();
    await noWrites(page);
    const before = (await calls(page, "get_draft_start_basis")).length;
    await dialog(page).getByRole("button", { name: "Retry", exact: true }).click();
    await expect(approve(page)).toBeEnabled();
    expect(await calls(page, "get_draft_start_basis")).toHaveLength(before + 1);
    await approve(page).click();
    await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
  });
}

test("批准后 revision 与 ref 推进不替换实参，提交中重复批准只发送一次", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc);
  await openConfirmation(page);
  await expect(approve(page)).toBeEnabled();
  const release = await delayHostResponse(page, "approve_and_run_change");
  await approve(page).evaluate((button: HTMLButtonElement, commit) => {
    button.click();
    window.approveRunFixture.revision = 10;
    window.approveRunFixture.commit = commit;
    button.click();
  }, advancedCommit);
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
  const commands = await calls(page, "approve_and_run_change");
  expect(commands).toHaveLength(1);
  expect(commands[0]?.args).toMatchObject({ expectedRevision: 9, expectedCommit: approvedCommit });
  await card(page).getByRole("button").filter({ hasText: /Approving|Approve/ }).first().evaluate((button: HTMLButtonElement) => button.click());
  expect(await calls(page, "approve_and_run_change")).toHaveLength(1);
  await release();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator(".action-execution-dialog")).toHaveCount(1);
});

test("执行失败不自动重发，下一次批准重新展示新的精确材料", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc);
  await openConfirmation(page);
  await page.evaluate(() => { window.approveRunFixture.fail = "approve_and_run_change"; });
  await approve(page).click();
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(1);
  await expect(card(page).getByRole("button", { name: "Approve & Run", exact: true })).toBeEnabled();
  await page.evaluate(commit => { window.approveRunFixture.revision = 11; window.approveRunFixture.commit = commit; return window.approveRunFixture.emit(); }, advancedCommit);
  await openConfirmation(page);
  await expect(dialog(page)).toContainText("11");
  await expect(dialog(page)).toContainText(advancedShort);
  expect(await calls(page, "approve_and_run_change")).toHaveLength(1);
  await approve(page).click();
  await expect.poll(() => calls(page, "approve_and_run_change").then(items => items.length)).toBe(2);
  const commands = await calls(page, "approve_and_run_change");
  expect(commands[1]?.args).toMatchObject({ expectedRevision: 11, expectedCommit: advancedCommit });
  expect(commands[1]?.args.commandId).not.toBe(commands[0]?.args.commandId);
});

test("中文入口与确认使用同一批准名称", async ({ page, installScenarioPageIpc }) => {
  await openBoard(page, installScenarioPageIpc, { locale: "zh-CN" });
  await card(page).getByRole("button", { name: "批准并运行", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "批准并运行", exact: true });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText(description);
  await expect(confirmation.getByRole("button", { name: "批准并运行", exact: true })).toBeEnabled();
  await confirmation.getByRole("button", { name: "返回检查", exact: true }).click();
  await noWrites(page);
});



scopeTest("切换项目后旧读取结果不会重新打开确认或污染新项目", async ({ page, installScenarioPageIpc, projectScope }) => {
    await installApproveRunHost(page, installScenarioPageIpc);
    await page.goto(projectScope.url);
    await page.getByRole("button", { name: "Board", exact: true }).click();
    await expect(card(page)).toBeVisible();
    const release = await delayHostResponse(page, "get_draft_start_basis");
    await card(page).getByRole("button", { name: "Approve & Run", exact: true }).click();
    await expect(card(page).getByRole("button", { name: /Approving/ })).toBeDisabled();
    await expect.poll(() => calls(page, "get_draft_start_basis").then(items => items.length)).toBe(1);
    await page.evaluate(commit => {
      (window as unknown as { selectConfirmationProject(): void }).selectConfirmationProject();
      window.approveRunFixture.revision = 12;
      window.approveRunFixture.commit = commit;
    }, advancedCommit);
    await expect(page.locator(".board-shell")).toHaveAttribute("aria-label", "第二个项目 Board");
    await expect(dialog(page)).toHaveCount(0);
    await release();
    await expect(card(page)).toBeVisible();
    await noWrites(page);
    await expect(dialog(page)).toHaveCount(0);
    await openConfirmation(page);
    await expect(approve(page)).toBeEnabled();
    await expect(dialog(page)).toContainText("12");
    await expect(dialog(page)).toContainText(advancedShort);
    const reads = await calls(page, "get_draft_start_basis");
    expect(reads.at(-1)?.args.projectId).toBe("project:second");
    await dialog(page).getByRole("button", { name: "Return to review", exact: true }).click();
    await noWrites(page);
});
