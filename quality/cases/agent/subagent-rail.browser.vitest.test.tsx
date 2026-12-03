import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/subagent-rail/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("first child expands current parent once and manual collapse survives activity", async () => {
  await mount();
  await expect
    .poll(() => page.getBySelector(".subagent-rail-group__toggle").length)
    .toBe(0);
  await flushSync(() => (window as any).addChildren(1));
  const toggle = page.getByRole("button", {
    name: "Collapse sessions",
    exact: false,
  });
  await expect.element(toggle).toHaveAttribute("aria-expanded", "true");
  await toggle.click();
  await expect
    .poll(() => page.getBySelector(".global-work-item--subagent").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".subagent-rail-group__parent .global-work-item__running",
        ).length,
    )
    .toBe(1);
  await flushSync(() => (window as any).updateChild());
  await flushSync(() => (window as any).addChildren(1));
  await expect
    .poll(() => page.getBySelector(".global-work-item--subagent").length)
    .toBe(0);
  await (page
    .getByRole("button", { name: "Expand sessions", exact: false })
    .element()
    .focus(),
  userEvent.keyboard("{Enter}"));
  await expect
    .poll(() => page.getBySelector(".global-work-item--subagent").length)
    .toBe(2);
  await page.getByRole("button", { name: "Task 1", exact: false }).click();
  expect(await (window as any).selection()).toEqual({
    selected: "parent",
    viewed: "child-1",
  });
  await page.getByRole("button", { name: "Parent", exact: false }).click();
  expect(await (window as any).selection()).toEqual({
    selected: "parent",
    viewed: null,
  });
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".global-work-item--subagent .global-work-item__completion-pending",
        ).length,
    )
    .toBe(0);
  await flushSync(() => (window as any).setChildRunning(false));
  await expect
    .poll(() => page.getBySelector(".global-work-item--subagent").length)
    .toBe(2);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".global-work-item--subagent .global-work-item__running",
        ).length,
    )
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".subagent-rail-group__parent .global-work-item__running",
        ).length,
    )
    .toBe(0);
});
test("children stay in creation order and reveal ten per batch", async () => {
  await mount();
  await flushSync(() => (window as any).addChildren(12));
  const children = page.getBySelector(".global-work-item--subagent");
  await expect.poll(() => children.length).toBe(10);
  await expect.element(children.first()).toMatchTextContent("Task 1");
  await expect.element(children.last()).toMatchTextContent("Task 10");
  await page.getByRole("button", { name: "Show more", exact: false }).click();
  await expect.poll(() => children.length).toBe(12);
  await expect.element(children.last()).toMatchTextContent("Task 12");
});
