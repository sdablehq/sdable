import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/readable-evidence-review/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("current R groups its conclusion and evidence; originals open directly and reasoning is disclosed", async () => {
  await mount();
  const current = page.getBySelector("[data-requirement-key=r1]");
  await expect
    .element(current)
    .toMatchTextContent("Missing native recovery and real Agent evidence.");
  await expect
    .element(current)
    .toMatchTextContent(
      "Only browser tests passed; native and real Agent remain unverified.",
    );
  await expect
    .element(current.getByText("Full review reason r1", { exact: true }))
    .not.toBeVisible();
  await expect
    .element(current.getByText("Full rationale b1", { exact: true }))
    .not.toBeVisible();
  await expect
    .element(current.getByText("Full feedback only b1", { exact: true }))
    .not.toBeVisible();
  expect(await (window as any).calls).toEqual([]);
  await expect
    .element(current.getBySelector(".requirement-evidence__facts"))
    .toHaveTextContent("TerminalAgent report");
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".execution-verification__history,.evidence-review-entries",
        ).length,
    )
    .toBe(0);
  await expect
    .element(
      page.getByRole("region", { name: "Unbound material", exact: false }),
    )
    .toMatchTextContent("Unbound observation");
  await current.getByText("Expand review reason", { exact: true }).click();
  await expect
    .element(current.getByText("Full review reason r1", { exact: true }))
    .toBeVisible();
  await current
    .getBySelector(".requirement-evidence__explanation > summary")
    .click();
  await expect
    .element(current.getByText("Full rationale b1", { exact: true }))
    .toBeVisible();
  await expect
    .element(current.getByText("Full feedback only b1", { exact: true }))
    .toBeVisible();
  await expect
    .element(
      current.getByRole("region", { name: "Review conclusion", exact: true }),
    )
    .toMatchTextContent("Not approved");
  await expect
    .element(
      current.getByRole("region", { name: "Related evidence", exact: true }),
    )
    .toMatchTextContent("Evidence summary:");
  await expect
    .element(current.getByText("Collapse review reason", { exact: true }))
    .toBeVisible();
  const originalButton = current.getByRole("button", {
    name: "View original material",
    exact: true,
  });
  await originalButton.click();
  const original = page.getByRole("dialog", { exact: false });
  await expect
    .element(original)
    .toMatchTextContent("Original terminal output e1");
  await expect
    .poll(
      () =>
        original.getByRole("button", { name: "View full data", exact: false })
          .length,
    )
    .toBe(0);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => original.length).toBe(0);
  await expect.element(originalButton).toHaveFocus();
  const facts = current.getBySelector(".requirement-evidence__facts > span");
  expect(
    await ((nodes) =>
      nodes.every(
        (node) =>
          getComputedStyle(node).color === getComputedStyle(nodes[0]!).color,
      ))(facts.elements()),
  ).toBe(true);
});
test("switching R and E retains independent selection and expanded detail without inventing legacy summaries", async () => {
  await mount();
  const first = page.getBySelector("[data-requirement-key=r1]");
  await first.getByRole("tab", { name: "Evidence2", exact: true }).click();
  await expect.element(first).toMatchTextContent("Evidence summary: None");
  await first
    .getBySelector(".requirement-evidence__explanation > summary:visible")
    .click();
  await expect
    .element(first.getByText("Full rationale b2", { exact: true }))
    .toBeVisible();
  await page.getByRole("tab", { name: /Requirement2/, exact: false }).click();
  const second = page.getBySelector("[data-requirement-key=r2]");
  await expect.element(second).toMatchTextContent("Only browser tests passed");
  await second
    .getBySelector(".requirement-evidence__explanation > summary")
    .click();
  await expect
    .element(second.getByText("Separate feedback b3", { exact: true }))
    .toBeVisible();
  await expect
    .poll(
      () => second.getByText("Full feedback only b1", { exact: true }).length,
    )
    .toBe(0);
  await page.getByRole("tab", { name: /Requirement1/, exact: false }).click();
  await expect
    .element(first.getByRole("tab", { name: "Evidence2", exact: true }))
    .toHaveAttribute("aria-selected", "true");
  await expect
    .element(first.getByText("Full rationale b2", { exact: true }))
    .toBeVisible();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.data.requirementEvidence[0].reviewSummary = null;
      state.refresh();
    })(),
  );
  const conclusion = first.getByRole("region", {
    name: "Review conclusion",
    exact: true,
  });
  await expect.element(conclusion).toMatchTextContent("Not approved");
  await expect.element(conclusion).not.toMatchTextContent("No author summary");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.data.requirementEvidence[0].status = "unverified";
      state.refresh();
    })(),
  );
  await expect
    .element(conclusion)
    .toMatchTextContent("No review conclusion yet");
  await expect
    .element(first.getByText("Full rationale b2", { exact: true }))
    .toBeVisible();
});
test("keyboard navigation preserves all R statuses and the unified Rework draft", async () => {
  await mount();
  await flushSync(() => (window as any).ready(true));
  const tabs = page.getBySelector(".requirement-switcher");
  await expect
    .element(
      tabs.getByRole("tab", {
        name: /Requirement1.*Not approved/,
        exact: false,
      }),
    )
    .toBeVisible();
  await expect
    .element(
      tabs.getByRole("tab", { name: /Requirement2.*Approved/, exact: false }),
    )
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".change-review textarea").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page
          .getBySelector(".change-review")
          .getByRole("button", {
            name: /^(Disagree with conclusion|Add overall comment|Save comments)$/,
            exact: false,
          }).length,
    )
    .toBe(0);
  await page.getByRole("button", { name: "Rework", exact: true }).click();
  const dialog = page.getByRole("dialog", {
    name: "Review comments",
    exact: false,
  });
  const draft = dialog.getByRole("textbox", {
    name: "Overall comment (optional)",
    exact: false,
  });
  await draft.fill("Requirement 1: retain the native gap");
  await dialog
    .getByRole("button", { name: "Close", exact: true })
    .last()
    .click();
  await tabs
    .getByRole("tab", { name: /Requirement2/, exact: false })
    .element()
    .focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .element(tabs.getByRole("tab", { name: /Requirement2/, exact: false }))
    .toHaveAttribute("aria-selected", "true");
  await tabs.getByRole("tab", { name: /Requirement1/, exact: false }).click();
  await page
    .getBySelector("[data-requirement-key=r1]")
    .getByRole("tab", { name: "Evidence2", exact: true })
    .click();
  await flushSync(() => (window as any).refresh());
  expect(
    await ((node) => node.scrollWidth <= node.clientWidth)(
      page.getBySelector("main").element(),
    ),
  ).toBe(true);
  await page.getByRole("button", { name: "Rework", exact: true }).click();
  await expect
    .element(draft)
    .toHaveValue("Requirement 1: retain the native gap");
  await expect
    .poll(() => dialog.getByRole("textbox", { exact: false }).length)
    .toBe(1);
  expect(
    await ((node) => node.scrollWidth <= node.clientWidth)(dialog.element()),
  ).toBe(true);
  expect(
    await (window as any).calls.filter(
      (call: { command: string }) => call.command !== "get_change_review",
    ),
  ).toEqual([]);
});
test("R and E retain actual outer positions and explanations across pointer and keyboard switches", async ({
  annotate,
}) => {
  await mount();
  await flushSync(() =>
    (() => {
      (window as any).longOriginal = true;
    })(),
  );
  const outer = page.getBySelector("main.stage-book__page-scroll");
  (outer.element() as HTMLElement).style.setProperty(
    "height",
    "260px",
    "important",
  );
  (outer.element() as HTMLElement).style.setProperty(
    "scroll-behavior",
    "auto",
    "important",
  );
  const first = page.getBySelector("[data-requirement-key=r1]");
  const second = page.getBySelector("[data-requirement-key=r2]");
  const active = () =>
    page.getBySelector(
      ".execution-verification__requirement:not([hidden]) .requirement-evidence-panel > div:not([hidden])",
    );
  const position = () => ((node) => node.scrollTop)(outer.element());
  const near = async (actual: () => number, expected: number) => {
    await expect
      .poll(async () => Math.abs((await actual()) - expected))
      .toBeLessThanOrEqual(2);
  };
  const pointer = async (tab: import("vitest/browser").Locator) => {
    await flushSync(() =>
      ((node) =>
        node.addEventListener(
          "pointerdown",
          () => {
            (window as any).positionAtSwitch = node.closest(
              ".stage-book__page-scroll",
            )!.scrollTop;
          },
          { once: true, capture: true },
        ))(tab.element()),
    );
    await tab.click();
    return (window as any).positionAtSwitch as number;
  };
  const keyboard = async (
    tab: import("vitest/browser").Locator,
    key: string,
    top: number,
  ) => {
    await tab.element().focus();
    await flushSync(() =>
      ((node, value) => {
        node.scrollTop = value;
      })(outer.element(), top),
    );
    await expect.poll(position).toBeGreaterThan(0);
    await flushSync(() =>
      ((node) =>
        node.addEventListener(
          "keydown",
          () => {
            (window as any).positionAtSwitch = node.closest(
              ".stage-book__page-scroll",
            )!.scrollTop;
          },
          { once: true, capture: true },
        ))(tab.element()),
    );
    await userEvent.keyboard("{" + key + "}");
    return (window as any).positionAtSwitch as number;
  };
  const open = async () => {
    await active()
      .getBySelector(".requirement-evidence__explanation > summary")
      .click();
    const button = active().getByRole("button", {
      name: "View original material",
      exact: true,
    });
    await button.click();
    await expect
      .element(page.getByRole("dialog", { exact: false }))
      .toMatchTextContent("Recorded line");
    await userEvent.keyboard("{Escape}");
    await expect.element(button).toHaveFocus();
  };
  await first.getByText("Expand review reason", { exact: true }).click();
  await open();
  const eTabs = first.getByRole("tablist", {
    name: "Evidence selection",
    exact: false,
  });
  const e1Outer = await pointer(
    eTabs.getByRole("tab", { name: "Evidence2", exact: true }),
  );
  expect(e1Outer).toBeGreaterThan(0);
  await open();
  const e2Outer = await pointer(
    eTabs.getByRole("tab", { name: "Evidence1", exact: true }),
  );
  expect(e2Outer).toBeGreaterThan(0);
  await near(position, e1Outer);
  await expect
    .element(active().getBySelector(".requirement-evidence__explanation"))
    .toHaveAttribute("open", "");
  await pointer(eTabs.getByRole("tab", { name: "Evidence2", exact: true }));
  await near(position, e2Outer);
  const rTabs = page.getBySelector(".requirement-switcher");
  const r1Outer = await keyboard(
    rTabs.getByRole("tab", { name: /Requirement1/, exact: false }),
    "ArrowRight",
    120,
  );
  await expect.element(second).toBeVisible();
  await second.getByText("Expand review reason", { exact: true }).click();
  await open();
  const r2Outer = await keyboard(
    rTabs.getByRole("tab", { name: /Requirement2/, exact: false }),
    "ArrowLeft",
    100,
  );
  await near(position, r1Outer);
  await expect
    .element(eTabs.getByRole("tab", { name: "Evidence2", exact: true }))
    .toHaveAttribute("aria-selected", "true");
  await keyboard(
    rTabs.getByRole("tab", { name: /Requirement1/, exact: false }),
    "ArrowRight",
    r1Outer,
  );
  await near(position, r2Outer);
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "get_evidence_original",
    ).length,
  ).toBe(3);
  await annotate(
    JSON.stringify({ e1Outer, e2Outer, r1Outer, r2Outer, tolerance: 2 }),
    "scroll-observations",
  );
});
