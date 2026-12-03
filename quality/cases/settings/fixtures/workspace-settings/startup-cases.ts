import { test } from "../../../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { create, save, startTest } from "./actions";
export function registerWorkspaceStartupCases(fixtureUrl: () => string) {
  test("Startup graph owns one test trigger and integration stays outside the aligned form", async ({
    page, outputPath }) => {
    await page.goto(fixtureUrl());
    await expect(
      page.getByRole("button", { name: "测试", exact: true }),
    ).toBeDisabled();
    await create(page, "tauri");
    const form = page.locator(".bundle-configuration-panel");
    await expect(form.getByText("检查集成")).toHaveCount(0);
    const host = await page
      .locator(".service-dialog__scroll > label input")
      .first()
      .boundingBox();
    const inside = await form.getByLabel("工作目录").boundingBox();
    expect(Math.abs(host!.x - inside!.x)).toBeLessThan(2);
    expect(Math.abs(host!.width - inside!.width)).toBeLessThan(2);
    await page
      .locator(".service-dialog__scroll")
      .evaluate((el) => (el.scrollTop = 0));
    await page
      .locator(".service-dialog")
      .screenshot({ path: outputPath("service-schema-zh-light.png") });
    await page.screenshot({ path: outputPath("workspace-form-top.png") });
    await save(page);
    await expect(page.locator(".service-dialog__status")).toHaveText(
      "配置已保存",
    );
    await page.getByRole("button", { name: "关闭", exact: true }).click();
    await page.screenshot({ path: outputPath("workspace-debug.png") });
    await page.getByRole("button", { name: "检查集成", exact: true }).click();
    await expect(page.locator(".bundle-integration-review")).toBeVisible();
    await page
      .locator(".bundle-integration-review")
      .getByRole("button", { name: "关闭", exact: true })
      .click();
    await expect(
      page
        .locator(".workspace-graph")
        .getByRole("button", { name: "测试", exact: true }),
    ).toHaveCount(1);
    await page.screenshot({ path: outputPath("workspace-integration.png") });
  });

  test("Workflow failure retains logs and explicit retry refreshes authoritative readiness", async ({
    page,
  }) => {
    await page.goto(fixtureUrl());
    await create(page, "backend");
    await page.getByRole("checkbox", { name: "默认启用" }).check();
    await save(page);
    await expect(page.locator(".service-dialog__status")).toHaveText(
      "配置已保存",
    );
    await page.getByRole("button", { name: "关闭", exact: true }).click();
    await page.evaluate(() => {
      (window as any).failTest = true;
    });
    await startTest(page);
    const dialog = page.locator(".startup-test-dialog");
    await expect(dialog).toContainText("失败 · 启动");
    await expect(dialog.locator(".startup-test__logs")).toContainText(
      "start refused",
    );
    await expect(
      dialog.getByRole("button", { name: "完成", exact: true }),
    ).toBeDisabled();
    await expect(
      dialog.getByRole("button", { name: "取消", exact: true }),
    ).toHaveCount(0);
    await dialog.getByRole("button", { name: "关闭", exact: true }).click();
    await page.getByRole("button", { name: "查看测试详情" }).click();
    await expect(dialog).toContainText("失败 · 启动");
    await dialog.getByRole("button", { name: "关闭", exact: true }).click();
    await page.evaluate(() => {
      (window as any).failTest = false;
    });
    await startTest(page);
    await expect(dialog).toContainText("通过 · 清理");
    await expect(
      dialog.getByRole("button", { name: "完成", exact: true }),
    ).toBeEnabled();
  });

  test("Group test displays all selected nodes and retains result with a version warning", async ({
    page, outputPath }) => {
    await page.goto(fixtureUrl());
    for (const name of ["backend", "web"]) {
      await create(page, name);
      await page.getByRole("checkbox", { name: "默认启用" }).check();
      await save(page);
      await expect(page.locator(".service-dialog__status")).toHaveText(
        "配置已保存",
      );
      await page.getByRole("button", { name: "关闭", exact: true }).click();
    }
    await page.getByRole("button", { name: "测试", exact: true }).click();
    await expect(
      page
        .locator(".startup-test-dialog")
        .getByRole("button", { name: "关闭", exact: true }),
    ).toHaveCount(0);
    await expect(
      page.locator(".startup-test-dialog__footer button"),
    ).toHaveText(["取消", "下一步"]);
    await expect(
      page.locator(".startup-test-dialog__footer button").first(),
    ).toHaveClass(/purpose-assist/);
    expect(
      await page.evaluate(
        () =>
          (window as any).calls.filter(
            (c: any) => c.name === "test_project_startup",
          ).length,
      ),
    ).toBe(0);
    await page.screenshot({ path: outputPath("startup-test-branch.png") });
    await page.getByRole("button", { name: "下一步", exact: true }).click();
    const dialog = page.locator(".startup-test-dialog");
    await expect(dialog).toContainText("通过 · 清理");
    await expect(dialog.locator(".startup-test__line--major li")).toHaveCount(
      4,
    );
    await expect(
      dialog.getByRole("button", { name: "取消", exact: true }),
    ).toHaveCount(0);
    await dialog
      .locator(".startup-test__line--major")
      .getByRole("button", { name: "backend", exact: true })
      .click();
    await expect(
      dialog.locator(".startup-test__line--minor li[data-state=complete]"),
    ).toHaveCount(3);
    await page.screenshot({
      path: outputPath("startup-test-multiple.png"),
      fullPage: true,
    });
    await expect(
      dialog.getByRole("button", { name: "关闭", exact: true }),
    ).toHaveCount(0);
    await dialog.getByRole("button", { name: "完成", exact: true }).click();
    await page.evaluate(() => {
      (window as any).bundleVersion = "2.1.0";
      (window as any).refresh();
    });
    await expect(page.locator(".startup-test__toolbar")).toContainText(
      "已测试 Preview 2.0.0，当前为 2.1.0",
    );
    await expect(page.locator(".startup-test__summary")).toContainText("通过");
    await expect(
      page.getByRole("button", { name: "测试", exact: true }),
    ).toBeEnabled();
    await page.evaluate(() => {
      (window as any).stale = true;
      (window as any).refresh();
    });
    await expect(page.locator(".startup-test__toolbar")).toContainText(
      "上次结果仅供查看",
    );
    await page.getByRole("button", { name: "查看测试详情" }).click();
    await expect(dialog.locator(".startup-test__line--major li")).toHaveCount(
      4,
    );
    await dialog.getByRole("button", { name: "完成", exact: true }).click();
    await expect(
      page.getByRole("heading", { name: "启动项", exact: true }),
    ).toHaveCount(1);
    await expect(page.locator(".workspace-graph header")).toHaveCount(0);
    const cards = page.locator(".preview-bundle-row"),
      a = await cards.nth(0).boundingBox(),
      b = await cards.nth(1).boundingBox();
    expect(Math.abs(a!.x - b!.x)).toBeLessThan(1);
    expect(b!.y).toBeGreaterThan(a!.y);
    await expect(cards.locator("strong")).toHaveText(["web", "tauri"]);
    await expect(
      page.getByRole("img", { name: "浏览器", exact: true }),
    ).toBeVisible();
    await expect(
      page.getByRole("img", { name: "Tauri", exact: true }),
    ).toBeVisible();
  });

  test("startup test lines fit the dialog and graph has one container border", async ({
    page, outputPath }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.goto(fixtureUrl());
    await create(page, "web");
    await page.getByRole("checkbox", { name: "默认启用" }).check();
    await save(page);
    await page.getByRole("button", { name: "关闭", exact: true }).click();
    expect(
      await page
        .locator(".workspace-graph__viewport")
        .evaluate((el) => getComputedStyle(el).borderWidth),
    ).toBe("0px");
    await startTest(page);
    const dialog = page.locator(".startup-test-dialog");
    await expect(dialog).toContainText("通过 · 清理");
    await expect(dialog.locator(".startup-test__content")).toHaveCSS(
      "border-top-width",
      "0px",
    );
    expect(
      await dialog
        .locator(".startup-test__line--minor")
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    ).toBe(true);
    await page.screenshot({ path: outputPath("startup-test-wide.png") });
  });
}
