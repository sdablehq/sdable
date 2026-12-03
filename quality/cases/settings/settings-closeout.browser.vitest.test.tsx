import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/settings-closeout/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
import { locales } from "../../../apps/desktop/src/i18n/locales";
for (const locale of ["zh-CN", "en-US"] as const) {
  const t = locales[locale];
  test(`${locale}: an install failure keeps a working same-page retry`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}&failure=download`, "http://fixture.test")
        .search,
    );
    const summary = page.getBySelector(".agent-connection-summary");
    const probe = page.getByRole("button", {
      name: t.agentConnectorProbeCandidate,
      exact: true,
    });
    await probe.click();
    const candidate = page.getByRole("group", {
      name: t.agentStepInstall,
      exact: true,
    });
    await expect
      .element(
        candidate
          .getByRole("status", { exact: false })
          .getByText(
            t.agentConnectorCandidateFound(
              "@agentclientprotocol/codex-acp",
              "1.6.0",
            ),
            { exact: true },
          ),
      )
      .toBeVisible();
    expect(
      await (window as any).calls.filter(
        (call: any) => call.command === "install_agent_connector",
      ),
    ).toEqual([]);
    const install = candidate.getByRole("button", {
      name: t.agentConnectorInstallCandidate("1.6.0"),
      exact: true,
    });
    await install.click();
    const error = page.getBySelector(".error-notification");
    await expect.element(error).toMatchTextContent("ACP download offline");
    await error
      .getByRole("button", {
        name: locale === "en-US" ? "Dismiss error" : "关闭错误提示",
        exact: true,
      })
      .click();
    await expect.poll(() => install.length).toBe(0);
    await page
      .getByRole("dialog", { exact: false })
      .getByRole("button", { name: t.close, exact: true })
      .click();
    await probe.click();
    await expect.element(install).toBeEnabled();
    await install.click();
    await expect.poll(() => error.length).toBe(0);
    await flushSync(() => (window as any).finishInstall());
    await page
      .getByRole("dialog", { exact: false })
      .getByRole("button", { name: t.close, exact: true })
      .click();
    await expect
      .poll(
        () =>
          summary.getByRole("button", {
            name: t.agentConnectorProbeCandidate,
            exact: true,
          }).length,
      )
      .toBe(0);
    await expect
      .element(
        summary.getByRole("button", {
          name: t.agentConnectionActionConnect,
          exact: true,
        }),
      )
      .toBeEnabled();
    await expect.poll(() => error.length).toBe(0);
  });
}
test("a missing connector candidate is reported without installing or retrying", async () => {
  await mount(new URL(`${url}?no-candidate`, "http://fixture.test").search);
  const summary = page.getBySelector(".agent-connection-summary");
  await page
    .getByRole("button", {
      name: locales["zh-CN"].agentConnectorProbeCandidate,
      exact: true,
    })
    .click();
  await expect
    .element(
      summary.getByText(locales["zh-CN"].agentConnectorCandidateMissing, {
        exact: true,
      }),
    )
    .toBeVisible();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "install_agent_connector",
    ),
  ).toEqual([]);
});
test("Settings exposes Host verification facts without source input", async () => {
  const t = locales["en-US"];
  await mount(new URL(`${url}?locale=en-US`, "http://fixture.test").search);
  await expect
    .poll(() => page.getBySelector('input[type="url"]').length)
    .toBe(0);
  await page
    .getByRole("button", { name: t.agentConnectorProbeCandidate, exact: true })
    .click();
  const candidate = page.getByRole("group", {
    name: t.agentStepInstall,
    exact: true,
  });
  await expect
    .element(candidate.getByText("verified release notes", { exact: true }))
    .toBeVisible();
  await expect
    .element(
      candidate.getByText(t.agentConnectorUpstreamUnknown, { exact: true }),
    )
    .toBeVisible();
  await expect
    .element(
      candidate.getByText(t.agentConnectorSelectedClientUnknown, {
        exact: true,
      }),
    )
    .toBeVisible();
  await expect
    .element(
      candidate.getByText(t.agentConnectorVerificationUnknown, { exact: true }),
    )
    .toBeVisible();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "install_agent_connector",
    ),
  ).toEqual([]);
});
