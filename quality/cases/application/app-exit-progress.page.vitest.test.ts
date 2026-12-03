import { fileURLToPath } from "node:url";
import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/app-exit-progress/entry.tsx", import.meta.url)), {
    resolve: { alias: [{
      find: /^.*features\/projects\/ProjectEntry(?:\.tsx)?$/,
      replacement: fileURLToPath(new URL("./fixtures/app-exit-progress/project-entry.tsx", import.meta.url)),
    }] },
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("idle ACP cleanup is visible and updates from the Host stage", async ({ page }) => {
  await page.goto(url);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await expect(dialog.getByTitle("正在停止工作并关闭…", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "进行中…" })).toBeDisabled();
  await page.evaluate(() => (window as any).emitExit("disconnectingAgents"));
  await expect(dialog.getByTitle("正在断开 ACP 连接…", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "进行中…" })).toBeDisabled();
});
test("a missed progress event is recovered from the Host request", async ({ page }) => {
  await page.goto(`${url}?phase=disconnectingAgents`);
  await expect(page.getByRole("dialog", { name: "正在关闭 Sdable" }).getByTitle("正在断开 ACP 连接…", { exact: true })).toBeVisible();
});
test("cleanup failure replaces progress with retry and force quit", async ({ page }) => {
  await page.goto(`${url}?phase=disconnectingAgents`);
  await page.evaluate(() => (window as any).emitExit("failed", ["ACP shutdown timed out"]));
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection__summary")).toContainText("ACP shutdown timed out");
  await expect(dialog.getByRole("button", { name: "重试关闭" })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "强制退出…" })).toBeVisible();
  await expect(dialog.getByText("强制退出会中断仍在运行的工作")).toHaveCount(0);
});
test("active work begins normal cleanup without an interruption confirmation", async ({ page }) => {
  await page.goto(`${url}?phase=stoppingWork&active`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText("仍有工作正在运行")).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "进行中…" })).toBeDisabled();
});
test("retry is a Host phase transition and pending state recovers from the Host snapshot", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect.poll(() => page.evaluate(() => (window as any).lookupCount)).toBe(1);
  await dialog.getByRole("button", { name: "继续关闭" }).click();
  await expect(page.getByRole("dialog", { name: "正在关闭 Sdable" })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).resolveCalls)).toEqual([{ requestId: "1", confirmed: true }]);
});
test("a late return result and old event cannot replace a newer exit request", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision&requestId=10`);
  await page.evaluate(() => { (window as any).delayCancel = true; });
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await dialog.getByRole("button", { name: "返回应用" }).click();
  await expect.poll(() => page.evaluate(() => (window as any).resolveCalls)).toEqual([{ requestId: "10", confirmed: false }]);
  await page.evaluate(() => (window as any).emitExit("awaitingDecision", [], "11"));
  await expect(dialog.getByText("Agent session 11")).toBeVisible();
  await page.evaluate(() => (window as any).finishCancel(false));
  await expect(dialog.getByText("Agent session 11")).toBeVisible();
  await page.evaluate(() => (window as any).emitExit("awaitingDecision", ["stale old result"], "10"));
  await expect(dialog.getByText("Agent session 11")).toBeVisible();
  await expect(dialog.locator(".error-projection")).toHaveCount(0);
});
test("an old cancellation error cannot appear in a newer request", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision&requestId=20`);
  await page.evaluate(() => { (window as any).delayCancel = true; });
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await dialog.getByRole("button", { name: "返回应用" }).click();
  await page.evaluate(() => (window as any).emitExit("awaitingDecision", [], "21"));
  await expect(dialog.getByText("Agent session 21")).toBeVisible();
  await page.evaluate(() => (window as any).finishCancel(true));
  await expect(dialog.getByText("Agent session 21")).toBeVisible();
  await expect(dialog.locator(".error-projection")).toHaveCount(0);
});
test("a new pending generation does not inherit the previous force confirmation", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision&requestId=30`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await dialog.getByRole("button", { name: "强制退出…" }).click();
  await expect(dialog.getByText("强制退出会中断仍在运行的工作")).toBeVisible();
  await page.evaluate(() => (window as any).emitExit("awaitingDecision", [], "31"));
  await expect(dialog.getByText("Agent session 31")).toBeVisible();
  await expect(dialog.getByText("强制退出会中断仍在运行的工作")).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "确认强制退出" })).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "强制退出…" })).toBeVisible();
});
test("pending resources and real diagnostics remain visible together", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision&structured`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.getByText("Agent 1 is still disconnecting.")).toBeVisible();
  await expect(dialog.locator(".error-projection__code")).toHaveText(["70041", "70042"]);
  await expect(dialog.getByText("强制退出会中断仍在运行的工作")).toHaveCount(0);
});
test("a persistence-only failure does not claim that a resource is still running", async ({ page }) => {
  await page.goto(`${url}?phase=failed&persistenceFailure`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.getByText("退出清理未完成。可查看诊断后重试、返回应用，或选择强制退出。" )).toBeVisible();
  await expect(dialog.getByText("仍有资源正在运行")).toHaveCount(0);
  await expect(dialog.locator(".error-projection__code")).toHaveText("70043");
});
test("the first failed review is visible without an earlier confirmation", async ({ page }) => {
  await page.goto(`${url}?phase=none`);
  await expect.poll(() => page.evaluate(() => (window as any).lookupCount)).toBe(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.evaluate(() => (window as any).emitExit("failed", ["Project ownership unavailable"]));
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection__summary")).toContainText("Project ownership unavailable");
  await expect(dialog.getByRole("button", { name: "强制退出…" })).toBeVisible();
  await dialog.getByRole("button", { name: "重试关闭" }).click();
  await expect(page.getByRole("dialog", { name: "正在关闭 Sdable" })).toBeVisible();
});
test("failure reason is recovered from the Host snapshot after missing its event", async ({ page }) => {
  await page.goto(`${url}?phase=failed`);
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection__summary")).toContainText("Project ownership unavailable");
  await dialog.getByRole("button", { name: "返回应用" }).click();
  await expect(dialog).toHaveCount(0);
});
test("pre-business preparation wait and timeout share the recoverable exit dialog", async ({ page }) => {
  await page.goto(`${url}?phase=waitingForPreparation&preparation=1`);
  const progress = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(progress.getByTitle("正在等待数据准备安全停止…", { exact: true })).toBeVisible();
  await expect(progress.getByRole("button", { name: "进行中…" })).toBeDisabled();
  await page.evaluate(() => (window as any).emitExit("failed", ["Storage preparation did not reach a durable boundary"]));
  const failed = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(failed.locator(".error-projection__summary")).toContainText("durable boundary");
  await failed.getByRole("button", { name: "返回应用" }).click();
  await expect(failed).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(1);
});
test("a rejected cancellation keeps the Host exit failure visible", async ({ page }) => {
  await page.goto(`${url}?phase=failed`);
  await page.evaluate(() => { (window as any).rejectCancel = true; });
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await dialog.getByRole("button", { name: "返回应用" }).click();
  await expect(dialog).toBeVisible();
  await dialog.getByText("查看详情", { exact: true }).first().click();
  await expect(dialog.locator(".error-projection__details").first()).toContainText("Host cannot cancel");
});
test("rejected exit keeps structured cause available to display and copy", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision`);
  await page.evaluate(() => {
    (window as any).rejectConfirm = true;
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text: string) => { (window as any).copiedError = text; } } });
  });
  await page.getByRole("button", { name: "继续关闭" }).click();
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection__code")).toHaveText("70041");
  await dialog.getByRole("button", { name: "复制报错信息" }).click();
  await expect.poll(() => page.evaluate(() => JSON.parse((window as any).copiedError).diagnosticData)).toContain("disconnectingAgents");
  await expect.poll(() => page.evaluate(() => JSON.parse((window as any).copiedError).causes[0]?.message)).toContain("Agent shutdown timed out");
});
test("exit error and Host diagnostics merge only the repeated source occurrence", async ({ page }) => {
  await page.goto(`${url}?phase=awaitingDecision&structured`);
  await page.evaluate(() => {
    (window as any).rejectConfirm = true;
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text: string) => { (window as any).copiedError = text; } } });
  });
  await page.getByRole("button", { name: "继续关闭" }).click();
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection")).toHaveCount(2);
  await dialog.locator(".error-projection").first().locator(".error-projection__details > summary").click();
  await expect(dialog.locator(".error-projection").first().getByText("ownership-occurrence").first()).toBeVisible();
  await dialog.locator(".error-projection").first().getByRole("button", { name: "复制报错信息" }).click();
  await expect.poll(() => page.evaluate(() => JSON.parse((window as any).copiedError).additionalDiagnostics[0]?.causes[0]?.message)).toBe("Project writer was lost");
  await expect(dialog.locator(".error-projection").nth(1).locator(".error-projection__code")).toHaveText("70042");
});
test("missed exit event restores every structured failure from the Host snapshot", async ({ page }) => {
  await page.goto(`${url}?phase=failed&structured`);
  await page.evaluate(() => Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text: string) => { (window as any).copiedError = text; } } }));
  const dialog = page.getByRole("dialog", { name: "正在关闭 Sdable" });
  await expect(dialog.locator(".error-projection__code")).toHaveText(["70041", "70042"]);
  await dialog.getByRole("button", { name: "复制报错信息" }).nth(1).click();
  await expect.poll(() => page.evaluate(() => JSON.parse((window as any).copiedError).diagnosticData)).toContain("session-b");
  await expect.poll(() => page.evaluate(() => JSON.parse((window as any).copiedError).causes[0]?.message)).toContain("Agent connection did not close");
});
test("English exit progress retains its source diagnostic and can retry closing", async ({ page }) => {
  await page.goto(`${url}?english`);
  const dialog = page.getByRole("dialog", { name: "Closing Sdable" });
  await expect(page.locator("html")).toHaveAttribute("lang", "en-US");
  const row = dialog.locator('[data-step-id="project:project-a"] .status-list__title');
  await expect(row).toContainText("Stop project work");
  await page.evaluate(() => (window as unknown as { emitExit: (phase: string) => void }).emitExit("failed"));
  await expect(dialog.locator(".error-projection__summary")).toBeVisible();
  await expect(dialog.locator(".error-projection__summary")).not.toContainText("工作区清理已停止");
  await dialog.getByText("View details", { exact: true }).click();
  await expect(dialog.getByText("工作区清理已停止", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Retry closing" }).click();
  await expect(dialog).toHaveAttribute("aria-busy", "true");
});
