import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/subagent-transcript/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("parent transcript keeps delegation transport facts passive and child history labels actual senders", async () => {
  await mount();
  const parent = page.getBySelector("#parent");
  await expect
    .element(parent.getByText("Human task", { exact: false }))
    .toBeVisible();
  await expect
    .element(parent.getByText("Parent summary", { exact: false }))
    .toBeVisible();
  await expect
    .element(parent.getByText("Actual subagent result body", { exact: false }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        parent.getBySelector(".assistant-message__user-bubble--delegated")
          .length,
    )
    .toBe(1);
  await expect
    .element(parent.getBySelector(".assistant-message__user-bubble--delegated"))
    .toMatchTextContent("Subagent");
  await expect.element(parent).not.toMatchTextContent("parentTurnId");
  await expect.element(parent).not.toMatchTextContent("Private coordination");
  await expect
    .element(parent)
    .not.toMatchTextContent("Subagent result received");
  const messages = page.getBySelector(
    "#child .assistant-message__user-content",
  );
  await expect
    .element(messages.filter({ hasText: "Incoming instruction" }))
    .toMatchTextContent("Parent Agent");
  await expect
    .element(messages.filter({ hasText: "Incoming instruction" }))
    .toMatchTextContent(
      '{"sourceSessionId":"business:not-transport","message":"Incoming instruction","details":"Keep this JSON body"}',
    );
  await expect
    .element(
      parent
        .getBySelector(".assistant-message__user-content")
        .filter({ hasText: "Outgoing report" }),
    )
    .toMatchTextContent("Subagent");
  await expect
    .element(page.getBySelector("#child"))
    .not.toMatchTextContent("targetSessionId");
  await expect
    .poll(() => page.getBySelector("#child .assistant-composer").length)
    .toBe(0);
});
