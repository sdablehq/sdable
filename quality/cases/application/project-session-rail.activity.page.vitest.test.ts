import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { url, expectVisibleFocusRing, expectSharedAreaTitle } from "./fixtures/project-session-rail/setup.ts";

declare const window: Window & {
  setRailRunning: (running: boolean) => void;
  selectFixtureSession: (sessionId: string | null) => void;
  publishTurnOutcome: (sessionId: string, turnId: string, outcome?: "completed" | "failed" | "interrupted") => void;
  startSession: (id: string, startedAtMs: number) => void;
  finishSession: (id: string) => void;
  holdPageRead: () => void;
  releasePageRead: () => void;
  publishForeignActivity: (sessionId: string) => void;
  lastSnapshotSessionIds: string[];
};

test("project sessions reveal ten at a time and the full right list scrolls", async ({
  page }) => {
  await page.goto(url);
  const group = page.locator(".chat-change-group--project");
  const sessions = group.locator(".global-work-item");
  const more = group.getByRole("button", { name: "显示更多" });
  const scroll = page.locator(".chat-session-scroll");
  const newSession = page.locator(".chat-rail-new-session-region");
  const showMorePadding = () =>
    page.evaluate(() => {
      const list = document.querySelector<HTMLElement>(".chat-session-scroll")!;
      const button = document.querySelector<HTMLElement>(
        ".chat-change-group--project .chat-change-group__next-page",
      )!;
      const listBox = list.getBoundingClientRect();
      const buttonBox = button.getBoundingClientRect();
      return {
        left: buttonBox.left - listBox.left,
        right: listBox.left + list.clientWidth - buttonBox.right,
      };
    });
  const expectSymmetricShowMore = async () => {
    await expect
      .poll(async () => {
        const padding = await showMorePadding();
        return Math.abs(padding.left - padding.right);
      })
      .toBeLessThanOrEqual(1);
  };
  const expectNoReturnToLatest = async () =>
    await expect(group.locator("button", { hasText: "返回最新" })).toHaveCount(0);
  await expect(sessions).toHaveCount(10);
  const snapshotSessionIds = () =>
    page.evaluate(
      () =>
        (window as typeof window & { lastSnapshotSessionIds: string[] })
          .lastSnapshotSessionIds,
    );
  const displayedSessions = (count: number) =>
    Array.from({ length: count }, (_, index) => `project-session-${index + 1}`);
  await expect.poll(snapshotSessionIds).toContain("project-session-1");
  const initialSnapshotIds = await snapshotSessionIds();
  expect(initialSnapshotIds).toEqual(
    expect.arrayContaining([...displayedSessions(10), "change-session"]),
  );
  expect(initialSnapshotIds).not.toContain("project-session-11");
  expect(initialSnapshotIds).not.toContain("many-session-0");
  expect(initialSnapshotIds).not.toContain("guide-session");
  await expect(more).toBeVisible();
  await expectNoReturnToLatest();
  await expectSymmetricShowMore();
  await more.click();
  await expect(sessions).toHaveCount(20);
  await expectNoReturnToLatest();
  await expectSymmetricShowMore();
  await page.evaluate(() => {
    document.querySelector<HTMLElement>(".board-shell")!.style.width = "200px";
  });
  await expectSymmetricShowMore();
  await page.evaluate(() => {
    document.querySelector<HTMLElement>(".board-shell")!.style.width = "300px";
  });
  await expect
    .poll(snapshotSessionIds)
    .toEqual(expect.arrayContaining(displayedSessions(20)));
  await more.click();
  await expect(sessions).toHaveCount(23);
  await expectNoReturnToLatest();
  await expect
    .poll(snapshotSessionIds)
    .toEqual(
      expect.arrayContaining([...displayedSessions(22), "legacy-session"]),
    );
  await expect(more).toHaveCount(0);
  await expectNoReturnToLatest();
  const headerTop = (await newSession.boundingBox())!.y;
  await sessions.last().scrollIntoViewIfNeeded();
  const position = await scroll.evaluate((element) => ({
    top: element.scrollTop,
    max: element.scrollHeight - element.clientHeight }));
  expect(position.max).toBeGreaterThan(0);
  expect(position.top).toBeGreaterThan(0);
  await expect(sessions.last()).toBeInViewport();
  await expect(
    sessions.last().locator(".global-work-item__legacy"),
  ).toHaveCount(1);
  await expect(
    sessions.last().locator(".global-work-item__indicator"),
  ).toHaveCSS("background-image", "none");
  expect((await newSession.boundingBox())!.y).toBe(headerTop);
});
for (const running of [true, false]) {
  test(`${running ? "当前工作" : "项目会话"}标题左右边界、中央与键盘只切换本区`, async ({ page }) => {
    await page.goto(url + (running ? "?rail-boundaries" : "?many-running"));
    const global = page.locator(".chat-change-group--project");
    const group = running ? page.locator(".chat-change-running") : global;
    const header = group.locator(":scope > .chat-change-group__header");
    const title = header.locator(".chat-change-group__project-toggle");
    const other = page.locator(running ? ".chat-session-scroll" : ".chat-change-running__list");
    await global.locator(".global-work-item").first().click();
    await other.evaluate(el => { el.scrollTop = 24; });
    const scrollTop = () => other.evaluate(el => el.scrollTop);
    expect(await scrollTop()).toBe(24);
    const originalWidth = (await header.boundingBox())!.width;
    for (const action of ["left", "right", "center", "Enter", "Space"]) {
      for (const expanded of [false, true]) {
        await expectSharedAreaTitle(title);
        if (action === "Enter" || action === "Space") {
          await title.press(action);
          await expect(title).toBeFocused();
        } else {
          await header.scrollIntoViewIfNeeded();
          const box = (await header.boundingBox())!;
          const offset = action === "left" ? 1 : action === "right" ? box.width - 1 : box.width / 2;
          await page.mouse.click(box.x + offset, box.y + box.height / 2);
        }
        await expect(title).toHaveAttribute("aria-expanded", String(expanded));
        if (running) await expect(title).toHaveText(expanded ? "当前工作" : "当前工作2 项待答复");
        await expect(group.getByRole("searchbox")).toHaveCount(0);
        expect(await scrollTop()).toBe(24);
        expect(await page.evaluate(() => (window as any).selectedProjectSession)).toBe("project-session-1");
      }
    }
    if (!running) {
      await header.getByRole("button", { name: "搜索项目会话" }).click();
      await expect(group.getByRole("searchbox")).toBeFocused();
      expect((await title.boundingBox())!.width).toBeCloseTo(originalWidth, 1);
      await expect(title).toHaveAttribute("aria-expanded", "true");
    }
    await expect(global.locator(".global-work-item").first()).toHaveAttribute("aria-current", "page");
    expect(await page.evaluate(() => (window as any).openNewSessionCalls)).toBe(0);
  });
}
test("project discussion title only toggles its Session group", async ({
  page }) => {
  await page.goto(url);
  const group = page.locator(".chat-change-group--project");
  const title = group.getByRole("button", { name: "项目会话", exact: true });
  const sessions = group.locator(".global-work-item");
  const more = group.getByRole("button", { name: "显示更多" });
  await expect(title).toHaveAttribute("aria-expanded", "true");
  await more.click();
  await expect(sessions).toHaveCount(20);
  await title.click();
  await expect(title).toHaveAttribute("aria-expanded", "false");
  await expect(title.locator(".disclosure-chevron")).toHaveCount(0);
  const titleBox = await title
    .locator(".chat-change-group__title")
    .boundingBox();
  const buttonBox = await title.boundingBox();
  expect(
    Math.abs(
      titleBox!.x + titleBox!.width / 2 - (buttonBox!.x + buttonBox!.width / 2),
    ),
  ).toBeLessThan(2);
  await expect(sessions).toHaveCount(0);
  await expect(more).toHaveCount(0);
  expect(
    await page.evaluate(() => (window as any).selectedProjectSession),
  ).toBeNull();

  await title.press("Enter");
  await expect(title).toHaveAttribute("aria-expanded", "true");
  await expect(sessions).toHaveCount(20);
  await sessions.first().click();
  expect(
    await page.evaluate(() => (window as any).selectedProjectSession),
  ).toBe("project-session-1");
  await title.focus();
  await title.press("Space");
  await expect(title).toHaveAttribute("aria-expanded", "false");
  expect(
    await page.evaluate(() => (window as any).selectedProjectSession),
  ).toBe("project-session-1");
});
test("a newly established running project Session reaches the first row before settlement", async ({
  page }) => {
  await page.goto(url);
  const group = page.locator(".chat-change-group--project");
  await page.evaluate(() =>
    (window as unknown as { establish: () => void }).establish(),
  );
  await expect(group.locator(".global-work-item").first()).toContainText(
    "Fresh running session",
  );
  await expect(
    group
      .locator(".global-work-item")
      .first()
      .locator(".global-work-item__running"),
  ).toHaveCount(1);
  const saved = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("sdable:chat-rail:project-1") ?? "null"),
  );
  expect(saved.sessions.project[0]).toBe("fresh-session");
  await page.reload();
  await expect(group.locator(".global-work-item").first()).toContainText(
    "Fresh running session",
  );
});
test("列表读取在途时已展示会话的运行图标随提交活动亮灭", async ({ page }) => {
  await page.goto(url);
  const group = page.locator(".chat-change-group--project");
  const rows = group.locator(".global-work-item");
  await expect(rows).toHaveCount(10);
  await rows.nth(1).click();
  await expect(group.locator(".global-work-item--current")).toContainText("Project session 2");
  await page.evaluate(() => window.holdPageRead());
  await page.evaluate(() => window.startSession("project-session-2", 100));
  await expect(rows.first()).toContainText("Project session 2");
  await expect(rows.first().locator(".global-work-item__running")).toHaveCount(1);
  await page.evaluate(() => window.publishForeignActivity("project-session-2"));
  await expect(rows.first().locator(".global-work-item__running")).toHaveCount(1);
  await page.evaluate(() => window.finishSession("project-session-2"));
  await expect(rows.first().locator(".global-work-item__running")).toHaveCount(0);
  await expect(group.locator(".global-work-item--current")).toContainText("Project session 2");
  await expect(rows).toHaveCount(10);
  await page.evaluate(() => window.releasePageRead());
});
test("Change 标题、WorkRound 摘要与无主 Session 行保持左线与状态指示", async ({
  page, outputPath }) => {
  await page.goto(url);
  const group = page
    .locator(".chat-change-running .chat-change-list > .chat-change-group")
    .first();
  const row = group.locator(".global-work-item").first();
  const summary = group.locator(".chat-change-group__work-round");
  await expect(summary).toHaveText("实现中 尚未送审");
  await expect(
    summary.locator(
      "[data-work-round-column='activity'] [data-work-round-icon='loading']",
    ),
  ).toHaveCount(1);
  await expect(
    summary.locator(
      "[data-work-round-column='review'] [data-work-round-icon='notSubmitted']",
    ),
  ).toHaveCount(1);
  await expect(
    summary.locator(".chat-change-group__work-round-column"),
  ).toHaveCount(2);
  await expect(
    summary.locator(".chat-change-group__work-round-spinner"),
  ).toHaveCount(1);
  await expect(group.locator(".chat-change-group__toggle")).toHaveCount(0);
  await expect(group.locator(".chat-change-group__header .disclosure-chevron")).toHaveCount(0);
  await expect(row.locator(".global-work-item__running")).toHaveCount(1);
  await expect(row.locator(".global-work-item__completion-pending")).toHaveCount(0);
  await expect(row.locator(".global-work-item__attention")).toHaveCount(1);
  const positions = await group.evaluate((element) => {
    const box = (selector: string) =>
      element.querySelector(selector)!.getBoundingClientRect();
    return {
      groupTitle: box(".chat-change-group__title-text").x,
      summary: box(".chat-change-group__work-round").x,
      summaryRight: box(".chat-change-group__work-round").right,
      activityRight: box("[data-work-round-column='activity']").right,
      activityText: box(".chat-change-group__work-round-text").x,
      review: box("[data-work-round-column='review']").x,
      reviewRight: box("[data-work-round-column='review']").right,
      sessionTitle: box(".global-work-item__title").x,
      sessionEnd: box(".global-work-item__title").right,
      indicator: box(".global-work-item__indicator").x,
      rowRight: box(".global-work-item").right };
  });
  expect(Math.abs(positions.summary - positions.groupTitle)).toBeLessThan(2);
  expect(positions.activityText).toBeGreaterThan(positions.summary);
  expect(positions.review - positions.activityRight).toBeGreaterThan(0);
  expect(positions.review - positions.activityRight).toBeLessThan(10);
  expect(positions.summaryRight - positions.reviewRight).toBeGreaterThan(20);
  expect(positions.sessionTitle).toBeGreaterThan(positions.summary);
  expect(positions.indicator).toBeGreaterThan(positions.sessionTitle);
  expect(positions.indicator).toBeGreaterThan(positions.sessionEnd);
  expect(positions.rowRight - positions.indicator).toBeLessThan(80);
  const columnTextColors = await summary.evaluate((element) =>
    [...element.querySelectorAll(".chat-change-group__work-round-text")].map(
      (node) => getComputedStyle(node).color,
    ),
  );
  expect(columnTextColors).toHaveLength(2);
  expect(columnTextColors[0]).not.toBe(columnTextColors[1]);
  const reviewIcon = await summary
    .locator("[data-work-round-column='review'] svg")
    .boundingBox();
  expect(Math.round(reviewIcon!.width)).toBe(12);
  expect(Math.round(reviewIcon!.height)).toBe(12);
  await expect(row.locator(".global-work-item__indicator")).toHaveCSS(
    "background-image",
    "none",
  );
  await expect(row.locator(".global-work-item__running")).toHaveCSS(
    "background-color",
    "rgba(0, 0, 0, 0)",
  );
  await expect(row.locator(".global-work-item__running")).not.toHaveCSS(
    "animation-name",
    "none",
  );
  await page.screenshot({ path: outputPath("session-rail-status.png") });
  await page.evaluate(() => {
    window.setRailRunning(false);
    window.publishTurnOutcome("change-session", "background");
  });
  await expect(row.locator(".global-work-item__completion-pending")).toHaveCount(1);
  await expect(row.locator(".global-work-item__running")).toHaveCount(0);
  await row.click();
  await expect(row.locator(".global-work-item__completion-pending")).toHaveCount(0);
  await expect(row.locator(".global-work-item__attention")).toHaveCount(1);
  await expect(
    group
      .locator(".global-work-item")
      .nth(0)
      .locator(".global-work-item__indicator"),
  ).toHaveCount(1);
  const idle = page
    .locator(".chat-change-group--project .global-work-item")
    .first();
  await expect(idle.locator(".global-work-item__indicator")).toHaveCount(0);
  expect(
    await row
      .locator(".global-work-item__title")
      .evaluate((element) => element.getBoundingClientRect().x),
  ).toBe(positions.sessionTitle);
});
test("overall and behavior Spaces share the right status placement", async ({
  page }) => {
  await page.goto(url);
  for (const space of ["guide", "settings", "specs", "principles"]) {
    await page.evaluate((value) => (window as any).setRailSpace(value), space);
    const row = page
      .locator(
        ".session-rail-panel:not(.session-rail-panel--leaving) .global-work-item",
      )
      .first();
    await expect(row).toContainText(space + " Session");
    await expect(row.locator(".global-work-item__running")).toHaveCount(1);
    const positions = await row.evaluate((element) => ({
      title: element
        .querySelector(".global-work-item__title")!
        .getBoundingClientRect().x,
      indicator: element
        .querySelector(".global-work-item__indicator")!
        .getBoundingClientRect().x }));
    expect(positions.indicator).toBeGreaterThan(positions.title);
  }
});
test("后台完成蓝点在查看后清除，重复完成不复亮，重启清空", async ({ page }) => {
  await page.goto(url + "?completion-reminder");
  await expect
    .poll(() => page.evaluate(() => window.lastSnapshotSessionIds))
    .toEqual(expect.arrayContaining(["change-session", "child-session"]));
  const row = page.locator(".chat-change-running .global-work-item").first();
  const dot = row.locator(".global-work-item__completion-pending");
  const ring = row.locator(".global-work-item__running");
  await expect(ring).toHaveCount(1);

  await page.evaluate(() => window.publishTurnOutcome("change-session", "first"));
  await expect(ring).toHaveCount(1);
  await expect(dot).toHaveCount(0);
  await page.evaluate(() => window.setRailRunning(false));
  await expect(dot).toHaveCount(1);
  await row.click();
  await expect(dot).toHaveCount(0);
  await page.locator(".subagent-rail-group__toggle").click();
  const child = page.getByRole("button", { name: /Child session/ });
  await expect(child).toBeVisible();

  await page.evaluate(() => {
    window.publishTurnOutcome("change-session", "foreground");
    window.selectFixtureSession(null);
  });
  await page.evaluate(() => {
    window.publishTurnOutcome("change-session", "first");
    window.publishTurnOutcome("change-session", "foreground");
    window.publishTurnOutcome("change-session", "failed", "failed");
    window.publishTurnOutcome("change-session", "interrupted", "interrupted");
    window.publishTurnOutcome("child-session", "child");
  });
  await expect(dot).toHaveCount(0);
  await expect(child.locator(".global-work-item__completion-pending")).toHaveCount(0);
  await page.evaluate(() => window.publishTurnOutcome("change-session", "next"));
  await expect(dot).toHaveCount(1);

  await page.reload();
  await expect(ring).toHaveCount(1);
  await page.evaluate(() => window.setRailRunning(false));
  await expect(ring).toHaveCount(0);
  await expect(dot).toHaveCount(0);
  await page.evaluate(() => window.publishTurnOutcome("change-session", "after-restart"));
  await expect(dot).toHaveCount(1);
});
test("项目会话只搜索已载入的标题，退出时还原批次、滚动与焦点", async ({ page }) => {
  await page.goto(url);
  const scroll = page.locator(".chat-session-scroll");
  const group = page.locator(".chat-change-group--project");
  const rows = group.locator(".global-work-item");
  const search = group.getByRole("button", { name: "搜索项目会话" });
  const more = group.getByRole("button", { name: "显示更多" });
  await more.click();
  await expect(rows).toHaveCount(20);
  await scroll.evaluate(el => { el.scrollTop = 12; });
  const before = await scroll.evaluate(el => el.scrollTop);
  await search.click();
  const input = group.getByRole("searchbox");
  await expect(input).toBeFocused();
  await expect(input).toHaveAccessibleDescription("仅搜索已载入的会话标题");
  await input.fill("  PROJECT SESSION 19 ");
  await expect(rows).toHaveCount(1);
  await expect(rows).toHaveText("Project session 19");
  await expect(more).toHaveCount(0);
  await input.fill("Project session 21");
  await expect(group.getByRole("status")).toHaveText("已载入的会话中没有匹配的标题");
  await expect(page.locator(".chat-change-running .global-work-item")).toHaveCount(1);
  await input.clear();
  await expect(rows).toHaveCount(20);
  expect(await scroll.evaluate(el => el.scrollTop)).toBe(before);
  await input.fill("Project session 18");
  await input.press("Escape");
  await expect(rows).toHaveCount(20);
  await expect(more).toBeVisible();
  await expect(search).toBeFocused();
  expect(await scroll.evaluate(el => el.scrollTop)).toBe(before);
});

