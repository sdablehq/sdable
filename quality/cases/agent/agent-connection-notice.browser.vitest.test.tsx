import "../../fixtures/browser/browser-component";
import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { render } from "vitest-browser-react/pure";
import { createFixture } from "./fixtures/agent-connection-notice/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  return render(createFixture(search));
}
afterEach(async () => {
  (window as any).finishCheck?.();
  (window as any).finishInstall?.();
  delete (window as any).finishCheck;
  delete (window as any).finishInstall;
});
import { locales } from "../../../apps/desktop/src/i18n/locales";
const expectedConnectorCandidate = {
  adapter: "codex",
  package: "@agentclientprotocol/codex-acp",
  version: "1.12.0",
  integrity: "sha512-integrity",
  upstreamVersion: null,
  verifiedAgainst: null,
  releaseNotes: "verified release notes",
};
for (const { action, callback } of [
  { action: "connect", callback: "connects" },
  { action: "authenticate", callback: "logins" },
] as const) {
  test(`notice ${action} remains callable during automatic and manual directory checks`, async () => {
    const t = locales["zh-CN"];
    await mount(
      new URL(
        `${url}?action=${action}&maintenance=refreshUpdate&deferCheck=true`,
        "http://fixture.test",
      ).search,
    );
    const notice = page.getBySelector(".agent-connection-notice").first();
    const lifecycle = notice.getByRole("button", {
      name:
        action === "connect"
          ? t.agentConnectionActionConnect
          : t.agentConnectionActionLogin,
      exact: true,
    });
    await flushSync(() => (window as any).beginHostCheck());
    await expect.element(lifecycle).toBeEnabled();
    await lifecycle.click();
    expect(await ((key) => (window as any)[key])(callback)).toEqual(["codex"]);
    await flushSync(() => (window as any).finishHostCheck());
    await notice
      .getByRole("button", {
        name: t.agentConnectionActionRefreshUpdateConnector,
        exact: true,
      })
      .click();
    await expect
      .element(
        notice.getByRole("button", {
          name: t.agentConnectorCheckingCandidate,
          exact: true,
        }),
      )
      .toBeDisabled();
    await expect.element(lifecycle).toBeEnabled();
    await lifecycle.click();
    expect(await ((key) => (window as any)[key])(callback)).toEqual([
      "codex",
      "codex",
    ]);
    expect(
      await (window as any).calls.filter(
        (call: any) => call.command === "install_agent_connector",
      ),
    ).toEqual([]);
    await flushSync(() => (window as any).finishCheck());
    await notice
      .getByRole("button", {
        name: t.agentConnectorInstallCandidate("1.12.0"),
        exact: true,
      })
      .click();
    await expect
      .element(
        notice.getByRole("button", {
          name: t.agentConnectorDownloading,
          exact: true,
        }),
      )
      .toBeDisabled();
  });
}
test("a missing component offers installing where the Human is working", async () => {
  const t = locales["zh-CN"];
  await mount(
    new URL(`${url}?action=install&install=missing`, "http://fixture.test")
      .search,
  );
  const notice = page.getBySelector(".agent-connection-notice").first();
  await expect
    .element(notice)
    .toMatchTextContent(t.agentConnectionStateNeedsInstall);
  await expect
    .element(notice)
    .toMatchTextContent(t.agentConnectionInstallMissingDetail);
  await notice
    .getByRole("button", { name: t.agentConnectorProbeCandidate, exact: true })
    .click();
  await expect
    .element(
      notice
        .getBySelector(".agent-connection-notice__candidate")
        .getByRole("status", { exact: false })
        .getByText(
          t.agentConnectorCandidateFound(
            expectedConnectorCandidate.package,
            expectedConnectorCandidate.version,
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
  await notice
    .getByRole("button", {
      name: t.agentConnectorInstallCandidate("1.12.0"),
      exact: true,
    })
    .click();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "install_agent_connector",
    ),
  ).toEqual([
    {
      command: "install_agent_connector",
      args: { adapter: "codex", confirmationToken: "confirmed-codex" },
    },
  ]);
});
test("logging in and connecting stay with the caller", async () => {
  const t = locales["zh-CN"];
  const firstView = await mount(
    new URL(`${url}?action=authenticate`, "http://fixture.test").search,
  );
  await page
    .getBySelector(".agent-connection-notice")
    .first()
    .getByRole("button", { name: t.agentConnectionActionLogin, exact: true })
    .click();
  expect(await (window as any).logins).toEqual(["codex"]);
  await firstView.unmount();
  firstView.container.remove();
  await mount(new URL(`${url}?action=connect`, "http://fixture.test").search);
  await page
    .getBySelector(".agent-connection-notice")
    .first()
    .getByRole("button", { name: t.agentConnectionActionConnect, exact: true })
    .click();
  expect(await (window as any).connects).toEqual(["codex"]);
});
test.each(["zh-CN", "en-US"] as const)("Composer groups actions at the right edge in %s", async locale => {
  const view = await mount(`?locale=${locale}&action=authenticate&maintenance=refreshUpdate`);
  const notice = view.container.querySelector<HTMLElement>(".agent-connection-notice")!;
  const primary = page.getByRole("button", { name: locales[locale].agentConnectionActionLogin, exact: true }).element();
  for (const width of [720, 320, 240]) {
    notice.style.width = `${width}px`;
    const edge = notice.getBoundingClientRect().right - parseFloat(getComputedStyle(notice).paddingRight)
      - parseFloat(getComputedStyle(notice).borderRightWidth);
    expect(Math.abs(edge - primary.getBoundingClientRect().right)).toBeLessThan(1);
    expect(notice.scrollWidth).toBeLessThanOrEqual(notice.clientWidth);
  }
});

test("a settled Agent shows no notice at all", async () => {
  await mount(new URL(`${url}?action=none`, "http://fixture.test").search);
  await expect
    .poll(() => page.getBySelector(".agent-connection-notice").length)
    .toBe(0);
});
test("a failed connection probes an exact candidate without installing it", async () => {
  const t = locales["zh-CN"];
  await mount(
    new URL(
      `${url}?action=connect&maintenance=refreshUpdate`,
      "http://fixture.test",
    ).search,
  );
  const notice = page.getBySelector(".agent-connection-notice").first();
  await expect
    .element(
      notice.getByRole("button", {
        name: t.agentConnectionActionConnect,
        exact: true,
      }),
    )
    .toBeEnabled();
  await notice
    .getByRole("button", {
      name: t.agentConnectionActionRefreshUpdateConnector,
      exact: true,
    })
    .click();
  const reached = await (window as any).calls
    .map((call: any) => call.command)
    .filter(
      (command: string) =>
        command === "check_agent_connector_updates" ||
        command === "install_agent_connector",
    );
  expect(reached).toEqual(["check_agent_connector_updates"]);
  await expect
    .element(
      notice.getByRole("button", {
        name: t.agentConnectorInstallCandidate("1.12.0"),
        exact: true,
      }),
    )
    .toBeEnabled();
  await expect
    .poll(() => page.getBySelector(".agent-connection-notice").length)
    .toBe(1);
});
