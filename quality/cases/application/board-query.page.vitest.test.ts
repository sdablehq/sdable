import { beforeAll, afterAll, beforeEach } from "vitest";
import { test, type UiFixtures } from "../../fixtures/browser/ui-test.ts";
import { expect, type Page } from "@playwright/test";
import {
  browserFixtureConfig,
  prepareBrowserFixture,
  type PreparedBrowserFixture,
} from "../../config/browser-fixture.ts";

let server: PreparedBrowserFixture;
beforeAll(async () => {
  server = await prepareBrowserFixture(
    browserFixtureConfig(
      new URL("./fixtures/board-query/entry.tsx", import.meta.url),
    ),
  );
});
afterAll(() => server?.close());
test.override("contextOptions", { viewport: { width: 1450, height: 900 } });
beforeEach<UiFixtures>(async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-09-22T17:32:18.567+08:00"));
  await page.goto(server.resolvedUrls!.local[0]!);
  await expect(page.locator(".board-card-shell")).toHaveCount(150);
});

async function applyRange(page: Page, label: string) {
  await page.getByRole("button", { name: /^筛选:/ }).click();
  await page.getByRole("button", { name: label, exact: true }).click();
  await page.getByRole("button", { name: "应用", exact: true }).click();
}
async function openList(page: Page) {
  await page.getByRole("button", { name: "全部变更", exact: true }).click();
  const panel = page.locator(".project-change-list__panel");
  await expect(panel.locator(".project-change-list__row")).toHaveCount(20);
  return panel;
}

test("dismissing a filter draft preserves the applied range and query", async ({
  page,
}) => {
  const filter = page.getByRole("button", { name: /^筛选:/ });
  const original = await filter.getAttribute("aria-label");
  const requests = await page.evaluate(() => window.queryLog.length);
  await filter.click();
  await page.getByRole("button", { name: "今天", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(filter).toBeFocused();
  await expect(filter).toHaveAttribute("aria-label", original!);
  expect(await page.evaluate(() => window.queryLog.length)).toBe(requests);
});

test("reapplying a relative range evaluates now again", async ({ page }) => {
  const before = await page.evaluate(() =>
    window.queryLog.findLast((query) => query.stage === "Done")!,
  );
  const now = await page.evaluate(() => Date.now() + 60_000);
  await page.clock.setFixedTime(now);
  await applyRange(page, "最近 7 天");
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          window.queryLog.findLast((query) => query.stage === "Done")
            ?.stageEnteredBeforeMs,
      ),
    )
    .toBe(now + 1);
  expect(before.stageEnteredBeforeMs).not.toBe(now + 1);
});

test("a cursor expiry restarts the Done window", async ({ page }) => {
  const done = page.locator(".board-column--done");
  const reads = await page.evaluate(
    () => window.queryLog.filter((query) => query.stage === "Done").length,
  );
  await page.evaluate(() => {
    window.queryExpire = true;
  });
  await done.getByRole("button", { name: "加载更多", exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(
        () => window.queryLog.filter((query) => query.stage === "Done").length,
      ),
    )
    .toBe(reads + 2);
  await expect(done).toHaveAttribute("aria-busy", "false");
  expect(
    await page.evaluate(
      () => window.queryLog.findLast((query) => query.stage === "Done")?.cursor,
    ),
  ).toBeNull();
  await expect(done.locator(".board-card__title").first()).toHaveText(
    "Done change 0",
  );
});

test("a fixed start with now as the end retains only the fixed bound on refresh", async ({
  page,
}) => {
  await page.getByRole("button", { name: /^筛选:/ }).click();
  await page.getByRole("button", { name: "开始日期", exact: true }).click();
  await page
    .locator(".rdp-day:not([data-outside]) .rdp-day_button")
    .first()
    .click();
  await page.getByRole("button", { name: "应用", exact: true }).click();
  await expect(page.locator('.board-column[aria-busy="true"]')).toHaveCount(0);
  const initial = await page.evaluate(() =>
    window.queryLog.findLast((query) => query.stage === "Draft")!,
  );
  const now = await page.evaluate(() => Date.now() + 60_000);
  await page.clock.setFixedTime(now);
  await page.evaluate(() => window.queryNotify());
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          window.queryLog.findLast((query) => query.stage === "Draft")
            ?.stageEnteredBeforeMs,
      ),
    )
    .toBe(now + 1);
  expect(
    await page.evaluate(
      () =>
        window.queryLog.findLast((query) => query.stage === "Draft")
          ?.stageEnteredFromMs,
    ),
  ).toBe(initial.stageEnteredFromMs);
});

test("list detail return restores the selected page, scroll and focus", async ({
  page,
}) => {
  const panel = await openList(page);
  const rows = panel.locator(".project-change-list__row");
  await panel.locator(".rc-pagination-item-3").click();
  await expect(rows.first()).toContainText("history 40");
  await panel.locator(".project-change-list__rows").evaluate((el) => {
    el.scrollTop = 120;
  });
  const scroll = await panel
    .locator(".project-change-list__rows")
    .evaluate((el) => el.scrollTop);
  await rows.nth(5).click();
  await page.getByRole("button", { name: "Close detail" }).click();
  await expect(panel.locator(".rc-pagination-item-active")).toHaveText("3");
  expect(
    await panel
      .locator(".project-change-list__rows")
      .evaluate((el) => el.scrollTop),
  ).toBe(scroll);
  await expect(rows.nth(5).getByRole("button")).toBeFocused();
});

test("list page size survives an actual page reload", async ({ page }) => {
  const panel = await openList(page);
  await panel.locator("footer").getByRole("combobox").click();
  await page.getByRole("option", { name: "50", exact: true }).click();
  await expect(panel.locator(".project-change-list__row")).toHaveCount(50);
  await page.reload();
  await page.getByRole("button", { name: "全部变更", exact: true }).click();
  await expect(panel.locator(".project-change-list__row")).toHaveCount(50);
  expect(
    await page.evaluate(
      () =>
        window.queryLog.findLast((query) => query.page !== undefined)?.limit,
    ),
  ).toBe(50);
});

test("list search exposes an empty result", async ({ page }) => {
  const panel = await openList(page);
  await panel.getByRole("searchbox").fill("no match");
  await expect(panel.getByText("没有匹配的变更")).toBeVisible();
  await expect(panel.locator(".project-change-list__row")).toHaveCount(0);
});

test("a failed list refresh keeps readable rows and retries the query", async ({
  page,
}) => {
  const panel = await openList(page);
  await page.evaluate(() => {
    window.queryFailures = true;
  });
  await panel.getByRole("button", { name: "搜索", exact: true }).click();
  await expect(panel.getByText("以下为上次读取结果，尚未更新")).toBeVisible();
  await expect(panel.locator(".project-change-list__row")).toHaveCount(20);
  await page.evaluate(() => {
    window.queryFailures = false;
  });
  await panel.getByRole("button", { name: "重试", exact: true }).click();
  await expect(panel.getByRole("alert")).toHaveCount(0);
  await expect(panel.locator(".project-change-list__row")).toHaveCount(20);
});
