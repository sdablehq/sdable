import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/session-recovery-presentation/entry";
async function mount(mode: "establishing" | "failure" | "resumeOnly") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, mode);
}
test("首屏结算前后都隐藏未定位材料，当前事项仍可操作", async () => {
  await mount("establishing");
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("establishing");
  await expect
    .element(
      page.getByText("Recovered Provider body remains readable.", {
        exact: false,
      }),
    )
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".created-change-card").length)
    .toBe(0);
  await expect
    .element(
      page.getByText("Current approval remains visible", { exact: true }),
    )
    .toBeVisible();
  const failure = page.getBySelector(".assistant-turn-error .error-projection");
  await expect.element(failure).toBeVisible();
  await failure.getBySelector("summary").first().click();
  await expect
    .element(failure.getBySelector(".error-projection__summary"))
    .toHaveTextContent("Current execution failed before history settled.");
  await expect
    .element(page.getByRole("button", { name: /stop/i, exact: false }))
    .toBeVisible();
  await page.getByRole("button", { name: "Deny once", exact: false }).click();
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByText("Human selected native option: Deny once.", {
          exact: false,
        }).length,
    )
    .toBe(0);
  await page
    .getByRole("button", {
      name: "Retry history (fixture control)",
      exact: false,
    })
    .click();
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("loaded");
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".created-change-card").length)
    .toBe(0);
});
test("读取失败可重试到仅能继续的历史，已恢复的正文仍可读取", async () => {
  await mount("failure");
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("unavailable");
  const retry = page
    .getByLabelText("Agent conversation history")
    .getByRole("button", { name: "Retry", exact: true });
  await expect.element(retry).toBeVisible();
  await retry.click();
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("resumeOnly");
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".created-change-card").length)
    .toBe(0);
  await expect
    .element(
      page.getByText("Recovered Provider body remains readable.", {
        exact: false,
      }),
    )
    .toBeVisible();
});
test("重试等待与失败保留已恢复正文和读取诊断", async () => {
  await mount("resumeOnly");
  const governance = page.getBySelector(".agent-history__governance");
  await expect.poll(() => governance.length).toBe(0);
  await expect
    .element(
      page.getByText("Recovered Provider body remains readable.", {
        exact: false,
      }),
    )
    .toBeVisible();
  await page
    .getByRole("button", { name: "Hold next history retry", exact: false })
    .click();
  await expect
    .poll(
      () =>
        typeof (
          window as Window & {
            rejectHistory?: unknown;
          }
        ).rejectHistory,
    )
    .toBe("function");
  await expect.poll(() => governance.length).toBe(0);
  await expect
    .element(
      page.getByText("Recovered Provider body remains readable.", {
        exact: false,
      }),
    )
    .toBeVisible();
  await page
    .getByRole("button", { name: "Fail history retry", exact: false })
    .click();
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("unavailable");
  await expect.poll(() => governance.length).toBe(0);
  await expect
    .poll(() => page.getBySelector(".created-change-card").length)
    .toBe(0);
  await expect
    .element(
      page.getByText("Recovered Provider body remains readable.", {
        exact: false,
      }),
    )
    .toBeVisible();
  const failure = page.getBySelector(
    ".agent-history__notice .error-projection",
  );
  await expect.element(failure).toBeVisible();
  await failure.getBySelector(".error-projection__details > summary").click();
  await expect
    .element(failure.getByText("Controlled retry failure", { exact: true }))
    .toBeVisible();
});
