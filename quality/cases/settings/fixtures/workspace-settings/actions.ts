import { expect } from "@playwright/test";
export async function create(
  page: import("@playwright/test").Page,
  kind: string,
) {
  await page.locator(".workspace-graph__add").click();
  await page
    .getByRole("radio", {
      name: kind === "backend" ? "web" : kind,
      exact: true,
    })
    .check();
  await expect(
    page.locator(".service-config__field--command textarea").last(),
  ).not.toHaveValue("");
  if (kind === "backend")
    await page.locator(".service-dialog__scroll > label input").fill("backend");
}

export const save = (page: import("@playwright/test").Page) =>
  page
    .locator(".service-dialog__operations")
    .getByRole("button", { name: "保存", exact: true })
    .click();

export async function startTest(page: import("@playwright/test").Page) {
  await page.getByRole("button", { name: "测试", exact: true }).click();
  await expect(
    page.locator(".startup-test-dialog").getByLabel("选择分支"),
  ).toBeVisible();
  await page.getByRole("button", { name: "下一步", exact: true }).click();
}
