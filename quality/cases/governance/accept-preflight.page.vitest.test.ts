import { beforeAll, beforeEach, afterAll } from "vitest";
import { test as base, type UiFixtures } from "../../fixtures/browser/ui-test.ts";
import { expect, type Page } from "@playwright/test";
import { prepareAcceptPreflight, disposeAcceptPreflight, mount, entry, button, queries, openChangedBasis, finishPreparation, pinChecklist } from "./fixtures/accept-preflight/browser.ts";

beforeAll(prepareAcceptPreflight);
afterAll(disposeAcceptPreflight);

const test = base
  .extend("initiallyPaused", false)
  .extend("observeNotifications", false);
const pausedTest = test.extend("initiallyPaused", true);
const notificationTest = test.extend("observeNotifications", true);
beforeEach<UiFixtures & { initiallyPaused: boolean; observeNotifications: boolean }>(
  async ({ page, initiallyPaused, observeNotifications }) => {
    await mount(page, initiallyPaused, observeNotifications);
  },
);

test("qualification and reason share one owner; hover, render and unchanged heartbeat do not query", async ({ page, outputPath }) => {
  await expect(button(page)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page,2)).toHaveAccessibleName('检查中…');
  await expect(page.getByRole('dialog', {name:'验收检查',exact:true})).toHaveCount(0);
  await page.screenshot({path:outputPath('accept-checking.png'),animations:'disabled'});
  const checkingHeight = (await entry(page).boundingBox())!.height;
  await page.evaluate(() => { const w=window as any; w.resolveAll(); });
  await expect(button(page)).toBeEnabled();
  await expect(button(page)).toHaveAccessibleName('验收');
  const height = (await entry(page).boundingBox())!.height;
  expect(height).toBe(checkingHeight);
  await page.evaluate(() => (window as any).signal());
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => { const w=window as any; w.resolveCheck('dirty',['destinationDirty']); w.resolveCheck('clean'); });
  await expect(button(page)).toBeDisabled();
  await expect(button(page,2)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  await page.evaluate(() => (window as any).signal());
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page,2)).toHaveAccessibleName('检查中…');
  await expect(button(page)).toBeDisabled();
  await expect(button(page,1)).toBeEnabled();
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  await page.evaluate(() => { const w=window as any; w.resolveCheck('dirty',['destinationDirty']); w.resolveCheck('clean'); });
  await expect(button(page)).toHaveAccessibleName('验收');
  const count=await queries(page);
  await entry(page).locator('.accept-action__trigger').hover();
  await expect(page.getByRole('dialog', {name:'验收检查',exact:true})).toContainText('未提交内容');
  await page.mouse.move(0,0);
  await entry(page).locator('.accept-action__trigger').focus();
  await expect(page.getByRole('dialog', {name:'验收检查',exact:true})).toContainText('未提交内容');
  await page.keyboard.press('Escape');
  await page.evaluate(() => {
    const publications: Promise<void>[] = []; const w=window as any; publications.push(w.signal({domain:'session'})); publications.push(w.signal({reason:'visibility',domain:null,projectId:null})); publications.push(w.signal({resourceId:'unrelated'})); w.draft(true);
    return Promise.all(publications);
  });
  await page.clock.fastForward(15000);
  expect(await queries(page)).toBe(count);
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  expect((await entry(page).boundingBox())!.height).toBe(height);
  await page.screenshot({path:outputPath('accept-shared-reason.png'),animations:'disabled'});
});

test("review edits do not block Human Accept", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await page.evaluate(() => (window as any).draft(true));
  await expect(button(page)).toBeEnabled();
  const count=await queries(page);
  await button(page).focus();
  await page.keyboard.press('Enter');
  await expect.poll(()=>queries(page)).toBe(count+1);
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect.poll(() => page.evaluate(() => (window as any).commands.length)).toBe(1);
});

for (const failure of [false, true]) {
  test(`迟到${failure ? '失败' : '成功'}不清除新检查进度或覆盖新结论`, async ({ page }) => {
    await page.evaluate(() => (window as any).resolveAll());
    await page.evaluate(() => {
    const publications: Promise<void>[] = []; const w=window as any; publications.push(w.signal()); publications.push(w.signal());
    return Promise.all(publications);
  });
    await page.evaluate(failure => {
      const w=window as any;
      if (failure) w.rejectCheck('dirty');
      else w.resolveCheck('dirty',['destinationDirty']);
    }, failure);
    await expect(button(page)).toHaveAccessibleName('检查中…');
    await expect(button(page,2)).toHaveAccessibleName('检查中…');
    await expect(button(page)).toBeEnabled();
    await page.evaluate(() => (window as any).resolveCheck('dirty'));
    await expect(button(page)).toHaveAccessibleName('验收');
    await expect(button(page,2)).toHaveAccessibleName('验收');

    await page.evaluate(() => {
    const publications: Promise<void>[] = []; const w=window as any; publications.push(w.signal()); publications.push(w.signal());
    return Promise.all(publications);
  });
    await page.evaluate(() => (window as any).resolveCheck('dirty',[],1));
    await expect(button(page)).toHaveAccessibleName('验收');
    await page.evaluate(failure => {
      const w=window as any;
      if (failure) w.rejectCheck('dirty');
      else w.resolveCheck('dirty',['destinationDirty']);
    }, failure);
    await expect(button(page)).toHaveAccessibleName('验收');
    await expect(button(page,2)).toHaveAccessibleName('验收');
    await expect(button(page)).toBeEnabled();
    await expect(entry(page).getByRole('button',{name:'重试',exact:true})).toHaveCount(0);
  });
}

