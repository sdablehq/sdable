import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect } from "@playwright/test";
import { inject } from "vitest";

declare global {
  interface Window {
    detailRead: { calls: string[]; hold(): void; release(): void; fail: boolean };
  }
}

test("repeated Change view navigation renders recorded facts without checks or extra project reads", async ({ page, installScenarioPageIpc }) => {
  const server = { url: inject("uiApplicationUrl") };
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installScenarioPageIpc(page, () => {
    localStorage.setItem("sdable.locale", "en-US");
    let pending: Promise<void>;
    let release: () => void;
    window.detailRead = {
      calls: [],
      fail: true,
      hold() { pending = new Promise(resolve => { release = resolve; }); },
      release() { release(); },
    };
    window.detailRead.hold();
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      window.detailRead.calls.push(command);
      if (command === "get_change_projection") {
        const fail = window.detailRead.fail;
        await pending;
        if (fail) throw new Error("Delayed read failed");
      }
      return fallback(command, args);
    });
  }, null);
  await page.goto(`${server.url}?scenario=evidence-long`);
  await expect(page.locator(".detail-workspace [role=status]")).toBeVisible();
  await page.evaluate(() => window.detailRead.release());
  await expect(page.locator(".detail-workspace [role=alert]")).toBeVisible();
  await page.evaluate(() => {
    window.detailRead.fail = false;
    window.detailRead.hold();
  });
  await page.locator(".detail-workspace").getByRole("button", { name: "Retry", exact: true }).click();
  await expect(page.locator(".detail-workspace [role=status]")).toBeVisible();
  await page.evaluate(() => window.detailRead.release());
  await expect(page.getByText("Change detail", { exact: true })).toBeVisible();
  await page.getByRole("dialog").filter({ hasText: "Delayed read failed" }).getByRole("button", { name: "Dismiss error" }).click();
  const beforeNavigation = await page.evaluate(() => window.detailRead.calls.length);
  for (let click = 0; click < 12; click++) {
    await page.getByRole("tab", { name: "Definition", exact: true }).click();
    await page.getByRole("tab", { name: "Runtime", exact: true }).click();
    await expect(page.getByText("/preview/evidence-long", { exact: true })).toBeVisible();
  }
  const calls = await page.evaluate(() => window.detailRead.calls);
  expect(calls.filter((command) => command === "get_project_projection")).toHaveLength(0);
  expect(calls.filter((command) => command === "get_change_verification")).toHaveLength(0);
  expect(calls.slice(beforeNavigation).filter((command) => /^(inspect_(attempt_worktree|project_git)|get_attempt_material_basis|watch_attempt_material_basis|preflight_|probe_|warm_agent_session|prepare_agent_target|fast_check_preferred_agents)/.test(command))).toEqual([]);
  expect(errors).toEqual([]);
});
