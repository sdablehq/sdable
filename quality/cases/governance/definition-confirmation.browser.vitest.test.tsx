import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/definition-confirmation/entry";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
async function release() {
  await expect
    .poll(() => typeof (window as any).releaseSubmission)
    .toBe("function");
  await flushSync(() =>
    (() => {
      (window as any).releaseSubmission();
      (window as any).releaseSubmission = null;
    })(),
  );
}
for (const approved of [true, false])
  test(`rejection preserves ${approved ? "confirmation" : "custom input"} and exact retry`, async () => {
    await mount(new URL(url, "http://fixture.test").search);
    if (!approved) {
      await page
        .getByRole("button", { name: "Customize", exact: true })
        .click();
      await page
        .getByRole("textbox", { exact: false })
        .fill("Preserve this adjustment");
    }
    const button = page.getByRole("button", {
      name: approved ? "Confirm and save plan" : "Send changes",
      exact: true,
    });
    await button.click();
    await release();
    const notification = page
      .getBySelector(".error-notification .error-projection")
      .filter({ hasText: "Definition admission rejected exactly" })
      .first();
    await expect.element(notification).toBeVisible();
    await notification
      .getBySelector(".error-projection__details > summary")
      .click();
    await expect
      .element(notification.getBySelector(".error-projection__detail-body"))
      .toMatchTextContent("Definition admission rejected exactly");
    await expect.element(button).toBeEnabled();
    if (!approved)
      await expect
        .element(page.getByRole("textbox", { exact: false }))
        .toHaveValue("Preserve this adjustment");
    await flushSync(() =>
      (() => {
        (window as any).rejectRequest = false;
      })(),
    );
    await button.click();
    await release();
    await expect
      .element(page.getByText("Card dismissed", { exact: true }))
      .toBeVisible();
    const command = approved
      ? "confirm_definition_review"
      : "send_agent_message";
    const calls = await ((c) =>
      (window as any).calls.filter((call: any) => call.command === c))(command);
    expect(calls).toHaveLength(2);
    if (approved) {
      expect(calls[0].args).toEqual(calls[1].args);
      expect(calls[0].args.proposalEventId).toBe("proposal");
      expect(
        await (window as any).calls.some(
          (call: any) => call.command === "send_agent_message",
        ),
      ).toBe(false);
    } else expect(calls[0].args.content).toBe("Preserve this adjustment");
  });
test("durable admission dismisses confirmation before execution response", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const panel = page.getBySelector(
    ".agent-interaction-panel.plan-confirmation-card",
  );
  await page
    .getByRole("button", { name: "Confirm and save plan", exact: true })
    .click();
  await expect.element(panel).toHaveAttribute("aria-busy", "true");
  await flushSync(() => (window as any).recordAdmission());
  await expect.poll(() => panel.length).toBe(0);
  await release();
});
test("confirmation remains available without Provider, model or permission selection", async () => {
  await mount(new URL(`${url}?unavailable`, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      (window as any).rejectRequest = false;
    })(),
  );
  await page
    .getByRole("button", { name: "Confirm and save plan", exact: true })
    .click();
  await release();
  await expect
    .element(page.getByText("Card dismissed", { exact: true }))
    .toBeVisible();
  expect(
    await (window as any).calls.some(
      (call: any) => call.command === "send_agent_message",
    ),
  ).toBe(false);
});
test("recovery reads original command, survives remount and stops after completed Action", async () => {
  await mount(new URL(`${url}?recovery`, "http://fixture.test").search);
  const button = page.getByRole("button", {
    name: "Resume saving",
    exact: true,
  });
  await button.click();
  await release();
  await expect
    .element(page.getByRole("alert", { exact: false }))
    .toMatchTextContent("Definition admission rejected exactly");
  await flushSync(() => (window as any).setCardMounted(false));
  await flushSync(() => (window as any).setCardMounted(true));
  await expect.element(page.getByRole("alert", { exact: false })).toBeVisible();
  await flushSync(() =>
    (() => {
      (window as any).rejectRequest = false;
    })(),
  );
  await button.click();
  await release();
  await expect.poll(() => button.length).toBe(0);
  const calls = await (window as any).calls.filter(
    (call: any) => call.command === "confirm_definition_review",
  );
  expect(calls[0].args).toEqual(calls[1].args);
  expect(calls[0].args.commandId).toBe("save");
});
test("historical text without durable command never grants recovery", async () => {
  await mount(
    new URL(`${url}?recovery-unproven`, "http://fixture.test").search,
  );
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "Resume saving", exact: false })
          .length,
    )
    .toBe(0);
});
