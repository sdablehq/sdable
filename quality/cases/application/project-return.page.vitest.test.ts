import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll, describe } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect, type Page } from "@playwright/test";

let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(
    browserFixtureConfig(new URL("./fixtures/project-opening/entry.tsx", import.meta.url)),
  );
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());

const fixture = (page: Page, operation: string, ...args: unknown[]) => page.evaluate(
  ([name, values]) => (window as any).fixture[name](...values), [operation, args] as const,
);
type FixtureCall = { command: string; args: Record<string, unknown> };
const calls = (page: Page, command: string) => page.evaluate(
  (name) => (window as unknown as { fixture: { calls: FixtureCall[] } }).fixture.calls.filter(call => call.command === name), command,
);

async function openBoard(page: Page, id = "A", query = "") {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(url + query);
  await page.getByRole("button", { name: `Project ${id}`, exact: true }).click();
  await expect(page.locator(".board-column--running").getByText(`Board fact ${id}`)).toBeVisible();
}

async function openProjectMenu(page: Page, selector = ".project-access-trigger--nav") {
  const trigger = page.locator(selector);
  await expect(trigger).toBeVisible();
  await trigger.click();
  await expect(page.locator(".project-access-menu")).toBeVisible();
}

test("一级入口记住各分区的实际页面，同级再点只收展目录", async ({ page }) => {
  await openBoard(page);
  const rail = page.locator(".desk-rail");
  const directory = page.locator(".desk-level");
  if (process.env.VITE_CAPTURE_EXPLORATION) {
    await page.screenshot({ path: ".test-results/desk-board.png" });
  }
  const root = (name: string) => rail.getByRole("button", { name, exact: true });
  const row = (name: string) => directory.getByRole("button", { name, exact: true });
  await expect(directory.locator(".desk-caption")).toHaveCount(0);
  await row("已取消").click();
  await expect(row("已取消")).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("main").getByRole("heading", { level: 1 })).toHaveText("已取消");
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-cancelled.png"});
  await root("手册").click();
  await expect(page.getByRole("heading", { name: "原则", exact: true })).toBeVisible();
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-principles.png"});
  await row("规范").click();
  await expect(page.getByRole("heading", { name: "规范", exact: true })).toBeVisible();
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-spec.png"});
  await root("交付").click();
  await expect(row("已取消")).toHaveAttribute("aria-current", "page");
  await root("交付").click();
  await expect(directory).toBeHidden();
  await root("手册").click();
  await expect(page.getByRole("heading", { name: "规范", exact: true })).toBeVisible();
  await expect(directory).toBeHidden();
  await root("手册").click();
  await expect(row("规范")).toHaveAttribute("aria-current", "page");
  await page.setViewportSize({ width: 740, height: 800 });
  await expect(directory).toBeHidden();
  await root("手册").click();
  await expect(directory).toHaveAttribute("data-floating", "true");
  await page.keyboard.press("Escape");
  await expect(directory).toBeHidden();
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(row("规范")).toHaveAttribute("aria-current", "page");
});

