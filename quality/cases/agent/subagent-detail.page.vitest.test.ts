import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll, describe } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(
    browserFixtureConfig(new URL("./fixtures/subagent-detail/page.tsx", import.meta.url)),
  );
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
describe("WorkRound touch reading", () => {
  test.override("contextOptions", { hasTouch: true, reducedMotion: "reduce" });
  test("tap and keyboard keep the same read-only node detail in dark and enlarged layouts", async ({ page, annotate }) => {
    await page.goto(url);
    await page.getByRole("button", { name: "Open review" }).tap();
    const node = page.locator('.work-round-node[aria-current="step"]');
    await expect(node).toBeVisible();
    const readCalls = await page.evaluate(() => (window as any).calls.length);
    for (const theme of ["light", "dark"]) {
      await page.evaluate(theme => {
        document.documentElement.dataset.theme = theme;
        document.documentElement.dataset.reducedMotion = "true";
        document.documentElement.style.fontSize = theme === "dark" ? "20px" : "16px";
      }, theme);
      await node.tap();
      const detail = page.locator(".work-round-details");
      await expect(detail).toBeVisible();
      await expect(detail).toContainText("Submission 1");
      const bounds = await detail.boundingBox();
      const header = await page.locator(".workspace-page-header:visible").boundingBox();
      expect(bounds!.y).toBeGreaterThanOrEqual(header!.y + header!.height);
      await annotate(`workround-${theme}-touch-reduced-motion`, { body: await page.screenshot(), contentType: "image/png" });
      await detail.getByRole("button", { name: "Close", exact: true }).tap();
      await expect(detail).toHaveCount(0);
      await expect(node).toBeFocused();
    }
    expect(await page.evaluate(() => (window as any).calls.length)).toBe(readCalls);
  });
});
