import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { fileURLToPath } from "node:url";
import { beforeEach, beforeAll, afterAll } from "vitest";
import { test, type UiFixtures } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/agent-initialization/entry.tsx", import.meta.url)), {
    resolve: { alias: [
      "useProjectEntryModel", "useProjectEntrySessionActions", "useProjectEntryLifecycleActions",
      "useProjectEntryProjectActions", "ProjectDesk",
      "ChangeDefinitionSection", "ChangeDetailStatus", "ChangeTimes", "DefinitionRevisionPanel",
    ].map(name => ({
      find: new RegExp("^.*/" + name + "$"),
      replacement: fileURLToPath(new URL("./fixtures/agent-initialization/" + name + ".tsx", import.meta.url)),
    })) },
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
beforeEach<UiFixtures>(({ page }) => { page.on("pageerror", error => console.error(error)); });
test("draft preserves input while Settings owns Agent discovery failure and retry",async({page})=>{
  await page.goto(url);
  await page.getByRole("button",{name:"新建会话",exact:true}).click();
  await expect(page.locator(".assistant-composer")).toContainText("正在初始化 OpenCode");
  await expect(page.locator(".assistant-composer__configure")).toHaveCount(0);
  const input=page.locator(".assistant-composer textarea");
  await input.fill("Keep my draft");await input.press("Enter");
  await expect(page.locator(".assistant-composer__send")).toBeDisabled();
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command.includes("send_agent_message")))).toEqual([]);
  await page.evaluate(()=>(window as any).setStates({opencode:"failed",codex:"unconfigured"}));
  const composer = page.locator(".assistant-composer");
  await expect(composer).toContainText("初始化失败");
  await expect(composer).not.toContainText("Agent model discovery timed out");
  await expect(composer.getByRole("button", { name: "复制报错信息" })).toHaveCount(0);
  await expect(composer.locator("[aria-busy=true]")).toHaveCount(0);
  await composer.getByRole("button", { name: "设置", exact: true }).click();
  const settings = page.locator(".settings-pane--agents");
  const modelStatus = settings.locator(".agent-console .agent-model-selection__status");
  await expect(modelStatus).toContainText("Agent model discovery timed out after 30 seconds");
  await page.evaluate(()=>Object.defineProperty(navigator,"clipboard",{configurable:true,value:{writeText:async(text:string)=>{(window as any).copied=text;}}}));
  await modelStatus.getByRole("button",{name:"复制报错信息",exact:true}).click();
  expect(await page.evaluate(()=>({code:JSON.parse((window as any).copied).code,errorId:JSON.parse((window as any).copied).errorId}))).toEqual({code:90808,errorId:"same-source-error"});
  await settings.getByRole("button",{name:"重新初始化",exact:true}).click();
  await expect(modelStatus).toHaveAttribute("aria-busy", "true");
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="refresh_agent_models"))).toEqual([{command:"refresh_agent_models",args:{adapter:"opencode"}}]);
  await page.evaluate(()=>(window as any).fail());
  await expect(settings.getByRole("button",{name:"重新初始化",exact:true})).toBeVisible();
  expect(await page.evaluate(() => (window as any).globalReports.filter((report: { errorId: string }) => report.errorId === "same-source-error")))
    .toEqual([{ errorId: "same-source-error", severity: "warning" }]);
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="get_agent_catalog").length)).toBeGreaterThan(0);
  await settings.getByRole("button",{name:"重新初始化",exact:true}).click();
  await page.evaluate(()=>(window as any).finish());
  await expect(settings.getByRole("button",{name:"重新初始化",exact:true})).toHaveCount(0);
  await page.evaluate(()=>(window as any).closeSettings());
  await expect(composer.getByRole("button",{name:"模型",exact:true})).toBeVisible();
  await expect(input).toHaveValue("Keep my draft");
  await expect(page.locator(".assistant-composer__send")).toBeEnabled();
});
test("bound Session retains history identity and draft through initialization failure",async({page})=>{
  await page.goto(url);await page.evaluate(()=>(window as any).bind());
  await expect(page.getByText("Saved conversation history",{exact:true})).toBeVisible();
  const input=page.locator(".assistant-composer textarea");await input.fill("Session draft");
  await page.evaluate(()=>(window as any).setStates({opencode:"failed",codex:"ready"}));
  await expect(page.locator(".assistant-composer")).toContainText("初始化失败");
  await expect(page.locator(".agent-selection")).toContainText("OpenCode");
  await expect(input).toHaveValue("Session draft");
  await expect(page.getByText("Saved conversation history",{exact:true})).toBeVisible();

});
test("another ready Agent remains usable and unconfigured offers configuration",async({page})=>{
  await page.goto(url);await page.evaluate(()=>(window as any).setStates({opencode:"failed",codex:"ready"}));
  await page.getByRole("button",{name:"新建会话",exact:true}).click();
  await expect(page.locator(".agent-selection")).toContainText("Codex");
  await page.locator(".assistant-composer textarea").fill("Ready draft");
  await expect(page.locator(".assistant-composer__send")).toBeEnabled();
  await page.locator(".assistant-composer textarea").press("Enter");
  await expect.poll(()=>page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="start_and_send_agent_message").length)).toBe(1);
  const sent=await page.evaluate(()=>(window as any).calls.find((call:any)=>call.command==="start_and_send_agent_message").args);
  expect(sent).toMatchObject({trigger:"changesNewSession",content:"Ready draft",adapter:null});
  await page.evaluate(()=>{(window as any).bind();(window as any).setStates({opencode:"unconfigured",codex:"unconfigured"});});
  await expect(page.locator(".assistant-composer__configure")).toBeVisible();
  await expect(page.getByRole("button",{name:"重新初始化",exact:true})).toHaveCount(0);
  await expect(page.locator(".assistant-composer [aria-busy=true]")).toHaveCount(0);
  await page.locator(".assistant-composer__configure").click();
  expect(await page.evaluate(()=>(window as any).configured)).toBe(1);
});
test("initialization projections preserve draft identity and existing attachments",async({page})=>{
  await page.goto(url);
  await page.evaluate(()=>(window as any).setStates({opencode:"ready",codex:"unconfigured"}));
  await page.getByRole("button",{name:"新建会话",exact:true}).click();
  const blocks = page.locator(".assistant-composer textarea");
  const input = blocks.first();
  await input.fill("Draft with image");
  const chooser=page.waitForEvent("filechooser");
  const addAttachment = page.getByRole("button", { name: "添加附件", exact: true });
  await addAttachment.click();
  await (await chooser).setFiles({name:"fixture.png",mimeType:"image/png",buffer:Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=","base64")});
  await expect(page.locator(".assistant-composer__attachment")).toHaveCount(1);
  await expect(blocks).toHaveCount(2);
  await expect(blocks.last()).toHaveValue("");
  await input.evaluate(node=>(node as any).identityProbe="same-composer");
  await page.evaluate(()=>(window as any).setStates({opencode:"initializing",codex:"ready"}));
  await expect(page.locator(".agent-selection")).toContainText("OpenCode");
  expect(await page.evaluate(()=>(window as any).runtimeSelection)).toEqual({effort:"medium",tier:null});
  await expect(page.locator(".assistant-composer")).toContainText("正在初始化 OpenCode");
  await expect(addAttachment).toHaveCount(0);
  await expect(page.locator(".assistant-composer__attachment")).toHaveCount(1);
  await expect(input).toHaveValue("Draft with image");
  expect(await input.evaluate(node=>(node as any).identityProbe)).toBe("same-composer");
  await input.press("Enter");
  await expect(page.locator(".assistant-composer__send")).toBeDisabled();
  const rejected=await page.evaluate(()=>(window as any).submitDraft("Do not misroute",[],{model:"saved-model",reasoningEffort:null,serviceTier:null},(window as any).draft));
  expect(rejected).toEqual({kind:"admission-failed"});
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="start_and_send_agent_message"))).toEqual([]);
  await page.evaluate(()=>(window as any).setStates({opencode:"failed",codex:"ready"}));
  await expect(page.locator(".assistant-composer__attachment")).toHaveCount(1);
  await expect(page.locator(".agent-selection")).toContainText("OpenCode");
  await page.evaluate(()=>(window as any).setStates({opencode:"ready",codex:"unconfigured"}));
  await expect(page.locator(".assistant-composer__attachment")).toHaveCount(1);
  await expect(input).toHaveValue("Draft with image");
  await expect(page.locator(".assistant-composer__send")).toBeEnabled();
});
for (const state of ["initializing", "failed"] as const) {
  for (const entry of ["principles", "running-new-session"] as const) {
    test(`${entry} opens a blocked draft while Agent is ${state}`, async ({ page }) => {
      await page.goto(url);
      await page.evaluate(({state,entry}) => {
        const change={id:"change-a",projectId:"project-a",title:"Running Change",description:"",stage:"Running",contextChangeIds:[],principleKeys:[],requirements:[],history:[],definitionRevision:0};
        (window as any).patch({states:{opencode:state,codex:"unconfigured"},behavior:entry==="principles"?"principles":null,change:entry==="principles"?null:change,view:entry==="principles"?"chat":"detail"});
      }, {state,entry});
      const button = entry === "principles" ? page.getByRole("button",{name:"通过讨论创建",exact:true})
        : page.locator(".detail-workspace__footer").getByRole("button",{name:"新建会话",exact:true});
      await expect(button).toBeEnabled();
      await button.click();
      const composer=page.locator(".assistant-composer");
      await expect(composer).toBeVisible();
      await expect(composer).toContainText(state === "initializing" ? "正在初始化 OpenCode" : "初始化失败");
      await composer.locator("textarea").fill("Keep blocked draft");
      await composer.locator("textarea").press("Enter");
      await expect(composer.locator(".assistant-composer__send")).toBeDisabled();
      const result=await page.evaluate(()=>(window as any).submitDraft("Reject send",[],{model:"saved-model",reasoningEffort:null,serviceTier:null},(window as any).draft));
      expect(result).toEqual({kind:"admission-failed"});
      expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command.includes("send_agent_message")))).toEqual([]);
    });
  }
}
