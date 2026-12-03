import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import { createFixture } from "./fixtures/change-description-presentation/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  await render(createFixture());
}

test("deleted and own changes are excluded while eligible stages remain", async () => {
  await mount();
  await expect
    .poll(() =>
      page
        .getBySelector(".choice-row")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["Running", "Ready", "Done"]);
});
test("shared Principle layout preserves selection, frozen keys and disabled writes", async () => {
  await mount();
  await expect
    .element(page.getBySelector("#editable input").first())
    .toBeChecked();
  await expect
    .element(page.getBySelector("#editable input").first())
    .toBeDisabled();
  await page
    .getBySelector("#editable")
    .getByLabelText("Optional rule", { exact: false })
    .click();
  await expect.element(page.getBySelector("output")).toHaveTextContent("opt");
  await page
    .getBySelector("#editable")
    .getByLabelText("Optional rule", { exact: false })
    .click();
  await expect.element(page.getBySelector("output")).toBeEmptyDOMElement();
  await expect
    .poll(() => page.getBySelector("#readonly .detail-principle-choice").length)
    .toBe(3);
  await expect
    .element(page.getBySelector("#readonly"))
    .not.toMatchTextContent("Later base");
  await expect
    .element(page.getBySelector("#readonly"))
    .toMatchTextContent("missing");
  for (const input of await page
    .getBySelector("#readonly input, #saving input")
    .all())
    await expect.element(input).toBeDisabled();
});