test("切换 Change 后仅展示当前作用域的检查进度", async ({ page }) => {
  await page.evaluate(() => (window as any).changeIds(['other','clean','dirty']));
  await expect.poll(() => queries(page)).toBe(4);
  await page.evaluate(() => {
    const w=window as any;
    w.resolveCheck('dirty'); w.resolveCheck('dirty'); w.resolveCheck('clean');
  });
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page)).toBeDisabled();
  await expect(button(page,2)).toHaveAccessibleName('验收');
  await expect(button(page,2)).toBeEnabled();
  await page.evaluate(() => (window as any).resolveCheck('other',['destinationDirty']));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page)).toBeDisabled();
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  await page.evaluate(() => (window as any).signal({resourceId:'dirty'}));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page,2)).toHaveAccessibleName('检查中…');
});

test("英文检查文案随语言切换且不增加查询", async ({ page }) => {
  const count = await queries(page);
  await page.evaluate(() => (window as any).setEnglish(true));
  await expect(button(page)).toHaveAccessibleName('Checking…');
  await expect(button(page,2)).toHaveAccessibleName('Checking…');
  await expect(button(page)).toBeDisabled();
  expect(await queries(page)).toBe(count);
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toHaveAccessibleName('Accept');
  await expect(button(page)).toBeEnabled();
  expect(await queries(page)).toBe(count);
});

test("same revision re-entry reads fresh facts and failure retries preserve original error", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => (window as any).show(false));
  await expect(button(page)).toHaveCount(0);
  await page.evaluate(() => (window as any).show(true));
  await expect.poll(() => queries(page)).toBe(6);
  await page.evaluate(() => { const w=window as any;w.rejectCheck('dirty'); w.resolveCheck('dirty',['destinationDirty']);w.resolveCheck('clean'); });
  await expect(button(page)).toBeDisabled();
  await page.evaluate(() => (window as any).signal({resourceId:'clean'}));
  await expect(button(page,1)).toBeDisabled();
  await expect(button(page,1)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).rejectCheck('clean'));
  await expect(button(page,1)).toHaveAccessibleName('验收');
  await expect(entry(page,1).locator('.accept-action__trigger')).toHaveAccessibleName(/暂时无法检查/);
  await pinChecklist(page, 1);
  await expect(page.getByRole('dialog')).toContainText('qualification failed');
  await page.getByRole('dialog').getByText('查看详情', {exact:true}).click();
  await expect(page.getByRole('dialog')).toContainText('original-read');
  await page.getByRole('dialog').getByRole('button',{name:'重试',exact:true}).click();
  await expect(button(page,1)).toHaveAccessibleName('检查中…');
  await expect(button(page,1)).toBeDisabled();
  await page.evaluate(() => (window as any).resolveCheck('clean'));
  await expect(button(page,1)).toBeEnabled();
  await expect(button(page,1)).toHaveAccessibleName('验收');
  expect(await page.evaluate(() => (window as any).errors.some((e:any)=>e.errorId==='original-read'))).toBe(true);
  await page.evaluate(() => (window as any).signal({resourceId:'clean'}));
  await page.evaluate(() => (window as any).resolveCheck('clean',['acceptanceBasisChanged']));
  await expect(button(page,1)).toBeDisabled();
  await expect(entry(page,1).locator('.accept-action__trigger')).toHaveAccessibleName(/原验收依据已变化，无法继续该验收计划/);

});

test("点击复检失败结束进度并保留诊断与重试", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).signal());
  await page.evaluate(() => (window as any).rejectCheck('dirty'));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page,2)).toHaveAccessibleName('验收');
  await expect(button(page)).toBeDisabled();
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page)).toBeDisabled();
  await pinChecklist(page);
  await page.getByRole('dialog').getByText('查看详情',{exact:true}).click();
  await expect(page.getByRole('dialog')).toContainText('original-read');
  await page.getByRole('dialog').getByRole('button',{name:'重试',exact:true}).click();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page)).toBeEnabled();
  await expect(page.getByRole('dialog').getByRole('button',{name:'重试',exact:true})).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).commands.length)).toBe(0);
});

test("ordinary OpenSpec invalid content retains issues without becoming a tool execution failure", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await page.evaluate(() => (window as any).signal({ resourceId: 'clean' }));
  await page.evaluate(() => (window as any).resolveCheck('clean', ['openSpecInvalid'], 0, 1, 'basis', 'accept', null, {
    openspecValidation: { name: 'change', valid: false, cliVersion: '1', issues: [{ level: 'ERROR', path: 'specs/example.md', message: 'Scenario missing' }] },
  }));
  const dialog = await pinChecklist(page, 1);
  await dialog.getByText('检查观察', {exact:true}).click();
  await expect(dialog.getByRole('heading', { name: '方案校验 · change', exact: true })).toBeVisible();
  await expect(dialog).toContainText('specs/example.md');
  await expect(dialog).toContainText('Scenario missing');
  await expect(dialog.locator('.error-projection')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '重试', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '验收检查详情' })).toHaveCount(0);
  await expect(button(page, 1)).toBeDisabled();
});

test("click owns both entries until command result; later background read cannot swallow dispatch", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await expect(button(page)).toBeDisabled();
  await expect(button(page,2)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page,2)).toHaveAccessibleName('检查中…');
  await expect(button(page,1)).toBeEnabled();
  await page.evaluate(() => (window as any).signal());
  await page.evaluate(() => (window as any).resolveCheck('dirty',[],0));
  await expect.poll(()=>page.evaluate(()=>(window as any).commands.length)).toBe(1);
  await expect(button(page)).toHaveAccessibleName('验收进行中');
  await expect(button(page,2)).toHaveAccessibleName('验收进行中');
  await page.evaluate(() => { const w=window as any;w.resolveCheck('dirty');w.resolveCheck('clean'); });
  await expect(button(page)).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.map((c:any)=>[c.operation,c.project,c.id,c.revision,c.basis]))).toEqual([['accept','project','dirty',1,'basis']]);
  await page.evaluate(() => (window as any).finishCommand());
  await expect(button(page)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect(button(page)).toHaveAccessibleName('验收');
});

