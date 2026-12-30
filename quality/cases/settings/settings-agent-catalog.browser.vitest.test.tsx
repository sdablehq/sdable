import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/settings-agent-catalog/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
import { locales } from "../../../apps/desktop/src/i18n/locales";
test("closing a failed custom Agent editor keeps its error available", async () => {
  const t = locales["en-US"];
  await mount(new URL(`${url}?locale=en-US`, "http://fixture.test").search);
  await page
    .getBySelector(".agent-console__tabs")
    .getByRole("button", { name: t.customAgents, exact: true })
    .click();
  const dialog = page.getBySelector(".custom-agents-dialog__surface");
  await dialog
    .getByRole("button", { name: t.customAgentAdd, exact: true })
    .click();
  await dialog.getByLabelText(t.customAgentId).fill("my-agent");
  await dialog.getByLabelText(t.customAgentName).fill("My Agent");
  await dialog.getByLabelText(t.customAgentProgram).fill("/opt/my-agent/agent");
  await flushSync(() =>
    (() => {
      (window as any).rejectSave = true;
    })(),
  );
  await dialog.getByRole("button", { name: t.save, exact: true }).click();
  const toast = page.getBySelector(".error-notification");
  await expect.element(toast).toMatchTextContent("Custom Agent save failed");
  await expect
    .poll(
      () =>
        dialog.getBySelector(
          ".custom-agents-dialog__surface > .error-projection",
        ).length,
    )
    .toBe(0);
  await dialog.getByRole("button", { name: t.cancel, exact: true }).click();
  await expect.poll(() => toast.length).toBe(1);
  await dialog
    .getByRole("button", { name: t.customAgentAdd, exact: true })
    .click();
  await expect.poll(() => toast.length).toBe(1);
  await (dialog
    .getByRole("button", { name: t.close, exact: true })
    .element()
    .focus(),
  userEvent.keyboard("{Enter}"));
  await expect.poll(() => dialog.length).toBe(0);
  await expect.element(toast).toBeVisible();
  await toast
    .getByRole("button", { name: "Dismiss error", exact: true })
    .click();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "set_custom_agents",
    ),
  ).toHaveLength(1);
});
test("custom Agents are submitted and removed as one Host-owned set", async () => {
  const t = locales["en-US"];
  await mount(new URL(`${url}?locale=en-US`, "http://fixture.test").search);
  await expect
    .poll(() => page.getBySelector(".agent-custom-agents").length)
    .toBe(0);
  await page
    .getBySelector(".agent-console__tabs")
    .getByRole("button", { name: t.customAgents, exact: true })
    .click();
  const section = page.getByRole("dialog", {
    name: t.customAgents,
    exact: false,
  });
  await expect.element(section).toMatchTextContent(t.customAgentEmpty);
  await section
    .getByRole("button", { name: t.customAgentAdd, exact: true })
    .click();
  await section.getByLabelText(t.customAgentId).fill("my-agent");
  await section.getByLabelText(t.customAgentName).fill("My Agent");
  await section
    .getByLabelText(t.customAgentProgram)
    .fill("/opt/my-agent/agent");
  await section.getByLabelText(t.customAgentArgs).fill("--acp\n  --verbose  ");
  await section
    .getByLabelText(t.customAgentEnv)
    .fill("MY_AGENT_HOME=/opt/my-agent\nLOG=  debug=a  ");
  await section.getByLabelText(t.customAgentProgram).fill("");
  await expect
    .element(section.getByRole("button", { name: t.save, exact: true }))
    .toBeDisabled();
  await section
    .getByLabelText(t.customAgentProgram)
    .fill("/opt/my-agent/agent");
  await section.getByRole("button", { name: t.save, exact: true }).click();
  await expect
    .element(section.getBySelector("li"))
    .toMatchTextContent("My Agent");
  expect(
    await (window as any).calls
      .filter((call: any) => call.command === "set_custom_agents")
      .at(-1),
  ).toEqual({
    command: "set_custom_agents",
    args: {
      expectedRevision: "fixture-0",
      customAgents: [
        {
          id: "my-agent",
          name: "My Agent",
          program: "/opt/my-agent/agent",
          args: ["--acp", "  --verbose  "],
          env: { MY_AGENT_HOME: "/opt/my-agent", LOG: "  debug=a  " },
        },
      ],
    },
  });
  await section
    .getByRole("button", { name: t.customAgentRemove, exact: true })
    .click();
  await expect.element(section).toMatchTextContent(t.customAgentEmpty);
  expect(
    await (window as any).calls
      .filter((call: any) => call.command === "set_custom_agents")
      .at(-1),
  ).toEqual({
    command: "set_custom_agents",
    args: { expectedRevision: "fixture-1", customAgents: [] },
  });
});
