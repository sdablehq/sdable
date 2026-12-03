import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect } from "@playwright/test";
import { inject } from "vitest";

test("workspace without Accept reconciles terminal changes and keeps cards navigable", async ({ page, installScenarioPageIpc }) => {
  const server = { url: inject("uiApplicationUrl") };
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
    await installScenarioPageIpc(page, () => {
      localStorage.setItem("sdable.locale", "en-US");
      const target = window as any;
      let revision = 1;
      target.__advanceProjection = async (notify: boolean) => {
        revision++;
        if (notify) await window.scenarioPageIpc.emit("sdable-projection-invalidated", {
          revision, domain: "change", projectId: "project:evidence-long",
        });
      };
      target.__projectionCalls = [];
      window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
        target.__projectionCalls.push(command);
        if (command === "get_projection_invalidation_revision") return revision;
        if (command === "query_changes") {
          const query = { ...args.query };
          delete query.stageEnteredFromMs;
          delete query.stageEnteredBeforeMs;
          args = { ...args, query };
        }
        const result = await fallback(command, args) as any;
        if (command === "get_change_projection" || command === "query_changes") {
          const copy = structuredClone(result);
          for (const item of command === "query_changes" ? copy.items : [copy]) {
            item.change.revision = revision;
            if (revision > 1) item.change.title = `Stopped Change revision ${revision}`;
          }
          return copy;
        }
        return result;
      });
    }, null);
    await page.goto(`${server.url}?scenario=evidence-long`);
    await expect(page.getByText("Change detail", { exact: true })).toBeVisible();
    const calls = await page.evaluate(() => (window as unknown as { __projectionCalls: string[] }).__projectionCalls);
    expect(calls.filter(command => command === "get_change_projection")).toHaveLength(1);
    expect(errors).toEqual([]);
    await expect(page.locator(".accept-action")).toHaveCount(0);
    await page.evaluate(() => (window as any).__advanceProjection(true));
    await expect(page.getByRole("heading", { name: "Stopped Change revision 2" })).toBeVisible({ timeout: 2000 });
    await page.evaluate(() => {
      (window as any).__advanceProjection(false);
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await expect(page.getByRole("heading", { name: "Stopped Change revision 3" })).toBeVisible({ timeout: 8000 });
    await page.getByRole("button", { name: "Back to Board", exact: true }).click();
    await page.locator("button.board-card").filter({ hasText: "Stopped Change revision 3" }).click();
    await expect(page.getByRole("heading", { name: "Stopped Change revision 3" })).toBeVisible();
    expect(errors).toEqual([]);

});
