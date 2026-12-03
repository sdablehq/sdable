import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mountFixture } from "./fixtures/agent-model-selection/entry";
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
for (const surface of ["routing", "composer"])
  test(`${surface} updates each capability while keeping the popup open`, async () => {
    await mount(
      new URL(`${url}/?surface=${surface}`, "http://fixture.test").search,
    );
    const trigger = page.getByRole("button", { name: "Model", exact: true });
    await expect.element(trigger).toHaveTextContent("GPT-6 · low");
    await expect
      .element(
        trigger.getByRole("img", { name: "Speed: Standard", exact: false }),
      )
      .toBeVisible();
    await trigger.click();
    for (const [row, value] of [
      ["Model", "Luna"],
      ["Reasoning", "max"],
      ["Speed", "Fast"],
    ] as const) {
      const item = page
        .getBySelector(".agent-model-selection__row")
        .filter({ hasText: row });
      await item.element().focus();
      await (item.element().focus(), userEvent.keyboard("{ArrowRight}"));
      await page.getByRole("menuitem", { name: value, exact: true }).click();
      await expect
        .element(page.getBySelector(".agent-model-selection__popover"))
        .toBeVisible();
      if (row === "Speed")
        await expect
          .element(
            trigger.getByRole("img", { name: "Speed: Fast", exact: false }),
          )
          .toBeVisible();
      else await expect.element(trigger).toMatchTextContent(value);
      await userEvent.keyboard("{ArrowLeft}");
    }
    expect(await (window as any).selections).toEqual([
      { model: "gpt-5.6-luna", reasoningEffort: "low", serviceTier: null },
      { model: "gpt-5.6-luna", reasoningEffort: "max", serviceTier: null },
      { model: "gpt-5.6-luna", reasoningEffort: "max", serviceTier: "fast" },
    ]);
    await expect.element(trigger).toHaveTextContent("Luna · max");
    await userEvent.keyboard("{Escape}");
    await expect
      .poll(() => page.getBySelector(".agent-model-selection__popover").length)
      .toBe(0);
    await trigger.click();
    await page.getByRole("button", { name: "Outside", exact: true }).click();
    await expect
      .poll(() => page.getBySelector(".agent-model-selection__popover").length)
      .toBe(0);
    await expect.element(trigger).toHaveTextContent("Luna · max");
  });
