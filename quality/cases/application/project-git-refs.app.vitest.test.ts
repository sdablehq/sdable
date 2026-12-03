import { beforeAll } from "vitest";
import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect } from "@playwright/test";
import { inject } from "vitest";

test.override("actionTimeout", 5_000);

const server = { url: inject("uiApplicationUrl") };
let url: string;
beforeAll(async () => {
  url = `${server.url}?scenario=evidence-long`;
});


test("Git refs load asynchronously, remain selected and recover after read failure", async ({ page, installScenarioPageIpc }) => {
  await installScenarioPageIpc(page, () => {
    localStorage.setItem("sdable.locale", "en-US");
    const state = window as unknown as { gitReadFails: boolean; gitRefsRecovered?: boolean };
    state.gitReadFails = false;
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      if (command === "list_project_services" || command === "get_project_service_readiness") return [];
      if (command === "inspect_project_git") {
        if (state.gitReadFails) throw new Error("Git refs unavailable");
        return state.gitRefsRecovered ? ["init", "origin/init", "origin/recovered"] : ["init", "origin/init"];
      }
      return fallback(command, args);
    });
  }, null);
  await page.goto(url);
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.getByRole("button", { name: "New Change", exact: true }).click();
  const select = page.locator("#new-change-destination");
  await expect(select.locator('option[value="init"]')).toHaveCount(1);
  await select.selectOption("init");
  await page.evaluate(() => {
    (window as unknown as { gitReadFails: boolean }).gitReadFails = true;
    window.dispatchEvent(new Event("focus"));
  });
  await expect(page.getByText(/Git refs unavailable/).first()).toBeAttached();
  await expect(select).toHaveValue("init");
  await page.evaluate(() => {
    const state = window as unknown as { gitReadFails: boolean; gitRefsRecovered: boolean };
    state.gitReadFails = false;
    state.gitRefsRecovered = true;
    window.dispatchEvent(new Event("focus"));
  });
  await expect(select.locator('option[value="origin/recovered"]')).toHaveCount(1);
  await expect(select).toHaveValue("init");
});
