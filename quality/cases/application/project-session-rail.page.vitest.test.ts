import { test } from "../../fixtures/browser/ui-test.ts";
import { expect, type Locator } from "@playwright/test";
import { url, visibleDividers, expectVisibleFocusRing, expectSharedAreaTitle } from "./fixtures/project-session-rail/setup.ts";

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

test("An empty conversation list has no search button or group header", async ({ page }) => {
  await page.goto(`${url}?empty-changes&empty-sessions`);
  await page.waitForFunction(() => (window as Window & { queryCompleted?: boolean }).queryCompleted);
  const list = page.locator(".chat-session-scroll");
  await expect(list).toBeVisible();
  await expect(list.locator(".chat-change-group--project")).toHaveCount(0);
  await expect(list.getByRole("button")).toHaveCount(0);
});

test("Project conversations keep search and only need a group title alongside Changes", async ({ page, outputPath }) => {
  await page.goto(`${url}?empty-changes`);
  await page.waitForFunction(
    () =>
      (window as typeof window & { queryCompleted?: boolean }).queryCompleted,
  );
  const projectGroup = page.locator(".chat-change-group--project");
  const projectToggle = projectGroup.locator(".chat-change-group__project-toggle");
  await expect(page.getByRole("button", { name: "配置 Agent", exact: true })).toBeVisible();
  await expect(page.locator(".chat-change-list")).toHaveCount(0);
  await expect(page.locator(".chat-change-running")).toHaveCount(0);
  await expect(projectGroup).toBeVisible();
  await expect(projectGroup.locator(".global-work-item")).toHaveCount(10);
  await expect(projectGroup).toHaveCSS("border-top-style", "none");
  await expect(projectToggle).toHaveCount(0);
  await projectGroup.getByRole("button", { name: "搜索项目会话", exact: true }).click();
  await expect(projectGroup.getByRole("searchbox")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(projectGroup.getByRole("searchbox")).toHaveCount(0);

  await page.goto(url);
  await expect(
    page.locator(".chat-change-running .chat-change-group"),
  ).toHaveCount(1);
  await expect(page.locator(".chat-session-scroll .chat-change-list")).toHaveCount(0);
  const runningToggle = page.locator(
    ".chat-change-running .chat-change-group__project-toggle",
  );
  await expect(
    page
      .locator(".chat-change-running")
      .getByRole("button", { name: "当前工作", exact: true }),
  ).toHaveCount(1);
  await expect(projectGroup).toHaveCSS("border-top-style", "none");
  await expectSharedAreaTitle(runningToggle);
  await expectSharedAreaTitle(projectToggle);
  for (const theme of ["light", "dark"]) {
    await page.evaluate((theme) => {
      document.documentElement.dataset.theme = theme;
      document.querySelector<HTMLElement>(".board-shell")!.style.width =
        "260px";
    }, theme);
    await expect.poll(() => visibleDividers(projectToggle)).toBe(2);
    await page.locator(".chat-session-rail").screenshot({
      path: outputPath(`global-discussion-${theme}.png`) });
  }
  await page.goto(`${url}?locale=en-US`);
  await expect(page.getByRole("button", { name: "Set up Agent", exact: true })).toBeVisible();
  await expect(
    projectGroup.getByRole("button", { name: "Project conversations", exact: true }),
  ).toBeVisible();
  await expectSharedAreaTitle(projectToggle);
  await page.locator(".board-shell").evaluate(el => { el.style.width = "200px"; });
  await expectSharedAreaTitle(projectToggle);
  expect(await projectGroup.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("Change query failure stays visible without an empty group or divider", async ({
  page }) => {
  await page.goto(`${url}?query-error`);
  await expect(
    page.locator(".change-page-controls > [role=alert]"),
  ).toBeVisible();
  await expect(page.locator(".chat-change-list")).toHaveCount(0);
  await expect(page.locator(".chat-change-running")).toHaveCount(0);
});
test("Running Change 区域固定在 New Discussion 下方，滚动列表只保留其余 Change", async ({
  page }) => {
  await page.goto(`${url}?mixed&paged`);
  const pinned = page.locator(".chat-change-running");
  const pinnedList = pinned.locator(".chat-change-running__list");
  const scroll = page.locator(".chat-session-scroll");
  await expect(pinned).toBeVisible();
  await expect(pinned).toHaveCSS("border-bottom-width", "1px");
  await expect(pinned).not.toHaveCSS("box-shadow", "none");
  await expect(
    pinned.getByRole("button", { name: "当前工作", exact: true }),
  ).toHaveCount(1);
  await expect(pinnedList.locator(".chat-change-list > .chat-change-group")).toHaveCount(2);
  await expect(scroll.locator(".chat-change-list > .chat-change-group")).toHaveCount(2);
  await expect(
    scroll.getByRole("button", { name: "Change group", exact: true }),
  ).toHaveCount(0);
  await expect(
    scroll.getByRole("button", { name: "Change group similarly", exact: true }),
  ).toHaveCount(0);
  await expect(
    scroll.getByRole("button", { name: "Draft group", exact: true }),
  ).toHaveCount(1);
  await expect(
    scroll.getByRole("button", { name: "Ready group", exact: true }),
  ).toHaveCount(1);
  await expect(scroll.locator(".change-page-controls")).toBeVisible();
  await expect(scroll.locator(".chat-change-group--project")).toBeVisible();

  const headerTop = (await page.locator(".chat-rail-new-session-region").boundingBox())!.y;
  const pinnedTop = (await pinned.boundingBox())!.y;
  await scroll.evaluate((element) => {
    element.scrollTop = 120;
  });
  expect(await scroll.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  expect((await pinned.boundingBox())!.y).toBe(pinnedTop);
  expect((await page.locator(".chat-rail-new-session-region").boundingBox())!.y).toBe(headerTop);
  expect(await pinnedList.evaluate((element) => element.scrollTop)).toBe(0);

  const pinnedToggle = pinned.locator(".chat-change-group__project-toggle");
  await expectSharedAreaTitle(pinnedToggle);
  for (const theme of ["light", "dark"]) {
    await page.evaluate((theme) => {
      document.documentElement.dataset.theme = theme;
    }, theme);
    await expect.poll(() => visibleDividers(pinnedToggle)).toBe(2);
  }

  await page.goto(`${url}?mixed&paged&locale=en-US`);
  await expect(
    pinned.getByRole("button", { name: "Current work", exact: true }),
  ).toBeVisible();
  await expectSharedAreaTitle(pinnedToggle);
});
test("没有 Running Change 时不渲染固定区域或占位", async ({ page }) => {
  await page.goto(`${url}?no-running&paged`);
  await expect(page.locator(".chat-change-running")).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "当前工作", exact: true }),
  ).toHaveCount(0);
  await expect(
    page.locator(".chat-session-scroll .chat-change-list > .chat-change-group"),
  ).toHaveCount(2);
  await expect(
    page.locator(".chat-session-scroll .change-page-controls"),
  ).toBeVisible();
  await expect(page.locator(".chat-change-group--project")).toBeVisible();
});
test("Running 区域内容过多时在自身区域内滚动且下方列表独立可达", async ({
  page }) => {
  await page.goto(`${url}?many-running`);
  const pinned = page.locator(".chat-change-running");
  const pinnedList = pinned.locator(".chat-change-running__list");
  const scroll = page.locator(".chat-session-scroll");
  const newSession = page.locator(".chat-rail-new-session-region");
  const firstGroup = pinnedList
    .locator(".chat-change-group")
    .filter({ hasText: "Running group 0" });
  await expect(pinnedList.locator(".chat-change-group")).toHaveCount(12);
  expect(
    await pinnedList.evaluate(
      (element) => element.scrollHeight - element.clientHeight,
    ),
  ).toBeGreaterThan(0);
  const pinnedTop = (await pinned.boundingBox())!.y;
  const headerTop = (await newSession.boundingBox())!.y;
  const scrollTop = await scroll.evaluate((element) => element.scrollTop);

  const showAll = firstGroup.getByRole("button", {
    name: "显示全部 7 个会话" });
  await pinnedList.evaluate((element) => {
    element.scrollTop = 0;
  });
  await expect(showAll).toBeVisible();
  await showAll.click();
  await expect(firstGroup.locator(".global-work-item")).toHaveCount(7);
  await pinnedList.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  expect(
    await pinnedList.evaluate((element) => {
      const groups = element.querySelectorAll<HTMLElement>(
        ".chat-change-group",
      );
      const lastGroup = groups[groups.length - 1]!;
      const listBox = element.getBoundingClientRect();
      const groupBox = lastGroup.getBoundingClientRect();
      return groupBox.top >= listBox.top - 1 && groupBox.bottom <= listBox.bottom + 1;
    }),
  ).toBe(true);
  await expect(
    pinnedList.locator(".chat-change-group:last-child .chat-change-group__title"),
  ).toBeVisible();

  expect(await scroll.evaluate((element) => element.scrollTop)).toBe(scrollTop);
  expect((await pinned.boundingBox())!.y).toBe(pinnedTop);
  expect((await newSession.boundingBox())!.y).toBe(headerTop);
  await scroll.evaluate((element) => {
    element.scrollTop = 200;
  });
  expect(await scroll.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  expect((await pinned.boundingBox())!.y).toBe(pinnedTop);
  expect(
    await pinnedList.evaluate((element) => element.scrollTop),
  ).toBeGreaterThan(0);
});
test("Running 底边可拖动和键盘调高，取消与折叠可恢复", async ({ page }) => {
  await page.goto(`${url}?many-running`);
  const area = page.locator(".chat-change-running");
  const rail = page.locator(".changes-rail-content");
  const title = area.getByRole("button", { name: "当前工作", exact: true });
  const grip = area.getByRole("separator", { name: "当前工作" });
  const upperList = area.locator(".chat-change-running__list");
  const lowerList = rail.locator(".chat-session-scroll");
  const height = async (item: Locator) => (await item.boundingBox())!.height;
  await expect(grip).toBeVisible();
  await expect(grip).toHaveCSS("cursor", "ns-resize");
  const idleGrip = await grip.evaluate((el) => {
    const mark = getComputedStyle(el, "::before");
    return { width: parseFloat(mark.width), height: parseFloat(mark.height), color: mark.backgroundColor };
  });
  expect(idleGrip.width).toBeGreaterThan(0);
  expect(idleGrip.height).toBeGreaterThan(0);
  const automatic = await height(area);
  expect(automatic).toBeCloseTo((await height(rail)) * 0.75, 0);
  await grip.press("Home");
  const start = (await grip.boundingBox())!;
  const initial = await height(area);
  const top = (await area.boundingBox())!.y;
  const x = start.x + start.width / 2;
  const y = start.y + start.height / 2;
  await page.mouse.move(x, y);
  await expect.poll(() => grip.evaluate((el) => getComputedStyle(el, "::before").backgroundColor)).not.toBe(idleGrip.color);
  await page.mouse.down();
  await page.mouse.move(start.x - 5, y + 50, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => height(area)).toBeCloseTo(initial + 50, 0);
  expect((await area.boundingBox())!.y).toBe(top);
  const dragged = (await grip.boundingBox())!;
  expect(dragged.y + dragged.height).toBeCloseTo(top + initial + 49, 0);
  expect(await page.evaluate(() => (window as any).selectedRailChange)).toBeNull();
  expect(await page.evaluate(() => (window as any).openNewSessionCalls)).toBe(0);

  await grip.evaluate((el) => {
    el.addEventListener("pointerdown", (event) => {
      el.dataset.testPointerId = String((event as PointerEvent).pointerId);
    }, { once: true });
  });
  await page.mouse.move(x, dragged.y + dragged.height / 2);
  await page.mouse.down();
  await page.mouse.move(x, dragged.y - 25);
  await expect.poll(() => height(area)).toBeLessThan(initial + 50);
  await grip.dispatchEvent("pointercancel", { pointerId: Number(await grip.getAttribute("data-test-pointer-id")) });
  await page.mouse.up();
  await expect.poll(() => height(area)).toBeCloseTo(initial + 50, 0);

  await grip.press("Home");
  const minimum = await height(area);
  expect(minimum).toBeCloseTo(initial, 0);
  expect(minimum).toBeLessThan(automatic);
  expect(await height(upperList)).toBeGreaterThanOrEqual(28);
  await expect(grip).toHaveAttribute("aria-valuenow", String(Math.round(minimum)));
  await grip.press("ArrowDown");
  await expect.poll(() => height(area)).toBeGreaterThan(minimum);
  await grip.press("ArrowUp");
  await expect.poll(() => height(area)).toBeCloseTo(minimum, 0);
  await grip.press("End");
  const maximum = await height(area);
  expect(maximum).toBeCloseTo(automatic, 0);
  expect(await height(lowerList)).toBeGreaterThan(0);
  await expect(grip).toHaveAttribute("aria-valuenow", String(Math.round(maximum)));
  await expectVisibleFocusRing(grip);
  await title.click();
  await expect(grip).toHaveCount(0);
  await title.press("Enter");
  await expect.poll(() => height(area)).toBeCloseTo(maximum, 0);
});
test("Running 区域标题只切换区域展开并保留 Change 与 Session 交互", async ({
  page }) => {
  await page.goto(`${url}?mixed`);
  const area = page.locator(".chat-change-running");
  const title = area.getByRole("button", { name: "当前工作", exact: true });
  const groups = area.locator(".chat-change-list > .chat-change-group");
  await expect(title).toHaveAttribute("aria-expanded", "true");
  await expect(groups).toHaveCount(2);
  await title.click();
  await expect(title).toHaveAttribute("aria-expanded", "false");
  await expect(groups).toHaveCount(0);
  expect(
    await page.evaluate(() => (window as any).selectedRailChange),
  ).toBeNull();
  expect(
    await page.evaluate(() => (window as any).openNewSessionCalls),
  ).toBe(0);

  await title.press("Enter");
  await expect(title).toHaveAttribute("aria-expanded", "true");
  await expect(groups).toHaveCount(2);
  await title.focus();
  await title.press("Space");
  await expect(title).toHaveAttribute("aria-expanded", "false");
  await title.press("Space");
  await expect(title).toHaveAttribute("aria-expanded", "true");
  await expect(groups).toHaveCount(2);

  const firstGroup = groups.first();
  await expect(firstGroup).toHaveAttribute("draggable", "true");
  const groupTitle = firstGroup.getByRole("button", { name: "Change group", exact: true });
  await expect(groupTitle).toHaveAttribute("aria-expanded", "true");
  await groupTitle.click();
  await expect(groupTitle).toHaveAttribute("aria-expanded", "false");
  await expect(firstGroup.locator(".global-work-item")).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).selectedRailChange)).toBeNull();
  await groupTitle.click();
  await expect(groupTitle).toHaveAttribute("aria-expanded", "true");

  await firstGroup.locator(".chat-change-group__work-round").click();
  expect(await page.evaluate(() => (window as any).selectedRailSession)).toBe("worker:change-1");
  expect(await page.evaluate(() => (window as any).selectedRailChange)).toBe("change-1");
  await expect(firstGroup.locator(".chat-change-group__work-round")).toHaveAttribute("aria-current", "page");
  await expect(firstGroup.getByRole("button", { name: "Worker change session" })).toHaveCount(0);
  const independentRow = firstGroup.getByRole("button", { name: /A long Change Session title/ });
  await expect(independentRow).toHaveCount(1);
  await independentRow.click();
  expect(await page.evaluate(() => (window as any).selectedRailSession)).toBe("change-session");
  await expect(independentRow).toHaveAttribute("aria-current", "page");
  await expect(firstGroup.locator('[aria-current="page"]')).toHaveCount(1);
  expect((await independentRow.boundingBox())!.x).toBeCloseTo((await area.boundingBox())!.x, 0);
  await page.evaluate(() => window.selectFixtureSession(null));
  await expect(firstGroup.locator('[aria-current="page"]')).toHaveCount(0);

  await firstGroup.dispatchEvent("dragstart");
  await expect
    .poll(() => page.evaluate(() => (window as any).changeDragStarts))
    .toContain("change-1");
  await independentRow.dispatchEvent("dragstart");
  expect(
    await page.evaluate(() => (window as any).sessionDragStarts),
  ).toEqual([{ changeId: "change-1", sessionId: "change-session" }]);

  await groupTitle.focus();
  await groupTitle.press("Enter");
  await expect(groupTitle).toHaveAttribute("aria-expanded", "false");
  await groupTitle.press("Space");
  await expect(groupTitle).toHaveAttribute("aria-expanded", "true");
  expect(await page.evaluate(() => (window as any).selectedRailSession)).toBe("change-session");
  expect(
    await page.evaluate(() => (window as any).openNewSessionCalls),
  ).toBe(0);
});
test("Running 与项目会话区域标题整行居中、无箭头且 hover 显示共享阴影", async ({
  page }) => {
  await page.goto(`${url}?mixed`);
  const areas = [
    page
      .locator(".chat-change-running")
      .getByRole("button", { name: "当前工作", exact: true }),
    page
      .locator(".chat-change-group--project")
      .getByRole("button", { name: "项目会话", exact: true }),
  ];
  for (const title of areas) {
    await expect(title.locator(".disclosure-chevron")).toHaveCount(0);
    await expectSharedAreaTitle(title);
    await title.hover();
    await expect(title).not.toHaveCSS("box-shadow", "none");
  }
});
test("WorkRound 摘要固定活动与受审两栏，blocking 留在固定区并按受审结果区分图标", async ({
  page }) => {
  await page.goto(`${url}?work-round-states`);
  const pinned = page.locator(".chat-change-running");
  const scroll = page.locator(".chat-session-scroll");
  const pinnedTitles = pinned.locator(".chat-change-list > .chat-change-group");
  const scrollTitles = scroll.locator(".chat-change-list > .chat-change-group");
  await expect(pinnedTitles).toHaveCount(3);
  await expect(scrollTitles).toHaveCount(3);
  const summary = (group: Locator) =>
    group.locator(".chat-change-group__work-round");
  const column = (group: Locator, name: "activity" | "review") =>
    group.locator(`[data-work-round-column='${name}']`);
  const working = summary(pinnedTitles.filter({ hasText: "Working change" }));
  const reviewing = summary(
    pinnedTitles.filter({ hasText: "Reviewing change" }),
  );
  const blocking = summary(
    pinnedTitles.filter({ hasText: "Blocking change" }),
  );
  const paused = summary(scrollTitles.filter({ hasText: "Paused change" }));
  const settled = summary(scrollTitles.filter({ hasText: "Settled change" }));

  await expect(working).toHaveText("实现中 尚未送审");
  await expect(reviewing).toHaveText("审核中 第 1 次受审");
  await expect(blocking).toHaveText("等待 Human 决策 尚未送审");
  await expect(paused).toHaveText("已由用户暂停 尚未送审");
  await expect(settled).toHaveText("已 Ready 第 1 次受审通过");
  await expect(
    scrollTitles
      .filter({ hasText: "Roundless change" })
      .locator(".chat-change-group__work-round"),
  ).toHaveCount(0);

  for (const group of [
    pinnedTitles.filter({ hasText: "Working change" }),
    pinnedTitles.filter({ hasText: "Reviewing change" }),
    pinnedTitles.filter({ hasText: "Blocking change" }),
    scrollTitles.filter({ hasText: "Paused change" }),
    scrollTitles.filter({ hasText: "Settled change" }),
  ]) {
    await expect(column(group, "activity")).toHaveCount(1);
    await expect(column(group, "review")).toHaveCount(1);
    await expect(summary(group)).toHaveAccessibleName(/.+, .+/);
  }

  await expect(
    column(pinnedTitles.filter({ hasText: "Working change" }), "activity").locator(
      "[data-work-round-icon='loading'] .chat-change-group__work-round-spinner",
    ),
  ).toHaveCount(1);
  await expect(
    column(pinnedTitles.filter({ hasText: "Working change" }), "review").locator(
      "[data-work-round-icon='notSubmitted']",
    ),
  ).toHaveCount(1);
  await expect(
    column(pinnedTitles.filter({ hasText: "Reviewing change" }), "review").locator(
      "[data-work-round-icon='awaitingReview']",
    ),
  ).toHaveCount(1);
  await expect(
    column(pinnedTitles.filter({ hasText: "Blocking change" }), "activity").locator(
      "[data-work-round-icon='pause']",
    ),
  ).toHaveCount(1);
  await expect(
    column(scrollTitles.filter({ hasText: "Settled change" }), "review").locator(
      "[data-work-round-icon='pass']",
    ),
  ).toHaveCount(1);
  await expect(
    summary(pinnedTitles.filter({ hasText: "Reviewing change" })).locator(
      ".chat-change-group__work-round-spinner",
    ),
  ).toHaveCount(1);
  await expect(
    summary(scrollTitles.filter({ hasText: "Settled change" })).locator(
      ".chat-change-group__work-round-spinner",
    ),
  ).toHaveCount(0);

  const geometry = (group: Locator) =>
    group
      .locator(".chat-change-group__work-round")
      .evaluate((element) => {
        const box = (selector: string) =>
          element.querySelector(selector)!.getBoundingClientRect();
        return {
          activity: box("[data-work-round-column='activity']").x,
          review: box("[data-work-round-column='review']").x,
          height: element.getBoundingClientRect().height,
        };
      });
  const workingGeometry = await geometry(
    pinnedTitles.filter({ hasText: "Working change" }),
  );
  const reviewingGeometry = await geometry(
    pinnedTitles.filter({ hasText: "Reviewing change" }),
  );
  expect(reviewingGeometry.activity).toBeCloseTo(workingGeometry.activity, 0);
  expect(reviewingGeometry.review).toBeCloseTo(workingGeometry.review, 0);
  expect(reviewingGeometry.height).toBeCloseTo(workingGeometry.height, 0);
});
test("Change 查询未完成时不把结果当作空 Running 区域", async ({ page }) => {
  await page.goto(`${url}?query-pending`);
  await expect(page.locator(".chat-session-scroll")).toHaveAttribute(
    "aria-busy",
    "true",
  );
  await expect(page.locator(".chat-change-running")).toHaveCount(0);
  await expect(page.locator(".chat-change-group--project")).toBeVisible();
});
test("Board and Rail share an identity mark and link the exact Change on hover and focus", async ({
  page }) => {
  await page.goto(`${url}?identity`);
  const board = page.locator(".board-card-shell[data-change-identity='0']");
  const rail = page.locator(
    ".chat-change-running .chat-change-group[data-change-identity='0']",
  );
  await expect(board).toHaveCount(2);
  await expect(rail).toHaveCount(2);
  await expect(
    page.locator(
      ".chat-session-scroll .chat-change-list .chat-change-group[data-change-identity='0']",
    ),
  ).toHaveCount(0);
  const marks = await page.evaluate(() => {
    const card = document.querySelector(
      ".board-card-shell[data-change-identity='0'] .board-card",
    )!;
    const group = document.querySelector(
      ".chat-change-running .chat-change-group[data-change-identity='0'] .chat-change-group__header",
    )!;
    return [
      getComputedStyle(card, "::before").backgroundColor,
      getComputedStyle(group, "::before").backgroundColor,
    ];
  });
  expect(marks[0]).toBe(marks[1]);
  expect(marks[0]).not.toBe("rgba(0, 0, 0, 0)");
  await board.first().hover();
  await page.mouse.move(950, 400);
  await rail.first().getByRole("button", { name: "Change group" }).focus();
  await page.locator(".board-column--done").scrollIntoViewIfNeeded();
  await expect(
    page.locator(".board-card-shell").filter({ hasText: "Done group" }),
  ).not.toHaveAttribute("data-change-identity", /./);
  await expect(page.locator(".chat-change-group--project")).not.toHaveAttribute(
    "data-change-identity",
    /./,
  );
});