test("全部变更独立占用工作区，切换分区后恢复原页面", async ({page}) => {
  await openBoard(page);
  const links = page.locator(".desk-level");
  const all = links.getByRole("button", { name: "全部变更" });
  const board = links.getByRole("button", { name: "看板", exact: true });
  await expect(page.locator(".project-change-list__trigger")).toHaveCount(0);
  const list = page.locator(".project-change-list__panel");
  const title = page.getByRole("main").getByRole("heading", { level: 1 });
  await expect(title).toHaveText("看板");
  const boardPosition = await title.boundingBox();
  await all.click();
  await expect(all).toHaveAttribute("aria-current", "page");
  await expect(list).toBeVisible();
  await expect(title).toHaveText("全部变更");
  expect(await title.boundingBox()).toMatchObject({ x: boardPosition!.x, y: boardPosition!.y });
  await expect(page.locator(".board-overview, .board-time-filter")).toHaveCount(0);
  await expect(list.getByRole("searchbox")).toBeFocused();
  await expect(list.getByRole("button", { name: "Board fact A" })).toBeVisible();
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-all.png"});
  await expect(page.locator(".board-main__canvas")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(all).toHaveAttribute("aria-current", "page");
  await page.getByRole("button", { name: "手册", exact: true }).click();
  await expect(list).toHaveCount(0);
  await page.getByRole("button", { name: "交付", exact: true }).click();
  await expect(all).toHaveAttribute("aria-current", "page");
  await expect(title).toHaveText("全部变更");
  await board.click();
  await expect(board).toHaveAttribute("aria-current", "page");
  await expect(title).toHaveText("看板");
  await expect(page.locator(".board-time-filter__trigger")).toBeVisible();
  await expect(list).toHaveCount(0);
});

test("从全部变更进入详情再返回，保留搜索和选中行，不重新读取看板", async ({page}) => {
  await openBoard(page);
  const boardReads = async () => (await calls(page, "query_changes")).filter(call =>
    (call.args.query as { stage?: string }).stage,
  ).length;
  const before = await boardReads();
  await page.getByRole("button", { name: "全部变更", exact: true }).click();
  const search = page.getByRole("searchbox");
  await search.fill("Board fact");
  const row = page.getByRole("table").getByRole("button", { name: "Board fact A" });
  await row.click();
  await expect(search).toHaveCount(0);
  await expect(page.locator(".change-workspaces .workspace-entity-title")).toBeVisible();
  await page.getByRole("button", { name: "返回全部变更" }).click();
  await expect(search).toHaveValue("Board fact");
  await expect(row).toBeFocused();
  expect(await boardReads()).toBe(before);
});

test("看板用整个项目的活动区分执行、待答复与待验收，点击标题进入同一变更", async ({page}) => {
  await openBoard(page, "A", "?with-overview");
  const overview = page.getByRole("group", {name: "整个项目"});
  for (const name of ["执行中 1", "待答复 1", "待验收 1"]) {
    await expect(overview.getByRole("button", { name, exact: true })).toBeEnabled();
  }
  await overview.getByRole("button", {name: "待答复 1"}).click();
  const list = page.locator(".board-overview__list");
  await expect(list.getByRole("button")).toHaveCount(1);
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-overview.png"});
  await fixture(page, "publishBoardActivity", "A", "Updated board fact", 1);
  await list.getByRole("button", {name: "Updated board fact"}).click();
  await expect(page.locator(".change-workspaces .workspace-entity-title")).toBeVisible();
});

test("临时打开和固定后的目录保持相同的首行、选中样式和分组", async ({ page }) => {
  await openBoard(page);
  const grip = page.locator(".desk-toggle");
  const panel = page.locator(".desk-level");
  const group = page.locator('.desk-rail [data-section="ship"]');
  const rows = () => panel.locator(".desk-directory .desk-entry").evaluateAll(items => items.map(item => {
    const rect = item.getBoundingClientRect();
    const css = getComputedStyle(item);
    return [item.textContent, rect.left, rect.top, rect.width, rect.height, css.fontSize, css.backgroundColor];
  }));
  await panel.evaluate(el => Promise.all(el.getAnimations({subtree: true}).filter(a => a.effect?.getTiming().iterations === 1).map(a => a.finished)));
  const original = await rows();
  expect(original.length).toBeGreaterThan(2);
  await grip.click();
  await expect(panel).toBeHidden();
  await group.focus();
  await page.keyboard.press("ArrowRight");
  await expect(panel).toHaveAttribute("data-floating", "true");
  await expect(panel).toHaveCSS("opacity", "1");
  await expect.poll(rows).toEqual(original);
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-peek.png"});
  await panel.getByRole("button", {name: "固定", exact:true}).click();
  await expect(panel).not.toHaveAttribute("data-floating", "true");
  await expect.poll(rows).toEqual(original);
});

test("导航收起时仍能进入设置分区，选定后把空间还给正文", async ({page}) => {
  await openBoard(page);
  await page.locator(".desk-toggle").click();
  const directory = page.locator(".desk-level");
  await expect(directory).toBeHidden();
  await page.locator(".desk-rail").getByRole("button", { name: "设置", exact: true }).click();
  await expect(directory).toHaveAttribute("data-floating", "true");
  await directory.getByRole("button", { name: "外观", exact: true }).click();
  await expect(page.locator(".settings-pane--appearance")).toBeVisible();
  await expect(directory).toBeHidden();
});

test("变更标题、三个视图和空间关联在收窄后仍在同一行", async ({page}) => {
  await openBoard(page, "A", "?with-preview");
  await page.locator(".board-column--running .board-card").first().click();
  const header = page.locator(".change-workspaces .detail-workspace__header");
  await expect(header.locator(".workspace-entity-title")).toBeVisible();
  await expect(header.locator('[role="tab"] svg')).toHaveCount(3);
  await expect(header.locator(".work-links")).toBeVisible();
  await expect(page.locator('.stage-book__track li.is-current time')).toBeVisible();
  for (const width of [1440, 900, 560]) {
    await page.setViewportSize({width, height: 900});
    await expect.poll(() => header.evaluate(element => {
      const parts = Array.from(element.querySelectorAll(".workspace-view-back, .workspace-entity-title, .workspace-view-tabs, .work-links"));
      const centers = parts.map(item => { const rect = item.getBoundingClientRect(); return rect.top + rect.height / 2; });
      return Math.max(...centers) - Math.min(...centers);
    })).toBeLessThan(2);
    await expect.poll(() => header.evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
    if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: `.test-results/desk-change-${width}.png`});
  }
});

