import { expect, type Page } from "@playwright/test";
import { mergeConfig } from "vite";
import { fileURLToPath } from "node:url";
import {
  browserFixtureConfig,
  prepareBrowserFixture,
  type PreparedBrowserFixture,
} from "../../../../config/browser-fixture.ts";

let server: PreparedBrowserFixture;
export async function prepareAcceptPreflight() {
  server = await prepareBrowserFixture(
    mergeConfig(browserFixtureConfig(new URL("./entry.tsx", import.meta.url)), {
      resolve: { alias: [{
        find: /^.*\/lib\/desktop(?:\.ts)?$/,
        replacement: fileURLToPath(new URL("./desktop.ts", import.meta.url)),
      }] },
      plugins: [{
        name: "accept-error-observation",
        enforce: "pre",
        resolveId(source: string, importer?: string) {
          if (/\/lib\/errorReporting(?:\.ts)?$/.test(source)
            && !importer?.endsWith("/accept-preflight/errors.ts"))
            return fileURLToPath(new URL("./errors.ts", import.meta.url));
          return undefined;
        },
      }],
    }),
  );
}
export async function disposeAcceptPreflight() {
  await server?.close();
}
export async function mount(
  page: Page,
  initiallyPaused = false,
  observeNotifications = false,
) {
  await page.clock.install();
  await page.setViewportSize({ width: 860, height: 500 });
  const url = new URL(server.resolvedUrls!.local[0]!);
  url.searchParams.set("paused", String(initiallyPaused));
  url.searchParams.set("notifications", String(observeNotifications));
  await page.goto(url.href);
  await page.waitForFunction(() => typeof (window as any).backendSignal === "function");
  await expect
    .poll(() => page.evaluate(() => (window as any).pendingChecks.length))
    .toBe(initiallyPaused ? 0 : 3);
}
export const entry = (page: Page, index = 0) =>
  page.locator(`[data-entry="${index}"]`);
export const button = (page: Page, index = 0) =>
  entry(page, index).locator(".accept-action button").first();
export const queries = (page: Page) =>
  page.evaluate(() => (window as any).pendingChecks.length);

export async function openChangedBasis(page: Page, paths: string[] = []) {
  await page.evaluate(() => (window as any).resolveAll());
  await button(page).click();
  await page.evaluate(
    (paths) =>
      (window as any).resolveCheck("dirty", [], 0, 1, "basis", "accept", {
        currentSpecPaths: paths,
      }),
    paths,
  );
  await expect(page.locator("dialog")).toBeVisible();
  expect(await page.evaluate(() => (window as any).commands.length)).toBe(0);
}
export async function finishPreparation(page: Page, conflicts: string[] = []) {
  await page.evaluate((conflicts) => {
    const request = (window as any).preparations.at(-1);
    request.resolve({
      projectId: request.project,
      changeId: request.id,
      revision: request.revision,
      acceptanceBasis: request.basis,
      preparationId: conflicts.length ? null : "prepared-tree",
      destinationRef: "init",
      destinationHead: "target-head",
      currentSpecPaths: ["openspec/specs/example/spec.md"],
      conflicts,
    });
  }, conflicts);
}

export async function pinChecklist(page: Page, index = 0) {
  const trigger = entry(page, index).locator(".accept-action__trigger");
  await trigger.focus();
  await page.keyboard.press("Enter");
  const popup = page.getByRole("dialog", { name: "验收检查", exact: true });
  await expect(popup).toBeVisible();
  return popup;
}