notificationTest("ordinary click blocker sends no command; changed basis ends visibly without retargeting", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await page.evaluate(() => (window as any).resolveCheck('dirty',['destinationDirty']));
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
  expect(await page.evaluate(()=>(window as any).errors.length)).toBe(0);
  await page.evaluate(() => (window as any).signal({resourceId:'dirty'}));
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  const beforeClick = await queries(page);
  await button(page).click();
  await expect.poll(()=>queries(page)).toBe(beforeClick+1);
  await page.evaluate(() => (window as any).resolveCheck('dirty',[],0,1,'new-basis'));
  await expect(button(page)).toBeDisabled();
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/验收材料已过期/);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
  expect(await page.evaluate(()=>(window as any).errors.some((e:any)=>JSON.stringify(e).includes('依据已变化')))).toBe(true);
  expect(await page.evaluate(()=>(window as any).errors.at(-1).code)).toBe(40001);
  await expect(page.locator('.error-notification')).toContainText('验收依据已变化');
});

test("captured click survives entry departure; unknown command result reads progress without replay", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await page.evaluate(() => (window as any).show(false));
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect.poll(()=>page.evaluate(()=>(window as any).commands.length)).toBe(1);
  await page.evaluate(() => (window as any).finishCommand(true));
  await expect.poll(()=>page.evaluate(()=>(window as any).progressReads.length)).toBe(1);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(1);
  expect(await page.evaluate(()=>(window as any).pendingAcceptCommands[0].diagnostic.errorId)).toBe('original-write');
  expect(await page.evaluate(()=>(window as any).errors)).toEqual([]);
});

test("recover route uses the same fresh basis and revision; obsolete revision cannot authorize", async ({ page }) => {
  await page.evaluate(() => { const w=window as any;w.resolveCheck('dirty',[],0,1,'recovery','recover');w.resolveCheck('dirty',[],0,1,'recovery','recover');w.resolveCheck('clean'); });
  await button(page).click();
  await page.evaluate(() => (window as any).resolveCheck('dirty',[],0,1,'recovery','recover'));
  await expect.poll(()=>page.evaluate(()=>(window as any).commands.length)).toBe(1);
  expect(await page.evaluate(()=>(window as any).commands[0].operation)).toBe('recover');
  await page.evaluate(() => (window as any).finishCommand());
  await page.evaluate(() => (window as any).changeRevision(2));
  await expect(button(page)).toBeDisabled();
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toBeDisabled();
});


test("click blocker overrides an allowed concurrent background response", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await page.evaluate(() => (window as any).signal());
  await page.evaluate(() => (window as any).resolveCheck('dirty',[],1));
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await expect(button(page,2)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).resolveCheck('dirty',['destinationDirty'],0));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page)).toBeDisabled();
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/未提交内容/);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

notificationTest("a new visible revision rejects the old click instead of silently rebinding it", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  const beforeClick = await queries(page);
  await button(page).click();
  await expect.poll(()=>queries(page)).toBe(beforeClick+1);
  await page.evaluate(() => (window as any).changeRevision(2));
  await expect(button(page)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).resolveCheck('dirty',[],0,1));
  await expect.poll(()=>page.evaluate(()=>(window as any).errors.some((e:any)=>JSON.stringify(e).includes('依据已变化')))).toBe(true);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
  await page.evaluate(() => { const w=window as any;w.resolveCheck('dirty',[],0,2,'new-basis');w.resolveCheck('dirty',[],0,2,'new-basis');w.resolveCheck('clean',[],0,2,'new-basis'); });
  await expect(button(page)).toBeEnabled();
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(page.locator('.error-notification')).toContainText('验收依据已变化');
});


test("production invalidation signals query only the related Change or Project shared facts", async ({ page }) => {
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toBeEnabled();
  await expect.poll(() => page.evaluate(() => typeof (window as any).backendSignal)).toBe('function');
  const count = await queries(page);
  for (const payload of [
    {domain:'preview',projectId:'project'},
    {domain:'preview',projectId:'project',resourceId:'dirty'},
    {domain:'behavior',projectId:'project'},
    {domain:'session',projectId:'project'},
    {domain:'system',projectId:'project'},
    {domain:'project',projectId:'project'},
    {domain:'evidence',projectId:'project'},
    {domain:'acceptance',projectId:'project'},
    {domain:'change',projectId:'another-project'},
    {domain:'change',projectId:'project',resourceId:'another-change'},
  ]) {
    await page.evaluate(payload => (window as any).backendSignal({...payload,revision:1}), payload);
  }
  expect(await queries(page)).toBe(count);
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => (window as any).backendSignal({domain:'change',projectId:'project',resourceId:'dirty',revision:2}));
  await expect.poll(() => queries(page)).toBe(count + 1);
  await expect(button(page)).toBeDisabled();
  await expect(button(page,1)).toBeEnabled();
  await page.evaluate(() => (window as any).resolveCheck('dirty'));
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => (window as any).backendSignal({domain:'change',projectId:'project',revision:3}));
  await expect.poll(() => queries(page)).toBe(count + 3);
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => (window as any).resolveAll());
});


