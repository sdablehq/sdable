import { beforeAll, afterAll } from "vitest";
import { fileURLToPath } from "node:url";
import { mergeConfig } from "vite";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";

let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(
    browserFixtureConfig(new URL("./fixtures/storage-preparation/entry.tsx", import.meta.url)),
    { resolve: { alias: [{
      find: /^.*features\/projects\/ProjectEntry$/,
      replacement: fileURLToPath(new URL("./fixtures/storage-preparation/ProjectEntry.tsx", import.meta.url)),
    }] } },
  ));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());

test("application preparation holds business and an older lookup cannot replace newer progress", async ({
  page, outputPath }) => {
  await page.setViewportSize({ width: 420, height: 720 });
  await page.goto(`${url}?mode=held`);
  await page.waitForFunction(
    () => typeof (window as any).releaseSnapshot === "function",
  );
  await expect(page.getByTestId("business-entry")).toHaveCount(0);
  const dialog = page.getByRole("dialog", { name: "正在准备应用设置" });
  const quit = dialog.getByRole("button", { name: "退出 Sdable" });
  await expect(quit).toBeVisible();
  await expect(quit).toBeEnabled();
  await expect(quit).toHaveCSS("min-height", "32px");
  await expect(quit).toHaveCSS("border-top-width", "1px");
  await expect(dialog.getByRole("button", { name: "进行中…" })).toBeDisabled();
  const heading = dialog.getByRole("heading", { name: "正在准备应用设置" });
  await expect(heading).toBeFocused();
  await expect(heading).toHaveCSS("outline-style", "none");
  await expect(quit).toHaveCSS("outline-style", "none");
  await dialog.locator(".confirmation-card").screenshot({
    path: outputPath("sdable-first-startup-dialog.png"),
    animations: "disabled",
  });
  await page.keyboard.press("Tab");
  await expect(quit).toBeFocused();
  await expect(quit).toHaveCSS("outline-style", "solid");

  const restingBorder = await quit.evaluate(button => getComputedStyle(button).borderTopColor);
  await quit.hover();
  await expect(quit).not.toHaveCSS("border-top-color", restingBorder);

  await page.evaluate(() =>
    (window as any).publish("application", "preparing", "Convert", 2),
  );
  await expect(dialog.getByTitle("正在转换", { exact: true })).toBeVisible();
  await expect(quit).toBeFocused();
  await page.evaluate(() => (window as any).releaseSnapshot());
  await expect(dialog.getByTitle("正在转换", { exact: true })).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  expect(
    await page.evaluate(() =>
      (window as any).calls.filter(
        (call: any) => call.command === "get_node_runtime_status",
      ),
    ),
  ).toHaveLength(0);
  await page.evaluate(() =>
    (window as any).publish("application", "ready", "Open", 3),
  );
  await expect(page.getByTestId("business-entry")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as any).calls.filter(
            (call: any) => call.command === "get_node_runtime_status",
          ).length,
      ),
    )
    .toBe(1);
  await page.evaluate(() =>
    (window as any).publish("application", "ready", "Open", 4),
  );
  expect(
    await page.evaluate(() =>
      (window as any).calls.filter(
        (call: any) => call.command === "get_node_runtime_status",
      ),
    ),
  ).toHaveLength(1);
});

test("a missed completion notification is recovered by reading Host state", async ({
  page }) => {
  await page.goto(`${url}?mode=held`);
  await page.waitForFunction(
    () => typeof (window as any).releaseSnapshot === "function",
  );
  await page.evaluate(() => (window as any).releaseSnapshot());
  await expect(
    page.getByRole("dialog", { name: "正在准备应用设置" }),
  ).toBeVisible();
  await page.evaluate(() =>
    (window as any).publish("application", "ready", "Open", 4, false),
  );
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.getByTestId("business-entry")).toBeVisible({
    timeout: 10_000 });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a missed blocked notification restores the typed Host failure on snapshot read", async ({
  page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Open A" }).click();
  await page.evaluate(() =>
    (window as any).publish("A", "blocked", "Verify", 4, false),
  );
  const dialog = page.getByRole("dialog", { name: "项目打开未完成" });
  await expect(dialog).toBeVisible({ timeout: 10_000 });
  await expect(dialog.getByLabel("错误码: 24117")).toBeVisible();
  await dialog.getByText("查看详情").click();
  await expect(dialog).toContainText("storage preflight");
});