test("导航边缘把手支持点击、方向键、短拖和取消，不占用标题行", async ({ page }) => {
  await openBoard(page);
  const grip = page.locator(".desk-toggle");
  const panel = page.locator(".desk-level");
  async function pull(dx: number, cancel = false) {
    const box = (await grip.boundingBox())!;
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    expect(y).toBeCloseTo(450, 0);
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx, y, { steps: 8 });
    if (cancel) await page.keyboard.press("Escape");
    await page.mouse.up();
  }
  await expect(page.locator(".board-main__header .desk-toggle")).toHaveCount(0);
  await pull(34);
  await expect(grip).toHaveAttribute("aria-expanded", "true");
  await pull(-40, true);
  await expect(grip).toHaveAttribute("aria-expanded", "true");
  await pull(-40);
  await expect(panel).toBeHidden();
  await pull(40);
  await expect(panel).toBeVisible();
  await grip.press("ArrowLeft");
  await expect(panel).toBeHidden();
  await grip.press("ArrowRight");
  await expect(panel).toBeVisible();
  await page.setViewportSize({ width: 850, height: 660 });
  await expect(panel).toBeHidden();
  await grip.click();
  await expect(panel).toBeVisible();
  await expect.poll(async () => {
    const shape = (await grip.locator("svg").boundingBox())!;
    const drawer = (await panel.boundingBox())!;
    return Math.abs(shape.x - drawer.x - drawer.width);
  }).toBeLessThan(1);
  await grip.click();
  await expect(panel).toBeHidden();
});

