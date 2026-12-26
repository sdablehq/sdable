import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/definition-content/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("review, detail, and historical reading share projection without changing recorded text", async () => {
  await mount();
  const review = page.getByRole("region", { name: "review", exact: false });
  const current = page.getByRole("region", { name: "current", exact: false });
  const history = page.getByRole("region", { name: "history", exact: false });
  await expect.element(review).toMatchTextContent("为什么");
  await expect
    .element(review)
    .toMatchTextContent("当 changed, MAYBE inspect original");
  await expect.element(review).toMatchTextContent("新增验收项");
  await expect
    .element(history)
    .toMatchTextContent("当 changed, MAYBE inspect original");
  await current.getByRole("tab", { name: "Proposal", exact: false }).click();
  await expect
    .element(current)
    .toMatchTextContent("当 changed, MAYBE inspect original");
  await current.getByRole("tab", { name: "Specs", exact: false }).click();
  await current.getBySelector(".spec-impact-row summary").click();
  await expect.element(current).toMatchTextContent("新增验收项");
  await expect.element(current).toMatchTextContent("Board");
  expect(await (window as any).first.proposal).toBe(
    "## Why\n\nWHEN changed, MAYBE inspect original",
  );
  await flushSync(() => (window as any).updateCurrent());
  await expect.element(current).toMatchTextContent("修改验收项");
  await expect.element(history).toMatchTextContent("新增验收项");
  await expect.element(history).not.toMatchTextContent("Second rule");
});