pausedTest("paused production subscriptions resume only deferred entries and preserve every related scope", async ({ page }) => {
  await expect.poll(() => page.evaluate(() => typeof (window as any).backendSignal)).toBe('function');
  await expect(button(page)).toBeDisabled();
  await expect(button(page)).toHaveAccessibleName('验收');
  await page.evaluate(() => {
    const publications: Promise<void>[] = [];
    const w=window as any;
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'dirty',revision:9}));
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'dirty',revision:5}));
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'clean',revision:7}));
    publications.push(w.backendSignal({domain:'change',projectId:'other-project',resourceId:'dirty',revision:8}));
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'other-change',revision:10}));
    publications.push(w.backendSignal({domain:'preview',projectId:'project',revision:12}));
    publications.push(w.backendSignal({domain:'session',projectId:'project',revision:13}));
    return Promise.all(publications);
  });
  expect(await queries(page)).toBe(0);
  await page.evaluate(() => (window as any).pauseReads(false));
  await expect.poll(() => queries(page)).toBe(2);
  await expect(button(page)).toHaveAccessibleName('检查中…');
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toBeEnabled();
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(button(page,1)).toBeEnabled();
  const signals=await page.evaluate(() => (window as any).observedSignals.filter((x:any)=>x.reason==='invalidation'));
  expect(signals.filter((x:any)=>x.resourceId==='dirty'&&x.projectId==='project')).toHaveLength(1);
  expect(signals.some((x:any)=>x.projectId==='other-project')).toBe(true);
  await page.evaluate(() => {
    const publications: Promise<void>[] = [];
    const w=window as any;
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'dirty',revision:14}));
    publications.push(w.backendSignal({domain:'session',projectId:'project',revision:15}));
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'clean',revision:16}));
    publications.push(w.backendSignal({domain:'preview',projectId:'project',revision:17}));
    return Promise.all(publications);
  });
  await expect.poll(() => queries(page)).toBe(4);
  await page.evaluate(() => (window as any).resolveAll());
  await page.evaluate(() => { const w=window as any;w.pauseReads(true);w.pauseReads(false); });
  await page.clock.fastForward(15000);
  expect(await queries(page)).toBe(4);
});

pausedTest("paused production entry resumes without an event and departed scopes are not retried", async ({ page }) => {
  await page.evaluate(() => (window as any).pauseReads(false));
  await expect.poll(() => queries(page)).toBe(2);
  await page.evaluate(() => (window as any).resolveAll());
  await expect(button(page)).toBeEnabled();
  await page.evaluate(() => { const w=window as any;w.pauseReads(true);w.show(false); });
  await expect(button(page)).toHaveCount(0);
  await page.evaluate(() => (window as any).show(true));
  await expect(button(page)).toBeDisabled();
  expect(await queries(page)).toBe(2);
  await page.evaluate(() => (window as any).show(false));
  await expect(button(page)).toHaveCount(0);
  await page.evaluate(() => {
    const publications: Promise<void>[] = [];
    const w=window as any;
    publications.push(w.backendSignal({domain:'change',projectId:'project',resourceId:'dirty',revision:1}));
    w.pauseReads(false);
    return Promise.all(publications);
  });
  await page.clock.fastForward(15000);
  expect(await queries(page)).toBe(2);
});

test("changed basis hands the captured click to explicit Git check and one Human Accept", async ({ page, outputPath }) => {
  await openChangedBasis(page,['openspec/specs/example/spec.md']);
  await expect(page.locator('dialog')).toContainText('原 Spec 已变化');
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toHaveCount(0);
  await expect(button(page)).toHaveAccessibleName('验收');
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await expect(button(page)).toHaveAccessibleName('验收');
  expect(await page.evaluate(()=>(window as any).preparations.length)).toBe(1);
  await finishPreparation(page);
  await expect(page.locator('dialog')).toContainText('合并结果未重新测试或复核，可能存在语义不兼容');
  await page.screenshot({path:outputPath('accept-basis-checked.png'),animations:'disabled'});
  await expect(button(page)).toHaveAccessibleName('验收');
  await page.getByRole('button',{name:'仍然验收',exact:true}).click();
  await expect(button(page)).toHaveAccessibleName('验收进行中');
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.map((x:any)=>[x.id,x.basis,x.preparationId]))).toEqual([['dirty','basis','prepared-tree']]);
  await page.evaluate(()=>(window as any).finishCommand());
  await expect(page.locator('dialog')).toHaveCount(0);
  await expect(button(page)).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(1);
});

test("prepared modal exposes the same stop control during checking and actual Accept", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button', { name: 'Git 检查', exact: true }).click();
  await page.evaluate(() => (window as any).publishExecution({ projectId: 'project', changeId: 'dirty', commandId: 'reused-command', executionId: 'preparation-owner', step: null, stopping: false, stopFailure: null }));
  const dialog = page.locator('dialog');
  await dialog.getByRole('button', { name: '停止本次验收' }).click();
  expect(await page.evaluate(() => (window as any).stops)).toEqual([{ projectId: 'project', changeId: 'dirty', executionId: 'preparation-owner' }]);
  await finishPreparation(page);
  await dialog.getByRole('button', { name: '仍然验收', exact: true }).click();
  await page.evaluate(() => (window as any).publishExecution({ projectId: 'project', changeId: 'dirty', commandId: 'reused-command', executionId: 'accept-owner', step: 'commitWorktree', stopping: false, stopFailure: null }));
  await expect(dialog.getByRole('button', { name: '取消', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: '停止本次验收' }).click();
  expect(await page.evaluate(() => (window as any).stops.at(-1))).toEqual({ projectId: 'project', changeId: 'dirty', executionId: 'accept-owner' });
});

