import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/execution-content/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("completed chat cards keep recorded failures and human follow-up visible", async () => {
  await mount();
  const ordinary = page.getByTestId("ordinary-completed");
  await expect
    .poll(() => ordinary.getBySelector(".execution-content").length)
    .toBe(0);
  await expect
    .element(ordinary.getByRole("button", { name: "View steps", exact: false }))
    .toBeVisible();
  await ordinary
    .getByRole("button", { name: "View steps", exact: false })
    .click();
  for (const testId of [
    "completed-failed-step",
    "completed-blocker",
    "completed-human-blocker",
  ]) {
    const card = page.getByTestId(testId!);
    await expect
      .element(card.getBySelector(".execution-content"))
      .toBeVisible();
    await expect
      .poll(
        () =>
          card.getByRole("button", { name: "View steps", exact: false }).length,
      )
      .toBe(0);
    await expect
      .element(card.getByRole("alert", { exact: false }))
      .toBeVisible();
  }
});
test("progress and chat retain the recorded execution body", async () => {
  await mount();
  const progress = page.getByTestId("recorded-progress");
  const chat = page.getByTestId("recorded-chat");
  for (const entry of [progress, chat]) {
    await expect
      .element(entry.getByRole("alert", { exact: false }))
      .toMatchTextContent("Recorded startup failure");
    await expect
      .poll(
        () =>
          entry.getBySelector(
            '.status-list li[data-status="dependency-blocked"]',
          ).length,
      )
      .toBe(1);
    await entry
      .getByRole("button", { name: "Progress details", exact: true })
      .click();
    await expect
      .element(entry.getBySelector(".progress-steps pre"))
      .toMatchTextContent("Recorded startup failure");
  }
  await flushSync(() => window.executionContentFixture.damage());
  for (const entry of [progress, chat]) {
    await expect
      .element(entry.getBySelector(".progress-steps__errors"))
      .toMatchTextContent("Unknown dependency: root → missing");
    await expect
      .element(entry.getBySelector(".progress-steps pre"))
      .toMatchTextContent("Still recorded");
    await expect
      .element(entry.getByRole("alert", { exact: false }))
      .toMatchTextContent("Still recorded");
  }
});
