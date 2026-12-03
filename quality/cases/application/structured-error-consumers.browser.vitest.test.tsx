import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/structured-error-consumers/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("project, runtime, and chat catches preserve one source envelope for display and copy", async () => {
  await mount();
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        (window as any).copiedError = text;
      }),
  );
  await page
    .getByTestId("workspace-usage")
    .getByRole("button", { name: "Inspect workspace usage", exact: false })
    .click();
  await page
    .getByTestId("plan")
    .getByRole("button", { name: "Confirm and save plan", exact: false })
    .click();
  for (const surface of [
    "change-read",
    "logs",
    "capture",
    "workspace-preparation",
    "global",
  ]) {
    const error =
      surface === "global"
        ? page.getBySelector(".error-notification .error-projection").filter({
            has: page
              .getBySelector(".error-projection__code")
              .filter({ hasText: "30001" }),
          })
        : page.getByTestId(surface).getBySelector(".error-projection");
    await expect
      .element(error.getBySelector(".error-projection__code"))
      .toHaveTextContent("30001");
    await error
      .getByRole("button", {
        name: /Copy error details|复制报错信息/,
        exact: false,
      })
      .click();
    await expect
      .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
      .toContain("native-command");
    await expect
      .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
      .toContain("Original Node IO failure");
    await expect
      .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
      .toContain("Cleanup failed");
    await expect
      .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
      .toContain("Underlying resource disappeared");
  }
  await expect
    .poll(
      () =>
        page.getByTestId("workspace-usage").getBySelector(".error-projection")
          .length,
    )
    .toBe(0);
  await expect
    .element(page.getByTestId("plan").getByRole("alert"))
    .toMatchTextContent("The source operation failed");
  const startup = page
    .getByTestId("startup")
    .getBySelector(".error-projection");
  await expect
    .element(startup.getBySelector(".error-projection__code"))
    .toHaveTextContent("70043");
  await startup
    .getByRole("button", {
      name: /Copy error details|复制报错信息/,
      exact: false,
    })
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).code)
    .toBe(70043);
  await expect
    .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
    .toContain("startup-loader");
  await expect
    .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
    .toContain("Original registry read failed");
  await expect
    .poll(() => JSON.parse((window as any).copiedError).errorId)
    .toBeNull();
  await flushSync(() =>
    (() => {
      (window as any).failing = false;
    })(),
  );
  await page
    .getByTestId("change-read")
    .getByRole("button", { name: "Retry change read", exact: false })
    .click();
  await page
    .getByTestId("workspace-usage")
    .getByRole("button", { name: "Retry workspace usage", exact: false })
    .click();
  await page
    .getByTestId("plan")
    .getByRole("button", { name: "Confirm and save plan", exact: false })
    .click();
  await page
    .getByTestId("workspace-preparation")
    .getByRole("button", { name: /Refresh/, exact: false })
    .click();
  await expect
    .poll(
      () =>
        page.getByTestId("change-read").getBySelector(".error-projection")
          .length,
    )
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByTestId("workspace-usage").getBySelector(".error-projection")
          .length,
    )
    .toBe(0);
  await expect
    .poll(
      () => page.getByTestId("plan").getBySelector(".error-projection").length,
    )
    .toBe(0);
  await expect
    .poll(
      () => page.getByTestId("logs").getBySelector(".error-projection").length,
    )
    .toBe(0);
  await expect
    .poll(
      () =>
        page
          .getByTestId("workspace-preparation")
          .getBySelector(".error-projection").length,
    )
    .toBe(0);
});
test("shared error details separate runtime causes and nested cleanup, while copy keeps all payload folded", async () => {
  await mount();
  await page.viewport(
    { width: 1024, height: 900 }.width,
    { width: 1024, height: 900 }.height,
  );
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        (window as any).copiedError = text;
      }),
  );
  const surfaces: Array<[string, string, string, string]> = [
    ["shared-en", "Causes", "Handling failures", "Raw diagnostic JSON"],
    ["shared-zh", "错误原因", "处理失败", "原始诊断 JSON"],
  ];
  for (const [surface, causeLabel, handlingLabel, rawLabel] of surfaces) {
    const root = page.getByTestId(surface);
    await root.getBySelector(".error-projection__details > summary").click();
    await expect
      .element(
        root
          .getByText("95b8fe9b-958e-41a0-972e-37dc516102d4", { exact: false })
          .first(),
      )
      .toBeVisible();
    await root
      .getByRole("button", {
        name: /Copy error details|复制报错信息/,
        exact: false,
      })
      .click();
    await expect
      .element(
        root.getByRole("button", { name: /Copied|已复制/, exact: false }),
      )
      .toBeVisible();
    await expect
      .poll(() => JSON.parse((window as any).copiedError).errorId)
      .toBe("95b8fe9b-958e-41a0-972e-37dc516102d4");
    await expect
      .poll(() =>
        JSON.stringify(JSON.parse((window as any).copiedError).causes),
      )
      .toContain("Original Node IO failure");
    await expect
      .poll(() =>
        JSON.stringify(JSON.parse((window as any).copiedError).handlingErrors),
      )
      .toContain("Nested cleanup failed");
    await expect
      .poll(() =>
        JSON.stringify(JSON.parse((window as any).copiedError).handlingErrors),
      )
      .not.toContain("abc123456789");
    await expect
      .element(root.getByRole("heading", { name: causeLabel, exact: false }))
      .toBeVisible();
    await expect
      .element(root.getByRole("heading", { name: handlingLabel, exact: false }))
      .toBeVisible();
    const runtimeSummary = root
      .getBySelector(".error-projection__cause > summary")
      .filter({ hasText: "Worker stopped" })
      .first();
    await runtimeSummary.click();
    await expect
      .element(
        root
          .getBySelector(".error-projection__cause > summary")
          .filter({ hasText: "Original Node IO failure" }),
      )
      .toBeVisible();
    const handlingSummary = root
      .getBySelector(".error-projection__cause > summary")
      .filter({ hasText: "Cleanup failed" })
      .first();
    await handlingSummary.click();
    await expect
      .element(
        root
          .getBySelector(".error-projection__cause > summary")
          .filter({ hasText: "Nested cleanup failed" }),
      )
      .toBeVisible();
    await expect
      .element(
        root
          .getBySelector(".error-projection__cause > summary")
          .filter({ hasText: "cleanup source cause" }),
      )
      .toBeVisible();
    await expect
      .element(
        root
          .getBySelector(".error-projection__cause > summary")
          .filter({ hasText: "nested runtime cause" }),
      )
      .toBeVisible();
    await expect
      .element(
        root
          .getBySelector(".error-projection__cause > summary")
          .filter({ hasText: "nested runtime cleanup failure" }),
      )
      .toBeVisible();
    await expect
      .element(root.getByText(rawLabel, { exact: false }).first())
      .toBeVisible();
  }
});
test("the exit collection merges only matching source IDs and retains repeat evidence", async () => {
  await mount();
  const group = page.getByTestId("occurrences");
  await expect
    .poll(() => group.getBySelector(".error-projection").length)
    .toBe(3);
  await group
    .getBySelector(".error-projection")
    .first()
    .getByText("View details", { exact: false })
    .click();
  await expect
    .element(group.getByText("Repeated observation", { exact: true }).first())
    .toBeVisible();
  await group
    .getBySelector(".error-projection")
    .nth(1)
    .getBySelector(".error-projection__details > summary")
    .click();
  await expect
    .poll(() => group.getByText("repeat-2", { exact: true }).length)
    .toBe(1);
  await expect
    .element(
      group
        .getBySelector(".error-projection")
        .nth(1)
        .getByText("Repeated failure", { exact: true }),
    )
    .toBeVisible();
  await group
    .getBySelector(".error-projection")
    .nth(2)
    .getBySelector(".error-projection__details > summary")
    .click();
  await expect
    .element(
      group
        .getBySelector(".error-projection")
        .nth(2)
        .getByText("Repeated failure", { exact: true }),
    )
    .toBeVisible();
});
