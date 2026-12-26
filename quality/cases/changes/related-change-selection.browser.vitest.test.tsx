import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/related-change-selection/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
async function openDefinition(
  config: {
    locale?: string;
    creation?: boolean;
    count?: number;
  } = {},
) {
  await flushSync(() =>
    ((config) => {
      localStorage.setItem("sdable.locale", config.locale);
      (window as any).relatedConfiguration = config;
    })({ locale: "en-US", ...config }),
  );
  await mount();
}
function relatedPanel(title = "Related Changes") {
  return page.getBySelector(".change-definition-context section.draft-description-field").filter({
    has: page.getBySelector(".config-label").filter({ hasText: title }),
  });
}
for (const [locale, title, empty] of [
  ["zh-CN", "关联变更", "暂无"],
  ["en-US", "Related Changes", "None"],
] as const) {
  test(`concise related Change label and empty state in ${locale}`, async () => {
    await openDefinition({ locale });
    const panel = relatedPanel(title);
    await expect.element(panel).toBeVisible();
    await expect
      .element(panel.getBySelector(".compact-setting__body"))
      .toHaveTextContent(empty);
    expect(await (window as any).relatedQueries).toEqual([]);
  });
}
test("scroll and browse all eligible pages while limiting selection to five", async () => {
  await openDefinition();
  const panel = relatedPanel();
  await panel.getByRole("button", { name: "Edit", exact: true }).click();
  const options = panel.getByRole("group", {
    name: "Related Changes",
    exact: true,
  });
  await expect
    .poll(() => options.getByRole("checkbox", { exact: false }).length)
    .toBe(49);
  await expect
    .element(options.getByRole("checkbox", { name: "Related 4", exact: true }))
    .toBeEnabled();
  await expect
    .poll(() => options.getByText("Current Change", { exact: true }).length)
    .toBe(0);
  await expect
    .poll(() => options.getByText(/^Cancelled /, { exact: false }).length)
    .toBe(0);
  const size = await ((el) => ({
    height: el.clientHeight,
    content: el.scrollHeight,
    overflow: getComputedStyle(el).overflowY,
  }))(options.element());
  expect(size.content).toBeGreaterThan(size.height);
  expect(size.height).toBeLessThanOrEqual(320);
  expect(size.overflow).toBe("auto");
  await options
    .getByRole("checkbox", { name: "Related 49", exact: true })
    .element()
    .scrollIntoView();
  expect(await ((el) => el.scrollTop)(options.element())).toBeGreaterThan(0);
  for (let i = 1; i <= 5; i++)
    await options
      .getByRole("checkbox", { name: `Related ${i}`, exact: true })
      .click();
  await expect
    .element(options.getByRole("checkbox", { name: "Related 6", exact: true }))
    .toBeDisabled();
  await options
    .getByRole("checkbox", { name: "Related 1", exact: true })
    .click();
  await options
    .getByRole("checkbox", { name: "Related 6", exact: true })
    .click();
  await panel.getByRole("button", { name: "Next page", exact: true }).click();
  await expect
    .poll(() => options.getByRole("checkbox", { exact: false }).length)
    .toBe(16);
  await expect
    .element(options.getByRole("checkbox", { name: "Related 65", exact: true }))
    .toBeDisabled();
  await panel
    .getByRole("button", { name: "Cancel related-2", exact: true })
    .click();
  await options
    .getByRole("checkbox", { name: "Related 65", exact: true })
    .click();
  await panel
    .getByRole("button", { name: "Back to latest", exact: true })
    .click();
  await expect
    .element(options.getByRole("checkbox", { name: "Related 6", exact: true }))
    .toBeChecked();
  expect(await (window as any).relatedSelection).toEqual([
    "related-3",
    "related-4",
    "related-5",
    "related-6",
    "related-65",
  ]);
  const queries = await (window as any).relatedQueries;
  expect(queries).toHaveLength(3);
  expect(
    queries.every(
      (q: { excludeStage?: string; limit: number }) =>
        q.excludeStage === "Cancelled" && q.limit === 50,
    ),
  ).toBe(true);
  await panel.getByRole("button", { name: "Save", exact: true }).click();
  await expect
    .poll(() =>
      panel
        .getBySelector(".compact-setting__body li")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual([
      "Related 3",
      "Related 4",
      "Related 5",
      "Related 6",
      "Related 65",
    ]);
  await panel.getByRole("button", { name: "Edit", exact: true }).click();
  await panel
    .getByRole("button", { name: "Cancel related-65", exact: true })
    .click();
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect
    .poll(() => panel.getBySelector(".compact-setting__body li").length)
    .toBe(5);
});
test("failed candidate page retries without losing selected identities", async () => {
  await openDefinition();
  const panel = relatedPanel();
  await panel.getByRole("button", { name: "Edit", exact: true }).click();
  const options = panel.getByRole("group", {
    name: "Related Changes",
    exact: true,
  });
  await options
    .getByRole("checkbox", { name: "Related 1", exact: true })
    .click();
  await flushSync(() =>
    (() => {
      (window as any).relatedFailNext = true;
    })(),
  );
  await panel.getByRole("button", { name: "Next page", exact: true }).click();
  await expect
    .element(panel.getBySelector(".change-page-controls .error-projection"))
    .toMatchTextContent("Candidate read failed");
  await expect
    .poll(() => panel.getByText("None", { exact: true }).length)
    .toBe(0);
  expect(await (window as any).relatedSelection).toEqual(["related-1"]);
  await panel.getByRole("button", { name: "Retry", exact: true }).click();
  await expect
    .element(options.getByRole("checkbox", { name: "Related 65", exact: true }))
    .toBeEnabled();
  await expect
    .poll(() => panel.getByRole("alert", { exact: false }).length)
    .toBe(0);
  await panel
    .getByRole("button", { name: "Back to latest", exact: true })
    .click();
  await expect
    .element(options.getByRole("checkbox", { name: "Related 1", exact: true }))
    .toBeChecked();
});
test("new Change reuses the concise scrollable candidate selector", async () => {
  await openDefinition({ locale: "zh-CN", creation: true });
  const field = page.getBySelector(".change-drawer__context");
  await field.getBySelector("summary").click();
  await expect
    .element(field.getBySelector(".change-drawer__field-label"))
    .toHaveTextContent("关联变更");
  await expect
    .poll(() => field.getByText("供后续会话使用", { exact: false }).length)
    .toBe(0);
  const options = field.getByRole("group", {
    name: "关联变更",
    exact: true,
  });
  await expect
    .poll(() => options.getByRole("checkbox", { exact: false }).length)
    .toBe(50);
  await expect
    .poll(() => options.getByText(/^Cancelled /, { exact: false }).length)
    .toBe(0);
  await options
    .getByRole("checkbox", { name: "Related 49", exact: true })
    .element()
    .scrollIntoView();
  const overflow = await ((el) => ({
    top: el.scrollTop,
    horizontal: el.scrollWidth > el.clientWidth,
  }))(options.element());
  expect(overflow.top).toBeGreaterThan(0);
  expect(overflow.horizontal).toBe(false);
});
