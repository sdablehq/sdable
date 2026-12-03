import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { flushSync } from "react-dom";
import { page, userEvent } from "vitest/browser";
import { mountFixture } from "./fixtures/definition-reference-links/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("the complete plan exposes its documents and supports tab keyboard navigation", async () => {
  await mount();
  const card = page.getBySelector(".definition-review");
  await (card
    .getByRole("tab", { name: "Tasks", exact: true })
    .element()
    .focus(),
  userEvent.keyboard("{Home}"));
  await expect
    .element(card.getByRole("tab", { name: "Overview", exact: false }))
    .toHaveFocus();
  await (card
    .getByRole("tab", { name: "Overview", exact: false })
    .element()
    .focus(),
  userEvent.keyboard("{ArrowRight}"));
  await expect
    .element(card.getByRole("tabpanel", { exact: false }))
    .toHaveTextContent("Read the plan");
  await card.getByRole("tab", { exact: false }).nth(2).click();
  await expect
    .element(card.getByRole("tabpanel", { exact: false }))
    .toHaveTextContent("Late proposal");
  await card.getByRole("tab", { exact: false }).nth(3).click();
  await expect
    .poll(() => card.getBySelector(".definition-review__pending").length)
    .toBe(0);
  await expect
    .element(card.getByRole("tabpanel", { exact: false }))
    .toHaveTextContent("This plan does not change any project specs.");
  await card.getByRole("tab", { name: "Overview", exact: false }).click();
  for (const content of [
    "Read the plan",
    "Late proposal",
    "Task arrived first",
    "Design",
  ])
    await expect
      .element(card.getByRole("tabpanel", { exact: false }))
      .toMatchTextContent(content);
  await expect
    .poll(() => card.getBySelector(".definition-review__pending").length)
    .toBe(0);
  for (const theme of ["light", "dark"]) {
    await flushSync(() =>
      ((theme) => (document.documentElement.dataset.theme = theme))(theme),
    );
  }
});
test("external links retain application on failure, retry, keyboard and middle click", async () => {
  await mount();
  const originalUrl = location.href;
  const link = page.getByRole("link", { name: /Apple/, exact: false });
  await expect.element(link).toMatchTextContent("www.apple.com");
  await link.click();
  await expect
    .element(page.getBySelector(".error-notification"))
    .toMatchTextContent("Browser launch failed");
  expect(location.href).toBe(originalUrl);
  await flushSync(() =>
    (() => {
      (window as any).fail = false;
    })(),
  );
  await page
    .getByRole("button", { name: /Dismiss error|关闭错误提示/, exact: false })
    .click();
  await link.click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(0);
  await link.element().focus();
  await (link.element().focus(), userEvent.keyboard("{Enter}"));
  await link.click({ button: "middle" });
  await link.click({ modifiers: ["Meta"] });
  const calls = await (window as any).calls.filter(
    (call: any) => call.command === "open_external_url",
  );
  expect(calls).toHaveLength(5);
  expect(
    calls.every(
      (call: any) =>
        call.command === "open_external_url" &&
        call.args.url === "https://www.apple.com/airpods/",
    ),
  ).toBe(true);
  expect(location.href).toBe(originalUrl);
  await expect
    .poll(() => page.getByRole("link", { name: "local", exact: true }).length)
    .toBe(0);
  await expect
    .poll(() => page.getByRole("link", { name: "script", exact: true }).length)
    .toBe(0);
  await expect
    .poll(
      () => page.getByRole("link", { name: "credentials", exact: true }).length,
    )
    .toBe(0);
});
test("web preview opens an independent browsing context", async () => {
  const originalUrl = location.href;
  await mount();
  await flushSync(() =>
    (() => {
      delete (window as any).__TAURI_INTERNALS__;
      (window as any).opened = [];
      window.open = (...args: any[]) => {
        (window as any).opened.push(args);
        return null;
      };
    })(),
  );
  await page.getByRole("link", { name: /Apple/, exact: false }).click();
  expect(await (window as any).opened).toEqual([
    ["https://www.apple.com/airpods/", "_blank", "noopener,noreferrer"],
  ]);
  expect(location.href).toBe(originalUrl);
});
