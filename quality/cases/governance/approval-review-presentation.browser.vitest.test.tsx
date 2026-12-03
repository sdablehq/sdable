import "../../fixtures/browser/browser-component";
import "../../../apps/desktop/src/styles/app.scss";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/approval-review-presentation/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("native automatic review preserves denied, timeout, and aborted outcomes without an invented retry", async () => {
  await mount();
  await expect
    .element(page.getByText("Denied by native review", { exact: false }))
    .toBeVisible();
  await page.getBySelector(".assistant-activity__item > summary").click();
  await expect
    .element(
      page.getByText("Native review reason: Network access was denied", {
        exact: false,
      }),
    )
    .toBeVisible();
  const reason = document.querySelector<HTMLElement>(".assistant-activity__review-note")!;
  expect(getComputedStyle(reason).marginBlock).toBe("0px");
  const rawData = document.querySelector<HTMLDetailsElement>(".tool-details__raw")!;
  expect(rawData.open).toBe(false);
  await page.getBySelector(".tool-details__raw > summary").click();
  await expect.element(page.getBySelector(".tool-details__raw pre").last()).toBeVisible();
  const output = JSON.parse(rawData.querySelector(".tool-details__raw section:last-child pre")!.textContent!);
  expect(output.review.status).toBe("denied");
  await expect
    .element(
      page.getByText(/No verified native retry action/, { exact: false }),
    )
    .toBeVisible();
  await expect
    .poll(
      () => page.getByRole("button", { name: /retry/i, exact: false }).length,
    )
    .toBe(0);
  await page
    .getByRole("button", { name: "Timeout fixture", exact: false })
    .click();
  await expect
    .element(page.getByText("Review timed out", { exact: false }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByText(/No verified native retry action/, { exact: false })
          .length,
    )
    .toBe(0);
  await page
    .getByRole("button", { name: "Abort fixture", exact: false })
    .click();
  await expect
    .element(page.getByText("Review aborted", { exact: false }))
    .toBeVisible();
});
