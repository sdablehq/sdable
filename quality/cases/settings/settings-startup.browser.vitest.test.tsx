import "@desktop/styles/app.scss";
import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/settings-startup/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("saved Node appears without choosing and settings navigation never redetects", async () => {
  await mount();
  await vi.waitFor(() =>
    expect(typeof (window as any).finish === "function").toBeTruthy(),
  );
  await flushSync(() => (window as any).finish());
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/saved/node");
  await expect
    .poll(() => page.getBySelector(".node-runtime-cell code").length)
    .toBe(2);
  for (const card of document.querySelectorAll(".node-runtime-cell__select")) {
    const path = card.querySelector("code")!;
    const npm = card.querySelector("small")!;
    expect(path.getBoundingClientRect().top).toBeGreaterThanOrEqual(npm.getBoundingClientRect().bottom);
  }
  await page.getBySelector(".node-runtime-cell.active").click();
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/saved/node");
  await page.getByText("Toggle settings", { exact: false }).click();
  await page.getByText("Toggle settings", { exact: false }).click();
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/saved/node");
  expect(await (window as any).calls).toBe(1);
});
test("late startup cannot replace newer selection", async () => {
  await mount();
  await page.getByText("New selection", { exact: false }).click();
  await flushSync(() => (window as any).finish());
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/new/node");
});
test("startup failure stays visible and explicit refresh recovers", async () => {
  await mount();
  await vi.waitFor(() =>
    expect(typeof (window as any).fail === "function").toBeTruthy(),
  );
  await flushSync(() => (window as any).fail());
  await page
    .getBySelector(".error-projection__details > summary")
    .first()
    .click();
  await expect
    .element(page.getByText(/startup offline/, { exact: false }).first())
    .toBeVisible();
  await page.getByRole("button", { name: "Refresh", exact: true }).click();
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/new/node");
});
test("folder action does not select and recovers after failure", async () => {
  await mount();
  await vi.waitFor(() =>
    expect(typeof (window as any).finish === "function").toBeTruthy(),
  );
  await flushSync(() => (window as any).finish());
  const other = page
    .getBySelector(".node-runtime-cell")
    .filter({ hasText: "/other/node" });
  await flushSync(() =>
    (() => {
      (window as any).folderFails = true;
    })(),
  );
  await other
    .getByRole("button", { name: "Open folder", exact: false })
    .click();
  await page
    .getBySelector(".error-notification .error-projection__details > summary")
    .click();
  await expect
    .element(
      page
        .getBySelector(".error-notification")
        .getByText("folder unavailable", { exact: true }),
    )
    .toBeVisible();
  await page
    .getBySelector(".error-notification .error-projection__details > summary")
    .click();
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/saved/node");
  await flushSync(() =>
    (() => {
      (window as any).folderFails = false;
    })(),
  );
  await other
    .getByRole("button", { name: "Open folder", exact: false })
    .click();
  const notification = page
    .getBySelector(".error-notification")
    .filter({ hasText: "folder unavailable" });
  await expect.poll(() => notification.length).toBe(1);
  await notification
    .getByRole("button", { name: /Dismiss error|关闭错误提示/, exact: false })
    .click();
  await expect
    .poll(() => page.getByText(/folder unavailable/, { exact: false }).length)
    .toBe(0);
  expect(await (window as any).folderCalls).toEqual([
    {
      command: "reveal_node_runtime_directory",
      args: { command: "/other/node" },
    },
    {
      command: "reveal_node_runtime_directory",
      args: { command: "/other/node" },
    },
  ]);
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/saved/node");
  await other.getBySelector(".node-runtime-cell__select").click();
  await expect
    .element(page.getBySelector(".node-runtime-cell.active"))
    .toMatchTextContent("/new/node");
});
