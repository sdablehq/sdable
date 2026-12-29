import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/blocker-presentation/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
declare const window: Window & {requests:unknown[];reads:number;responses:Record<string,unknown>[];commands:string[];readFail:boolean;fail:boolean;publishInteractions(): Promise<void>;};
const card = (page: import("@playwright/test").Page, id="one", surface="chat") => page.locator(`[data-surface="${surface}"] [data-interaction-id="${id}"]`);
for (const [kind, name, response] of [
  ["questions", "Send", { cancelled: false, answers: { q1: { answers: ["First"] } } }],
  ["form", "Submit", { action: "accept", content: { name: "valid" } }],
  ["url", "I have finished", { action: "accept", content: null }],
] as const) {
  for (const mode of ["modal", "blocker", "runtime"]) {
    test(`${kind} offers one affirmative action on ${mode}`, async ({ page }) => {
      await page.goto(url + "?kind=" + kind + "&" + mode);
      const request = card(page, "one", mode === "runtime" ? "runtime" : "chat");
      await expect(request.getByRole("button", { name: /^Process( and continue)?$/ })).toHaveCount(0);
      if (kind === "questions") await request.getByText("First", { exact: true }).click();
      if (kind === "form") await request.getByRole("textbox", { name: "Name" }).fill("valid");
      await request.getByRole("button", { name, exact: true }).click();
      await expect.poll(() => page.evaluate(() => window.responses)).toEqual([
        { projectId: "p", requestId: "one", response, outputLocale: "en-US" },
      ]);
    });
  }
}
test("two Questions with q1 and hidden same-request surface retain independent answers across repeated updates", async ({page}) => {
 await page.goto(url+"?kind=questions&multiple");
 const first=card(page),second=card(page,"two"),hidden=card(page,"one","runtime");
 await first.getByText("First",{exact:true}).click();
 await second.getByText("Second",{exact:true}).click();
 await hidden.locator('input[type="radio"]').nth(1).evaluate((element:HTMLInputElement)=>element.click());
 await page.evaluate(() => window.publishInteractions());
 await expect(first.getByRole("radio").first()).toBeChecked();
 await expect(second.getByRole("radio").nth(1)).toBeChecked();
 expect(await hidden.locator('input[type="radio"]').nth(1).isChecked()).toBe(true);
});
test("title revision shares modal and blocker and preserves the saved outcome after an adoption retry", async ({page}) => {
 await page.goto(url+"?kind=definitionRevision&titleOnly&modal");
 const modal=page.locator('.assistant-input-stack__extension [data-interaction-id="one"]');
 await expect(modal.getByText("Reviewed title",{exact:true})).toBeVisible();
 await expect(modal.getByText(/Only the title actually changes/)).toBeVisible();
 await expect(modal.getByText("Recorded original title",{exact:true})).toBeVisible();
 expect(await page.evaluate(()=>window.responses)).toEqual([]);
 await page.getByRole("button",{name:"End origin"}).click();
 const item=card(page);
 await expect(item.getByText(/Only the title actually changes/)).toBeVisible();
 await expect(item.getByText("Recorded original title",{exact:true})).toBeVisible();
 await page.evaluate(()=>{window.fail=true;});
 await item.getByRole("button",{name:"Confirm adoption",exact:true}).click();
 await expect(item.locator(".error-projection")).toHaveCount(1);
 await expect(item.getByText("Reviewed title",{exact:true})).toBeVisible();
 await page.evaluate(()=>{window.fail=false;});
 await item.getByRole("button",{name:"Confirm adoption",exact:true}).click();
 await expect(item.getByRole("button",{name:"Retry continuation only"})).toHaveCount(0);
 expect(await page.evaluate(()=>window.responses.slice(0,2))).toEqual([
  expect.objectContaining({projectId:"p",changeId:"c",revision:2,fingerprint:"exact",action:"accept",planId:null,versionId:null}),
  expect.objectContaining({projectId:"p",changeId:"c",revision:2,fingerprint:"exact",action:"accept",planId:null,versionId:null}),
 ]);
 await expect(item.getByRole("button",{name:"Confirm adoption",exact:true})).toHaveCount(0);
 expect(await page.evaluate(() => window.requests[0])).toMatchObject({
  processed:true, continuation:null,
  definitionProposal:{title:"Reviewed title",review:{previousTitle:"Recorded original title"}},
 });
 await page.getByRole("button",{name:"Switch surface"}).click();
 await expect(page.locator('[data-surface="runtime"]').getByRole("button",{name:"Confirm adoption",exact:true})).toHaveCount(0);
});
test("form validation preserves the draft and submits a valid answer", async ({page}) => {
 await page.goto(url+"?kind=form&modal");
 await page.locator('.assistant-input-stack__extension input').fill("ab");
 await page.getByRole("button",{name:"End origin"}).click();
 await expect(card(page).getByRole("textbox",{name:"Name"})).toHaveValue("ab");
 await card(page).getByRole("button",{name:"Submit",exact:true}).click();
 expect(await page.evaluate(()=>window.responses.length)).toBe(0);
 await card(page).getByRole("textbox",{name:"Name"}).fill("valid");
 await card(page).getByRole("button",{name:"Submit",exact:true}).click();
 expect(await page.evaluate(()=>window.responses[0])).toMatchObject({response:{action:"accept",content:{name:"valid"}}});

});
test("Definition decline keeps its exact response", async ({page}) => {
 await page.goto(url+"?kind=definitionRevision");
 await expect(card(page).getByText("exact proposal",{exact:true})).toBeVisible();
 await expect(card(page).getByRole("button",{name:"Confirm adoption",exact:true})).toBeEnabled();
 await expect(card(page).getByRole("button",{name:"Confirm adoption and continue",exact:true})).toHaveCount(0);
 await card(page).getByRole("button",{name:"Decline",exact:true}).click();
 await expect.poll(() => page.evaluate(()=>window.responses[0])).toMatchObject({projectId:"p",changeId:"c",revision:2,fingerprint:"exact",action:"decline",planId:null,versionId:null});

});
test("stale Definition can be ignored but not adopted", async ({page}) => {
 await page.goto(url+"?kind=definitionRevision&stale");
 await expect(card(page).getByRole("button",{name:"Confirm adoption",exact:true})).toBeDisabled();
 await card(page).getByRole("button",{name:"Ignore",exact:true}).click();
 await expect.poll(() => page.evaluate(()=>window.responses[0])).toMatchObject({projectId:"p",changeId:"c",revision:2,fingerprint:"exact",action:"cancel",planId:null,versionId:null});

});
test("an unknown source can be processed without continuation", async ({page}) => {
 await page.goto(url+"?kind=form&unknown&runtime");
 await expect(card(page,"one","runtime").getByRole("button",{name:"Process and continue"})).toHaveCount(0);
 await card(page,"one","runtime").getByRole("textbox").fill("Unknown source answer");
 await card(page,"one","runtime").getByRole("button",{name:"Submit",exact:true}).click();
 await expect(card(page,"one","runtime")).toContainText("Answer saved but not sent");
 await expect(card(page,"one","runtime").getByRole("button",{name:/Retry/})).toHaveCount(0);
});
test("Runtime entry flashes twice, repeated updates do not replay it and reduced motion stops it",async({page})=>{
 await page.goto(url+"?runtime");
 const attention=page.locator(".change-runtime-attention");
 await expect(attention).toHaveCSS("animation-iteration-count","2");
 await attention.evaluate(element=>{(window as Window&{blockerAnimationStarts?:number}).blockerAnimationStarts=0;element.addEventListener("animationstart",()=>{(window as Window&{blockerAnimationStarts?:number}).blockerAnimationStarts=(window as Window&{blockerAnimationStarts?:number}).blockerAnimationStarts!+1;});});
 await page.evaluate(() => window.publishInteractions());
 expect(await page.evaluate(()=>(window as Window&{blockerAnimationStarts?:number}).blockerAnimationStarts)).toBe(0);
 await page.getByRole("button",{name:"Switch surface"}).click();
 await page.getByRole("button",{name:"Switch surface"}).click();
 await expect.poll(()=>page.evaluate(()=>(window as Window&{blockerAnimationStarts?:number}).blockerAnimationStarts)).toBe(1);
 await page.emulateMedia({reducedMotion:"reduce"});
 await expect(attention).toHaveCSS("animation-name","none");
});
test("native permission retains live option identity and has no deferred processing choice",async({page})=>{
 await page.goto(url+"?kind=permission");
 const modal=page.locator('.assistant-input-stack__extension [data-interaction-id="one"]');
 await expect(modal.getByRole("button",{name:"Process",exact:true})).toHaveCount(0);
 await modal.getByRole("button",{name:"Allow once",exact:true}).click();
 expect(await page.evaluate(()=>window.responses[0])).toMatchObject({response:{outcome:"selected",optionId:"allow-once"}});
 expect(await page.evaluate(()=>window.commands)).toContain("respond_agent_interaction");
 expect(await page.evaluate(()=>window.commands)).not.toContain("process_session_interaction");
});
test("Questions skip sends a cancelled answer", async ({page}) => {
 await page.goto(url+"?kind=questions");
 await card(page).getByRole("button",{name:/Skip/}).click();
 expect(await page.evaluate(()=>window.responses[0])).toMatchObject({response:{cancelled:true,answers:{}}});

});
test("URL decline sends a declined answer", async ({page}) => {
 await page.goto(url+"?kind=url");
 await expect(card(page).getByRole("link",{name:"https://example.com/verify"})).toBeVisible();
 await card(page).getByRole("button",{name:"Decline",exact:true}).click();
 await expect.poll(() => page.evaluate(()=>window.responses[0])).toMatchObject({response:{action:"decline",content:null}});

});
test("URL cancel sends a cancelled answer", async ({page}) => {
 await page.goto(url+"?kind=url");
 await card(page).getByRole("button",{name:"Cancel",exact:true}).click();
 expect(await page.evaluate(()=>window.responses[0])).toMatchObject({response:{action:"cancel",content:null}});

});
test("Definition adoption sends the exact request", async ({page}) => {
 await page.goto(url+"?kind=definitionRevision");
 await card(page).getByRole("button",{name:"Confirm adoption",exact:true}).click();
 await expect.poll(() => page.evaluate(()=>window.responses[0])).toMatchObject({projectId:"p",changeId:"c",revision:2,fingerprint:"exact",action:"accept",planId:null,versionId:null});
});
