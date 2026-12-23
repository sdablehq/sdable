import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll, inject } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/execution-workspace/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("Ready opens the formal R reason, full promise and inactive decisions",async({page, outputPath })=>{
  await page.goto(url+"?ready");await expect(page.getByText("已有截图，尚未证明原生 API 调用边界。")).toBeVisible();
  await expect(page.getByText(/同次访问手动退出后/)).toBeVisible();
  await page.getByRole("tab",{name:"记录",exact:true}).click();
  await page.locator(".execution-decisions__event").last().getByRole("button", {name:"查看过程与原件"}).click();
  await expect(page.getByText(/旧修订或已替代 · 不作为当前有效决定/)).toBeVisible();
  await page.setViewportSize({width:1280,height:900});await page.screenshot({path:outputPath("review-experience/execution-review.png"),fullPage:true});
});
test("Runtime forms keep independent drafts across unrelated updates", async ({page}) => {
  await page.goto(url+"?attention&structured");
  await openRuntime(page);
  const forms = page.locator(".change-runtime-attention .runtime-interaction");
  await expect(forms).toHaveCount(2);
  const first = forms.nth(0).getByRole("textbox");
  const second = forms.nth(1).getByRole("textbox");
  await first.fill("保留尚未提交的答复");
  await second.fill("另一项答复");
  await page.evaluate(()=>{(window as any).setWorkspacePath("/workspace/updated");});
  await expect(first).toHaveValue("保留尚未提交的答复");
  await expect(second).toHaveValue("另一项答复");
});
test("verification keeps evidence visible when Preview is unavailable", async ({ page }) => {
  await page.goto(url + "?ready");
  await expect(page.getByRole("tab", { name: "预览", exact: true })).toHaveCount(0);
  await expect(page.getByText("已有截图，尚未证明原生 API 调用边界。")).toBeVisible();
});
test("History renders Core-provided compact steps and keeps the source event",async({page})=>{
  await page.goto(url); await openRuntime(page);
  await expect(page.getByRole("button",{name:/执行记录/})).toHaveCount(0);
  await page.getByRole("tab",{name:"记录",exact:true}).click();
  const action=page.locator('.execution-decisions__event[data-node-id="action:start"]');
  await action.getByRole("button",{name:"查看过程与原件"}).click();
  await expect(action.locator('[data-step-id]')).toHaveCount(4);
  await expect(action.locator('[data-step-id]')).toContainText(["准备 Workspace", "准备治理工具", "启动 Tilt", "提交 Agent 执行"]);
  await expect(action.locator('[data-step-id]').nth(2)).toContainText("失败");
  await expect(action.locator('.execution-decisions__record-body')).toContainText("approveAndRun");
  await action.getByRole("button",{name:"原始事件 #2",exact:true}).click();
  await expect(action.locator('.execution-decisions__record-body')).toContainText("workspacePreparation");
});
test("reduced motion stops status waves and Ready differs from Done",async({page})=>{
  await page.emulateMedia({reducedMotion:"reduce"});await page.goto(url);
  await expect(page.locator(".samples .change-state-mark--ready .change-state-mark__seam")).toHaveCount(1);
  await expect(page.locator(".samples .change-state-mark--done .change-state-mark__seam")).toHaveCount(0);
  expect(await page.locator(".samples .change-state-mark--active .change-state-mark__wave").evaluate(el=>getComputedStyle(el).animationName)).toBe("none");
});
test("Requirement Content renders source Markdown and groups steps under each Scenario", async ({page}) => {
  await page.goto(url + "?ready&requirement=markdown");
  const content = page.locator(".requirement-content__body").first();
  await expect(content.locator("p").first().locator("br")).toHaveCount(1);
  await expect(content.getByRole("link", { name: "reference" })).toHaveAttribute("href", "https://example.com/source");
  await expect(content.locator("li li")).toHaveText("Child");
  await expect(content.locator("pre code")).toContainText("#### Scenario: literal example");
  await expect(content.getByRole("heading")).toHaveText(["Scenario: First case", "Scenario: Second case"]);
  await expect(content.locator("h4 + ul").first().locator("li strong")).toHaveText(["WHEN", "THEN", "AND"]);
  await expect(content.locator("h4 + ul").last().locator("li")).toHaveText(["WHEN reopened", "THEN read the second result"]);
  await page.goto(url + "?ready&requirement=legacy");
  await expect(content.getByRole("heading")).toHaveText(["场景 1", "场景 2"]);
  await expect(content.locator("h4 + ul")).toHaveText(["WHEN 首次打开", "WHEN 再次打开"]);
});
test("requirement content and evidence start open and fold independently", async ({page}) => {
  for (const mode of ["short", "long"]) {
    await page.goto(url + "?ready&requirement=" + mode);
    const row = page.locator(".execution-verification__requirement").first();
    const body = row.locator(".requirement-body");
    const title = row.locator(".requirement-title");
    await expect(title).toHaveAttribute("aria-expanded", "true");
    await expect(body).toBeVisible();
    await expect(body).toContainText(mode === "short" ? "简短要求" : "要求".repeat(60));
    await expect(page.getByText("完整要求", {exact:true})).toHaveCount(0);
    await expect(page.getByText("no recorded material basis", {exact:true})).toHaveCount(0);
    await title.focus(); await page.keyboard.press("Enter");
    await expect(title).toHaveAttribute("aria-expanded", "false");
    await expect(body).toBeHidden();
    await expect(row.locator(".requirement-evidence__summary")).toHaveCount(0);
    await page.evaluate(() => (window as any).attend());
    await expect(body).toBeHidden();
    await page.keyboard.press("Enter");
    await expect(title).toHaveAttribute("aria-expanded", "true");
    await expect(body).toBeVisible();
    await expect(page.getByText("已有截图，尚未证明原生 API 调用边界。")).toBeVisible();
  }
});
test("real Detail shell preserves preclassified times and lane geometry in both themes", async ({page}) => {
  const productionCss = inject("uiApplicationStyles");
  for (const theme of ["light", "dark"] as const) {
    await page.setViewportSize({width:1280,height:900});
    await page.goto(url+"?timePolicy");
    await page.addStyleTag({content:productionCss});
    await page.evaluate(value => {document.documentElement.dataset.theme=value;}, theme);
    await page.getByRole("tab", {name:"详情",exact:true}).click();
    await page.getByRole("tab", {name:"记录",exact:true}).click();
    const nodes=page.locator(".execution-decisions__track > .execution-decisions__event");
    await expect(nodes).toHaveCount(6);
    const instant=nodes.filter({has:page.getByText("接纳证明", {exact:true})});
    const long=nodes.filter({has:page.getByText("定义 Change", {exact:true})});
    const unknown=nodes.filter({has:page.getByText("验证 Candidate", {exact:true})});
    const unfinished=nodes.filter({has:page.getByText("继续执行", {exact:true})});
    await expect(instant.locator(".execution-decisions__card-header small").filter({hasText:"结束"})).toContainText("结束");
    await expect(instant.locator(".execution-decisions__card-header small").filter({hasText:"结束"})).not.toContainText("耗时");
    await expect(long.locator(".execution-decisions__card-header small").filter({hasText:"实际耗时"})).toContainText("实际耗时 1 秒");
    await expect(unknown.locator(".execution-decisions__card-header small").filter({hasText:"结束时间未知"})).toHaveText("结束时间未知");
    await expect(unknown.locator(".execution-decisions__card-header small").filter({hasText:"耗时未知"})).toHaveText("耗时未知");
    await expect(unfinished.locator(".execution-decisions__card-header small").filter({hasText:"未记录结束"})).toContainText("未记录结束");
    const geometry=await page.evaluate(() => {
      const system=document.querySelector('[data-node-id="action:instant"]')!;
      const human=document.querySelector('[data-node-id="event:human"]')!;
      const humanCard=human.querySelector('.execution-decisions__card')!;
      const humanDot=human.querySelector('.execution-decisions__node')!;
      const card=system.querySelector('.execution-decisions__card')!;
      const dot=system.querySelector('.execution-decisions__node')!;
      return {systemRight:card.getBoundingClientRect().right,dotX:dot.getBoundingClientRect().x,humanLeft:humanCard.getBoundingClientRect().left,humanDotRight:humanDot.getBoundingClientRect().right};
    });
    expect(geometry.systemRight).toBeLessThanOrEqual(geometry.dotX);
    expect(geometry.humanLeft).toBeGreaterThanOrEqual(geometry.humanDotRight);
  }
});
async function openSelectedOriginal(page: import("@playwright/test").Page) {
  await page.locator(".execution-verification__requirement .requirement-evidence-panel > div:not([hidden])").first().getByRole("button", {name:"查看原始材料",exact:true}).click();
}
async function closeSelectedOriginal(page: import("@playwright/test").Page) {
  await page.getByRole("dialog").getByRole("button", {name:"关闭",exact:true}).click();
}
test("evidence tabs show four types and recover from an original read failure", async ({page}) => {
  await page.goto(url + "?ready&allKinds");
  const tabs = page.getByRole("tablist", {name:"证据切换"});
  await expect(tabs.getByRole("tab")).toHaveCount(4);
  for (const [index, kind, content] of [[0, "text", "验证记录"], [1, "code", "return true"], [2, "terminal", "4 passed"], [3, "image", ""]] as const) {
    if (index) { await tabs.locator("[aria-selected=true]").focus(); await page.keyboard.press("ArrowRight"); }
    const preview = page.locator(".requirement-evidence-panel > div:not([hidden]) .evidence-inline").first();
    await preview.scrollIntoViewIfNeeded();
    if (kind === "image") await expect(preview.locator(".image-view__image")).toBeVisible();
    else if (kind === "terminal") await expect(preview.locator(".terminal-view")).toBeVisible();
    else await expect(preview.locator(".evidence-content--" + kind)).toContainText(content);
    if (process.env.VITE_CAPTURE_EXPLORATION && !index) await page.screenshot({path: ".test-results/desk-inline.png"});
    await openSelectedOriginal(page);
    const dialog = page.getByRole("dialog");
    if (kind === "image") await expect(dialog.locator(".image-view__image")).toBeVisible();
    else if (kind === "terminal") await expect(dialog.locator(".terminal-view")).toBeVisible();
    else await expect(dialog.locator(".evidence-content--" + kind)).toContainText(content);
    if (kind !== "image") await expect(dialog.getByRole("button", {name:"复制原文",exact:true})).toBeVisible();
    await expect(dialog.getByRole("button", {name:"原始输出"})).toHaveCount(0);
    await expect(dialog.getByRole("button", {name:"原始内容"})).toHaveCount(0);
    await expect(dialog.getByRole("button", {name:"查看完整数据"})).toHaveCount(0);
    await closeSelectedOriginal(page);
  }
  expect(await page.evaluate(() => (window as any).calls.filter((call: {command: string}) => /^(accept|rework|save_|submit_|bind_|record_|resolve_|confirm_|archive|delete_)/.test(call.command)))).toEqual([]);
  expect(await page.evaluate(() => (window as any).calls.filter((call: {command: string}) => call.command === "get_evidence_original"))).toHaveLength(4);
  await page.addInitScript(() => { (window as any).failEvidence = true; });
  await page.reload();
  await openSelectedOriginal(page);
  const retry = page.getByRole("dialog").getByRole("button", {name:"重试",exact:true});
  await expect(retry).toBeVisible();
  await page.evaluate(() => { (window as any).failEvidence = false; });
  await retry.click();
  await expect(page.getByRole("dialog").locator(".evidence-content--text")).toContainText("验证记录");
  await closeSelectedOriginal(page);
});
async function openRuntime(page: import("@playwright/test").Page) {
 await page.getByRole("tab",{name:"详情",exact:true}).click();
 await page.getByRole("tab",{name:"运行",exact:true}).click();
}
test("runtime groups live metrics and inline workspace usage while process details stay bounded", async ({page, outputPath }) => {
  await page.goto(url + "?metrics");
  await openRuntime(page);
  await expect(page.locator(".change-runtime-group > h3")).toHaveText(["工作区", "日志"]);
  await expect(page.getByRole("group", {name:"工作区占用"})).toBeVisible();
  await expect(page.getByRole("img", {name:/CPU: .* 核/})).toBeVisible();
  await expect(page.getByRole("img", {name:/RSS: .* MiB/})).toBeVisible();
  await expect(page.locator(".attempt-resources__meta")).toContainText("2 次采样");
  await expect(page.locator(".attempt-resources__line").first()).toHaveAttribute("d", / L/);
  await expect(page.locator(".attempt-resources__processes")).not.toHaveAttribute("open", "");
  await page.getByText("进程明细 (12)").click();
  expect(await page.locator(".attempt-resources__process-scroll").evaluate((element) => element.scrollHeight>element.clientHeight)).toBe(true);
  await page.getByRole("button", {name:"查看工作区占用"}).click();
  await expect(page.locator(".change-runtime-workspace .workspace-usage__value")).toHaveText("3.00 GiB");
  await expect(page.locator(".workspace-usage__value")).toHaveAttribute("title", /175 个文件/);
  await expect(page.getByRole("button", {name:/回收/})).toHaveCount(0);
  await page.screenshot({path:outputPath("review-experience/runtime-groups.png"),fullPage:true});
});
test("runtime workspace relates path and branches with aligned actions and wraps in a narrow window", async ({page}) => {
  await page.setViewportSize({width:1280,height:900});
  await page.goto(url + "?metrics&branches");
  await openRuntime(page);
  const workspace = page.locator(".change-runtime-workspace");
  await expect(workspace.locator(".change-runtime-workspace__path code")).toHaveText("/workspace/sdable/change-board");
  await expect(workspace.locator(".change-runtime-workspace__actions")).toBeVisible();
  await page.getByRole("button",{name:"查看工作区占用"}).click();
  await expect(workspace.locator(".workspace-usage__value")).toHaveText("3.00 GiB");
  const branches = page.locator(".change-runtime-workspace__branches");
  await expect(branches.locator("dt")).toHaveText(["所属分支","目标分支"]);
  await expect(branches.locator("dd")).toHaveText(["sdable/runtime-branch","main"]);
  const measure = () => page.evaluate(() => {
    const workspace = document.querySelector<HTMLElement>(".change-runtime-workspace")!;
    const panel = document.querySelector<HTMLElement>(".change-runtime-panel")!;
    const path = workspace.querySelector<HTMLElement>(".change-runtime-workspace__path")!;
    const actions = workspace.querySelector<HTMLElement>(".change-runtime-workspace__actions")!;
    const branches = document.querySelector<HTMLElement>(".change-runtime-workspace__branches")!;
    const pathBox = path.getBoundingClientRect();
    const actionsBox = actions.getBoundingClientRect();
    const panelBox = panel.getBoundingClientRect();
    const branchesBox = branches.getBoundingClientRect();
    return {
      pathCenter: pathBox.top + pathBox.height / 2,
      actionsCenter: actionsBox.top + actionsBox.height / 2,
      pathBottom: pathBox.bottom,
      actionsTop: actionsBox.top,
      actionsLeft: actionsBox.left,
      actionsRight: actionsBox.right,
      pathRight: pathBox.right,
      workspaceOverflow: workspace.scrollWidth - workspace.clientWidth,
      panelOverflow: panel.scrollWidth - panel.clientWidth,
      branchesOverflow: branches.scrollWidth - branches.clientWidth,
      branchesRight: branchesBox.right,
      panelRight: panelBox.right,
      branchChildren: [...branches.children].map(node => {
        const box = node.getBoundingClientRect();
        return { right: box.right, width: box.width };
      }),
    };
  });
  const wide = await measure();
  expect(Math.abs(wide.pathCenter - wide.actionsCenter)).toBeLessThanOrEqual(2);
  expect(wide.actionsLeft).toBeGreaterThanOrEqual(wide.pathRight - 1);
  expect(wide.actionsRight).toBeLessThanOrEqual(wide.panelRight + 1);
  expect(wide.workspaceOverflow).toBeLessThanOrEqual(1);
  expect(wide.panelOverflow).toBeLessThanOrEqual(1);

  await page.setViewportSize({width:360,height:740});
  await expect(workspace).toBeVisible();
  const narrow = await measure();
  expect(narrow.actionsTop).toBeGreaterThanOrEqual(narrow.pathBottom - 1);
  expect(narrow.workspaceOverflow).toBeLessThanOrEqual(1);
  expect(narrow.panelOverflow).toBeLessThanOrEqual(1);
  expect(narrow.branchesOverflow).toBeLessThanOrEqual(1);
  expect(narrow.branchesRight).toBeLessThanOrEqual(narrow.panelRight + 1);
  for (const child of narrow.branchChildren) expect(child.right).toBeLessThanOrEqual(narrow.panelRight + 1);
});
test("resource collection failure keeps empty chart frames and an explicit error", async ({page}) => {
  await page.goto(url + "?metricFailure");
  await openRuntime(page);
  await expect(page.locator(".attempt-resources [role='status']")).toContainText("采集暂不可用");
  await expect(page.locator(".attempt-resources__chart")).toHaveCount(2);
  await expect(page.locator(".attempt-resources__line")).toHaveCount(0);
});
test("partial resource observations keep known values and structured diagnostic copy entries", async ({page}) => {
  await page.addInitScript(() => { (window as any).metricResponse = {sampledAtMs:1000,generation:"first",coverage:"ownedProcesses",cpuCores:0.5,processRssBytes:10485760,peakProcessRssBytes:10485760,processes:[],diagnostics:[{code:30501,message:"owner unavailable",data:{errorId:"metrics-owner",owner:"web"}}]}; });
  await page.goto(url);
  await openRuntime(page);
  await expect(page.getByRole("img", {name:"CPU: 0.50 核"})).toBeVisible();
  await expect(page.getByRole("img", {name:"RSS: 10.0 MiB"})).toBeVisible();
  await expect(page.locator(".attempt-resources__diagnostics")).toContainText("局部观测");
  await expect(page.locator(".attempt-resources__diagnostics").getByRole("button", {name:"复制报错信息"})).toBeVisible();
  await expect(page.locator(".attempt-resources")).toContainText("已登记服务和辅助进程组");
});
test("resource history deduplicates cached samples, resets generations and recovers after null or failure", async ({page}) => {
  const metric = (sampledAtMs: number, generation: string, mib: number) => ({sampledAtMs,generation,coverage:"ownedProcesses",cpuCores:0.5,processRssBytes:mib*1048576,peakProcessRssBytes:mib*1048576,processes:[],diagnostics:[]});
  await page.addInitScript(value => { (window as any).metricResponse = value; }, metric(1000, "first", 100));
  await page.goto(url);
  await openRuntime(page);
  const meta = page.locator(".attempt-resources__meta");
  const setResponse = async (value: unknown) => { await page.evaluate(next => { (window as any).metricResponse = next; }, value); };
  await expect(meta).toContainText("1 次采样");
  await expect.poll(() => page.evaluate(() => (window as any).calls.filter((call: {command: string}) => call.command === "get_attempt_resource_metrics").length)).toBeGreaterThan(1);
  await expect(meta).toContainText("1 次采样");
  await setResponse(metric(3000, "first", 200));
  await expect(meta).toContainText("2 次采样");
  await setResponse(metric(5000, "second", 10));
  await expect(meta).toContainText("1 次采样");
  await expect(meta).toContainText("采样峰值 10.0 MiB");
  await setResponse(null);
  await expect(page.locator(".attempt-resources__line")).toHaveCount(0);
  await expect(meta).toHaveCount(0);
  await setResponse(metric(7000, "second", 20));
  await expect(meta).toContainText("1 次采样");
  await expect(meta).toContainText("采样峰值 20.0 MiB");
  await setResponse({code:30501,message:"sampling failed",data:{errorId:"metrics-read"}});
  await expect(page.locator(".attempt-resources > header [role='status']")).toContainText("采集暂不可用");
  await expect(page.getByRole("img", {name:"CPU: —"})).toBeVisible();
  await expect(page.locator(".attempt-resources__line")).toHaveCount(0);
  await setResponse(metric(9000, "second", 30));
  await expect(meta).toContainText("2 次采样");
  await expect(page.locator(".attempt-resources > header [role='status']")).toHaveCount(0);
});
test("runtime before the first Attempt still reserves empty charts", async ({page}) => {
  await page.goto(url + "?noAttempt");
  await openRuntime(page);
  await expect(page.locator(".attempt-resources__chart")).toHaveCount(2);
  await expect(page.locator(".attempt-resources__line")).toHaveCount(0);
  await expect(page.locator(".workspace-usage")).toHaveCount(0);
  await expect(page.locator(".execution-workspace__environment-line")).toHaveCount(0);
  await expect(page.locator(".change-runtime-empty")).toContainText("资源图表暂无采样");
  expect(await page.evaluate(() => (window as any).calls.filter((call: {command: string}) => call.command === "get_attempt_resource_metrics"))).toHaveLength(0);
});
test("record timeline reads exact events and their Action links", async ({page}) => {
  await page.setViewportSize({width:1280,height:900});
  await page.goto(url + "?structured");
  await page.getByRole("tab", {name:"详情",exact:true}).click();
  await page.getByRole("tab", {name:"记录",exact:true}).click();
  const timeline = page.locator(".execution-decisions");
  await expect(timeline.locator(".execution-decisions__event")).toHaveCount(3);
  await expect(timeline).not.toContainText("创建 Change");
  const decision = timeline.locator(".execution-decisions__event").last();
  await decision.getByRole("button", {name:"查看过程与原件"}).click();
  await expect(decision).toContainText("先证明失败恢复");
  await expect(timeline.locator('.execution-decisions__event[data-node-id="action:start"]')).toHaveCount(1);
});
test("empty history does not infer milestones or blockers from current objects", async ({page}) => {
  await page.goto(url + "?noTimes&humanCode");
  await page.getByRole("tab", {name:"详情",exact:true}).click();
  await page.getByRole("tab", {name:"记录",exact:true}).click();
  await expect(page.locator(".execution-decisions")).toContainText("尚无记录");
  await expect(page.locator(".execution-decisions__event")).toHaveCount(0);
});
test("history detail shows exact Definition and Review content", async ({page}) => {
  await page.goto(url + "?authority");
  await page.getByRole("tab", {name:"详情",exact:true}).click();
  await page.getByRole("tab", {name:"记录",exact:true}).click();
  const authority = page.locator(".execution-decisions");
  await expect(authority.locator(".execution-decisions__event")).toHaveCount(2);
  await authority.locator(".execution-decisions__event").first().getByRole("button",{name:"查看过程与原件"}).click();
  await expect(authority.locator(".execution-decisions__record-body").first()).toContainText("旧定义决定");
  await authority.locator(".execution-decisions__event").last().getByRole("button",{name:"查看过程与原件"}).click();
  await expect(authority.locator(".execution-decisions__record-body").last()).toContainText("当前验收意见");
  await expect(authority.getByText("保留验证缺口")).toBeVisible();
});
test("each Evidence owns its limits and feedback while old associations exit the R view", async ({page, outputPath }) => {
  await page.goto(url + "?ready&dedup");
  const activeEvidence=page.locator(".requirement-evidence-panel > div:not([hidden])");
  const warning=activeEvidence.getByText("离线场景尚未验证", {exact:true});
  await expect(warning).toBeVisible();
  await expect(page.getByText("仅桌面截图的定点反馈", {exact:true})).toBeVisible();
  await expect(page.getByText("已有截图，尚未证明原生 API 调用边界。", {exact:true})).toBeVisible();
  await expect(activeEvidence.locator(".requirement-evidence__summary > p")).toHaveText("桌面观察");
  await page.getByRole("tab", {name:/证据 2/}).click();
  await expect(activeEvidence.locator(".requirement-evidence__summary > p")).toHaveText("窄窗口观察");
  await expect(warning).toHaveCount(1);
  await expect(page.getByText("仅桌面截图的定点反馈", {exact:true})).toBeHidden();
  await expect(page.locator(".execution-verification__history")).toHaveCount(0);
  await expect(page.getByText("历史限制", {exact:true})).toHaveCount(0);
  await expect(page.locator(".execution-workspace__unbound")).toHaveCount(0);
  await page.screenshot({path:outputPath("review-experience/change-detail-review.png"),fullPage:true});
});
test("reading materials preserves the Rework draft after the original reader closes", async ({page}) => {
  await page.goto(url + "?ready&dedup&multipleRequirements");
  await openSelectedOriginal(page);
  await expect(page.getByRole("dialog")).toContainText("验证记录");
  await page.keyboard.press("Escape");
  const first = page.locator('.execution-verification__requirement[data-requirement-key="r1"]');
  await expect(first.getByRole("button", {name:"查看原始材料",exact:true})).toBeFocused();
  await page.getByRole("button",{name:"返工",exact:true}).click();
  const review = page.getByRole("dialog",{name:"审阅意见"});
  const field = review.getByRole("textbox",{name:"整体意见（可选）"});
  await field.fill("需求 1 待补观察；需求 2 待补观察。");
  await review.getByRole("button",{name:"关闭",exact:true}).last().click();
  await page.getByRole("tab", {name:/证据 2/}).click();
  await expect(first.getByRole("tab", {name:/证据 2/})).toHaveAttribute("aria-selected","true");
  const second = page.locator('.execution-verification__requirement[data-requirement-key="r2"]');
  await expect(second).toBeVisible();
  await expect(second).toContainText("仅第二条要求的定点反馈");
  await expect(second).not.toContainText("仅桌面截图的定点反馈");
  await expect(second.getByRole("textbox")).toHaveCount(0);
  await page.evaluate(() => (window as any).attend());
  await page.getByRole("button",{name:"返工",exact:true}).click();
  await expect(field).toHaveValue("需求 1 待补观察；需求 2 待补观察。");
  expect(await page.evaluate(() => (window as any).calls.filter((call: {command: string}) =>
    ["save_change_review", "request_rework", "mark_change_ready", "accept_change", "admit_evidence_bindings"].includes(call.command)))).toEqual([]);
});
test("三态汇总显示真实数量，连续列表按未通过、未验证、已通过排序", async ({page}) => {
  await page.goto(url + "?ready&manyRequirements");
  const totals = page.locator(".execution-verification__total");
  await expect(totals.filter({hasText:"已通过"})).toContainText("1");
  await expect(totals.filter({hasText:"未通过"})).toContainText("1");
  await expect(totals.filter({hasText:"未验证"})).toContainText("4");
  const rows = page.locator(".execution-verification__requirement");
  await expect(rows).toHaveCount(6);
  await expect(rows.nth(0)).toHaveAttribute("data-requirement-key", "r1");
  await expect(rows.nth(1)).toHaveAttribute("data-requirement-key", "r3");
  await expect(rows.nth(5)).toHaveAttribute("data-requirement-key", "r2");
  await expect(rows.nth(0).locator(".requirement-title__number")).toHaveText("01");
  await expect(rows.nth(1).locator(".requirement-title__number")).toHaveText("03");
  await expect(rows.nth(5).locator(".requirement-title__number")).toHaveText("02");
  const firstTitle = rows.first().locator(".requirement-title");
  await firstTitle.focus();
  await page.keyboard.press("Enter");
  await expect(firstTitle).toHaveAttribute("aria-expanded", "false");
  await expect(rows.nth(1)).toBeVisible();
  await expect(rows.nth(0).locator(".requirement-title__number")).toHaveText("01");
  await page.keyboard.press("Enter");
  await expect(firstTitle).toHaveAttribute("aria-expanded", "true");
});
test("proof details stay readable while review editing stays in Rework", async ({page}) => {
  await page.goto(url + "?ready&allKinds");
  await openSelectedOriginal(page);
  await expect(page.getByRole("dialog").locator(".evidence-content--text")).toContainText("验证记录");
  await closeSelectedOriginal(page);
  await expect(page.locator(".requirement-evidence__details")).toBeVisible();
  await expect(page.getByText("观察对应要求",{exact:true})).toBeVisible();
  await expect(page.locator(".requirement-evidence__explanation")).toHaveCount(0);
  await expect(page.locator(".change-review textarea")).toHaveCount(0);
  await expect(page.locator(".change-review").getByRole("button", {name: /^(不同意此结论|补充整体意见|保存意见)$/})).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).calls.filter((call: {command: string}) => call.command === "save_change_review"))).toEqual([]);
  await page.getByRole("button",{name:"返工",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"审阅意见"});
  const field=dialog.getByRole("textbox",{name:"整体意见（可选）",exact:true});
  await field.fill("需求 1 尚未证明失败恢复");
  await dialog.getByRole("button",{name:"保存意见",exact:true}).click();
  await expect(dialog.getByRole("status")).toHaveText("意见已保存");
  await page.reload();
  await expect(page.locator(".change-review textarea")).toHaveCount(0);
  await expect(page.locator(".change-review").getByRole("button", {name: /^(不同意此结论|补充整体意见|保存意见)$/})).toHaveCount(0);
  await page.getByRole("button",{name:"返工",exact:true}).click();
  await expect(field).toHaveValue("需求 1 尚未证明失败恢复");
});
test("History has no parallel StartupReview entrance", async ({ page }) => {
  await page.goto(url + "?allExecutions");
  await openRuntime(page);
  await page.getByRole("tab", { name: "记录", exact: true }).click();
  await expect(page.locator(".startup-review")).toHaveCount(0);
  await expect(page.getByRole("button", {name:/执行记录/})).toHaveCount(0);
  await expect(page.locator(".execution-decisions__track > .execution-decisions__event")).toHaveCount(3);
  expect(await page.evaluate(() => (window as any).calls.filter((call: any) => /^(approve|resume|start|stop)/.test(call.command)))).toEqual([]);
});
