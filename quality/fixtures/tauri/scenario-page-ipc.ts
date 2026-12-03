import type { Page } from "@playwright/test";
import { buildBrowserFixture } from "../../config/browser-fixture.ts";
import { test as base } from "../browser/ui-test.ts";
import type {} from "./scenario-page-ipc-entry.ts";

export type InstallScenarioPageIpc = <Data>(
  page: Page, configure: (data: Data) => void, data: Data,
) => Promise<void>;

export const test = base.extend("installScenarioPageIpc", { scope: "worker" }, async () => {
  const script = await buildBrowserFixture(new URL("./scenario-page-ipc-entry.ts", import.meta.url));
  const install: InstallScenarioPageIpc = async (page, configure, data) => {
    await page.addInitScript({ content: `${script}\n;(${configure.toString()})(${JSON.stringify(data)});` });
  };
  return install;
});
