import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/change-description-presentation/page.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test('Description focus has no halo and wrapper follows resize in both directions',async({page})=>{
  await page.goto(url);
  const editor=page.getByRole('textbox',{name:'Description'});
  const wrapper=page.locator('.line-numbered-textarea');
  await editor.focus();
  await expect(editor).toBeFocused();
  await expect(editor).toHaveCSS('box-shadow','none');
  await expect(wrapper).toHaveCSS('box-shadow','none');
  async function drag(delta:number){
    const box=await editor.boundingBox();if(!box)throw Error('editor');
    await page.mouse.move(box.x+box.width-5,box.y+box.height-5);
    await page.mouse.down();await page.mouse.move(box.x+box.width-5,box.y+box.height-5+delta,{steps:10});await page.mouse.up();
    const height=await editor.evaluate(el=>el.getBoundingClientRect().height);
    await expect.poll(async () => Math.abs(await wrapper.evaluate(el=>el.getBoundingClientRect().height) - height)).toBeLessThanOrEqual(3);
    return height;
  }
  const initial=(await editor.boundingBox())!.height;
  const tall=await drag(130);expect(tall).toBeGreaterThan(initial+80);
  const short=await drag(-100);expect(short).toBeLessThan(tall-70);
  await editor.fill('Short content');
  expect((await wrapper.boundingBox())!.height).toBeLessThan(tall);
});