test("当前工作调到上限后随可见内容缩短", async ({ page }) => {
  await page.goto(url);
  const area = page.locator(".chat-change-running");
  const grip = area.getByRole("separator");
  await grip.press("End");
  const initial = (await area.boundingBox())!.height;
  await area.getByRole("button", { name: "Change group", exact: true }).click();
  await expect.poll(async () => (await area.boundingBox())!.height).toBeLessThan(initial);
  const limited = Math.round((await area.boundingBox())!.height);
  await expect(grip).toHaveAttribute("aria-valuemax", String(limited));
  await grip.press("End");
  expect(Math.round((await area.boundingBox())!.height)).toBe(limited);
});

test("当前工作 Home 后折起，重开按新容器高度和实际内容恢复", async ({ page }) => {
  await page.goto(url);
  const area = page.locator(".chat-change-running");
  const title = area.locator(".chat-change-group__project-toggle");
  const grip = area.getByRole("separator");
  const selected = area.locator(".global-work-item").first();
  await selected.click();
  for (const height of [520, 236]) {
    await grip.press("Home");
    await expect(grip).toHaveAttribute("aria-valuenow", "96");
    await title.click();
    await expect(grip).toHaveCount(0);
    await page.locator(".board-shell").evaluate((el, h) => { el.style.height = h + "px"; }, height);
    await title.press("Enter");
    await expect(grip).toBeVisible();
    const { limit, content, actual } = await area.evaluate(el => {
      const list = el.querySelector(".chat-change-running__list")!;
      const actual = el.getBoundingClientRect().height;
      return {
        limit: el.parentElement!.clientHeight * 0.75,
        content: actual - list.getBoundingClientRect().height + list.firstElementChild!.getBoundingClientRect().height,
        actual,
      };
    });
    expect(content > limit).toBe(height === 236);
    expect(actual).toBeCloseTo(Math.min(content, limit), 0);
    await expect(grip).toHaveAttribute("aria-valuenow", String(Math.round(actual)));
    await expect(grip).toHaveAttribute("aria-valuemax", String(Math.round(actual)));
    await expect(selected).toHaveAttribute("aria-current", "page");
    await grip.press("ArrowUp");
    await expect(grip).toBeFocused();
    expect((await area.boundingBox())!.height).toBeLessThan(actual);
  }
});

