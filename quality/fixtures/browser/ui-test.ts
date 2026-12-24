import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium, type BrowserContextOptions } from "playwright";
import { inject, test as base } from "vitest";

declare module "vitest" {
  interface ProvidedContext {
    uiBrowserEndpoint: string;
    uiOutputDirectory: string;
    uiApplicationDirectory: string;
    uiApplicationUrl: string;
    uiApplicationStyles: string;
  }
}

export const test = base
  .extend("browser", { scope: "worker" }, async ({}, { onCleanup }) => {
    const browser = await chromium.connect(inject("uiBrowserEndpoint"));
    onCleanup(() => browser.close());
    return browser;
  })
  .extend("contextOptions", {} as BrowserContextOptions)
  .extend("actionTimeout", 5_000)
  .extend("context", async ({ browser, contextOptions, actionTimeout }, { onCleanup }) => {
    const context = await browser.newContext({ locale: "zh-CN", ...contextOptions });
    context.setDefaultTimeout(actionTimeout);
    onCleanup(() => context.close());
    return context;
  })
  .extend("page", async ({ context }) => context.newPage())
  .extend("outputPath", async ({ task }) => {
    const directory = join(inject("uiOutputDirectory"), task.id);
    mkdirSync(directory, { recursive: true });
    return (name: string) => join(directory, name);
  });

export type UiFixtures = {
  page: import("playwright").Page;
  context: import("playwright").BrowserContext;
  browser: import("playwright").Browser;
  outputPath: (name: string) => string;
};
