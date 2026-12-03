import { expect } from "@playwright/test";
import { test } from "../../fixtures/browser/ui-test.ts";
import { browserFixtureConfig, prepareBrowserFixture } from "../../config/browser-fixture.ts";
const entry = new URL("./fixtures/markdown-worker-build/entry.ts", import.meta.url);
test("production Vite executes the real parser Worker", async ({ page }) => {
  const server = await prepareBrowserFixture(browserFixtureConfig(entry));
  try {
    await page.goto(server.resolvedUrls!.local[0]!);
    await expect(page.locator("output")).toHaveAttribute("data-state", "ready");
    const production = await page.locator("output").textContent();
    expect(production).toContain("built worker");
    expect(production).toContain("https://example.com");

  } finally { await server.close(); }
});