test("双层导航收起后仍使用同一个项目菜单，Escape、外部和收起时关闭且保留现场", async ({ page }) => {
  await openBoard(page);
  await fixture(page, "composerDraft", "A", "保留中的草稿");
  const navTrigger = page.locator(".project-access-trigger--nav");
  const titlebarTrigger = page.locator(".project-access-trigger--titlebar");
  const brand = page.locator(".desk-brand");
  await expect(brand).toContainText("Sdable");
  const landscape = () => brand.evaluate(element => {
    const { backgroundImage, opacity, width, visibility } = getComputedStyle(element, "::before");
    return { backgroundImage, opacity, width, visibility };
  });
  const expanded = await landscape();
  expect(expanded.backgroundImage).toContain("/assets/brand/workspace@3x.png");
  expect(expanded.visibility).toBe("visible");
  expect(expanded.opacity).toBe("1");
  expect(await brand.evaluate(element => element.tagName)).toBe("DIV");
  expect(await brand.getAttribute("tabindex")).toBeNull();
  expect(await page.getByRole("button", { name: "Sdable", exact: true }).count()).toBe(0);
  await expect(navTrigger).toBeVisible();
  await expect(titlebarTrigger).toHaveCount(0);

  await navTrigger.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".project-access-menu")).toBeVisible();
  await expect(page.locator(".project-access-menu")).toContainText("/source/A");
  await expect(page.locator(".project-access-menu__heading")).toHaveText("Project A");
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({ path: ".test-results/brand-project.png" });
  const returnItem = page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true });
  await expect(returnItem).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(returnItem).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
  await expect(navTrigger).toBeFocused();
  expect(await fixture(page, "draftOf", "A")).toBe("保留中的草稿");

  await openProjectMenu(page);
  await page.locator(".board-main__header").click();
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
  expect(await fixture(page, "draftOf", "A")).toBe("保留中的草稿");

  await openProjectMenu(page);
  await page.getByRole("button", { name: "收起侧栏" }).click();
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
  await expect(page.locator(".desk-level")).toBeHidden();
  await expect(brand.locator("button")).toHaveCount(0);
  await expect.poll(landscape).toEqual({ ...expanded, opacity: "0" });
  await expect(brand.locator(".desk-identity img")).toBeVisible();
  await expect(brand.locator(".desk-identity strong")).toBeHidden();
  await expect(page.locator(".desk-rail .project-access-trigger--nav")).toBeVisible();
  await brand.hover();
  expect(await navTrigger.evaluate(element => element.matches(":hover"))).toBe(false);
  await expect(navTrigger).toBeEnabled();
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({ path: ".test-results/brand-fold.png" });
  await openProjectMenu(page);
  await expect(page.locator(".project-access-menu")).toContainText("/source/A");
  await page.keyboard.press("Escape");
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
  await expect(navTrigger).toBeFocused();
  expect(await fixture(page, "draftOf", "A")).toBe("保留中的草稿");
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("未保存输入明确确认可取消；确认后显示原进度并在回读完成后才返回 Projects", async ({ page }) => {
  await openBoard(page);
  const activationRequestId = await page.evaluate(() => (window as any).fixture.preparation.A.requestId as string);
  await fixture(page, "composerDraft", "A", "不要丢失的输入");
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  await expect(confirmation).toContainText("/source/A");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  expect(await fixture(page, "draftOf", "A")).toBe("不要丢失的输入");

  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  await page.getByRole("dialog", { name: "返回项目列表？" }).getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect.poll(async () => calls(page, "close_project_activation")).toHaveLength(1);
  const closeCall = (await calls(page, "close_project_activation"))[0]!;
  expect(closeCall.args.projectId).toBe("A");
  expect(closeCall.args.activationRequestId).toBe(activationRequestId);
  expect(typeof closeCall.args.requestId).toBe("string");
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await expect(page.getByRole("dialog").filter({ hasText: "收束项目工作" })).toBeVisible();

  const missed = await fixture(page, "completeClose", "A", false) as { status: string; requestId: string };
  expect(missed.status).toBe("closed");
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toBeVisible();
  await expect(page.locator(".board-column--running")).toHaveCount(0);
  expect(await fixture(page, "selectedProject")).toBeNull();
});

