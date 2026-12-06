import "../../fixtures/browser/browser-component";
import { afterEach, expect, test } from "vitest";
import { cdp, page, userEvent } from "vitest/browser";
import {
  mountFixture,
  type StatusListFixtureApi,
} from "./fixtures/horizontalStatusLists";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";

async function mount(search = "?locale=en-US") {
  const container = document.body.appendChild(document.createElement("div"));
  await mountFixture(container, search);
}
const fixture = () =>
  (window as unknown as { statusListFixture: StatusListFixtureApi })
    .statusListFixture;
const checks = () =>
  page.getByRole("region", { name: "Horizontal checks", exact: true });
const summary = () => page.getBySelector(".agent-connection-summary");
const operation = () => summary().getBySelector(".agent-connection-operation");

test("check reasons retain each cause and a keyboard-accessible diagnostic", async () => {
  await mount();
  await expect
    .element(checks())
    .toMatchTextContent("Sign in before connecting");
  await expect.element(checks()).toMatchTextContent("Waiting for sign-in");
  await expect
    .poll(() => checks().getBySelector(".status-list__reason").length)
    .toBe(3);
  checks().getBySelector(".check-list__error > summary").element().focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .element(checks().getBySelector(".error-projection__code"))
    .toHaveTextContent("70043");
  await expect
    .element(checks().getByRole("button", { name: /Copy error details/ }))
    .toBeVisible();
});

test("passed observations clear their previous check reasons", async () => {
  await mount();
  await expect
    .poll(() => checks().getBySelector(".status-list__reason").length)
    .toBe(3);
  fixture().setChecksPassed();
  await expect
    .poll(() => checks().getBySelector(".status-list__reasons").length)
    .toBe(0);
  await expect
    .poll(() => checks().getBySelector('[data-status="success"]').length)
    .toBe(6);
});

test.each(["Vertical comfortable", "Vertical compact"])(
  "%s retains check facts",
  async (label) => {
    await mount();
    const region = page.getByRole("region", { name: label, exact: true });
    await expect
      .element(region)
      .toMatchTextContent("Sign in before connecting");
    const rows = Array.from(region.getByRole("list").element().children, node => node.getBoundingClientRect());
    expect(new Set(rows.map(node => node.top)).size).toBe(6);
    expect(new Set(rows.map(node => node.left)).size).toBe(1);
  },
);

const runningIcon = () =>
  page
    .getByRole("list", { name: "Progress nodes", exact: true })
    .getBySelector('[data-status="running"] > .status-list__mark > svg')
    .element();
test("only running progress animates", async () => {
  await mount();
  await expect
    .poll(() => runningIcon().getAnimations().length)
    .toBeGreaterThan(0);
  const pending = page
    .getByRole("list", { name: "Inner progress", exact: true })
    .getBySelector(".status-list__mark");
  expect(pending.element().getAnimations({ subtree: true })).toHaveLength(0);
});

test.each(["system", "application"])(
  "%s reduced motion stops progress animation",
  async (source) => {
    await mount();
    await expect
      .poll(() => runningIcon().getAnimations().length)
      .toBeGreaterThan(0);
    if (source === "system")
      await cdp().send("Emulation.setEmulatedMedia", {
        features: [{ name: "prefers-reduced-motion", value: "reduce" }],
      });
    else document.documentElement.dataset.reducedMotion = "true";
    await expect.poll(() => runningIcon().getAnimations().length).toBe(0);
  },
);

test.each(["zh-CN", "en-US"] as const)(
  "login enables connection in %s",
  async (locale) => {
    await mount(`?view=agent&locale=${locale}`);
    await summary()
      .getByRole("button", {
        name: locales[locale].agentConnectionActionLogin,
        exact: true,
      })
      .click();
    await expect
      .element(
        summary().getByRole("button", {
          name: locales[locale].agentConnectionActionConnect,
          exact: true,
        }),
      )
      .toBeEnabled();
    expect(fixture().calls).toContainEqual({ command: "login", args: "codex" });
  },
);

test("failed connection can retry and clears its reason after success", async () => {
  await mount("?view=agent&locale=en-US");
  fixture().setAgent("failed");
  await expect
    .poll(() => summary().getBySelector(".agent-requirement-status--error").length)
    .toBe(1);
  await summary()
    .getByRole("button", {
      name: locales["en-US"].retry,
      exact: true,
    })
    .click();
  await operation()
    .getByRole("button", { name: "Progress details", exact: true })
    .click();
  await expect
    .element(operation())
    .toMatchTextContent(locales["en-US"].agentConnecting);
  expect(fixture().calls.filter((call) => call.command === "connect")).toEqual([
    { command: "connect", args: "codex" },
  ]);
  fixture().setAgent("connected");
  await expect
    .poll(() => summary().getBySelector(".agent-requirement-status--error").length)
    .toBe(0);
  await expect.poll(() => operation().length).toBe(0);
});

test("installation shows its current stage and expandable detail", async () => {
  await mount("?view=agent&locale=en-US");
  fixture().setAgent("installing");
  await expect
    .element(operation())
    .toMatchTextContent(locales["en-US"].agentStepInstall);
  await operation()
    .getByRole("button", { name: "Progress details", exact: true })
    .click();
  await expect
    .element(operation())
    .toMatchTextContent(locales["en-US"].agentConnectorDownloading);
});

afterEach(async () => {
  delete document.documentElement.dataset.reducedMotion;
  await cdp().send("Emulation.setEmulatedMedia", { features: [] });
});