for (const [region, id] of [[".chat-change-running", "change-1"], [".chat-session-scroll", "draft-1"]] as const) {
  test(`Change 色标中点只切换一次且保留选择与拖动 ${id}`, async ({ page }) => {
    await page.goto(url + "?rail-boundaries");
    const group = page.locator(region + " .chat-change-group[data-change-identity]");
    const header = group.locator(".chat-change-group__header");
    const title = header.getByRole("button");
    const selected = page.locator(".chat-change-group--project .global-work-item").first();
    await selected.click();
    await expect(header).toBeVisible();
    expect(await header.evaluate(el => parseFloat(getComputedStyle(el, "::before").width))).toBeGreaterThan(1);
    for (const expanded of [false, true]) {
      await header.scrollIntoViewIfNeeded();
      const box = (await header.boundingBox())!;
      await page.mouse.click(box.x + 1, box.y + box.height / 2);
      await expect(title).toHaveAttribute("aria-expanded", String(expanded));
      await expect(selected).toHaveAttribute("aria-current", "page");
      expect(await page.evaluate(() => {
        const w = window as any;
        return [w.openNewSessionCalls, w.selectedRailChange, w.selectedRailSession, w.selectedProjectSession, w.changeDragStarts];
      })).toEqual([0, null, null, "project-session-1", []]);
    }
    await title.dragTo(selected, { sourcePosition: { x: 1, y: 12 } });
    expect(await page.evaluate(() => (window as any).changeDragStarts)).toEqual([id]);
    await expect(title).toHaveAttribute("aria-expanded", "true");
  });
}

for (const size of [12, 14]) {
  test(`子会话展开键在 ${size}px 下有完整外偏焦点环`, async ({ page }) => {
    await page.goto(url + "?completion-reminder");
    await page.evaluate(value => document.documentElement.style.setProperty("--appearance-ui-size", value + "px"), size);
    const parent = page.locator(".subagent-rail-group__parent");
    const toggle = parent.locator(".subagent-rail-group__toggle");
    await expect(toggle).toHaveCSS("font-size", size + "px");
    const row = parent.locator(".global-work-item");
    await row.click();
    await expect(row).toHaveAttribute("aria-current", "page");
    await page.keyboard.press("Tab");
    await expect(toggle).toBeFocused();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expectVisibleFocusRing(toggle);
    expect(await toggle.evaluate(el => Number(getComputedStyle(el).zIndex)))
      .toBeGreaterThan(await row.evaluate(el => Number(getComputedStyle(el).zIndex)));
    await toggle.press("Enter");
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expectVisibleFocusRing(toggle);
    await toggle.press("Space");
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
  });
}
