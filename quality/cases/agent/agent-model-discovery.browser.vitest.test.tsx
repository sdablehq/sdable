import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/agent-model-discovery/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("model discovery failure copies the Host cause from catalog projection", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      vi.spyOn(navigator.clipboard, "writeText").mockImplementation(
        async (text: string) => {
          (window as any).copiedError = text;
        },
      );
      (window as any).show("failed");
    })(),
  );
  await page
    .getByRole("region", { ...{ name: "Composer" }, exact: false })
    .getByRole("button", {
      name: /复制报错信息|Copy error details/,
      exact: false,
    })
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).code)
    .toBe(70043);
  await expect
    .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
    .toContain("model-catalog");
  await expect
    .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
    .toBe("Provider catalog unavailable");
  await page
    .getBySelector(".agent-intents")
    .getByRole("button", {
      name: /复制报错信息|Copy error details/,
      exact: false,
    })
    .first()
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
    .toContain("model-catalog");
});
test("catalog loading, failure and retry stay beside model use, not configuration rows", async () => {
  await page.viewport(
    { width: 1120, height: 900 }.width,
    { width: 1120, height: 900 }.height,
  );
  await mount();
  await expect
    .poll(
      () =>
        page
          .getByRole("region", { name: "Composer" })
          .getByText("正在读取模型目录", { exact: false }).length,
    )
    .toBe(1);
  await expect
    .element(page.getBySelector(".agent-console__agent-settings"))
    .not.toMatchTextContent("模型目录");
  await flushSync(() => (window as any).show("failed"));
  await expect
    .element(page.getByRole("region", { name: "Composer" }))
    .toMatchTextContent("模型加载失败");
  await expect
    .poll(
      () =>
        page
          .getByRole("region", { name: "Composer" })
          .getByRole("button", { name: "重试", exact: true }).length,
    )
    .toBe(1);
  await page
    .getByRole("region", { name: "Composer", exact: false })
    .getByRole("button", { name: "重试", exact: true })
    .click();
  await expect
    .poll(
      () =>
        page
          .getByRole("region", { name: "Composer" })
          .getByText("正在读取模型目录", { exact: false }).length,
    )
    .toBe(1);
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "refresh_agent_models",
    ),
  ).toEqual([{ command: "refresh_agent_models", args: { adapter: "codex" } }]);
  await flushSync(() => (window as any).finish());
  await expect
    .poll(
      () =>
        page
          .getByRole("region", { name: "Composer" })
          .getByRole("button", { name: "模型", exact: true }).length,
    )
    .toBe(1);
  await expect
    .poll(() => page.getByText("模型加载失败", { exact: false }).length)
    .toBe(0);
  await expect
    .element(page.getBySelector(".agent-console__agent-settings"))
    .not.toMatchTextContent("模型目录");
  await expect
    .poll(() => page.getByText(/已读取.*个模型/, { exact: false }).length)
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".agent-model-selection__loading").length)
    .toBe(0);
  const trigger = page
    .getByRole("region", { name: "Composer", exact: false })
    .getByRole("button", { name: "模型", exact: true });
  await trigger.click();
  await page.getByRole("menuitem", { name: /模型/, exact: false }).hover();
  await expect
    .element(page.getByRole("menuitem", { name: "GPT-6-Astra", exact: true }))
    .toBeVisible();
  await userEvent.keyboard("{Escape}");
  await userEvent.keyboard("{Escape}");
  await flushSync(() => (window as any).selectModel("removed-model"));
  await expect.element(trigger).toMatchTextContent("removed-model");
  await flushSync(() =>
    (() => {
      document.documentElement.dataset.theme = "dark";
      (window as any).show("failed");
    })(),
  );
});
test("current runtime ignores repeated activation while another runtime remains selectable", async () => {
  await mount();
  const app = page.getByRole("button", { name: "App", exact: true });
  const cli = page.getByRole("button", { name: "CLI", exact: true });
  await expect.element(app).toHaveAttribute("aria-pressed", "true");
  await flushSync(() =>
    ((button: HTMLButtonElement) => {
      button.click();
      button.click();
    })(app.element() as HTMLButtonElement),
  );
  await expect
    .element(page.getBySelector(".agent-console__agent-settings"))
    .toMatchTextContent("0.153.4");
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "select-runtime",
    ),
  ).toEqual([]);
  await cli.click();
  await page.getByRole("button", { name: "断开并切换", exact: true }).click();
  await expect.element(cli).toHaveAttribute("aria-pressed", "true");
  await expect.element(app).toBeEnabled();
  await expect.element(app).toHaveAttribute("aria-pressed", "false");
  // Both source observations remain visible. Switching must not borrow the App version.
  const observations = page.getBySelector(".agent-runtime-observation");
  const cliStatus = observations.filter({ hasText: /^CLI/ });
  await expect.element(cliStatus).toMatchTextContent("0.148.0");
  await expect.element(cliStatus).not.toMatchTextContent("0.153.4");
  await expect.element(observations.filter({ hasText: /^App/ })).toMatchTextContent("0.153.4");
  await app.click();
  await page.getByRole("button", { name: "断开并切换", exact: true }).click();
  await expect.element(app).toHaveAttribute("aria-pressed", "true");
  expect(
    await (window as any).calls
      .filter((call: any) => call.command === "select-runtime")
      .map((call: any) => call.args.id),
  ).toEqual(["system", "codex-app"]);
});