test("Git conflict and execution failure preserve retry and reuse existing Rework", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await finishPreparation(page,['src/conflicting.ts']);
  await expect(page.locator('dialog')).toContainText('src/conflicting.ts');
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toHaveCount(0);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await page.evaluate(()=>(window as any).preparations.at(-1).reject({code:30501,message:'git failed',errorId:'original-git'}));
  await expect(page.locator('dialog')).toContainText('git failed');
  await page.locator('dialog').getByRole('button',{name:'返工',exact:true}).click();
  await expect(page.locator('dialog')).toHaveCount(0);
  expect(await page.evaluate(()=>(window as any).reworks.map((x:any)=>x.id))).toEqual(['dirty']);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

test("cancel after Git check discards preparation without accepting", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await finishPreparation(page);
  await page.locator('dialog').getByRole('button',{name:'取消',exact:true}).click();
  await expect(page.locator('dialog')).toHaveCount(0);
  expect(await page.evaluate(()=>(window as any).discards)).toEqual([{project:'project',id:'dirty',preparationId:'prepared-tree'}]);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

test("a new revision cannot authorize a late preparation", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await page.evaluate(()=>(window as any).changeRevision(2));
  await finishPreparation(page);
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toHaveCount(0);
  await expect(page.locator('dialog').locator('.error-projection')).toHaveCount(0);
  await expect(page.locator('dialog')).toContainText('检查结果已失效');
  await expect(page.getByRole('button',{name:'Git 检查',exact:true})).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

for (const durable of [false, true]) {
  test(`prepared uncertain Accept preserves ${durable ? 'active receipt' : 'unknown identity'} without discard or requalification`, async ({page}) => {
    await openChangedBasis(page);
    await page.getByRole('button',{name:'Git 检查',exact:true}).click();
    await finishPreparation(page);
    const checks = await queries(page);
    if (durable) await page.evaluate(() => { (window as any).durableProgress = {projectId:'project',changeId:'dirty',commandId:'original',revision:1,done:false,failed:false,steps:[]}; });
    await page.getByRole('button',{name:'仍然验收',exact:true}).click();
    await page.evaluate(()=>(window as any).finishCommand(true));
    await expect.poll(()=>page.evaluate(()=>(window as any).progressReads.length)).toBe(1);
    await expect.poll(()=>page.evaluate(()=>(window as any).pendingAcceptCommands.length)).toBe(1);
    await expect(page.locator('dialog')).toHaveCount(0);
    expect(await queries(page)).toBe(checks);
    expect(await page.evaluate(()=>(window as any).discards)).toEqual([]);
    expect(await page.evaluate(()=>(window as any).errors)).toEqual([]);
    expect(await page.evaluate(()=>(window as any).commands.length)).toBe(1);
    await expect(button(page)).toBeDisabled();
  });
}

test("destination advances again after check; explicit recheck requires a new Human choice", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await finishPreparation(page);
  await page.getByRole('button',{name:'仍然验收',exact:true}).click();
  const beforeRefusal = await queries(page);
  await page.evaluate(()=>{const r=(window as any).commands.find((x:any)=>!x.done);r.done=true;r.reject({kind:'gitMaterialChanged',detail:'destination advanced'});});
  await expect.poll(()=>page.evaluate(()=>(window as any).progressReads.length)).toBe(1);
  await expect(button(page)).toHaveAccessibleName('验收进行中');
  await page.evaluate(()=>(window as any).resolveCheck('dirty',[],0,1,'basis','accept',{currentSpecPaths:[]}));
  await expect.poll(() => queries(page)).toBe(beforeRefusal+2);
  await page.evaluate(()=>(window as any).resolveCheck('dirty',[],0,1,'basis','accept',{currentSpecPaths:[]}));
  await expect(button(page)).toHaveAccessibleName('验收');
  await expect(page.getByRole('button',{name:'Git 检查',exact:true})).toBeEnabled();
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toHaveCount(0);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(1);
});

test("cancelled check cannot reopen or authorize a late preparation", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await page.locator('dialog').getByRole('button',{name:'取消',exact:true}).click();
  await expect(page.locator('dialog')).toHaveCount(0);
  await finishPreparation(page);
  await expect.poll(()=>page.evaluate(()=>(window as any).discards.length)).toBe(1);
  await expect(page.locator('dialog')).toHaveCount(0);
  await expect(button(page)).toBeEnabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

notificationTest("basis-change fact cannot waive a changed original acceptance basis", async ({page}) => {
  await page.evaluate(()=>(window as any).resolveAll());
  await button(page).click();
  await page.evaluate(()=>(window as any).resolveCheck('dirty',[],0,1,'different-candidate','accept',{currentSpecPaths:[]}));
  await expect(entry(page).locator('.accept-action__trigger')).toHaveAccessibleName(/验收材料已过期/);
  await expect(page.locator('dialog')).toHaveCount(0);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
  expect(await page.evaluate(()=>(window as any).errors.length)).toBeGreaterThan(0);
  await expect(page.locator('.error-notification')).toContainText('验收依据已变化');
});

test("a visible revision invalidates an already presented preparation", async ({page}) => {
  await openChangedBasis(page);
  await page.getByRole('button',{name:'Git 检查',exact:true}).click();
  await finishPreparation(page);
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toBeEnabled();
  await page.evaluate(()=>(window as any).changeRevision(2));
  await expect(page.getByRole('button',{name:'仍然验收',exact:true})).toHaveCount(0);
  await expect(page.locator('dialog')).toContainText('检查结果已失效');
  await expect(page.getByRole('button',{name:'Git 检查',exact:true})).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

for (const late of ['success', 'failure'] as const) {
  test(`execution phase retires late qualification ${late} without changing current diagnostics`, async ({ page }) => {
    await page.evaluate(() => {
      const w = window as any;
      w.publishExecution({ projectId: 'project', changeId: 'dirty', commandId: 'active-command', executionId: 'active-execution', step: 'commitWorktree', stopping: false, stopFailure: null });
    });
    await expect(button(page)).toBeDisabled();
    await expect(button(page)).toHaveAccessibleName('验收进行中');
    await page.evaluate(kind => {
      const w = window as any;
      if (kind === 'success') w.resolveCheck('dirty');
      else w.rejectCheck('dirty');
    }, late);
    await expect(button(page)).toBeDisabled();
    expect(await page.evaluate(() => (window as any).errors)).toEqual([]);
    expect(await page.evaluate(() => (window as any).commands)).toEqual([]);
  });
}

for (const late of ['success', 'failure'] as const) {
  test(`same revision returns to qualification once after execution and retires old ${late}`, async ({ page }) => {
    await page.evaluate(() => {
      const w = window as any;
      w.publishExecution({ projectId: 'project', changeId: 'dirty', commandId: 'active-command', executionId: 'active-execution', step: 'commitWorktree', stopping: false, stopFailure: null });
    });
    await expect(button(page)).toBeDisabled();
    await page.evaluate(() => (window as any).signal({ resourceId: 'dirty' }));
    expect(await queries(page)).toBe(3);
    await page.evaluate(() => (window as any).publishExecution(null));
    await expect.poll(() => queries(page)).toBe(4);
    await expect(button(page)).toHaveAccessibleName('检查中…');
    await page.evaluate(kind => {
      const w = window as any;
      for (let index = 0; index < 2; index++) {
        if (kind === 'success') w.resolveCheck('dirty', [], 0, 1, 'obsolete');
        else w.rejectCheck('dirty');
      }
    }, late);
    await expect(button(page)).toBeDisabled();
    await expect(button(page)).toHaveAccessibleName('检查中…');
    await page.evaluate(() => (window as any).resolveCheck('dirty', [], 0, 1, 'fresh'));
    await expect(button(page)).toHaveAccessibleName('验收');
    await expect(button(page)).toBeEnabled();
    await page.evaluate(() => { const w = window as any; w.draft(true); w.publishExecution(null); });
    expect(await queries(page)).toBe(4);
    expect(await page.evaluate(() => (window as any).errors)).toEqual([]);
    expect(await page.evaluate(() => (window as any).commands)).toEqual([]);
  });
}


const destinationHead = "d".repeat(40);
const worktreeHead = "e".repeat(40);

const diagnosticReport = {
  checks: [
    {id:'stage',title:'变更阶段',state:{status:'settled',conclusion:{kind:'passed'}}},
    {id:'destination',title:'目标工作区',state:{status:'settled',conclusion:{kind:'blocked',reason:{code:'fixture-block',message:'观察到材料差异',details:[{kind:'comparison',label:'目标比较',expected:'expected-init',actual:'observed-feature'},{kind:'paths',label:'冲突文件',paths:['src/long-conflict.ts']}]}}}},
    {id:'worktree',title:'工作目录',state:{status:'settled',conclusion:{kind:'failed',error:{code:30501,message:'Git command failed',data:{errorId:'original-git-read',context:{path:'/fixture/worktree',command:'git status',exitCode:128,stderr:'Permission denied',token:'secret-token-value',password:'secret-password-value'},sources:[{code:'IO',message:'source read denied',data:{errorId:'source-io'}}],handlingErrors:[{code:70002,message:'release failed',data:{errorId:'release-id'}}]}}}}},
    {id:'openSpecValidation',title:'方案校验',state:{status:'settled',conclusion:{kind:'notApplicable',reason:{code:'openSpecNotRequired',message:'当前材料不适用',details:[]}}}},
    {id:'writer',title:'写入所有权',state:{status:'notRun',reason:{code:'prerequisiteUnavailable',message:'前置检查未满足，此项尚未执行。',details:[]},dependencies:['destination']}},
  ],
  writerHolder:'change-holder/commitWorktree', destinationRef:'expected-init',
  openspecValidation:{name:'fixture-change',valid:false,cliVersion:'1',issues:[{level:'ERROR',path:'specs/fixture/spec.md',message:'Required scenario absent'}]},
  destinationObservation:{branch:'observed-feature',head:destinationHead,refs:[],trackedChanges:['src/dirty.ts'],untracked:['new-file.ts'],conflicts:['src/conflict.ts']},
  worktreeObservation:{path:'/fixture/worktree',git:{branch:'candidate',head:worktreeHead,refs:[],trackedChanges:[],untracked:[],conflicts:[]}},
};

async function setDiagnosticReport(page: Page) {
  await page.evaluate(() => (window as any).resolveAll());
  await page.evaluate(() => (window as any).signal({resourceId:'clean'}));
  await page.evaluate(facts => (window as any).resolveCheck('clean',['destinationDirty'],0,1,'basis','accept',null,facts), diagnosticReport);
}

test('pinned checklist supports keyboard, mouse departure, dismissal and reading without queries', async ({ page }) => {
  await setDiagnosticReport(page);
  await expect(page.getByRole('button',{name:'验收检查详情',exact:true})).toHaveCount(0);
  await expect(page.locator('dialog')).toHaveCount(0);
  const count = await queries(page);
  await entry(page,1).locator('.accept-action__trigger').hover();
  const popup=page.getByRole('dialog',{name:'验收检查',exact:true});
  await popup.getByRole('button',{name:'固定检查清单',exact:true}).click();
  await expect(popup).not.toHaveAttribute('aria-modal','true');
  await page.mouse.move(0,0);
  await expect(popup).toBeVisible();
  await popup.getByRole('button',{name:/目标工作区/}).click();
  await expect(popup).toContainText('expected-init');
  await expect(popup).toContainText('observed-feature');
  await expect(popup).toContainText('src/long-conflict.ts');
  await page.keyboard.press('Escape');
  await expect(popup).toHaveCount(0);
  await expect(entry(page,1).locator('.accept-action__trigger')).toBeFocused();
  await pinChecklist(page,1);
  await popup.getByRole('button',{name:'关闭',exact:true}).focus();
  await page.keyboard.press('Enter');
  await expect(popup).toHaveCount(0);
  await expect(entry(page,1).locator('.accept-action__trigger')).toBeFocused();
  await pinChecklist(page,1);
  await page.mouse.click(2,2);
  await expect(popup).toHaveCount(0);
  await page.evaluate(()=>(window as any).showExternalFocus(true));
  await pinChecklist(page,1);
  await entry(page,1).getByRole('textbox',{name:'外部焦点验证'}).click();
  await expect(popup).toHaveCount(0);
  await expect(entry(page,1).getByRole('textbox',{name:'外部焦点验证'})).toBeFocused();
  await entry(page,1).locator('.accept-action__trigger').focus();
  await expect(entry(page,1).locator('.accept-action__trigger')).toBeFocused();
  await expect(popup).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(popup).toHaveCount(0);
  await page.evaluate(()=>(window as any).showExternalFocus(false));
  expect(await queries(page)).toBe(count);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

test('expanded checklist retains all facts and original error chain; copies redact and failure permits manual copy', async ({page}) => {
  await setDiagnosticReport(page);
  await page.evaluate(()=>Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async(value:string)=>{(window as any).copied=value;}}}));
  const count=await queries(page);
  const popup=await pinChecklist(page,1);
  for(const title of ['变更阶段','目标工作区','工作目录','方案校验','写入所有权']) await expect(popup.getByText(title,{exact:true}).first()).toBeVisible();
  await popup.getByRole('button',{name:/写入所有权/}).click();
  await expect(popup).toContainText('前置检查未满足，此项尚未执行。');
  await expect(popup).toContainText('目标工作区');
  await popup.getByRole('button',{name:/工作目录/}).click();
  await popup.getByText('查看详情',{exact:true}).click();
  await expect(popup).toContainText('original-git-read');
  await expect(popup).toContainText('source read denied');
  await expect(popup).toContainText('release failed');
  await popup.getByRole('button',{name:'复制报错信息',exact:true}).click();
  await expect(popup.getByRole('status').filter({hasText:'已复制'})).toBeVisible();
  const copied=await page.evaluate(()=>(window as any).copied);
  expect(copied).toContain('original-git-read');expect(copied).toContain('release failed');expect(copied).not.toContain('secret-token-value');
  await popup.getByText('检查观察',{exact:true}).click();
  for(const fact of ['change-holder/commitWorktree','specs/fixture/spec.md','Required scenario absent','dddddddd','eeeeeeee','/fixture/worktree','src/dirty.ts','new-file.ts','src/conflict.ts']) await expect(popup).toContainText(fact);
  await popup.getByRole('button',{name:'复制检查观察',exact:true}).click();
  const copiedFacts=await page.evaluate(()=>(window as any).copied);
  expect(copiedFacts).toContain(destinationHead);
  expect(copiedFacts).toContain(worktreeHead);
  expect(copiedFacts).not.toContain('secret-token-value');
  expect(copiedFacts).not.toContain('secret-password-value');
  await page.evaluate(()=>Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async()=>{throw Error('clipboard denied');}}}));
  await popup.getByRole('button',{name:'复制检查观察',exact:true}).click();
  await expect(popup).toContainText('复制失败，请重试或选择下方内容手动复制。');
  await expect(popup.getByRole('textbox',{name:'检查观察'})).toHaveValue(new RegExp(destinationHead));
  await expect(popup.getByRole('textbox',{name:'检查观察'})).not.toHaveValue(/secret-token-value|secret-password-value/);
  await expect(popup).toBeVisible();
  expect(await queries(page)).toBe(count);
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

test('failed retry remains single, preserves historical facts on failure, succeeds without Accept and resets revision', async ({page}) => {
  await setDiagnosticReport(page);
  const popup=await pinChecklist(page,1);
  const count=await queries(page);
  await popup.getByRole('button',{name:'重试',exact:true}).click();
  await expect.poll(()=>queries(page)).toBe(count+1);
  await expect(popup.getByRole('button',{name:'检查中',exact:true})).toBeDisabled();
  await page.mouse.move(0,0);
  await expect(popup).toBeVisible();
  await page.evaluate(()=>(window as any).rejectCheck('clean'));
  await expect(popup).toContainText('qualification failed');
  await expect(popup).toContainText('上次成功读取的检查结果');
  await popup.getByRole('button',{name:'重试',exact:true}).click();
  await expect.poll(()=>queries(page)).toBe(count+2);
  await page.evaluate(()=>(window as any).resolveCheck('clean',[],0,1,'basis','accept',null,{checks:[{id:'runtime',title:'运行状态',state:{status:'settled',conclusion:{kind:'passed'}}}]}));
  await expect(popup).toContainText('运行状态');
  await expect(popup).not.toContainText('qualification failed');
  await expect(popup.getByRole('button',{name:'重试',exact:true})).toHaveCount(0);
  await expect(button(page,1)).toBeEnabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
  await page.evaluate(()=>(window as any).changeRevision(2));
  await expect(popup).toHaveCount(0);
  await page.evaluate(()=>(window as any).resolveCheck('clean',[],0,1,'obsolete'));
  await expect(button(page,1)).toBeDisabled();
});


test('shared environment checklist keeps comfortable details directly readable', async ({page}) => {
  await page.evaluate(checks=>(window as any).showEnvironment(checks), [diagnosticReport.checks[1]]);
  const environment=page.getByRole('complementary',{name:'环境回归'});
  await expect(environment).toContainText('expected-init');
  await expect(environment).toContainText('observed-feature');
  await expect(environment).toContainText('src/long-conflict.ts');
  await expect(environment.getByRole('button')).toHaveCount(0);
});


test('outer failure without report remains readable and scope changes discard pinned expansions and late responses', async ({page}) => {
  await page.evaluate(()=>(window as any).rejectCheck('clean'));
  const popup=await pinChecklist(page,1);
  await expect(popup).toContainText('qualification failed');
  await expect(popup.locator('.check-list')).toHaveCount(0);
  await expect(popup.getByText('检查观察',{exact:true})).toHaveCount(0);
  await popup.getByRole('button',{name:'重试',exact:true}).click();
  await page.evaluate(()=>(window as any).changeIds(['dirty','different','dirty']));
  await expect(popup).toHaveCount(0);
  await page.evaluate(()=>(window as any).resolveCheck('clean'));
  await expect(button(page,1)).toBeDisabled();
  await page.evaluate(facts=>(window as any).resolveCheck('different',['destinationDirty'],0,1,'basis','accept',null,facts),diagnosticReport);
  await pinChecklist(page,1);
  await popup.getByRole('button',{name:/目标工作区/}).click();
  await expect(popup.getByRole('button',{name:/目标工作区/})).toHaveAttribute('aria-expanded','true');
  await page.evaluate(()=>(window as any).changeProject('other-project'));
  await expect(popup).toHaveCount(0);
  await expect(button(page,1)).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).commands.length)).toBe(0);
});

