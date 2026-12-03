import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/subagent-interaction/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("failed answer keeps the native choice available until it is recorded", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      (window as any).fail = true;
    })(),
  );
  await page
    .getByRole("button", { name: "Allow for this session", exact: true })
    .first()
    .click();
  await expect
    .element(
      page
        .getByRole("button", { name: "Allow for this session", exact: true })
        .first(),
    )
    .toBeEnabled();
  await expect
    .element(page.getByText("Read file 1", { exact: true }))
    .toBeVisible();
  expect(await (window as any).requests[0].requestId).toBe("request-1");
  await flushSync(() =>
    (() => {
      (window as any).fail = false;
    })(),
  );
  await page
    .getByRole("button", { name: "Allow for this session", exact: true })
    .first()
    .click();
  await expect
    .element(page.getByText("Read file 2", { exact: true }))
    .toBeVisible();
  expect(
    await (window as any).responses.map((value: any) => value.response),
  ).toEqual([
    { outcome: "selected", optionId: "allow-session-1" },
    { outcome: "selected", optionId: "allow-session-1" },
  ]);
});
test("parent presents each child approval and replies to the original child request", async () => {
  await mount();
  await expect
    .element(page.getByText("Subagent · Inspect source", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByText("Read file 1", { exact: true }))
    .toBeVisible();
  await expect
    .element(page.getByText("/tmp/test-1", { exact: true }))
    .toBeVisible();
  await expect
    .element(
      page
        .getByRole("button", { name: "Allow for this turn", exact: true })
        .first(),
    )
    .toBeVisible();
  await page
    .getByRole("button", { name: "Allow for this session", exact: true })
    .first()
    .click();
  await expect
    .element(page.getByText("Subagent · Check tests", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByText("Read file 2", { exact: true }))
    .toBeVisible();
  await page
    .getByRole("button", { name: "Cancel request", exact: false })
    .click();
  expect(
    await (window as any).responses.map((value: any) => [
      value.sessionId,
      value.requestId,
      value.response,
    ]),
  ).toEqual([
    [
      "parent",
      "request-1",
      { outcome: "selected", optionId: "allow-session-1" },
    ],
    ["parent", "request-2", { outcome: "cancelled" }],
  ]);
});
