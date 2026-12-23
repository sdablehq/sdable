import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { locales } from "../../../apps/desktop/src/i18n/locales";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/agent-connection-layers/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
for (const { state, guide, action, callback } of [
  { state: "update", guide: false, action: "connect", callback: "connects" },
  { state: "login", guide: true, action: "authenticate", callback: "logins" },
] as const) {
  test(`${action} remains callable during automatic and manual directory checks`, async ({ page }) => {
    const t = locales["en-US"];
    await page.goto(`${url}?locale=en-US&state=${state}&guide=${guide}&deferCheck=true`);
    const summary = page.locator(".agent-connection-summary");
    const lifecycle = summary.getByRole("button", { name: action === "connect" ? t.agentConnectionActionConnect : t.agentConnectionActionLogin, exact: true });
    await page.evaluate(() => (window as any).beginHostCheck());
    await expect(lifecycle).toBeEnabled();
    await lifecycle.click();
    expect(await page.evaluate(key => (window as any)[key], callback)).toEqual(["codex"]);
    await page.evaluate(() => (window as any).finishHostCheck());
    await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
    await expect(lifecycle).toBeEnabled();
    await lifecycle.click();
    expect(await page.evaluate(key => (window as any)[key], callback)).toEqual(["codex", "codex"]);
    expect(await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "install_agent_connector"))).toEqual([]);
    await page.evaluate(() => (window as any).finishCheck());
    await page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true }).click();
    await expect(summary.getByRole("button", { name: t.agentConnectorDownloading, exact: true })).toBeDisabled();
  });
}
test("Host connector diagnostics retain code and source in copied details", async ({page}) => {
  await page.goto(`${url}?locale=en-US&state=partial`);
  await page.evaluate(() => {
    Object.defineProperty(navigator,"clipboard",{configurable:true,value:{writeText:async(text:string)=>{(window as any).copiedError=text;}}});
    (window as any).setDiagnostics();
  });
  const diagnostics=page.locator(".agent-connections .error-projection");
  await expect(diagnostics.first().locator(".error-projection__code")).toHaveText("70043");
  await diagnostics.first().getByRole("button",{name:/Copy error details|复制报错信息/}).click();
  await expect.poll(()=>page.evaluate(()=>JSON.parse((window as any).copiedError).diagnosticData)).toContain("connector-install");
  await expect.poll(()=>page.evaluate(()=>JSON.parse((window as any).copiedError).causes[0]?.message)).toBe("Registry package missing");
});
test("Host target survives switching Agent and closing/reopening Settings without source choice", async ({page}) => {
  const t=locales["en-US"];
  await page.goto(`${url}?locale=en-US&state=source-isolation`);
  await expect(page.locator('input[type="url"]')).toHaveCount(0);
  await page.getByRole("button",{name:t.agentConnectionActionRefreshUpdateConnector,exact:true}).click();
  await expect(page.getByRole("button",{name:t.agentConnectorInstallCandidate("1.12.0"),exact:true})).toBeEnabled();
  await expect(page.getByText("verified release notes",{exact:true})).toBeVisible();
  await page.locator(".agent-console__tabs").getByRole("button",{name:"Claude Code",exact:true}).click();
  await expect(page.getByRole("button",{name:t.agentConnectorInstallCandidate("1.12.0"),exact:true})).toBeEnabled();
  await page.locator(".agent-console__tabs").getByRole("button",{name:"Codex",exact:true}).click();
  await page.evaluate(()=>(window as any).reopen());
  await expect(page.getByRole("button",{name:t.agentConnectorInstallCandidate("1.12.0"),exact:true})).toBeEnabled();
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="install_agent_connector"))).toEqual([]);
});
test("first setup confirms only the displayed Host token", async ({page}) => {
  const t=locales["en-US"];
  await page.goto(`${url}?locale=en-US&state=guide-unconfigured&guide=true`);
  await page.getByRole("button",{name:t.agentConnectorProbeCandidate,exact:true}).click();
  const candidate=page.getByRole("group",{name:t.agentStepInstall,exact:true});
  await expect(candidate.getByText("verified release notes",{exact:true})).toBeVisible();
  expect(await page.evaluate(()=>(window as any).calls.some((call:any)=>call.command==="install_agent_connector"))).toBe(false);
  await candidate.getByRole("button",{name:t.agentConnectorInstallCandidate("1.12.0"),exact:true}).click();
  await expect.poll(()=>page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==="install_agent_connector").at(-1))).toEqual({command:"install_agent_connector",args:{adapter:"codex",confirmationToken:"confirmed-codex"}});
  await page.evaluate(()=>(window as any).finishInstall(false));
});
for (const locale of ["zh-CN", "en-US"] as const) {
  const t = locales[locale];
  test(`${locale}: a Node runtime below the requirement blocks every Agent action`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=node`);
    const summary = page.locator(".agent-connection-summary");
    await expect(summary).toContainText(t.agentConnectionStateNode);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionConnect, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionLogin, exact: true })).toHaveCount(0);
    await expect(page.locator(".agent-console__agent-settings[data-locked]")).toHaveCount(1);
  });

  test(`${locale}: an unobserved machine claims nothing and offers nothing`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=checking`);
    const summary = page.locator(".agent-connection-summary");
    await expect(summary.getByRole("status")).toHaveText(t.agentStepChecking);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionLogin, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionConnect, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectorProbeCandidate, exact: true })).toHaveCount(0);
    await expect(page.locator(".agent-console__agent-settings[data-locked]")).toHaveCount(1);
    await expect(summary).not.toContainText(t.agentConnectionInstallMissingDetail);
  });

  test(`${locale}: installation progress settles in checking`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=partial`);
    await page.getByRole("button", {name:t.agentConnectorProbeCandidate, exact:true}).click();
    await expect(page.getByRole("button", {name:t.agentConnectorInstallCandidate("1.12.0"), exact:true})).toBeVisible();
    await page.getByRole("button", {name:t.agentConnectorInstallCandidate("1.12.0"), exact:true}).click();
    await expect(page.getByRole("button", {name:t.agentConnectorDownloading, exact:true})).toBeDisabled();
    await page.evaluate(() => (window as any).finishInstall(false));
    await expect(page.locator(".agent-connection-summary").getByRole("status")).toHaveText(t.agentStepChecking);
  });

  test(`${locale}: a failed installation ends progress and can be retried`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=partial`);
    await page.getByRole("button", {name:t.agentConnectorProbeCandidate, exact:true}).click();
    const install = page.getByRole("button", {name:t.agentConnectorInstallCandidate("1.12.0"), exact:true});
    await expect(install).toBeVisible();
    await install.click();
    await page.evaluate(() => (window as any).finishInstall(true));
    await expect(page.locator(".error-notification")).toContainText("fixture installation failed");
    await expect(install).toHaveCount(0);
    await page.locator(".error-notification").getByRole("button", { name: locale === "en-US" ? "Dismiss error" : "关闭错误提示" }).click();
    await expect(page.locator(".error-notification")).toHaveCount(0);
    await page.getByRole("button",{name:t.agentConnectorProbeCandidate,exact:true}).click();
    await expect(install).toBeEnabled();
    await install.click();
  });

  test(`${locale}: the supported Agents are listed before anything is known`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=awaiting`);
    await expect(page.locator(".agent-console__tabs > button:not(.agent-tab-add)")).toHaveCount(6);
    for (const name of ["Codex", "Claude Code", "Cursor", "OpenCode", "DeepSeek", "Pi"]) {
      await expect(page.locator(".agent-console__tabs").getByRole("button", { name, exact: true })).toBeVisible();
    }
    await expect(page.locator(".agent-connection-reading")).toHaveText(t.agentCatalogReading);
    await expect(page.locator(".agent-connection-summary")).toHaveCount(0);
    await expect(page.locator(".agent-console__agent-settings")).toHaveCount(0);
  });

  test(`${locale}: an Agent that is not on this machine offers no login`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=absent`);
    const summary = page.locator(".agent-connection-summary");
    await expect(summary).toContainText(t.agentConnectionGuidanceDownload("Codex"));
    await expect(summary.getByRole("button", { name: t.agentConnectionActionLogin, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionConnect, exact: true })).toHaveCount(0);
    await expect(page.locator(".agent-console__agent-settings[data-locked]")).toHaveCount(1);
  });

  test(`${locale}: a healthy Agent reports its steps without a failure digest`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=healthy`);
    await expect(page.locator(".agent-connection-summary").getByRole("button", { name: t.copyConnectionDiagnostic, exact: true })).toHaveCount(0);
    await expect(page.locator(".agent-console__agent-settings[data-locked]")).toHaveCount(0);
    await expect(page.locator(".agent-connection-table__row").filter({ hasText: t.agentStepInstall })).toContainText("v1.12.0");
  });

  test(`${locale}: a newer connector build stays an offer, never a lock`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=live-update`);
    const tab = page.locator(".agent-console__tabs > button").first();
    const summary = page.locator(".agent-connection-summary");
    const component = page.locator(".agent-connection-table__row").filter({ hasText: t.agentStepInstall });
    await expect(tab.locator(".agent-tab-usable")).toHaveCount(1);
    await expect(tab).toHaveAttribute("title", t.agentReady);
    await expect(page.locator(".agent-connection-actions__status--ready")).toContainText(t.agentReady);
    await expect(component).toContainText("v1.10.0");
    await expect(component.getByRole("button", { name: t.agentConnectionActionUpdateConnector, exact: true })).toHaveCount(0);
    await component.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
    await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toBeEnabled();
    expect(await page.evaluate(() => (window as any).calls.some((call: any) => call.command === "install_agent_connector"))).toBe(false);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionUpdateConnector, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionConnect, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionInstall, exact: true })).toHaveCount(0);
  });

  test(`${locale}: a newer connector build does not block connecting`, async ({page}) => {
    await page.goto(`${url}?locale=${locale}&state=update`);
    const tab = page.locator(".agent-console__tabs > button").first();
    const summary = page.locator(".agent-connection-summary");
    const component = page.locator(".agent-connection-table__row").filter({ hasText: t.agentStepInstall });
    await expect(tab.locator(".agent-tab-usable")).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionConnect, exact: true })).toBeEnabled();
    await expect(component).toContainText("v1.10.0");
    await expect(component.getByRole("button", { name: t.agentConnectionActionUpdateConnector, exact: true })).toHaveCount(0);
    await component.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
    await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toBeEnabled();
    expect(await page.evaluate(() => (window as any).calls.some((call: any) => call.command === "install_agent_connector"))).toBe(false);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionUpdateConnector, exact: true })).toHaveCount(0);
    await expect(summary.getByRole("button", { name: t.agentConnectionActionInstall, exact: true })).toHaveCount(0);
  });
}
test("installation and late failure remain with their Agent across tab changes", async ({ page }) => {
  await page.goto(`${url}?state=partial`);
  await page.getByRole("button", { name: locales["zh-CN"].agentConnectorProbeCandidate, exact: true }).click();
  await page.getByRole("button", { name: locales["zh-CN"].agentConnectorInstallCandidate("1.12.0"), exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "关闭", exact: true }).click();
  await page.locator(".agent-console__tabs").getByRole("button", { name: "OpenCode", exact: true }).click();
  await page.locator(".agent-console__tabs").getByRole("button", { name: "Codex", exact: true }).click();
  await page.locator(".agent-console__tabs").getByRole("button", { name: "OpenCode", exact: true }).click();
  await page.evaluate(() => (window as any).finishInstall(true));
  await expect(page.locator(".error-notification")).toContainText("fixture installation failed");
  await page.locator(".error-notification .error-projection__details > summary").click();
  await expect(page.locator(".error-notification .error-projection__detail-body")).toContainText("codex");
  await expect(page.locator(".agent-connection-summary")).not.toContainText("fixture installation failed");
  await page.locator(".agent-console__tabs").getByRole("button", { name: "Codex", exact: true }).click();
  await expect(page.locator(".error-notification")).toContainText("fixture installation failed");
  const tabs = page.locator(".agent-console__tabs > button:not(.agent-tab-add)");
  expect((await tabs.allTextContents()).map(text => text.replace("待支持", ""))).toEqual(["Codex", "OpenCode", "DeepSeek", "Pi"]);
});
test("checking with no update or failure never installs and retry remains available", async ({ page }) => {
  await page.goto(`${url}?state=update`);
  const check = page.getByRole("button", { name: locales["zh-CN"].agentConnectionActionRefreshUpdateConnector, exact: true });
  await page.evaluate(() => { (window as any).failCheck = true; });
  await check.click();
  await expect(page.locator(".error-notification")).toContainText("fixture check failed");
  await expect(check).toBeEnabled();
  await page.evaluate(() => { (window as any).failCheck = false; (window as any).noUpdate = true; });
  await check.click();
  await expect(page.locator(".agent-connection-summary")).toContainText(locales["zh-CN"].agentConnectorCandidateMissing);
  expect(await page.evaluate(() => (window as any).calls.some((call: any) => call.command === "install_agent_connector"))).toBe(false);
});
test("confirmed upgrade failure ends progress and can be retried", async ({ page }) => {
  await page.goto(`${url}?state=update`);
  const t = locales["zh-CN"];
  await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
  await page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true }).click();
  await page.evaluate(() => (window as any).finishInstall(true));
  await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toHaveCount(0);
  const notice = page.locator(".error-notification");
  await expect(notice).toContainText("fixture installation failed");
  await notice.getByRole("button", { name: "关闭错误提示" }).click();
  await expect(notice).toHaveCount(0);
  await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
  await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toBeEnabled();
});
test("a later catalog basis requires a new explicit check", async ({ page }) => {
  await page.goto(`${url}?state=update`);
  const t = locales["zh-CN"];
  await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
  await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toBeEnabled();
  await page.evaluate(() => (window as any).changeCatalog());
  await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
  await expect(page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true })).toBeEnabled();
});
test("confirmed upgrade success settles the Agent operation", async ({ page }) => {
  await page.goto(`${url}?state=update`);
  const t = locales["zh-CN"];
  await page.getByRole("button", { name: t.agentConnectionActionRefreshUpdateConnector, exact: true }).click();
  await page.getByRole("button", { name: t.agentConnectorInstallCandidate("1.12.0"), exact: true }).click();
  await page.evaluate(() => (window as any).finishInstall(false));
  await expect(page.locator(".agent-connection-summary")).toContainText(t.agentStepChecking);
  expect(await page.evaluate(() => (window as any).calls.filter((call: any) => call.command === "install_agent_connector").length)).toBe(1);
});
for (const guide of [false, true] as const) {
  test(`${guide ? "Guide" : "Settings"}: source cards keep per-source detection distinguishable and aligned`, async ({ page }) => {
    const t = locales["en-US"];
    await page.goto(`${url}?locale=en-US&state=healthy${guide ? "&guide=true" : ""}`);
    const cards = page.locator(".agent-runtime-card");
    await expect(cards).toHaveCount(2);
    for (const [index, label, status] of [[0, "CLI", t.agentRuntimePresent], [1, "App", t.agentRuntimeSourceNotDetected("App")]] as const) {
      const card = cards.nth(index);
      await expect(card.locator("strong")).toHaveText(label);
      await expect(card.locator(".agent-runtime-card__status")).toHaveText(status);
    }
    const refresh = page.getByRole("button", { name: t.agentRuntimeSourceRefresh("App"), exact: true });
    await refresh.focus();
    await expect(refresh).toBeFocused();
    await expect(page.getByRole("button", { name: "CLI", exact: true })).toHaveAttribute("aria-pressed", "true");
    const labels = await page.locator(".agent-connection-table__label").evaluateAll(elements => elements.map(element => {
      const rect = element.getBoundingClientRect();
      return { x: Math.round(rect.x), width: Math.round(rect.width) };
    }));
    expect(new Set(labels.map(item => item.x)).size).toBe(1);
    expect(new Set(labels.map(item => item.width)).size).toBe(1);
    const values = await page.locator(".agent-connection-table__row .agent-connection-table__value").evaluateAll(elements => elements.map(element => Math.round(element.getBoundingClientRect().x)));
    expect(new Set(values).size).toBe(1);
    const row = page.locator(".agent-connection-table__row--connection");
    const table = page.locator(".agent-connection-table");
    const rowBox = await row.boundingBox();
    const tableBox = await table.boundingBox();
    expect(Math.abs((rowBox?.width ?? 0) - (tableBox?.width ?? 0))).toBeLessThanOrEqual(2);
    await expect(row.locator(".agent-connection-actions__status--ready")).toBeVisible();
  });
}
test("absent sources state missing per card while selection stays untouched", async ({ page }) => {
  const t = locales["en-US"];
  await page.goto(`${url}?locale=en-US&state=absent`);
  const cards = page.locator(".agent-runtime-card");
  await expect(cards).toHaveCount(2);
  await expect(cards.nth(0).locator(".agent-runtime-card__status")).toHaveText(t.agentRuntimeSourceNotDetected("CLI"));
  await expect(cards.nth(1).locator(".agent-runtime-card__status")).toHaveText(t.agentRuntimeSourceNotDetected("App"));
  await expect(page.locator(".agent-runtime-card__refresh")).toHaveCount(2);
  await expect(page.locator(".agent-runtime-observation").first()).not.toContainText(t.agentRuntimeSourceNotDetected("CLI"));
});
