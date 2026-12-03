import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/settings-connection-repair/entry";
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
  test(`${locale}: a component that needs repair offers candidate discovery before installation`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    const summary = page.getBySelector(".agent-connection-summary");
    await expect
      .element(
        summary.getByRole("button", {
          name: t.agentConnectorProbeCandidate,
          exact: true,
        }),
      )
      .toBeEnabled();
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
            name: t.agentConnectionActionInstall,
            exact: true,
          }).length,
      )
      .toBe(0);
  });
  test(`${locale}: the refusal is not repeated as an error while repair is pending`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    await expect
      .poll(
        () =>
          page
            .getBySelector(".agent-connection-summary")
            .getByRole("alert", { exact: false }).length,
      )
      .toBe(0);
  });
  test(`${locale}: a ready component keeps the connect action and shows the failure`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}&install=ready`, "http://fixture.test")
        .search,
    );
    const summary = page.getBySelector(".agent-connection-summary");
    await expect
      .element(
        summary.getByRole("button", {
          name: t.agentConnectionActionConnect,
          exact: true,
        }),
      )
      .toBeEnabled();
    await expect
      .element(summary.getByRole("alert", { exact: false }))
      .toMatchTextContent("install it in Settings");
    await expect
      .element(
        summary.getByRole("button", {
          name: t.copyConnectionDiagnostic,
          exact: true,
        }),
      )
      .toBeVisible();
  });
}