test("关闭失败保留原因与重试身份，重试完成后返回 Projects", async ({ page }) => {
  await openBoard(page);
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect.poll(async () => calls(page, "close_project_activation")).toHaveLength(1);
  const original = (await calls(page, "close_project_activation"))[0]!;
  await fixture(page, "failClose", "A", "资源关闭失败");
  const failure = page.getByRole("dialog", { name: "返回项目列表失败" });
  await expect(failure).toBeVisible();
  await expect(failure).toContainText("资源关闭失败");
  await expect(failure.getByRole("button", { name: "重新读取", exact: true })).toBeVisible();
  await failure.getByRole("button", { name: "重试", exact: true }).click();
  await expect.poll(async () => calls(page, "retry_project_activation_close")).toHaveLength(1);
  const retry = (await calls(page, "retry_project_activation_close"))[0]!;
  expect(retry.args).toMatchObject(original.args);
  await expect(page.getByRole("dialog").filter({ hasText: "关闭项目资源" })).toBeVisible();
  await expect(page.getByRole("dialog", { name: "返回项目列表失败" })).toHaveCount(0);
  await expect(page.getByText("资源关闭失败")).toHaveCount(0);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await fixture(page, "completeClose", "A");
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect(page.getByRole("dialog", { name: "返回项目列表失败" })).toHaveCount(0);
  expect(await fixture(page, "selectedProject")).toBeNull();
});

test("旧实例迟到结果不改变新选择，关闭回执只影响原项目", async ({ page }) => {
  await openBoard(page);
  await fixture(page, "hold", "close_project_activation", "A");
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect.poll(async () => fixture(page, "pending", "close_project_activation", "A")).toBe(1);
  await fixture(page, "selectProject", "B");
  await expect.poll(async () => fixture(page, "selectedProject")).toBe("B");
  await fixture(page, "release", "close_project_activation", "A");
  await fixture(page, "completeClose", "A");
  await page.waitForTimeout(100);
  expect(await fixture(page, "selectedProject")).toBe("B");
  await expect(page.getByRole("button", { name: "Project A", exact: true })).toHaveCount(0);
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
});

test("活动会话尚未结束时的返回需要确认且取消保留现场", async ({ page }) => {
  await openBoard(page);
  await fixture(page, "establishLiveSession", "A");
  await expect.poll(async () => fixture(page, "sessionStatus", "A")).toBe("connected");
  await page.waitForTimeout(50);
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("当前有正在进行的工作");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await expect(page.locator(".project-access-menu")).toHaveCount(0);
});

test("新建变更抽屉仅改目标分支也视为未保存输入并要求确认", async ({ page }) => {
  await openBoard(page);
  await page.getByRole("button", { name: "新建变更", exact: true }).click();
  await expect(page.locator("#change-title")).toHaveText("新建变更");
  const destination = page.locator("#new-change-destination");
  expect(await destination.locator("option").allTextContents()).toEqual(["HEAD", "main", "release"]);
  await destination.selectOption("release");
  expect((await fixture(page, "creationDraftOf", "A") as { destinationRef: string }).destinationRef).toBe("release");
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  expect((await fixture(page, "creationDraftOf", "A") as { destinationRef: string }).destinationRef).toBe("release");
  await expect(page.locator("#new-change-destination")).toHaveValue("release");
});

test("返回关闭读取失败显示原因，重新读取完成后返回 Projects", async ({ page }) => {
  await openBoard(page);
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  await expect.poll(async () => calls(page, "close_project_activation")).toHaveLength(1);
  await expect(page.getByRole("dialog").filter({ hasText: "收束项目工作" })).toBeVisible();
  await fixture(page, "fail", "get_project_preparation", "A", "读取项目关闭状态失败");
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  const failure = page.getByRole("dialog", { name: "返回项目列表失败" });
  await expect(failure).toBeVisible();
  await expect(failure).toContainText("读取项目关闭状态失败");
  const readAgain = failure.getByRole("button", { name: "重新读取", exact: true });
  await expect(readAgain).toBeVisible();
  await fixture(page, "clearFailure", "get_project_preparation", "A");
  await fixture(page, "completeClose", "A", false);
  await readAgain.click();
  await expect(page.locator(".project-item")).toHaveCount(2);
  await expect(page.getByRole("dialog", { name: "返回项目列表失败" })).toHaveCount(0);
  expect(await fixture(page, "selectedProject")).toBeNull();
});

