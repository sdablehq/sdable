import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/composer-selectors/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
beforeEach(async () => {
  await mount();
  await vi.waitFor(() => expect(Boolean((window as any).setView)).toBeTruthy());
});
test("single Agent opens without a status subtitle and keyboard remains usable", async () => {
  const trigger = page.getBySelector(
    "button.model-selector__trigger[aria-label=agentLabel]",
  );
  await trigger.click();
  await expect
    .element(page.getByRole("option", { name: /Codex/, exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByRole("option", { name: "Codex", exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".model-selector__description").length)
    .toBe(0);
  await userEvent.keyboard("{Escape}");
  await trigger.element().focus();
  await userEvent.keyboard("{ArrowDown}");
  await expect
    .element(page.getByRole("option", { name: /Codex/, exact: false }))
    .toBeVisible();
});
test("bound Agent details stay inspectable without permitting rebinding", async () => {
  const trigger = page.getByRole("combobox", { name: "agentLabel", exact: true });
  await flushSync(() => (window as any).setView({ bound: true, multiple: true }));
  const commandsBefore = [...(window as any).commands];
  await trigger.click();
  const option = page.getByRole("option");
  expect(option.length).toBe(1);
  await expect.element(option.getByText("Codex", { exact: true })).toBeVisible();
  await expect.element(option.getByText("Agent available", { exact: true })).toBeVisible();
  await expect.element(option).toHaveAttribute("aria-disabled", "true");
  await userEvent.keyboard("{Enter}{Escape}");
  await flushSync(() => (window as any).setView({ offline: true }));
  trigger.element().focus();
  await userEvent.keyboard("{ArrowDown}");
  await expect.element(option.getByText("codex", { exact: true })).toBeVisible();
  await expect.element(option.getByText("Agent temporarily unavailable", { exact: true })).toBeVisible();
  await option.click({ force: true });
  await userEvent.keyboard("{Enter}{Escape}");
  await expect.element(trigger).toHaveFocus();
  expect((window as any).agentChanges).toEqual([]);
  expect((window as any).commands).toEqual(commandsBefore);
});
test("running permission selection preserves actual current IPC input and changes the next submission", async () => {
  await flushSync(() => (window as any).setView({ bound: true }));
  await page
    .getByRole("combobox", { name: "permissionModeLabel", exact: true })
    .click();
  await page
    .getByRole("option", { name: "requestApprovalLabel", exact: true })
    .click();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("first");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect
    .element(page.getByRole("button", { name: "stopLabel", exact: true }))
    .toBeVisible();
  const permission = page.getByRole("combobox", {
    name: "permissionModeLabel",
    exact: true,
  });
  await expect.element(permission).toBeEnabled();
  await expect
    .poll(() => page.getBySelector(".agent-permission-selection select").length)
    .toBe(0);
  await permission.element().focus();
  await (permission.element().focus(), userEvent.keyboard("{ArrowDown}"));
  await userEvent.keyboard("{Escape}");
  await expect
    .poll(() => page.getByRole("listbox", { exact: false }).length)
    .toBe(0);
  await expect.element(permission).toHaveTextContent("requestApprovalLabel");
  await (permission.element().focus(), userEvent.keyboard("{ArrowDown}"));
  await expect
    .element(page.getByRole("option", { name: "fullAccessLabel", exact: true }))
    .toBeVisible();
  await userEvent.keyboard("{ArrowDown}");
  await userEvent.keyboard("{ArrowDown}");
  await userEvent.keyboard("{Enter}");
  await expect.element(permission).toHaveTextContent("fullAccessLabel");
  await expect
    .poll(() => page.getByRole("listbox", { exact: false }).length)
    .toBe(0);
  expect(
    await (window as any).calls.map((x: any) => [x.content, x.permissionMode]),
  ).toEqual([["first", "requestApproval"]]);
  await flushSync(() => (window as any).finish());
  await expect
    .element(page.getByRole("button", { name: "sendLabel", exact: true }))
    .toBeVisible();
  await input.fill("second");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.poll(() => (window as any).calls.length).toBe(2);
  expect(
    await (window as any).calls.map((x: any) => [x.content, x.permissionMode]),
  ).toEqual([
    ["first", "requestApproval"],
    ["second", "fullAccess"],
  ]);
});
for (const adapter of ["cursor", "opencode"]) {
  test(`${adapter} capabilities supply the default permission and submitted input`, async () => {
    const permissionModes =
      adapter === "opencode"
        ? ["requestApproval"]
        : ["requestApproval", "fullAccess"];
    await flushSync(() =>
      (({ adapter, permissionModes }) =>
        (window as any).setView({ adapter, permissionModes }))({
        adapter,
        permissionModes,
      }),
    );
    const selection = page.getByRole("combobox", {
      name: "permissionModeLabel",
      exact: true,
    });
    await expect.element(selection).toHaveTextContent("requestApprovalLabel");
    await selection.click();
    await expect
      .poll(() =>
        page
          .getByRole("option")
          .elements()
          .map((element) => element.textContent),
      )
      .toEqual(permissionModes.map((mode) => mode + "Label"));
    await userEvent.keyboard("{Escape}");
    await page
      .getByPlaceholder("inputPlaceholder", { exact: false })
      .fill("supported default");
    await expect
      .element(page.getByRole("button", { name: "sendLabel", exact: true }))
      .toBeEnabled();
    await (page
      .getByPlaceholder("inputPlaceholder", { exact: false })
      .element()
      .focus(),
    userEvent.keyboard("{Enter}"));
    await expect
      .poll(() => (window as any).calls.map((call: any) => call.permissionMode))
      .toEqual(["requestApproval"]);
  });
}
test("switching Agent capabilities projects one safe permission into the control and IPC", async () => {
  const selection = page.getByRole("combobox", {
    name: "permissionModeLabel",
    exact: true,
  });
  await expect.element(selection).toHaveTextContent("approveForMeLabel");
  await flushSync(() =>
    (window as any).setView({
      adapter: "cursor",
      permissionModes: ["requestApproval", "fullAccess"],
    }),
  );
  await expect.element(selection).toHaveTextContent("requestApprovalLabel");
  await selection.click();
  await expect
    .poll(
      () =>
        page.getByRole("option", { name: "approveForMeLabel", exact: true })
          .length,
    )
    .toBe(0);
  await userEvent.keyboard("{Escape}");
  await page
    .getByPlaceholder("inputPlaceholder", { exact: false })
    .fill("after switching Agent");
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect
    .poll(() => (window as any).calls.map((call: any) => call.permissionMode))
    .toEqual(["requestApproval"]);
});
test("Agent capability changes preserve a supported Human permission choice", async () => {
  const selection = page.getByRole("combobox", {
    name: "permissionModeLabel",
    exact: true,
  });
  await selection.click();
  await page
    .getByRole("option", { name: "fullAccessLabel", exact: true })
    .click();
  await flushSync(() =>
    (window as any).setView({
      adapter: "cursor",
      permissionModes: ["requestApproval", "fullAccess"],
    }),
  );
  await expect.element(selection).toHaveTextContent("fullAccessLabel");
  await page
    .getByPlaceholder("inputPlaceholder", { exact: false })
    .fill("explicit retained permission");
  await (page
    .getByPlaceholder("inputPlaceholder", { exact: false })
    .element()
    .focus(),
  userEvent.keyboard("{Enter}"));
  await expect
    .poll(() => (window as any).calls.map((call: any) => call.permissionMode))
    .toEqual(["fullAccess"]);
});
test("missing permission capabilities block input and direct submission, then recover from capabilities", async () => {
  await flushSync(() => (window as any).setView({ permissionModes: [] }));
  await expect
    .poll(
      () =>
        page.getByRole("combobox", { name: "permissionModeLabel", exact: true })
          .length,
    )
    .toBe(0);
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  const send = page.getByRole("button", { name: "sendLabel", exact: true });
  await input.fill("preserved draft");
  await expect.element(send).toBeDisabled();
  await flushSync(() =>
    ((element: HTMLButtonElement) => element.click())(
      send.element() as HTMLButtonElement,
    ),
  );
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  expect(await (window as any).submitDirectly()).toEqual({
    kind: "admission-failed",
  });
  expect(await (window as any).calls).toEqual([]);
  await expect.element(input).toHaveValue("preserved draft");
  await flushSync(() =>
    (window as any).setView({
      permissionModes: ["requestApproval", "fullAccess"],
    }),
  );
  await expect
    .element(
      page.getByRole("combobox", { name: "permissionModeLabel", exact: true }),
    )
    .toHaveTextContent("requestApprovalLabel");
  await expect.element(send).toBeEnabled();
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect
    .poll(() => (window as any).calls.map((call: any) => call.permissionMode))
    .toEqual(["requestApproval"]);
});
test("full access capability alone requires an explicit Human selection", async () => {
  await flushSync(() =>
    (window as any).setView({ permissionModes: ["fullAccess"] }),
  );
  const selection = page.getByRole("combobox", {
    name: "permissionModeLabel",
    exact: true,
  });
  await expect.element(selection).toHaveTextContent("permissionModeLabel");
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  const send = page.getByRole("button", { name: "sendLabel", exact: true });
  await input.fill("explicit access only");
  await expect.element(send).toBeDisabled();
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  expect(await (window as any).calls).toEqual([]);
  await selection.click();
  await expect
    .poll(() =>
      page
        .getByRole("option", { exact: false })
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["fullAccessLabel"]);
  await page
    .getByRole("option", { name: "fullAccessLabel", exact: true })
    .click();
  await expect.element(selection).toHaveTextContent("fullAccessLabel");
  await expect.element(send).toBeEnabled();
  await send.click();
  await expect
    .poll(() => (window as any).calls.map((call: any) => call.permissionMode))
    .toEqual(["fullAccess"]);
});
