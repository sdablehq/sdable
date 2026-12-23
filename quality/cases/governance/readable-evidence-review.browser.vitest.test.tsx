import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/readable-evidence-review/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(document.createElement("div"));
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
const totals = () => Object.fromEntries(
  [...document.querySelectorAll<HTMLElement>(".execution-verification__total")].map(node => [node.dataset.status, node.querySelector("strong")?.textContent]),
);
test("连续列表先给出三态数量，当前需求直接读原文、结论和证据", async () => {
  await mount();
  expect(totals()).toEqual({ approved: "1", notApproved: "1", unverified: "0" });
  const first = page.getBySelector("[data-requirement-key=r1]");
  const second = page.getBySelector("[data-requirement-key=r2]");
  await expect.element(first).toBeVisible();
  await expect.element(second).toBeVisible();
  const columns = [...document.querySelectorAll<HTMLElement>(".execution-verification__requirement")].map(node => node.dataset.requirementKey);
  expect(columns).toEqual(["r1", "r2"]);
  await expect.element(first).toMatchTextContent("Original promise r1");
  await expect.element(first).toMatchTextContent("Original scenario r1");
  await expect.element(first).toMatchTextContent("Missing native recovery and real Agent evidence.");
  await expect.element(first).toMatchTextContent("Only browser tests passed; native and real Agent remain unverified.");
  const verdict = first.getBySelector(".requirement-review__verdict");
  await expect.element(verdict.getByRole("button", {name: "View review reason", exact: true})).toBeVisible();
  await expect.element(verdict).toMatchTextContent("Not approved");
  await expect
    .poll(() => first.getByText("Full review reason r1", { exact: true }).length)
    .toBe(0);
  expect(await document.querySelector(".execution-verification")!.textContent).not.toContain("Review conclusion");
  expect(await document.querySelector(".execution-verification")!.textContent).not.toContain("Related evidence");
  const evidenceRegion = first.getByRole("region", { name: "Related evidence", exact: true });
  await expect.element(evidenceRegion).toMatchTextContent("Submission source");
  await expect.element(evidenceRegion).toMatchTextContent("Agent report");
  await expect.element(first.getByText("Full rationale b1", { exact: true })).toBeVisible();
  await expect.element(first.getByText("Full feedback only b1", { exact: true })).toBeVisible();
  expect((window as any).calls.filter((call: {command: string}) => call.command !== "get_evidence_original")).toEqual([]);
  const firstEvidenceTab = first.getByRole("tab", { name: /Evidence 1/ });
  await expect.element(firstEvidenceTab).toMatchTextContent("Evidence 1");
  expect(firstEvidenceTab.element().getAttribute("aria-label")).toBe("Evidence 1 · Terminal");
  await expect.element(firstEvidenceTab).not.toMatchTextContent("Terminal");
  await expect
    .element(page.getByRole("region", { name: "Unbound material", exact: false }))
    .toMatchTextContent("Unbound observation");
  const reasonButton = first.getByRole("button", { name: "View review reason", exact: true });
  await reasonButton.click();
  const reasonDialog = page.getByRole("dialog");
  await expect.element(reasonDialog).toMatchTextContent("Full review reason r1");
  await expect.element(reasonDialog).toMatchTextContent("Requirement 1 · proof");
  await expect.element(reasonDialog).toMatchTextContent("Not approved");
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => reasonDialog.length).toBe(0);
  await expect.element(reasonButton).toHaveFocus();
  const originalButton = first.getByRole("button", { name: "View original material", exact: true });
  await originalButton.click();
  const original = page.getByRole("dialog", { exact: false });
  await expect.element(original).toMatchTextContent("Original terminal output e1");
  await expect.poll(() => original.getByRole("button", { name: "View full data", exact: false }).length).toBe(0);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => original.length).toBe(0);
  await expect.element(originalButton).toHaveFocus();
});
test("切换材料与需求保留各自结论和反馈归属，不虚构旧摘要", async () => {
  await mount();
  const first = page.getBySelector("[data-requirement-key=r1]");
  const second = page.getBySelector("[data-requirement-key=r2]");
  await first.getByRole("tab", { name: /Evidence 2/ }).click();
  await expect.element(first.getBySelector(".requirement-evidence__summary > p")).toHaveTextContent("None");
  await expect.element(first.getByText("Full rationale b2", { exact: true })).toBeVisible();
  await expect.element(first.getBySelector(".requirement-review__verdict")).toMatchTextContent("Not approved");
  await expect
    .element(first.getBySelector(".requirement-review__summary"))
    .toMatchTextContent("Missing native recovery and real Agent evidence.");
  await expect.element(second).toMatchTextContent("Only browser tests passed");
  await expect.element(second.getByText("Separate feedback b3", { exact: true })).toBeVisible();
  await expect
    .poll(() => second.getByText("Full feedback only b1", { exact: true }).length)
    .toBe(0);
  await expect.poll(() => {
    const tabs = document.querySelector<HTMLElement>(".requirement-evidence-tabs");
    return tabs ? getComputedStyle(tabs).flexWrap : "";
  }).toBe("wrap");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.data.requirementEvidence[0].reviewSummary = null;
      state.refresh();
    })(),
  );
  const verdict = first.getBySelector(".requirement-review__verdict");
  await expect.element(verdict).toMatchTextContent("Not approved");
  await expect.element(verdict).not.toMatchTextContent("No author summary");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.data.requirementEvidence[0].status = "unverified";
      state.refresh();
    })(),
  );
  await expect.poll(() => totals()).toEqual({ approved: "1", notApproved: "0", unverified: "1" });
  await expect.element(first.getBySelector(".requirement-review__empty")).toMatchTextContent("No review conclusion yet");
  await expect.element(first.getByText("Full rationale b2", { exact: true })).toBeVisible();
});
test("键盘折叠保持编号与前后的阅读位置，返工草稿跨阅读保留", async () => {
  await mount();
  await flushSync(() => (window as any).ready(true));
  const first = page.getBySelector("[data-requirement-key=r1]");
  const second = page.getBySelector("[data-requirement-key=r2]");
  const row = first.element() as HTMLElement;
  const heading = row.querySelector<HTMLButtonElement>(".requirement-title")!;
  const body = row.querySelector<HTMLElement>(".requirement-body")!;
  heading.focus();
  await flushSync(() => heading.click());
  await expect.poll(() => heading.getAttribute("aria-expanded")).toBe("false");
  await expect.poll(() => body.checkVisibility()).toBe(false);
  expect(document.activeElement).toBe(heading);
  expect(row.querySelector(".requirement-title__number")?.textContent).toBe("01");
  expect([...document.querySelectorAll<HTMLElement>(".execution-verification__requirement")].map(node => node.dataset.requirementKey)).toEqual(["r1", "r2"]);
  await expect.element(second).toBeVisible();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => heading.getAttribute("aria-expanded")).toBe("true");
  await page.getByRole("button", { name: "Rework", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Review comments", exact: false });
  const draft = dialog.getByRole("textbox", { name: "Overall comment (optional)", exact: false });
  await draft.fill("Requirement 1: retain the native gap");
  await dialog.getByRole("button", { name: "Close", exact: true }).last().click();
  await expect.poll(() => dialog.length).toBe(0);
  await flushSync(() => (window as any).refresh());
  await expect.poll(() => first.getByText("Full rationale b2", { exact: true }).length).toBe(0);
  await page.getByRole("button", { name: "Rework", exact: true }).click();
  await expect.element(dialog.getByRole("textbox", { name: "Overall comment (optional)", exact: false })).toHaveValue("Requirement 1: retain the native gap");
  await expect.poll(() => dialog.getByRole("textbox", { exact: false }).length).toBe(1);
  expect(
    await (window as any).calls.filter((call: { command: string }) => call.command !== "get_change_review" && call.command !== "get_evidence_original"),
  ).toEqual([]);
});
test("材料页签按来源键盘切换，关闭原件后恢复原入口与选择", async () => {
  (window as any).longOriginal = true;
  await mount();
  const first = page.getBySelector("[data-requirement-key=r1]");
  const tabs = first.getByRole("tablist", { name: "Evidence selection", exact: false });
  await tabs.getByRole("tab", { name: /Evidence 2/ }).element().focus();
  await userEvent.keyboard("{ArrowLeft}");
  await expect.element(tabs.getByRole("tab", { name: /Evidence 1/ })).toHaveAttribute("aria-selected", "true");
  const open = async () => {
    const button = first
      .getBySelector(".requirement-evidence-panel > div:not([hidden])")
      .getByRole("button", { name: "View original material", exact: true });
    await button.click();
    await expect.element(page.getByRole("dialog", { exact: false })).toMatchTextContent("Recorded line");
    await userEvent.keyboard("{Escape}");
    await expect.element(button).toHaveFocus();
  };
  await open();
  await tabs.getByRole("tab", { name: /Evidence 2/ }).click();
  await expect.element(tabs.getByRole("tab", { name: /Evidence 2/ })).toHaveAttribute("aria-selected", "true");
  await expect.element(first.getByText("Full rationale b2", { exact: true })).toBeVisible();
  await open();
  expect(
    await (window as any).calls.filter((call: any) => call.command === "get_evidence_original").length,
  ).toBeGreaterThanOrEqual(2);
});