async function observeChecklistLayout(page: Page, top: number) {
  await page.evaluate(() => {
    const w = window as any;
    w.layoutErrors = [];
    window.addEventListener('error', event => w.layoutErrors.push(event.message));
  });
  await page.addStyleTag({content:`[data-entry="1"] .accept-action__trigger {position:fixed;left:40px;top:${top}px}`});
}

async function expectReadableChecklistLayout(page: Page) {
  await expect(async () => {
    await page.clock.runFor(100);
    const popup = (await page.getByRole('dialog',{name:'验收检查',exact:true}).boundingBox())!;
    const trigger = (await button(page,1).boundingBox())!;
    const viewport = page.viewportSize()!;
    expect(popup.x).toBeGreaterThanOrEqual(0);
    expect(popup.y).toBeGreaterThanOrEqual(0);
    expect(popup.x+popup.width).toBeLessThanOrEqual(viewport.width);
    expect(popup.y+popup.height).toBeLessThanOrEqual(viewport.height);
    expect(popup.x+popup.width <= trigger.x || popup.x >= trigger.x+trigger.width
      || popup.y+popup.height <= trigger.y || popup.y >= trigger.y+trigger.height).toBe(true);
  }).toPass({timeout:3000});
  expect(await page.evaluate(() => (window as any).layoutErrors)).toEqual([]);
}