test("OpenCode keeps same-name models independent and shows each provider in options and selection", async () => {
  await mount(new URL(`${url}/?agent=opencode`, "http://fixture.test").search);
  const trigger = page.getBySelector(".agent-model-selection__trigger");
  await expect.element(trigger).toHaveTextContent("Shared · alpha · low");
  await expect
    .element(trigger)
    .toHaveAttribute("aria-label", "Model: Shared · alpha");
  await trigger.click();
  const modelRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await expect.element(modelRow).toMatchTextContent("Shared · alpha");
  await modelRow.element().focus();
  await (modelRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
  const alpha = page.getByRole("menuitem", {
    name: "Shared · alpha",
    exact: true,
  });
  const beta = page.getByRole("menuitem", {
    name: "Shared · beta",
    exact: true,
  });
  await expect.poll(() => alpha.length).toBe(1);
  await expect.poll(() => beta.length).toBe(1);
  await beta.click();
  await expect.element(trigger).toHaveTextContent("Shared · beta · low");
  await expect
    .element(trigger)
    .toHaveAttribute("aria-label", "Model: Shared · beta");
  expect(await (window as any).selections.at(-1)).toEqual({
    model: "beta/shared",
    reasoningEffort: "low",
    serviceTier: null,
  });
  await userEvent.keyboard("{ArrowLeft}");
  await userEvent.keyboard("{Escape}");
  await expect
    .poll(() => page.getBySelector(".agent-model-selection__popover").length)
    .toBe(0);
  await trigger.click();
  const reopenedRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await expect.element(reopenedRow).toMatchTextContent("Shared · beta");
  await reopenedRow.element().focus();
  await (reopenedRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
});
test("OpenCode shows a single-source provider consistently without adding a provider selection", async () => {
  await mount(new URL(`${url}/?agent=opencode`, "http://fixture.test").search);
  const trigger = page.getBySelector(".agent-model-selection__trigger");
  await trigger.click();
  const modelRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await modelRow.element().focus();
  await (modelRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
  await page
    .getByRole("menuitem", { name: "Only source · gamma", exact: true })
    .click();
  await expect
    .element(page.getBySelector(".agent-model-selection__popover"))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".agent-model-selection__row").length)
    .toBe(3);
  await userEvent.keyboard("{ArrowLeft}");
  await userEvent.keyboard("{Escape}");
  await trigger.click();
  await expect.element(trigger).toHaveTextContent("Only source · gamma · low");
  await expect
    .element(
      page
        .getBySelector(".agent-model-selection__row")
        .filter({ hasText: "Model" }),
    )
    .toMatchTextContent("Only source · gamma");
  expect(await (window as any).selections.at(-1)).toEqual({
    model: "gamma/only",
    reasoningEffort: "low",
    serviceTier: null,
  });
});
test("OpenCode keeps a long provider selectable with the keyboard", async () => {
  await mount(new URL(`${url}/?agent=opencode`, "http://fixture.test").search);
  const trigger = page.getBySelector(".agent-model-selection__trigger");
  await trigger.click();
  const modelRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await modelRow.element().focus();
  await (modelRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
  const longModel = page.getByRole("menuitem", {
    name: "A model name that also runs long · very-long-provider-identifier-for-a-narrow-window",
    exact: true,
  });
  await expect.element(longModel).toBeVisible();
  const provider = longModel.getBySelector(".agent-model-selection__provider");
  await expect.element(provider).toBeVisible();
  await expect.element(trigger).toHaveTextContent("Shared · alpha · low");
  await longModel.element().focus();
  await userEvent.keyboard("{Enter}");
  expect(await (window as any).selections.at(-1)).toEqual({
    model:
      "very-long-provider-identifier-for-a-narrow-window/a-model-name-that-also-runs-long",
    reasoningEffort: "low",
    serviceTier: null,
  });
});
test("OpenCode does not guess a provider for a model ID without one", async () => {
  await mount(new URL(`${url}/?agent=opencode`, "http://fixture.test").search);
  const trigger = page.getBySelector(".agent-model-selection__trigger");
  await trigger.click();
  const modelRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await modelRow.element().focus();
  await (modelRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
  const unscoped = page.getByRole("menuitem", {
    name: "Unscoped",
    exact: true,
  });
  await expect
    .poll(
      () => unscoped.getBySelector(".agent-model-selection__provider").length,
    )
    .toBe(0);
  await unscoped.click();
  await expect.element(trigger).toHaveTextContent("Unscoped · low");
  await expect.element(trigger).toHaveAttribute("aria-label", "Model");
  await expect
    .poll(
      () => trigger.getBySelector(".agent-model-selection__provider").length,
    )
    .toBe(0);
  expect(await (window as any).selections.at(-1)).toEqual({
    model: "unscoped-model",
    reasoningEffort: "low",
    serviceTier: null,
  });
});
test("a long model catalog stays bounded, scrollable and selectable", async () => {
  await page.viewport(
    { width: 900, height: 520 }.width,
    { width: 900, height: 520 }.height,
  );
  await mount(
    new URL(`${url}/?surface=composer&models=80`, "http://fixture.test").search,
  );
  const trigger = page.getByRole("button", { name: "Model", exact: true });
  await expect.element(trigger).toHaveTextContent("GPT-6 · low");
  await trigger.click();
  const modelRow = page
    .getBySelector(".agent-model-selection__row")
    .filter({ hasText: "Model" });
  await modelRow.element().focus();
  await (modelRow.element().focus(), userEvent.keyboard("{ArrowRight}"));
  const submenu = page.getBySelector(".agent-model-selection__submenu");
  await expect.element(submenu).toBeVisible();
  const metrics = await ((element) => {
    const rect = element.getBoundingClientRect();
    return {
      clientHeight: element.clientHeight,
      scrollHeight: element.scrollHeight,
      top: rect.top,
      bottom: rect.bottom,
    };
  })(submenu.element());
  expect(metrics.scrollHeight).toBeGreaterThan(metrics.clientHeight);
  expect(metrics.clientHeight).toBeLessThanOrEqual(340);
  expect(metrics.top).toBeGreaterThanOrEqual(0);
  expect(metrics.bottom).toBeLessThanOrEqual(520);
  await submenu.hover();
  await submenu.wheel({ delta: { y: 12000 } });
  await expect
    .poll(() => ((element) => element.scrollTop)(submenu.element()))
    .toBeGreaterThan(0);
  const last = page.getByRole("menuitem", { name: "Model 80", exact: true });
  await expect.element(last).toBeVisible();
  const lastBox = await last.element().getBoundingClientRect();
  const submenuBox = await submenu.element().getBoundingClientRect();
  expect(lastBox).not.toBeNull();
  expect(submenuBox).not.toBeNull();
  expect(lastBox!.y + lastBox!.height).toBeLessThanOrEqual(
    submenuBox!.y + submenuBox!.height + 1,
  );
  await last.click();
  await expect
    .element(page.getBySelector(".agent-model-selection__popover"))
    .toBeVisible();
  await expect.element(trigger).toHaveTextContent("Model 80 · low");
  expect(
    await (window as any).selections[(window as any).selections.length - 1],
  ).toEqual({ model: "model-80", reasoningEffort: "low", serviceTier: null });
});
