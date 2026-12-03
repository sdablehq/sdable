import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/input-focus/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
beforeEach(async () => {
  await mount();
});
async function preservesChosenFocus() {
  await page.getBySelector("#other").element().focus();
  await flushSync(() => (window as any).rerender());
  await expect.element(page.getBySelector("#other")).toHaveFocus();
}
test("API key explicit edit focuses and successful save reopens", async () => {
  await page.getByRole("button", { name: "api", exact: true }).click();
  await page
    .getByRole("button", { name: "Replace stored API key", exact: true })
    .click();
  const input = page.getBySelector('input[type="password"]');
  await expect.element(input).toHaveFocus();
  await userEvent.keyboard("test-only-key");
  await expect.element(input).toHaveValue("test-only-key");
  await preservesChosenFocus();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => input.length).toBe(0);
  await page
    .getByRole("button", { name: "Replace stored API key", exact: true })
    .click();
  await expect.element(input).toHaveFocus();
});
test("existing Principle and confirmation focus remains correct", async () => {
  await page.getByRole("button", { name: "principle", exact: true }).click();
  await page
    .getByRole("button", { name: "Create principle", exact: true })
    .click();
  await expect.element(page.getBySelector("#principle-title")).toHaveFocus();
  await userEvent.keyboard(" typed");
  await expect
    .element(page.getBySelector("#principle-title"))
    .toHaveValue("Existing principle typed");
  await preservesChosenFocus();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getBySelector(".principle-card__body").click();
  await page
    .getByRole("button", { name: "Edit: Principle content", exact: false })
    .click();
  await expect.element(page.getBySelector("#principle-content")).toHaveFocus();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "confirmation", exact: true }).click();
  await page
    .getByRole("button", { name: /changes|adjust|custom/i, exact: false })
    .last()
    .click();
  const input = page.getBySelector(".plan-confirmation-card textarea");
  await expect.element(input).toHaveFocus();
  await userEvent.keyboard("Adjustment");
  await expect.element(input).toHaveValue("Adjustment");
  await preservesChosenFocus();
});
test("existing interrupted Human message edit focuses and can reopen", async () => {
  await page.getByRole("button", { name: "message", exact: true }).click();
  await page.getBySelector(".assistant-message--user").hover();
  await page.getByRole("button", { name: "editLabel", exact: true }).click();
  const input = page.getBySelector(".assistant-message__edit textarea");
  await expect.element(input).toHaveFocus();
  await userEvent.keyboard(" typed");
  await expect.element(input).toHaveValue(" typedOriginal");
  await preservesChosenFocus();
  await page
    .getByRole("button", { name: "editCancelLabel", exact: true })
    .click();
  await page.getBySelector(".assistant-message--user").hover();
  await page.getByRole("button", { name: "editLabel", exact: true }).click();
  await expect.element(input).toHaveFocus();
});
