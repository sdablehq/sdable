import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/definition-revision/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("a rejected concurrent edit preserves exact text and its original basis", async () => {
  await mount();
  await page
    .getByRole("button", { name: "Edit Description", exact: true })
    .click();
  await page
    .getByRole("textbox", { exact: false })
    .fill("Keep this unsaved Human input");
  await flushSync(() =>
    (() => {
      (window as any).rejectRequest = true;
      (window as any).updateChange({
        id: "c",
        projectId: "p",
        stage: "Running",
        revision: 5,
        description: "Another edit",
      });
    })(),
  );
  await page.getByRole("button", { name: "Save edit", exact: true }).click();
  await expect
    .element(page.getByRole("textbox", { exact: false }))
    .toHaveValue("Keep this unsaved Human input");
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await expect
    .poll(
      () => page.getBySelector(".definition-revision .error-projection").length,
    )
    .toBe(0);
  const calls = await (window as any).calls;
  expect(calls).toHaveLength(1);
  expect(calls[0].args).toMatchObject({
    operation: "edit",
    expectedRevision: 4,
    description: "Keep this unsaved Human input",
  });
  await page.getByRole("button", { name: "Cancel edit", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await page
    .getByRole("button", { name: "Edit Description", exact: true })
    .click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  expect(await (window as any).calls).toHaveLength(1);
});