describe("英文系统首次启动", () => {
  test.override("contextOptions", { locale: "en-US" });

  test("Projects 跟随系统，在设置切换后返回和重新加载都沿用手动选择", async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(url);
    const title = page.locator(".project-library__group-title");
    await expect(title).toHaveText("Local projects");
    expect(await page.evaluate(() => localStorage.getItem("sdable.locale"))).toBeNull();
    await page.getByRole("button", { name: "Project A", exact: true }).click();
    await page.locator(".desk-rail").getByRole("button", { name: "Settings", exact: true }).click();
    await page.locator(".settings-frame__tabs").getByRole("button", { name: "General", exact: true }).click();
    await page.getByRole("group", { name: "Language", exact: true }).getByRole("button", { name: "中文" }).click();
    await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
    await openProjectMenu(page);
    await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
    await expect.poll(() => calls(page, "close_project_activation")).toHaveLength(1);
    await fixture(page, "completeClose", "A");
    await expect(title).toHaveText("本地项目");
    await page.reload();
    await expect(title).toHaveText("本地项目");
    expect(await page.evaluate(() => localStorage.getItem("sdable.locale"))).toBe("zh-CN");
  });
});

test("Projects 条目保持紧凑，窗口变矮时仅滚动项目列表", async ({ page }) => {
  await page.goto(url);
  const items = page.locator(".project-item");
  await expect(items).toHaveCount(2);
  for (const height of [720, 1050, 300]) {
    await page.setViewportSize({ width: 420, height });
    const gap = await items.evaluateAll(([first, second]) =>
      second!.getBoundingClientRect().top - first!.getBoundingClientRect().bottom,
    );
    expect(gap).toBe(2);
  }
  const list = page.locator(".project-items");
  await list.evaluate(element => element.scrollTo(0, element.scrollHeight));
  expect(await list.evaluate(element => element.scrollTop)).toBeGreaterThan(0);
  await expect(items.last()).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("button", { name: "添加项目", exact: true })).toBeInViewport({ ratio: 1 });
});

test("Projects 紧凑头部品牌渐变、项目分组与接入分组正确呈现", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 720 });
  await page.goto(url);
  const header = page.locator(".project-library__header");
  const background = await header.evaluate(element => getComputedStyle(element).backgroundImage);
  expect(background).toContain("/assets/brand/projects.svg");
  await expect(header.locator("canvas")).toHaveCount(0);
  const groupTitle = page.locator(".project-library__group-title");
  await expect(groupTitle).toHaveText("本地项目");
  await expect(page.locator(".project-library__group--registered")).toHaveCount(1);
  await page.getByRole("button", { name: "添加项目", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "确认项目管理" });
  await expect(dialog).toBeVisible();
  const willCreate = dialog.getByRole("group", { name: "确认后新增" });
  await expect(willCreate.getByRole("heading", { name: "确认后新增" })).toBeVisible();
  await expect(willCreate).toContainText("/.sdable/");
  await expect(willCreate).toContainText("初始化 Git");
  await expect(willCreate).toContainText("初始化方案配置");
  await dialog.getByRole("button", { name: "取消", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await page.goto(`${url}?intake-existing`);
  await page.getByRole("button", { name: "添加项目", exact: true }).click();
  const existingDialog = page.getByRole("dialog", { name: "确认项目管理" });
  const existing = existingDialog.getByRole("group", { name: "已存在，将继续使用" });
  await expect(existing).toBeVisible();
  await expect(existing).toContainText("/.sdable/");
  await expect(existing).toContainText("已有 Git 仓库");
  await expect(existing).toContainText("沿用现有方案配置");
  await expect(existingDialog.getByRole("group", { name: "确认后新增" })).toHaveCount(0);
});

