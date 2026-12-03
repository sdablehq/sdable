import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/evidence-review-rail/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("review provenance never creates Rail rows or replaces real delegated children", async () => {
  await mount();
  await flushSync(() =>
    (window as any).addReviews([
      (window as any).review("review-a1", "worker-a", 1),
      (window as any).review("review-b1", "worker-b", 1),
      (window as any).review("review-unknown", null, null),
    ]),
  );
  const groups = page.getBySelector(".subagent-rail-group");
  await expect.poll(() => groups.length).toBe(1);
  const toggle = groups.getByRole("button", { name: /sessions/, exact: false });
  if ((await toggle.element().getAttribute("aria-expanded")) !== "true")
    await toggle.click();
  await expect
    .poll(() => groups.getBySelector(".global-work-item--subagent").length)
    .toBe(1);
  await expect
    .element(groups.getBySelector(".global-work-item--subagent"))
    .toMatchTextContent("Delegated task 1");
  await expect
    .poll(
      () =>
        page
          .getBySelector(".chat-change-group .global-work-item")
          .filter({ hasText: "Untrusted source title" }).length,
    )
    .toBe(0);
});
