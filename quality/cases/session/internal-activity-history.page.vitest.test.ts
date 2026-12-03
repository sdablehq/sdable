import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/internal-activity-history/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
const thought = (id: string, text: string, status = "running") => ({id,kind:"reasoning",status,text});
const tool = (id: string, title: string, kind: string, extras: Record<string, unknown> = {}) =>
  ({id,kind:"toolCall",status:"complete",text:"",toolName:title,toolData:{name:id,kind},arguments:null,result:null,...extras});
test("replayed incomplete Parts retain details after reload without becoming blocker labels", async ({page}) => {
  await page.goto(url);
  const replay = {eventId:"provider-history:4:0",sequence:0,kind:"assistantMessage",content:"",interrupted:true,parts:[
    thought("reason", "", "incomplete"),
    tool("read", "Read source", "read", {status:"incomplete",result:"Partial provider diagnostic"}),
    tool("compact", "Compact conversation", "think", {activityKind:"contextCompaction",status:"incomplete"}),
  ]};
  await page.evaluate(event => (window as any).updateActivity({events:[event],parts:[],adapter:"codex",active:false}), replay);
  await expect(page.getByText("上下文压缩", {exact:true})).toBeVisible();
  await expect(page.locator(".assistant-activity__failure")).toHaveCount(0);
  await expect(page.locator(".assistant-activity__item[data-kind='reasoning']")).toHaveCount(0);
  const read = page.locator(".assistant-activity__item", {hasText:"Read source"});
  await expect(read).toBeVisible();
  await page.reload();
  await expect(page.getByText("上下文压缩", {exact:true})).toBeVisible();
  await expect(page.locator(".assistant-activity__failure")).toHaveCount(0);
  await expect(read).toBeVisible();
  await read.locator(":scope > summary").click();
  await expect(page.locator(".tool-details__value", {hasText:"Partial provider diagnostic"})).toBeVisible();
  await expect(page.getByText(/已取消|cancelled/i)).toHaveCount(0);
});
