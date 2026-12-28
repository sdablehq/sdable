import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mountFixture } from "./fixtures/agent-absent-entry/entry";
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
  test(`${locale}: without an Agent the composer keeps one handover action`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    await expect
      .element(page.getBySelector(".agent-connection-notice"))
      .toMatchTextContent(t.composerAgentUnavailable);
    await expect
      .poll(() => page.getBySelector(".agent-selection").length)
      .toBe(0);
    await expect
      .poll(() => page.getBySelector(".agent-model-selection").length)
      .toBe(0);
    await expect
      .poll(() => page.getBySelector(".agent-permission-selection").length)
      .toBe(0);
    // Local dictation remains available for drafts. Only Agent-dependent tools disappear.
    const composer = page.getBySelector(".assistant-composer");
    await expect.element(composer.getByRole("button", { name: t.chatVoice, exact: true })).toBeVisible();
    expect(composer.getBySelector(".assistant-composer__leading .assistant-composer__icon-button").length).toBe(0);
    expect(page.getByRole("button", { name: t.composerConfigureAgent, exact: true }).length).toBe(1);
    await page.getBySelector(".assistant-composer__configure").click();
    expect(await (window as any).settingsOpened).toBe(1);
  });
  test(`${locale}: without an Agent the send control and Enter submit nothing`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    const send = page.getBySelector(".assistant-composer__send");
    await expect.element(send).toBeDisabled();
    const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
    await input.fill("hello");
    await (input.element().focus(), userEvent.keyboard("{Enter}"));
    await userEvent.click(send, { force: true });
    expect(await (window as any).calls).toEqual([]);
  });
  test(`${locale}: the rail entry configures instead of failing silently`, async () => {
    await mount(
      new URL(`${url}?locale=${locale}`, "http://fixture.test").search,
    );
    const configure = page
      .getBySelector(".chat-new-session-control")
      .getByRole("button", { name: t.configureAgent, exact: true });
    await expect.element(configure).toBeVisible();
    await expect.element(configure).toBeEnabled();
    await configure.click();
    expect(await (window as any).settingsOpened).toBe(1);
  });
}