test("project A preparation and a late failure do not block healthy project B", async ({
  page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Open A" }).click();
  await expect(
    page.getByRole("dialog", { name: "正在打开项目" }),
  ).toBeVisible();
  await expect(page.getByTestId("workspace")).toHaveCount(0);
  await page.getByRole("button", { name: "返回项目列表" }).click();
  await page.getByRole("button", { name: "Open B" }).click();
  await expect(page.getByTestId("workspace")).toHaveText("Workspace B");
  await page.evaluate(() =>
    (window as any).publish("A", "blocked", "Verify", 3),
  );
  await expect(page.getByTestId("workspace")).toHaveText("Workspace B");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("the previous directory's ready snapshot cannot admit a rebound project", async ({
  page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Open B" }).click();
  await expect(page.getByTestId("workspace")).toHaveText("Workspace B");
  await page.evaluate(() =>
    (window as any).publish("B", "preparing", "Inspect", 4, false, {
      projectSourcePath: "/source/B-rebound",
      projectManagementPath: "/managed/B-rebound",
      requestId: "request:B:rebound" }),
  );
  await page.evaluate(() => (window as any).chooseProject("B", "-rebound"));
  await expect(page.getByTestId("workspace")).toHaveCount(0);
  await expect(
    page.getByRole("dialog", { name: "正在打开项目" }),
  ).toBeVisible();
  await page.evaluate(() =>
    (window as any).publish("B", "ready", "Open", 5, true, {
      projectSourcePath: "/source/B-rebound",
      projectManagementPath: "/managed/B-rebound",
      requestId: "request:B:rebound" }),
  );
  await expect(page.getByTestId("workspace")).toHaveText("Workspace B");
});

test("project preparation failure stays closed and a refused retry is visible", async ({
  page }) => {
  const pageErrors: string[] = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));
  await page.goto(url);
  await page.getByRole("button", { name: "Open A" }).click();
  await page.evaluate(() =>
    (window as any).publish("A", "blocked", "Verify", 3),
  );
  const dialog = page.getByRole("dialog", { name: "项目打开未完成" });
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("workspace")).toHaveCount(0);
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  await expect(dialog).toContainText("Retry admission rejected by Host");
  await expect(dialog).toHaveAttribute("aria-busy", "false");
  expect(pageErrors).toEqual([]);
});

test("Host step snapshot keeps committed progress on failure and replaces the plan on retry", async ({
  page , outputPath }) => {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto(url);
  await page.getByRole("button", { name: "Open A" }).click();
  const failure = {
    code: 24117,
    data: {
      module: "project_storage",
      scenario: "convert",
      technicalDetail: "Upgrade from 2 to 3 failed",
      context: { projectId: "A", token: "abc123456" },
      sources: [{ message: "legacy row 17" }, { message: "checksum mismatch" }] },
    message: "Upgrade from 2 to 3 failed" };
  const first = {
    objectId: "project.layout",
    sourceVersion: "1",
    targetVersion: "3",
    committedVersion: "2",
    status: "failed",
    phase: "Convert",
    error: failure,
    steps: [
      {
        id: "project.layout.1-to-2",
        sourceVersion: "1",
        targetVersion: "2",
        status: "completed",
        phase: null,
        error: null },
      {
        id: "project.layout.2-to-3",
        sourceVersion: "2",
        targetVersion: "3",
        status: "failed",
        phase: "Convert",
        error: failure },
    ] };
  await page.evaluate(
    (object) =>
      (window as any).publish("A", "blocked", "Convert", 4, true, {
        objects: [object],
        error: object.error }),
    first,
  );
  const dialog = page.getByRole("dialog", { name: "项目打开未完成" });
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await expect(dialog.getByTitle("项目数据", { exact: true })).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "第 1/2 步 · 更新项目数据 已完成", exact: true }),
  ).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "第 2/2 步 · 更新项目数据 失败", exact: true }),
  ).toBeVisible();
  await expect(dialog).toContainText("Upgrade from 2 to 3 failed");
  const overallFailure = dialog.getByRole("alert").first();
  await expect(overallFailure.getByLabel("错误码: 24117")).toBeVisible();
  await overallFailure.getByRole("button", { name: "复制报错信息" }).click();
  const copied = JSON.parse(
    await page.evaluate(() => navigator.clipboard.readText()),
  );
  expect(copied.code).toBe(24117);
  expect(copied.module).toBe("project_storage");
  expect(copied.scenario).toBe("convert");
  expect(copied.diagnosticData).toContain("projectId");
  expect(copied.diagnosticData).not.toContain("abc123456");
  expect(copied.causes[0].causes[0].message).toBe("checksum mismatch");
  await page.screenshot({
    path: outputPath("sdable-storage-upgrade-step-failure.png"),
    animations: "disabled" });
  await dialog.getByRole("button", { name: "项目数据 失败", exact: true }).click();
  await dialog.getByText("技术详情", { exact: true }).click();
  await expect(dialog).toContainText("已提交版本：2");
  await page.evaluate(() =>
    (window as any).publish("A", "preparing", "Convert", 3, true, {
      objects: [] }),
  );
  await expect(dialog.getByRole("button", { name: "第 1/2 步 · 更新项目数据 已完成", exact: true })).toBeVisible();
  await page.evaluate((object) => {
    (window as any).retryProjectSnapshot = {
      ...(window as any).preparation.A,
      requestId: "request:A:retry",
      revision: 5,
      status: "preparing",
      phase: "Convert",
      error: null,
      finishedAtMs: null,
      objects: [
        {
          ...object,
          sourceVersion: "2",
          committedVersion: "2",
          status: "active",
          error: null,
          steps: [{ ...object.steps[1], status: "active", error: null }] },
      ] };
  }, first);
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  const retryDialog = page.getByRole("dialog", { name: "正在打开项目" });
  await retryDialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await expect(retryDialog.getByTitle("第 1/2 步 · 更新项目数据", { exact: true })).toHaveCount(0);
  await expect(retryDialog.getByRole("button", { name: "更新项目数据 进行中", exact: true })).toBeVisible();
  await expect(retryDialog).not.toContainText("Upgrade from 2 to 3 failed");
  await expect(retryDialog.getByRole("alert")).toHaveCount(0);
});

