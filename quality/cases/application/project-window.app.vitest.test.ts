import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect, type Page } from "@playwright/test";
import { inject } from "vitest";
import { installProjectWindowFixture } from "./fixtures/projectWindowFixture";

const server = { url: inject("uiApplicationUrl") };

async function openBoard(page: Page, projectIndex = 0) {
  await page.locator(".project-item").nth(projectIndex).click();
  await page.locator('.desk-rail [data-section="ship"]').click();
  await expect(page.locator(".board-columns > .board-column")).toHaveCount(4);
  await expect(page.locator(".project-opening-dialog")).toHaveCount(0);
}

async function layout(page: Page) {
  return page.locator(".board-columns").evaluate(element => {
    const canvas = element.closest<HTMLElement>(".board-main__canvas")!;
    const columns = [...element.children].map(node => { const { width, top, left, right } = node.getBoundingClientRect(); return { width, top, left, right }; });
    return { columns, canvasWidth: canvas.clientWidth, scrollWidth: canvas.scrollWidth, scrollLeft: canvas.scrollLeft,
      canvasRight: canvas.getBoundingClientRect().right, viewport: window.innerWidth };
  });
}

for (const options of [{ width: 1920 }, { width: 1280 }, { width: 700 }, { width: 1920, scale: 2, x: -3840, y: 48 }, { width: 1280, scale: 1.25, x: 3000 }]) {
  test(`进入项目即使用当前屏幕工作区全宽，切换看板保留宽度 ${JSON.stringify(options)}`, async ({ page, installScenarioPageIpc, outputPath, annotate }) => {
    const native = await installProjectWindowFixture(page, installScenarioPageIpc, options);
    await page.goto(`${server.url}?scenario=library-empty`);
    await expect(page.locator(".project-item")).toHaveCount(2);
    await expect.poll(() => native.calls.filter(call => call.command === "set_position").length).toBeGreaterThan(0);
    expect(native.inner).toEqual({ width: 420 * native.scale, height: 720 * native.scale });
    native.calls.length = 0;
    await page.locator(".project-item").first().click();
    await expect.poll(() => native.inner.width).toBe(native.workArea.size.width);
    await native.settled();
    expect(native.calls.some(call => call.command === "set_position")).toBe(true);
    const writes = native.calls.filter(call => call.command === "set_size").length;
    await page.locator('.desk-rail [data-section="ship"]').click();
    await expect(page.locator(".board-columns > .board-column")).toHaveCount(4);
    expect(native.calls.filter(call => call.command === "set_size")).toHaveLength(writes);
    await expect(page.locator(".project-window-error")).toHaveCount(0);
    await native.settled();
    const measured = await layout(page);
    const widths = measured.columns.map(column => column.width);
    expect(widths).toEqual([240, 240, 240, 240]);
    expect(native.minimum.width).toBe(380 * native.scale);
    expect(new Set(measured.columns.map(column => column.top)).size).toBe(1);
    expect(native.inner.width).toBe(native.workArea.size.width);
    if (options.width >= 1280) {
      expect(measured.scrollWidth).toBeLessThanOrEqual(measured.canvasWidth + 1);
      expect(measured.columns.at(-1)!.right).toBeLessThanOrEqual(measured.canvasRight);
    } else {
      expect(measured.scrollWidth).toBeGreaterThan(measured.canvasWidth);
      expect(measured.columns.at(-1)!.right).toBeGreaterThan(measured.canvasRight);
      const filter = page.locator(".board-time-filter__trigger");
      const initialFilter = await filter.boundingBox();
      expect(initialFilter).not.toBeNull();
      await page.locator(".board-main__canvas").hover();
      await page.mouse.wheel(10_000, 0);
      await expect.poll(async () => (await layout(page)).scrollLeft).toBeGreaterThan(0);
      const scrolled = await layout(page);
      expect(scrolled.columns.at(-1)!.right).toBe(scrolled.canvasRight - 20);
      expect(scrolled.columns.map(column => column.width)).toEqual(widths);
      expect(await filter.boundingBox()).toEqual(initialFilter);
      console.info("board horizontal scroll", options, measured, scrolled);
    }
    expect(native.position.x).toBeGreaterThanOrEqual(native.workArea.position.x);
    expect(native.position.y).toBeGreaterThanOrEqual(native.workArea.position.y);
    expect(native.position.x + native.inner.width + native.frame.width).toBeLessThanOrEqual(native.workArea.position.x + native.workArea.size.width);
    expect(native.position.y + native.inner.height + native.frame.height).toBeLessThanOrEqual(native.workArea.position.y + native.workArea.size.height);
    expect(native.inner.height).toBe(900 * native.scale);
    await page.screenshot({ path: outputPath("board.png") });
    await annotate("observed-layout", { body: JSON.stringify({ source: "browser-with-simulated-native-boundary", options, native, measured }, null, 2), contentType: "application/json" });
    await page.locator(".board-card").first().scrollIntoViewIfNeeded();
    await page.locator(".board-card").first().click();
    await expect(page.locator('.change-workspaces[data-view="detail"]')).toBeVisible();
  });
}

