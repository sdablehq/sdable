import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/agent-runtime-recovery/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  return mountFixture(fixtureContainer, search);
}
import { locales } from "../../../apps/desktop/src/i18n/locales";
for (const locale of ["zh-CN", "en-US"] as const) {
  const t = locales[locale];
  test(`${locale}: unavailable App has repair guidance and complete copyable diagnostics`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    const summary = page.getBySelector(".agent-connection-summary");
    await expect
      .element(summary)
      .toMatchTextContent(t.agentRuntimeRepairApplication);
    await expect
      .poll(() => page.getByRole("alert", { exact: false }).length)
      .toBe(0);
    await expect
      .poll(
        () =>
          page.getByRole("button", {
            name: t.agentConnectionActionConnect,
            exact: true,
          }).length,
      )
      .toBe(0);
    await expect
      .poll(
        () =>
          page.getByRole("button", {
            name: t.agentConnectionActionLogin,
            exact: true,
          }).length,
      )
      .toBe(0);
    await summary
      .getByRole("button", { name: t.copyConnectionDiagnostic, exact: true })
      .click();
    const copied = JSON.parse(await (window as any).copied);
    expect(copied.code).toBeNull();
    expect(copied.technicalDetail).toContain("Full package diagnostic");
    expect(copied.technicalDetail).toContain("runtime codex-app: unavailable");
  });
  test(`${locale}: recheck can fail again then recover without changing selection or connecting`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    const retry = page.getByRole("button", {
      name: t.agentRuntimeSourceRefresh("App"),
      exact: true,
    });
    await retry.click();
    await expect.element(retry).toBeVisible();
    await flushSync(() =>
      (() => {
        (window as any).repaired = true;
      })(),
    );
    await retry.click();
    await expect
      .element(
        page.getByRole("button", {
          name: t.agentConnectionActionConnect,
          exact: true,
        }),
      )
      .toBeEnabled();
    await expect
      .element(page.getByRole("button", { name: "App", exact: true }))
      .toHaveAttribute("aria-pressed", "true");
    expect(await (window as any).selections).toEqual([]);
    expect(
      await (window as any).calls
        .filter((call: any) => call.command !== "get_agent_catalog" && call.command !== "discover_agent_connection_sources")
        .map((call: any) => call.command),
    ).toEqual(["check_agent_runtime", "check_agent_runtime"]);
    await page
      .getByRole("button", {
        name: t.agentConnectionActionConnect,
        exact: true,
      })
      .click();
    expect(await (window as any).calls.at(-1).command).toBe("connect");
  });
  test(`${locale}: available CLI can be chosen before connector installation`, async () => {
    const firstView = await mount(
      new URL(`${url}?locale=${locale}&install=missing`, "http://fixture.test")
        .search,
    );
    await page.getByRole("button", { name: "CLI", exact: true }).click();
    await expect
      .element(
        page.getByRole("button", {
          name: t.agentConnectorProbeCandidate,
          exact: true,
        }),
      )
      .toBeEnabled();
    expect(await (window as any).selections).toEqual(["codex-cli"]);
    expect(await (window as any).calls.filter((call:any) => call.command !== "discover_agent_connection_sources")).toEqual([]);
    await firstView.unmount();
    firstView.container.remove();
    await mount(
      new URL(`${url}?locale=${locale}&locked=1`, "http://fixture.test").search,
    );
    await expect
      .element(page.getByRole("button", { name: "CLI", exact: true }))
      .toBeDisabled();
  });
  test(`${locale}: the chat notice uses the same repair guidance and recheck`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}&notice=1`, "http://fixture.test").search,
    );
    await expect
      .element(page.getBySelector(".agent-connection-notice"))
      .toMatchTextContent(t.agentRuntimeRepairApplication);
    await page
      .getByRole("button", { name: t.agentRuntimeRecheck, exact: true })
      .click();
    await expect
      .poll(() =>
        (window as any).calls
          .filter((call: any) => call.command !== "get_agent_catalog" && call.command !== "discover_agent_connection_sources")
          .map((call: any) => call.command),
      )
      .toEqual(["check_agent_runtime"]);
  });
}