test("current format object does not display invented upgrade steps", async ({
  page }) => {
  await page.goto(url);
  await page.getByRole("button", { name: "Open A" }).click();
  await page.evaluate(() =>
    (window as any).publish("A", "preparing", "Open", 2, true, {
      objects: [
        {
          objectId: "project.layout",
          sourceVersion: "3",
          targetVersion: "3",
          committedVersion: "3",
          status: "completed",
          phase: null,
          error: null,
          steps: [] },
      ] }),
  );
  const dialog = page.getByRole("dialog", { name: "正在打开项目" });
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await expect(dialog.getByTitle("项目数据", { exact: true })).toBeVisible();
  await expect(dialog.getByText("更新项目数据")).toHaveCount(0);
  await expect(dialog.getByText("备份", { exact: true })).toHaveCount(0);
  await dialog.getByRole("button", { name: "项目数据 已完成", exact: true }).click();
  await dialog.getByText("技术详情", { exact: true }).click();
  await expect(dialog).toContainText("已提交版本：3");
});

test("long upgrade failure keeps details and return action usable in a narrow dark window", async ({
  page , outputPath }) => {
  await page.setViewportSize({ width: 420, height: 560 });
  await page.goto(url);
  await page.evaluate(() => {
    document.documentElement.dataset.theme = "dark";
  });
  await page.getByRole("button", { name: "Open A" }).click();
  const longError =
    "Upgrade failed: " + "integrity mismatch in project data; ".repeat(14);
  await page.evaluate((detail) => {
    const error = {
      code: 24117,
      data: {
        module: "project_storage",
        scenario: "verify",
        technicalDetail: detail },
      message: detail };
    (window as any).publish("A", "blocked", "Verify", 4, true, {
      error,
      objects: [
        {
          objectId: "project.layout",
          sourceVersion: "legacy-project-collection",
          targetVersion: "3",
          committedVersion: "2",
          status: "failed",
          phase: "Verify",
          error,
          steps: [
            {
              id: "project.layout.2-to-3",
              sourceVersion: "2",
              targetVersion: "3",
              status: "failed",
              phase: "Verify",
              error },
          ] },
      ] });
  }, longError);
  const dialog = page.getByRole("dialog", { name: "项目打开未完成" });
  const returnToProjects = dialog.getByRole("button", { name: "返回项目列表" });
  await expect(returnToProjects).toBeVisible();
  await expect(returnToProjects).toHaveCSS("min-height", "32px");
  await expect(returnToProjects).toHaveCSS("border-top-width", "1px");
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog.getByRole("button", { name: "更新项目数据 失败", exact: true }).click();
  await dialog.getByText("技术详情", { exact: true }).click();
  await expect(dialog).toContainText("来源 2 → 目标 3");
  expect(
    await dialog.evaluate((node) => node.scrollWidth <= node.clientWidth + 1),
  ).toBe(true);
  const actionBounds = await returnToProjects.boundingBox();
  expect(actionBounds).not.toBeNull();
  expect(actionBounds!.y + actionBounds!.height).toBeLessThanOrEqual(560);
  await page.screenshot({
    path: outputPath("sdable-storage-upgrade-narrow-dark.png"),
    animations: "disabled" });
});
