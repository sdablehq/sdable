import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { expect, type Locator } from "@playwright/test";
let server: PreparedBrowserFixture;
export let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(
    browserFixtureConfig(new URL("./entry.tsx", import.meta.url)),
  );
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
type Divider = { visible: boolean; width: number };
const dividerMetrics = (button: Locator): Promise<Divider[]> =>
  button.evaluate((element) =>
    ["::before", "::after"].map((pseudo) => {
      const line = getComputedStyle(element, pseudo);
      return {
        visible:
          line.content !== "none" &&
          line.display !== "none" &&
          parseFloat(line.width) > 0 &&
          parseFloat(line.height) > 0,
        width: parseFloat(line.width),
      };
    }),
  );
export const visibleDividers = async (button: Locator) =>
  (await dividerMetrics(button)).filter((line) => line.visible).length;
export async function expectVisibleFocusRing(button: Locator) {
  await expect(button).toHaveCSS("outline-style", "solid");
  await expect(button).toHaveCSS("outline-width", "2px");
  await expect(button).toHaveCSS("outline-offset", "2px");
  expect(await button.evaluate(el => {
    const rect = el.getBoundingClientRect();
    for (let parent = el.parentElement; parent; parent = parent.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(parent);
      const box = parent.getBoundingClientRect();
      if (overflowX !== "visible" && (rect.left - 4 < box.left || rect.right + 4 > box.right)) return false;
      if (overflowY !== "visible" && (rect.top - 4 < box.top || rect.bottom + 4 > box.bottom)) return false;
    }
    return true;
  })).toBe(true);
}
export async function expectSharedAreaTitle(button: Locator) {
  const dividers = await dividerMetrics(button);
  expect(dividers.filter((line) => line.visible)).toHaveLength(2);
  expect(Math.abs(dividers[0]!.width - dividers[1]!.width)).toBeLessThan(1);
  const buttonBox = (await button.boundingBox())!;
  const headerBox = (await button.locator("..").boundingBox())!;
  expect(buttonBox.width).toBeCloseTo(headerBox.width, 1);
  expect(buttonBox.x).toBeCloseTo(headerBox.x, 1);
  const titleBox = (await button
    .locator(".chat-change-group__title")
    .boundingBox())!;
  expect(
    Math.abs(
      titleBox.x + titleBox.width / 2 - (buttonBox.x + buttonBox.width / 2),
    ),
  ).toBeLessThan(2);
}
