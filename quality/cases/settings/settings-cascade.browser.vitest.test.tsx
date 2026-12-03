import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/settings-cascade/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
import { assert } from "vitest";
test("authentication shows every declared method and discards only its unsaved input", async () => {
  await mount();
  const methods = page.getBySelector(".agent-auth-option__choice input");
  await expect
    .poll(() => page.getBySelector(".agent-auth-option").length)
    .toBe(2);
  await expect.element(methods.nth(0)).toBeChecked();
  await expect
    .poll(() => page.getBySelector('input[type="password"]').length)
    .toBe(0);
  await methods.nth(1).click();
  await page
    .getByRole("button", { name: "Disconnect and switch", exact: false })
    .click();
  const secret = page.getBySelector('input[type="password"]');
  await secret.fill("fixture-only-value");
  await methods.nth(0).click();
  await expect.poll(() => secret.length).toBe(0);
  await methods.nth(1).click();
  await expect.element(secret).toHaveValue("");
  await secret.fill("fixture-only-value");
  await flushSync(() =>
    (() => {
      (window as any).failSave = true;
    })(),
  );
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect
    .element(page.getByRole("alert", { exact: false }))
    .toMatchTextContent("credential save failed");
  await expect.element(secret).toHaveValue("fixture-only-value");
  await flushSync(() =>
    (() => {
      (window as any).failSave = false;
    })(),
  );
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => secret.length).toBe(0);
  await expect
    .poll(() => page.getByRole("alert", { exact: false }).length)
    .toBe(0);
});
test("preferred menu supports repeated selection, limit, and keyboard dismissal", async () => {
  await mount();
  const trigger = page.getByRole("button", { name: "Preferred", exact: true });
  await expect.element(trigger).toHaveTextContent("0 / 3");
  await expect
    .element(page.getBySelector(".agent-preferred"))
    .toMatchTextContent("Connects automatically at launch");
  await expect
    .element(page.getBySelector(".agent-preferred"))
    .not.toMatchTextContent("Choose up to 3");
  await trigger.click();
  const menu = page.getByRole("menu", { exact: false });
  for (const name of ["Claude Code", "Codex", "OpenCode"])
    await menu.getByRole("menuitemcheckbox", { name, exact: true }).click();
  await expect.element(trigger).toHaveTextContent("3 / 3");
  await expect
    .element(
      menu.getByRole("menuitemcheckbox", { name: "Cursor", exact: true }),
    )
    .toBeDisabled();
  await menu
    .getByRole("menuitemcheckbox", { name: "Codex", exact: true })
    .click();
  await expect
    .element(
      menu.getByRole("menuitemcheckbox", { name: "Cursor", exact: true }),
    )
    .toBeEnabled();
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => menu.length).toBe(0);
  await expect.element(trigger).toHaveFocus();
});
test("connection sections preserve disabled providers and bounded controls align", async () => {
  await mount();
  await page.viewport(
    { width: 1000, height: 900 }.width,
    { width: 1000, height: 900 }.height,
  );
  const agents = page.getBySelector(".agent-console__tabs");
  await expect
    .element(agents.getByRole("button", { name: /DeepSeek/, exact: false }))
    .toBeDisabled();
  await agents.getByRole("button", { name: /Cursor/, exact: false }).click();
  await agents.getByRole("button", { name: /Codex/, exact: false }).click();
  await expect
    .poll(() => page.getBySelector(".agent-auth-option").length)
    .toBe(2);
  await expect
    .element(page.getBySelector(".agent-auth-option__choice input").nth(0))
    .toBeChecked();
  const refresh = await page
    .getBySelector(".node-runtime-toolbar .agent-refresh")
    .element()
    .getBoundingClientRect();
  const add = await page
    .getByRole("button", { name: "Choose Node executable…", exact: true })
    .element()
    .getBoundingClientRect();
  expect(refresh!.x).toBeLessThan(add!.x);
  const buttons = await agents.getByRole("button", { exact: false }).all();
  assert(buttons[0], "Agent actions must include a button");
  const top = (await buttons[0].element().getBoundingClientRect())!.y;
  for (const button of buttons)
    expect(
      Math.abs((await button.element().getBoundingClientRect())!.y - top),
    ).toBeLessThan(1);
  await expect
    .poll(() =>
      getComputedStyle(agents.element()).getPropertyValue("overflow-x"),
    )
    .toBe("auto");
  const scope = page.getBySelector(".agent-console__agent-scope");
  await expect
    .element(
      scope.getByRole("heading", { name: "Agent Connections", exact: true }),
    )
    .toBeVisible();
  const surface = await scope.element().getBoundingClientRect(),
    actions = await scope
      .getBySelector(".agent-connection-actions")
      .element()
      .getBoundingClientRect();
  const status = await scope
    .getBySelector(".agent-connection-actions__status")
    .element()
    .getBoundingClientRect();
  const table = await scope
    .getBySelector(".agent-connection-table")
    .element()
    .getBoundingClientRect();
  expect(actions!.y).toBeGreaterThanOrEqual(table!.y + table!.height);
  expect(
    surface!.y + surface!.height - actions!.y - actions!.height,
  ).toBeLessThan(24);
  expect(surface!.x + surface!.width - status!.x - status!.width).toBeLessThan(
    24,
  );
  await expect
    .poll(() =>
      scope
        .getBySelector(".agent-connection-table__label")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["Runtime"]);
  await expect
    .poll(() =>
      scope
        .getBySelector(".agent-connection-table__group-label")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["Authentication method"]);
  await expect
    .poll(() => scope.getByText("Managed by", { exact: false }).length)
    .toBe(0);
  const authGroup = scope.getBySelector(".agent-connection-table__group");
  const authLabel = await authGroup
    .getBySelector(".agent-connection-table__group-label")
    .element()
    .getBoundingClientRect();
  const authContent = await authGroup
    .getBySelector(".agent-connection-table__group-content")
    .element()
    .getBoundingClientRect();
  expect(authContent!.x).toBeGreaterThanOrEqual(
    authLabel!.x + authLabel!.width - 1,
  );
  expect(Math.abs(authContent!.y - authLabel!.y)).toBeLessThan(1);
  const runtimeButtons = page
    .getBySelector(".agent-runtime-inline")
    .getByRole("button", { exact: false })
    .filter({ hasText: /^(CLI|App)$/ });
  await expect.poll(() => runtimeButtons.length).toBe(2);
  expect(
    (await runtimeButtons.first().element().getBoundingClientRect())!.height,
  ).toBeLessThan(40);
  const account = page.getBySelector(".agent-auth-option").first();
  await expect
    .element(account.getBySelector("strong"))
    .toHaveTextContent("Account");
  await expect
    .element(account.getBySelector(".agent-auth-option__prepared > span"))
    .toHaveTextContent("Signed in");
  await expect
    .element(account.getBySelector(".agent-auth-option__prepared > span"))
    .toHaveAttribute("title", "Local account");
  const name = await account
      .getBySelector("strong")
      .element()
      .getBoundingClientRect(),
    detail = await account
      .getBySelector(".agent-auth-option__prepared")
      .element()
      .getBoundingClientRect();
  expect(
    Math.abs(name!.y + name!.height / 2 - detail!.y - detail!.height / 2),
  ).toBeLessThan(2);
  expect(
    await ((el) => getComputedStyle(el).borderWidth)(
      page.getBySelector(".node-runtime-cell__select").element(),
    ),
  ).toBe("0px");
  expect(
    await ((el) =>
      parseFloat(getComputedStyle(el.querySelector("code")!).fontSize) <
      parseFloat(getComputedStyle(el.querySelector("strong")!).fontSize))(
      page.getBySelector(".node-runtime-cell").element(),
    ),
  ).toBe(true);
  const cell = await page
      .getBySelector(".node-runtime-cell")
      .element()
      .getBoundingClientRect(),
    check = await page
      .getBySelector(".node-runtime-cell b")
      .element()
      .getBoundingClientRect();
  expect(
    Math.abs(check!.y + check!.height / 2 - cell!.y - cell!.height / 2),
  ).toBeLessThan(1);
  const lastTab = agents.getByRole("button", { exact: false }).last();
  await lastTab.element().focus();
  await expect.element(lastTab).toHaveFocus();
  const strip = await agents.element().getBoundingClientRect(),
    last = await lastTab.element().getBoundingClientRect();
  expect(last!.x).toBeGreaterThanOrEqual(strip!.x - 1);
  expect(last!.x + last!.width).toBeLessThanOrEqual(
    strip!.x + strip!.width + 1,
  );
});
test("every declared method is observed while only the selected one is editable", async () => {
  await mount();
  const rows = page.getBySelector(".agent-auth-option");
  await expect.poll(() => rows.length).toBe(2);
  await expect
    .element(rows.first().getBySelector(".agent-auth-option__prepared > span"))
    .toHaveTextContent("Signed in");
  await expect
    .element(rows.nth(1).getBySelector(".agent-requirement-status"))
    .toHaveTextContent("Not configured");
  await expect
    .poll(() => page.getBySelector('input[type="password"]').length)
    .toBe(0);
  await page.getBySelector(".agent-auth-option__choice input").nth(1).click();
  await page
    .getByRole("button", { name: "Disconnect and switch", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".agent-auth-option").length)
    .toBe(2);
  await expect
    .poll(() => page.getBySelector('input[type="password"]').length)
    .toBe(1);
});
test("OpenCode authentication uses a bounded short label", async () => {
  await mount();
  await page
    .getBySelector(".agent-console__tabs button")
    .filter({ hasText: "OpenCode" })
    .click();
  const label = page.getBySelector(".agent-auth-option strong");
  await expect.element(label).toHaveTextContent("Providers");
  expect(
    await ((el) => el.scrollWidth <= el.clientWidth)(label.element()),
  ).toBe(true);
});
test("connected selection cancels without mutation and confirms exactly once", async () => {
  await mount();
  const account = page
    .getBySelector(".agent-auth-option__choice input")
    .first();
  await account.click();
  await expect.element(account).toBeChecked();
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(0);
  await page.getByRole("button", { name: "App", exact: true }).click();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("conversation history are kept");
  await expect
    .element(page.getByRole("button", { name: "CLI", exact: true }))
    .toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  expect(
    await (window as any).calls.filter(
      (c: { command: string }) => c.command === "runtime",
    ),
  ).toEqual([]);
  await page.getByRole("button", { name: "App", exact: true }).click();
  await page
    .getByRole("button", { name: "Disconnect and switch", exact: false })
    .click();
  await expect
    .element(page.getByRole("button", { name: "App", exact: true }))
    .toHaveAttribute("aria-pressed", "true");
  expect(
    await (window as any).calls.filter(
      (c: { command: string }) => c.command === "runtime",
    ),
  ).toHaveLength(1);
  await page.getByRole("button", { name: "App", exact: true }).click();
  expect(
    await (window as any).calls.filter(
      (c: { command: string }) => c.command === "runtime",
    ),
  ).toHaveLength(1);
});
test("running Agent locks configuration choices", async () => {
  await mount();
  await flushSync(() => (window as any).lockConfiguration());
  for (const button of await page
    .getBySelector(".agent-runtime-inline")
    .getByRole("button", { exact: false })
    .filter({ hasText: /^(CLI|App)$/ })
    .all())
    await expect.element(button).toBeDisabled();
  for (const input of await page
    .getBySelector(".agent-auth-option__choice input")
    .all())
    await expect.element(input).toBeDisabled();
  await expect
    .element(
      page.getByText(
        "Stop this Agent’s running task before changing its runtime or authentication.",
        { exact: false },
      ),
    )
    .toBeVisible();
});
test("one Host login observation advances both authentication row and primary action", async () => {
  await mount();
  await flushSync(() => (window as any).requireLogin());
  await page
    .getByLabelText("Authentication method", { exact: true })
    .getByRole("button", { name: "Sign in", exact: true })
    .click();
  await expect
    .element(page.getBySelector(".agent-auth-option").first())
    .toMatchTextContent("Signed in");
  await expect
    .element(page.getByRole("button", { name: "Connect", exact: true }))
    .toBeVisible();
  expect(
    await (window as any).calls.filter(
      (c: { command: string }) =>
        c.command === "get_agent_authentication_inventory",
    ),
  ).toEqual([]);
});
