import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/session-speed/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]! + "?scenario=evidence-long";
});
afterAll(() => server?.close());
for (const space of ["Changes", "Settings"])
  for (const speed of ["Fast", "Standard"])
    test(
      space +
        " New Session preserves configured " +
        speed +
        " and requests fresh Host resolution on submit",
      async ({ page }) => {
        const errors: string[] = [];
        page.on("pageerror", (error) => errors.push(error.message));
        await page.addInitScript(() =>
          localStorage.setItem("sdable.locale", "en-US"),
        );
        await page.goto(url + (speed === "Standard" ? "&standard=1" : ""));
        if (space === "Settings") {
          await page.getByRole("button", { name: "Settings", exact: true }).click();
          await page.locator("[data-conversations-trigger]").click();
          await expect(page.locator(".desk-drawer")).toBeVisible();
          await expect(page.locator(".desk-drawer .chat-rail-new-session-region")).toHaveCount(0);
        }
        await page.locator(".desk-create .chat-rail-new-session").click();
        await expect(
          page.locator(".assistant-composer .agent-model-selection__trigger"),
        ).toHaveText(/Model · high/);
        await expect(
          page.getByRole("img", { name: "Speed: " + speed, exact: true }),
        ).toBeVisible();
        const input = page.locator(".assistant-composer textarea");
        await input.fill("First message");
        await input.press("Enter");
        await expect
          .poll(() => page.evaluate(() => (window as any).calls.length))
          .toBe(1);
        expect(
          await page.evaluate(() => (window as any).calls[0]),
        ).toMatchObject({
          sessionSpace: space.toLowerCase(),
          trigger:
            space === "Settings" ? "settingsNewSession" : "changesNewSession",
          adapter: null,
          model: null,
          reasoningEffort: null,
          serviceTier: null,
        });
        expect(errors).toEqual([]);
      },
    );
