import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/chat-capability-views/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";

async function mount() {
  const container = document.body.appendChild(document.createElement("div"));
  await mountFixture(container);
}

test("confirmed Definition displays execution progress and its created Change", async () => {
  await mount();
  await expect.element(page.getBySelector(".definition-review")).toBeVisible();
  await expect
    .poll(() => page.getBySelector(".action-execution-card").length)
    .toBe(0);
  await page.getByRole("button", { name: "确认", exact: true }).click();
  const execution = page.getBySelector(".action-execution-card");
  const created = page.getBySelector(".created-change-card");
  await expect.element(execution).toMatchTextContent("定义 Change");
  await expect.element(execution).toMatchTextContent("进行中");
  await expect.element(execution).toMatchTextContent("spec.md");
  await expect.element(created).toMatchTextContent("已创建");
  await expect
    .element(created.getBySelector("h3"))
    .toHaveTextContent("Change 示例");
});
