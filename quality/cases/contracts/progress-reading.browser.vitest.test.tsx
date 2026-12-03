import { expect, test } from "vitest";
import { render as renderComponent } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { ProgressSteps } from "../../../apps/desktop/src/components/ui/ProgressSteps";
import { groupParallelProgress } from "../../../apps/desktop/src/components/ui/groupProgressNodes";
import type { ProgressNode } from "../../../apps/desktop/src/components/ui/progressNodes";
import { ExecutionSteps } from "../../../apps/desktop/src/features/actions/ExecutionSteps";
import type { ActionStep } from "../../../apps/desktop/src/types/action";
import "../../../apps/desktop/src/styles/app.scss";

let container: HTMLDivElement;
const step = (id: string, dependsOn: string[], status: ProgressNode["status"]): ProgressNode => ({
  id, title: id, dependsOn, status, relations: "known", statusLabel: status,
  detail: <pre>{`${id} original output\n`.repeat(50)}</pre>,
});
function facts() {
  return [step("Prepare", [], "success"), step("A", ["Prepare"], "failed"), step("B", ["Prepare"], "running"),
    step("C", ["A"], "pending"), step("D", ["B", "C"], "pending")];
}
function mount() {
  container = document.createElement("div");
  container.style.width = "340px";
  document.body.append(container);
  return (items: ProgressNode[], identity = "first", orientation: "horizontal" | "vertical" = "horizontal") => renderComponent(
    <ProgressSteps identity={identity} locale="en-US" label="Execution" orientation={orientation}
      items={groupParallelProgress(items, identity, "Branches")} />, { container },
  );
}
function button(text: string) {
  const result = [...container!.querySelectorAll<HTMLButtonElement>("button")].find(item => (item.getAttribute("aria-label") ?? item.textContent)?.startsWith(text));
  if (!result) throw new Error(`Missing reading button: ${text}`);
  return result;
}
async function click(text: string) { await userEvent.click(button(text)); }
function detail() { return container!.querySelector<HTMLElement>(".progress-drawer__content > section")!; }

test("a single view retains exact dependencies and selection through updates", async () => {
  const render = mount();
  await render(facts());
  expect(container!.querySelectorAll('.status-list[data-orientation="horizontal"]')).toHaveLength(1);
  expect(container!.querySelector<HTMLElement>(".progress-drawer__content")!.hidden).toBe(true);
  await click("Progress details");
  expect(detail().getAttribute("aria-label")).toBe("Branches");
  await click("C");
  expect(detail().textContent).toContain("Actual prerequisites · A");
  const updated = facts().map(item => item.id === "A" ? { ...item, status: "success" as const } : item);
  await render([updated[0]!, updated[2]!, updated[1]!, ...updated.slice(3)]);
  expect(button("C").getAttribute("aria-expanded")).toBe("true");
  expect(detail().textContent).toContain("Actual prerequisites · A");
  await click("D");
  expect(detail().textContent).toContain("Actual prerequisites · B · C");
  expect(detail().textContent).not.toContain("Actual prerequisites · A");
  await render(updated.map(item => item.id === "B" ? { ...item, status: "failed" as const } : item));
  expect(detail().textContent).toContain("D original output");
  expect(detail().textContent).toContain("Actual prerequisites · B · C");
  expect(container!.scrollWidth).toBeLessThanOrEqual(container!.clientWidth + 1);
});

test("the details drawer has fixed height and preserves focus, scroll and disclosure", async () => {
  const render = mount();
  const original = facts();
  await render(original);
  await click("Progress details");
  const content = container!.querySelector<HTMLElement>(".progress-drawer__content")!;
  const initialHeight = content.getBoundingClientRect().height;
  await click("C");
  expect(content.scrollHeight).toBeGreaterThan(content.clientHeight);
  content.scrollTop = 90;
  const scroll = content.scrollTop;
  const summary = button("Progress details");
  summary.focus();
  await render([original[0]!, { ...original[2]!, title: "B with a very long resource path ".repeat(10) }, original[1]!, ...original.slice(3)]);
  expect(document.activeElement).toBe(summary);
  expect(content.getBoundingClientRect().height).toBe(initialHeight);
  expect(content.scrollTop).toBe(scroll);
  await click("D");
  expect(content.getBoundingClientRect().height).toBe(initialHeight);
  await click("Progress details");
  expect(content.hidden).toBe(true);
  await render(original.map(item => item.id === "A" ? { ...item, status: "running" as const } : item));
  expect(content.hidden).toBe(true);
  await render(original, "other");
  expect(container!.querySelector<HTMLElement>(".progress-drawer__content")!.hidden).toBe(true);
});

for (const orientation of ["horizontal", "vertical"] as const) {
  test(`duplicate ActionStep records retain individual results and diagnostics in ${orientation} and dependency views`, async () => {
    mount();
    const steps: ActionStep[] = [
      { key: "repeated", label: "First record", status: "completed", dependsOn: [], detail: "First body only" },
      { key: "repeated", label: "Second record", status: "active", dependsOn: [], detail: "Second body only",
        diagnostic: { code: 90001, message: "Second diagnostic only",
          data: { errorId: "second-occurrence", technicalDetail: "Second diagnostic only" } } },
    ];
    const original = structuredClone(steps);
    await renderComponent(<ExecutionSteps executionId="duplicates" locale="en-US" label="Execution"
      orientation={orientation} steps={steps}
      renderOutput={record => <p>{record === steps[0] ? "First result only" : "Second result only"}</p>} />, { container });
    const originalIds = () => [...container!.querySelectorAll("[data-step-id]")].map(node => node.getAttribute("data-step-id"));
    const assertSecond = async (element: Element) => {
      expect(element.textContent).toContain("Second body only");
      expect(element.textContent).toContain("Second result only");
      expect(element.textContent).not.toContain("First body only");
      const diagnostic = element.querySelector<HTMLDetailsElement>(".error-projection__details")!;
      if (!diagnostic.open) await userEvent.click(diagnostic.querySelector("summary")!);
      expect(diagnostic.open).toBe(true);
      expect(diagnostic.getBoundingClientRect().height).toBeGreaterThan(0);
      expect(diagnostic.innerText).toContain("Second diagnostic only");
    };
    expect(originalIds()).toEqual(["repeated", "repeated"]);
    expect(container!.querySelector(".progress-steps__errors")?.textContent).toContain("Duplicate step identity");
    await click("Progress details");
    await assertSecond(detail());
    await click("First record");
    expect(detail().textContent).toContain("First body only");
    expect(detail().textContent).toContain("First result only");
    expect(detail().textContent).not.toContain("Second diagnostic only");
    await click("Second record");
    await assertSecond(detail());
    expect(originalIds()).toEqual(["repeated", "repeated"]);
    expect(steps).toEqual(original);
  });
}
