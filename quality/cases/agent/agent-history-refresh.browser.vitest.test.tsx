import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/agent-history-refresh/entry";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
test("a Core-only completion page does not strand a pending Provider history read", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Complete with Core page", exact: false })
    .click();
  await expect
    .element(
      page.getByText("This Agent has not started a conversation yet.", {
        exact: false,
      }),
    )
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByText("Completed assistant answer", { exact: false }).length,
    )
    .toBe(0);
  await flushSync(() => (window as any).releaseInitial());
  await expect
    .element(page.getByText("Completed assistant answer", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByText("Original user input", { exact: false }))
    .toBeVisible();
});
test("a failed Provider read after a Core-only page remains retryable", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).rejectInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Complete with Core page", exact: false })
    .click();
  await flushSync(() => (window as any).rejectInitial());
  await expect
    .element(
      page
        .getByRole("alert")
        .getByText("Agent history is temporarily unavailable.", {
          exact: true,
        }),
    )
    .toBeVisible();
  await page.getByRole("button", { name: "Retry", exact: false }).click();
  await expect
    .element(page.getByText("Completed assistant answer", { exact: false }))
    .toBeVisible();
});
test("a delayed older Provider snapshot cannot replace a newer command page", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Apply newer snapshot", exact: false })
    .click();
  await expect
    .element(page.getByText("Newer completed answer", { exact: false }))
    .toBeVisible();
  await flushSync(() => (window as any).releaseInitial());
  await expect
    .element(page.getByText("Newer completed answer", { exact: false }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByText("Completed assistant answer", { exact: false }).length,
    )
    .toBe(0);
});
test("an older response from the same snapshot cannot replace a later command update", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Apply same snapshot update", exact: false })
    .click();
  await expect
    .element(page.getByText("Updated assistant answer", { exact: false }))
    .toBeVisible();
  await flushSync(() => (window as any).releaseInitial());
  await expect
    .element(page.getByText("Updated assistant answer", { exact: false }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByText("Completed assistant answer", { exact: false }).length,
    )
    .toBe(0);
});
test("first Provider binding admits its matching page and rejects the earlier unbound read", async () => {
  await mount(new URL(`${url}?unbound`, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Bind and apply page", exact: false })
    .click();
  await expect
    .element(page.getByText("Bound Provider answer", { exact: false }))
    .toBeVisible();
  await flushSync(() =>
    (() => {
      (window as any).initialResult.history = { kind: "establishing" };
      (window as any).releaseInitial();
    })(),
  );
  await expect
    .element(page.getByText("Bound Provider answer", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("loaded");
});
test("first recovery keeps unplaced records hidden while permission, stop and failure stay readable", async () => {
  await mount(new URL(`${url}?presentation`, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Apply establishing materials", exact: false })
    .click();
  await expect
    .element(page.getByTestId("show-historical-materials"))
    .toHaveTextContent("false");
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await expect
    .poll(() => page.getByText("Confirmed Definition", { exact: false }).length)
    .toBe(0);
  await expect
    .element(page.getBySelector(".agent-history__loading"))
    .toBeVisible();
  await expect
    .element(page.getByText("Current native permission", { exact: true }))
    .toBeVisible();
  const failure = page.getBySelector(".assistant-turn-error .error-projection");
  await expect.element(failure).toBeVisible();
  await failure.getBySelector("summary").first().click();
  await expect
    .element(failure.getBySelector(".error-projection__summary"))
    .toHaveTextContent("Current execution failed");
  await page
    .getByRole("button", { name: "Stop current work", exact: true })
    .click();
  expect(await (window as any).stops).toBe(1);
  await page.getByRole("button", { name: "Deny", exact: true }).click();
  const records = page.getBySelector(".agent-history__governance");
  await expect.poll(() => records.length).toBe(0);
  await expect
    .poll(() => page.getByText("Confirmed Definition", { exact: false }).length)
    .toBe(0);
  await flushSync(() => (window as any).releaseInitial());
  await expect
    .element(page.getByTestId("show-historical-materials"))
    .toHaveTextContent("true");
  await expect
    .element(page.getByText("Completed assistant answer", { exact: false }))
    .toBeVisible();
  await expect.poll(() => records.length).toBe(0);
});
test("retry and earlier-page failure retain the settled body without appending unplaced records", async () => {
  await mount(new URL(`${url}?presentation`, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Apply loaded metadata", exact: false })
    .click();
  const records = page.getBySelector(".agent-history__governance");
  await expect.poll(() => records.length).toBe(0);
  await page
    .getByRole("button", { name: "Await snapshot", exact: true })
    .click();
  await expect.poll(() => typeof (window as any).rejectHeld).toBe("function");
  await expect
    .element(page.getByTestId("show-historical-materials"))
    .toHaveTextContent("true");
  await expect
    .element(page.getByText("Updated assistant answer", { exact: false }))
    .toBeVisible();
  await expect.poll(() => records.length).toBe(0);
  await flushSync(() =>
    (() => {
      const fixture = window as any;
      const reject = fixture.rejectHeld;
      fixture.rejectHeld = null;
      reject();
    })(),
  );
  await expect
    .element(page.getByRole("button", { name: "Retry", exact: true }))
    .toBeVisible();
  await expect.poll(() => records.length).toBe(0);
  await page
    .getByRole("button", { name: "Apply loaded metadata", exact: false })
    .click();
  await page.getByRole("button", { name: "Hold earlier", exact: true }).click();
  await expect.poll(() => typeof (window as any).rejectHeld).toBe("function");
  await expect.poll(() => records.length).toBe(0);
  await flushSync(() => (window as any).rejectHeld());
  await expect
    .element(page.getByTestId("history-state"))
    .toHaveTextContent("unavailable");
  await expect
    .element(page.getByText("Updated assistant answer", { exact: false }))
    .toBeVisible();
  await expect.poll(() => records.length).toBe(0);
});
for (const [control, expected] of [
  ["Complete with Core page", "notStarted"],
  ["Apply resume only", "resumeOnly"],
  ["Apply unavailable", "unavailable"],
]) {
  test(`a ${expected} first result shows the history status without appending unplaced materials`, async () => {
    await mount(new URL(`${url}?presentation`, "http://fixture.test").search);
    await expect
      .poll(() => typeof (window as any).releaseInitial)
      .toBe("function");
    await page
      .getByRole("button", {
        name: "Apply establishing materials",
        exact: false,
      })
      .click();
    await expect
      .poll(() => page.getBySelector(".agent-history__governance").length)
      .toBe(0);
    await page.getByRole("button", { name: control!, exact: true }).click();
    await expect
      .element(page.getByTestId("history-state"))
      .toHaveTextContent(expected!);
    await expect
      .element(page.getByTestId("show-historical-materials"))
      .toHaveTextContent("true");
    await expect
      .poll(() => page.getBySelector(".agent-history__loading").length)
      .toBe(0);
    await expect
      .poll(() => page.getBySelector(".agent-history__governance").length)
      .toBe(0);
  });
}
test("switching Session isolates deferred materials and newly accepted answers from late old reads", async () => {
  await mount(new URL(`${url}?presentation`, "http://fixture.test").search);
  await expect
    .poll(() => typeof (window as any).releaseInitial)
    .toBe("function");
  await page
    .getByRole("button", { name: "Apply establishing materials", exact: false })
    .click();
  await page
    .getByRole("button", { name: "Record current answer", exact: true })
    .click();
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await page.getByRole("button", { name: "Open B", exact: true }).click();
  await expect
    .element(page.getByText("Other session", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
  await flushSync(() => (window as any).releaseInitial());
  await expect
    .poll(() => page.getByText("Confirmed Definition", { exact: false }).length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByText("Human selected native option: Deny", { exact: false })
          .length,
    )
    .toBe(0);
  await expect
    .element(page.getByText("Other session", { exact: true }))
    .toBeVisible();
});