test("首次完成后保留手动尺寸，已有恢复入口恢复 Projects 后可重开同一或另一项目", async ({ page, installScenarioPageIpc }) => {
  const native = await installProjectWindowFixture(page, installScenarioPageIpc);
  await page.goto(`${server.url}?scenario=library-empty`);
  await openBoard(page);
  await expect.poll(async () => { const value = await layout(page); return value.scrollWidth <= value.canvasWidth; }).toBe(true);
  await native.settled();
  await native.manualSize(1100, 800);
  const writes = native.calls.filter(call => ["set_size", "set_position"].includes(call.command)).length;
  await page.locator('.desk-rail [data-section="book"]').press("ArrowRight");
  await page.getByRole("button", { name: "原则", exact: true }).click();
  await expect(page.locator(".board-columns")).toHaveCount(0);
  await page.locator('.desk-rail [data-section="ship"]').click();
  await expect(page.locator(".board-columns")).toBeVisible();
  await page.evaluate(() => (window as any).windowFixture.refresh());
  await expect(page.locator(".board-card").first()).toBeVisible();
  expect(native.inner).toEqual({ width: 1100, height: 800 });
  expect(native.calls.filter(call => ["set_size", "set_position"].includes(call.command)).length).toBe(writes);
  expect(await page.getByRole("button", { name: "返回项目列表", exact: true }).count()).toBe(0);
  await page.evaluate(() => (window as any).windowFixture.blockProject((window as any).windowFixture.projects[0].id));
  await page.getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect.poll(() => native.inner).toEqual({ width: 420, height: 720 });
  await page.evaluate(() => (window as any).windowFixture.recoverProject((window as any).windowFixture.projects[0].id));
  await openBoard(page);
  await expect.poll(() => native.inner.width).toBeGreaterThan(1100);
  await expect(page.locator(".project-window-error")).toHaveCount(0);
  await page.evaluate(() => (window as any).windowFixture.blockProject((window as any).windowFixture.projects[0].id));
  await page.getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect.poll(() => native.inner).toEqual({ width: 420, height: 720 });
  native.workArea.size.width = 1280;
  await openBoard(page, 1);
  await expect.poll(() => native.inner).toEqual({ width: 1280, height: 900 });
  await expect(page.locator(".project-window-error")).toHaveCount(0);
});

test("窗口边界失败保留诊断和重试，重试失败后仍可再次恢复", async ({ page, installScenarioPageIpc, outputPath }) => {
  const native = await installProjectWindowFixture(page, installScenarioPageIpc);
  native.fail = "current_monitor";
  await page.goto(`${server.url}?scenario=library-empty`);
  const feedback = page.locator(".project-window-error");
  await expect(feedback).toContainText("窗口调整未完成");
  await expect(page.locator(".project-item")).toHaveCount(2);
  await feedback.getByText("查看详情", { exact: true }).click();
  await expect(feedback).toContainText("Controlled window failure: current_monitor");
  await feedback.getByRole("button", { name: "重试", exact: true }).click();
  await expect(feedback.getByRole("button", { name: "重试", exact: true })).toBeEnabled();
  await expect(feedback).toContainText("窗口调整未完成");
  native.fail = null;
  await feedback.getByRole("button", { name: "重试", exact: true }).click();
  await expect(feedback).toHaveCount(0);
  native.fail = "set_position";
  await openBoard(page);
  await expect(feedback).toContainText("窗口调整未完成");
  expect(native.inner.width).toBeGreaterThan(420);
  await page.screenshot({ path: outputPath("retry.png") });
  native.fail = null;
  await feedback.getByRole("button", { name: "重试", exact: true }).click();
  await expect(feedback).toHaveCount(0);
  await expect.poll(async () => { const value = await layout(page); return value.scrollWidth <= value.canvasWidth; }).toBe(true);
});

test("旧 Board 原生请求迟到后由 Projects 目标收敛", async ({ page, installScenarioPageIpc }) => {
  const native = await installProjectWindowFixture(page, installScenarioPageIpc);
  await page.goto(`${server.url}?scenario=library-empty`);
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect.poll(() => native.calls.filter(call => call.command === "set_position").length).toBeGreaterThan(0);
  let release!: () => void;
  native.hold = { command: "set_size", release: new Promise<void>(resolve => { release = resolve; }), pending: false };
  await openBoard(page);
  await expect.poll(() => native.hold?.pending).toBe(true);
  await page.evaluate(() => (window as any).windowFixture.blockProject((window as any).windowFixture.projects[0].id));
  await page.getByRole("button", { name: "返回项目列表", exact: true }).click();
  native.hold = null;
  release();
  await expect.poll(() => native.inner).toEqual({ width: 420, height: 720 });
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect(page.locator(".project-window-error")).toHaveCount(0);
});