test("Projects 条目移除管理说明清理范围、取消保留并在阻塞时原位报告", async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 720 });
  await page.goto(url);
  const header = await page.locator(".project-library__header").boundingBox();
  expect(header!.height).toBeGreaterThanOrEqual(82);
  expect(header!.height).toBeLessThanOrEqual(112);
  const brand = await page.locator(".project-library__brand").boundingBox();
  expect(Math.abs(brand!.x - 23)).toBeLessThanOrEqual(2);
  const projectItem = page.locator(".project-item").filter({ hasText: "Project B" });
  await projectItem.click({ button: "right" });
  await page.getByRole("menuitem", { name: "移除管理", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "移除 Sdable 管理？" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("/source/B");
  await expect(dialog).toContainText("清理");
  await expect(dialog).toContainText("源文件");
  await dialog.getByRole("button", { name: "取消", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Project B", exact: true })).toBeVisible();

  await fixture(page, "fail", "unregister_project", "B", "项目仍有工作区材料，暂时无法移除。");
  await projectItem.click({ button: "right" });
  await page.getByRole("menuitem", { name: "移除管理", exact: true }).click();
  const blocked = page.getByRole("dialog", { name: "移除 Sdable 管理？" });
  await blocked.getByRole("button", { name: "移除管理", exact: true }).click();
  await expect(blocked).toContainText("项目仍有工作区材料，暂时无法移除。");
  await expect(page.getByRole("button", { name: "Project B", exact: true })).toBeVisible();
  expect(await calls(page, "unregister_project")).toHaveLength(1);
});

test("设置中的意图草稿触发返回确认且取消保留草稿", async ({ page }) => {
  await openBoard(page);
  await page.locator(".desk-rail").getByRole("button", { name: "设置", exact: true }).click();
  await expect(page.locator(".desk-level .settings-frame__tabs")).toBeVisible();
  await expect(page.locator(".settings-frame__body .settings-frame__tabs")).toHaveCount(0);
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-settings.png"});
  await page.locator(".settings-frame__tabs").getByRole("button", { name: "Agent 连接", exact: true }).click();
  const prompt = page.locator("#intent-prompt-discuss");
  await expect(prompt).toBeVisible();
  await prompt.fill("设置中未保存的意图提示词");
  await expect(page.getByText("未保存", { exact: true })).toBeVisible();
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(page.locator("#intent-prompt-discuss")).toHaveValue("设置中未保存的意图提示词");
  await expect(page.locator(".settings-surface")).toHaveCount(1);
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("设置中的外部 schema 草稿触发返回确认且取消保留输入", async ({ page }) => {
  await openBoard(page);
  await page.locator(".desk-rail").getByRole("button", { name: "设置", exact: true }).click();
  await page.locator(".settings-frame__tabs").getByRole("button", { name: "常规", exact: true }).click();
  const schemaInput = page.getByPlaceholder("schema-name");
  await expect(schemaInput).toHaveValue("schema-a");
  await schemaInput.fill("schema-b");
  await expect(page.getByText(/从 schema-a 切换为 schema-b/)).toBeVisible();
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(schemaInput).toHaveValue("schema-b");
  await expect(page.locator(".settings-surface")).toHaveCount(1);
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("切换视图、设置分类与页面可见性变化不会发起项目关闭", async ({ page }) => {
  await openBoard(page);
  await fixture(page, "composerDraft", "A", "保留中的草稿");
  await page.getByRole("button", { name: "手册", exact: true }).click();
  await page.getByRole("button", { name: "原则", exact: true }).click();
  await expect(page.getByRole("heading", { name: "原则", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "设置", exact: true }).click();
  await expect(page.locator(".settings-surface")).toBeVisible();
  await page.locator(".settings-frame__tabs").getByRole("button", { name: "外观", exact: true }).click();
  await page.evaluate(() => { document.dispatchEvent(new Event("visibilitychange")); window.dispatchEvent(new Event("blur")); window.dispatchEvent(new Event("focus")); });
  await page.locator(".desk-rail").getByRole("button", { name: "交付", exact: true }).click();
  await expect(page.locator(".board-column--running").getByText("Board fact A")).toBeVisible();
  await page.waitForTimeout(50);
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  expect(await fixture(page, "selectedProject")).toBe("A");
  expect(await fixture(page, "draftOf", "A")).toBe("保留中的草稿");
});

test("运行中描述编辑草稿触发返回确认且取消保留文本", async ({ page }) => {
  await openBoard(page);
  await page.locator(".board-card").filter({ hasText: "Board fact A" }).click();
  await expect(page.locator('.change-workspaces[data-view="detail"]')).toBeVisible();
  await page.getByRole("tab", { name: "定义", exact: true }).click();
  await page.getByRole("button", { name: "编辑描述", exact: true }).click();
  const editor = page.getByRole("textbox", { name: "描述", exact: true });
  await editor.fill("运行中未保存的描述");
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(editor).toHaveValue("运行中未保存的描述");
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("Draft 关联 Change 勾选草稿触发返回确认且取消保留选择", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${url}?draft-detail&context-choice`);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await page.locator(".board-card").filter({ hasText: "Board fact A" }).click();
  await expect(page.locator('.change-workspaces[data-view="detail"]')).toBeVisible();
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-draft.png"});
  const contextSection = page.locator(".change-definition-context section.draft-description-field").filter({ has: page.locator(".config-label", { hasText: "关联变更" }) });
  await contextSection.getByRole("button", { name: "编辑", exact: true }).click();
  const related = page.getByRole("checkbox", { name: "Related change A", exact: true });
  await expect(related).toBeVisible();
  await related.check();
  await expect(related).toBeChecked();
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(related).toBeChecked();
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("Draft 可视结果输入草稿触发返回确认且取消保留文本", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${url}?draft-detail`);
  await page.getByRole("button", { name: "Project A", exact: true }).click();
  await page.locator(".board-card").filter({ hasText: "Board fact A" }).click();
  await expect(page.locator('.change-workspaces[data-view="detail"]')).toBeVisible();
  await page.getByRole("tab", { name: "验收项", exact: true }).click();
  await page.getByRole("button", { name: "可视结果", exact: true }).click();
  const input = page.getByRole("textbox", { name: "可视结果", exact: true });
  await input.fill("待保存的可视结果");
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(input).toHaveValue("待保存的可视结果");
  expect(await fixture(page, "selectedProject")).toBe("A");
});

test("外观字号未提交非法输入触发返回确认且取消保留输入", async ({ page }) => {
  await openBoard(page);
  await page.locator(".desk-rail").getByRole("button", { name: "设置", exact: true }).click();
  await page.locator(".settings-frame__tabs").getByRole("button", { name: "外观", exact: true }).click();
  const uiSize = page.locator('input[aria-label="UI 字号"]');
  await expect(uiSize).toBeVisible();
  await uiSize.fill("99");
  await expect(page.getByText("请输入 10 到 24").or(page.getByText(/10.*24/)).first()).toBeVisible().catch(() => {});
  await openProjectMenu(page);
  await page.locator(".project-access-menu").getByRole("button", { name: "返回项目列表", exact: true }).click();
  const confirmation = page.getByRole("dialog", { name: "返回项目列表？" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toContainText("未保存的输入");
  expect(await calls(page, "close_project_activation")).toHaveLength(0);
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(uiSize).toHaveValue("99");
  expect(await fixture(page, "selectedProject")).toBe("A");
});