test(`async checklist remains reachable after the report loads`, async ({page}) => {
  await page.setViewportSize({ width: 860, height: 500 });
  await observeChecklistLayout(page,455);
  const count = await queries(page);
  await entry(page,1).locator('.accept-action__trigger').hover();
  const popup = page.getByRole('dialog',{name:'验收检查',exact:true});
  await expect(popup).toContainText('正在检查验收前置条件');
  await page.evaluate(() => (window as any).resolveCheck('clean',[],0,1,'basis','accept',null,{
    checks:['runtime','stage','definition','attempt','candidate','review','worktree','destination'].map(id=>({id,title:id,state:{status:'settled',conclusion:{kind:'passed'}}})),
  }));
  await expect(popup.getByText('运行状态',{exact:true})).toBeVisible();
  await expectReadableChecklistLayout(page);
  const last = popup.getByText('目标工作区',{exact:true});
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport();
  await button(page,1).click({trial:true});
  expect(await queries(page)).toBe(count);
  expect(await page.evaluate(() => (window as any).commands.length)).toBe(0);
});

test('dynamic checklist diagnostics resize stays stable through expansion and refresh', async ({page}) => {
  await observeChecklistLayout(page,220);
  await page.evaluate(() => (window as any).resolveCheck('clean',[],0,1,'basis','accept',null,{
    checks:[{id:'worktree',title:'工作目录',state:{status:'settled',conclusion:{kind:'notApplicable',reason:{code:'fixture-diagnostic',message:'已有观察',details:[{kind:'paths',label:'路径',paths:Array.from({length:24},(_,index)=>`src/diagnostic-${index}.ts`)}]}}}}],
  }));
  const popup = await pinChecklist(page,1);
  const count = await queries(page);
  const diagnostic = popup.getByRole('button',{name:/工作目录/});
  await diagnostic.click();
  await expect(popup).toContainText('src/diagnostic-23.ts');
  await expectReadableChecklistLayout(page);
  await popup.getByText('src/diagnostic-23.ts',{exact:true}).scrollIntoViewIfNeeded();
  await expect(popup.getByText('src/diagnostic-23.ts',{exact:true})).toBeInViewport();
  await diagnostic.click();
  await expect(diagnostic).toHaveAttribute('aria-expanded','false');
  await expectReadableChecklistLayout(page);
  expect(await queries(page)).toBe(count);
  await page.evaluate(() => (window as any).signal({resourceId:'clean'}));
  await page.evaluate(() => (window as any).resolveCheck('clean',[],0,1,'basis','accept',null,{checks:[{id:'runtime',title:'运行状态',state:{status:'settled',conclusion:{kind:'passed'}}}]}));
  await expect(popup).toContainText('运行状态');
  await expectReadableChecklistLayout(page);
  await popup.getByRole('button',{name:'关闭',exact:true}).click();
  await expect(popup).toHaveCount(0);
  await pinChecklist(page,1);
  await expectReadableChecklistLayout(page);
  expect(await queries(page)).toBe(count+1);
  expect(await page.evaluate(() => (window as any).commands.length)).toBe(0);
});
