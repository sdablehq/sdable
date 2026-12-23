import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render as renderReact } from "vitest-browser-react/pure";
import { ProgressSteps, type ProgressNode } from "./ProgressSteps";
import { ProgressDialog } from "./ProgressDialog";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

afterEach(cleanup);

const items: ProgressNode[] = [
  { id: "first", title: "Prepare", status: "success", statusLabel: "Completed", relations: "known" },
  { id: "next", title: "Read progress from a very long named resource ".repeat(8), status: "running", statusLabel: "Running",
    summary: "Reading resources", detail: "Observed resource detail", dependsOn: ["first"], relations: "known" },
];

test.each([
  { width: 720, orientation: undefined },
  { width: 720, orientation: "horizontal" },
] as const)("progress aligns titles and marks at $width px ($orientation)", async ({ width, orientation }) => {
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = `${width}px`;
  await renderReact(<ProgressSteps identity="progress" items={items} label="Operation progress" locale="en-US" {...(orientation ? { orientation } : {})} />, { container: host });
  const list = host.querySelector("ol")!;
  expect(list.scrollWidth).toBeLessThanOrEqual(list.clientWidth + 1);
  expect(list.children).toHaveLength(2);
  expect(host.textContent).not.toContain("Observed resource detail");
  expect(host.textContent).toContain("Reading resources");

  for (const row of list.children) {
    const mark = row.querySelector(".status-list__mark")!.getBoundingClientRect();
    const title = row.querySelector<HTMLButtonElement>("button.status-list__title")!;
    const text = title.getBoundingClientRect();
    const style = getComputedStyle(title);
    expect(Math.abs(mark.top + mark.height / 2 - text.top - text.height / 2)).toBeLessThan(1);
    expect(text.left - mark.right).toBeGreaterThanOrEqual(10);
    expect(text.height).toBeLessThanOrEqual(parseFloat(style.lineHeight) + 1);
    expect(style.whiteSpace).toBe("nowrap");
    expect(style.borderTopWidth).toBe("0px");
    expect(style.backgroundColor).toBe("rgba(0, 0, 0, 0)");
  }

  const [first, next] = [...list.querySelectorAll<HTMLButtonElement>("button.status-list__title")];
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(first);
  expect(getComputedStyle(first!).outlineStyle).toBe("none");
  expect(getComputedStyle(first!.querySelector("strong")!).textDecorationLine).toBe("underline");
  await userEvent.keyboard("{Enter}");
  expect(first!.getAttribute("aria-pressed")).toBe("true");
  await userEvent.keyboard("{Tab}{Enter}");
  expect(next!.getAttribute("aria-pressed")).toBe("true");

  const details = host.querySelector<HTMLButtonElement>(".progress-drawer button")!;
  expect(details.getAttribute("aria-expanded")).toBe("false");
  await userEvent.click(details);
  expect(host.textContent).toContain("Observed resource detail");
  expect(host.textContent).toContain("Actual prerequisites · Prepare");
});

test("progress follows the running step in details until the user selects a node", async () => {
  const host = document.body.appendChild(document.createElement("div"));
  const render = (nodes: readonly ProgressNode[]) =>
    renderReact(<ProgressSteps identity="progress" items={nodes} label="Operation progress" locale="en-US" />, { container: host });
  const prepare = items[0]!;
  const read = items[1]!;
  await render([{ ...prepare, status: "pending" }, { ...read, status: "pending" }]);
  const [first, next] = host.querySelectorAll<HTMLButtonElement>("button.status-list__title");
  expect(first!.getAttribute("aria-pressed")).toBe("false");
  expect(next!.getAttribute("aria-pressed")).toBe("false");
  expect(getComputedStyle(first!).color).toBe(getComputedStyle(next!).color);

  const drawer = host.querySelector<HTMLButtonElement>(".progress-drawer button")!;
  drawer.focus();
  await userEvent.keyboard("{Enter}");
  const details = host.querySelector(".progress-drawer__content section")!;
  expect(details.getAttribute("aria-label")).toBe(prepare.title);

  await render(items);
  expect(document.activeElement).toBe(drawer);
  expect(details.getAttribute("aria-label")).toBe(read.title);
  expect(next!.closest("li")?.getAttribute("aria-current")).toBe("step");
  expect(host.querySelector('[aria-pressed="true"]')).toBeNull();

  first!.focus();
  await userEvent.keyboard("{Enter}");
  await render([prepare, { ...read, status: "success" }]);
  expect(document.activeElement).toBe(first);
  expect(first!.getAttribute("aria-pressed")).toBe("true");
  expect(details.getAttribute("aria-label")).toBe(prepare.title);
});

test("narrow progress keeps elapsed time, current work and pinned history independent", async () => {
  await page.viewport(340, 500);
  const [first, next] = items;
  const draw = (step: ProgressNode) => <ProgressDialog title="Approve and run a change with a long title"
    context={"feature/".repeat(30)} startedAtMs={1000} finishedAtMs={124000} closeLabel="Close" onClose={() => {}}>
    <ProgressSteps identity="execution" orientation="horizontal" items={[{ ...first!, detail: "Prepared files" }, step]}
      locale="en-US" label="Operation" />
  </ProgressDialog>;
  const view = await renderReact(draw(next!));
  const card = document.querySelector<HTMLElement>(".action-execution-dialog > .confirmation-card")!;
  const rect = (selector: string) => card.querySelector(selector)!.getBoundingClientRect();
  const close = rect(".dialog-close-button");
  const elapsed = rect(".progress-dialog__elapsed");
  const title = rect("h2");
  expect(close.top - card.getBoundingClientRect().top).toBeCloseTo(12);
  expect(card.getBoundingClientRect().right - close.right).toBeCloseTo(12);
  expect(title.height).toBeGreaterThan(30);
  expect(elapsed.left - title.right).toBeGreaterThanOrEqual(10);
  expect(close.left - elapsed.right).toBeGreaterThanOrEqual(8);
  expect(elapsed.top).toBeLessThan(title.top + 16);
  expect(card.scrollWidth).toBe(card.clientWidth);
  const [prepare, read] = card.querySelectorAll<HTMLButtonElement>("button.status-list__title");
  expect(read!.getBoundingClientRect().top).toBeGreaterThan(prepare!.getBoundingClientRect().bottom);
  expect(getComputedStyle(prepare!.closest("li")!, "::after").content).not.toBe("none");
  await userEvent.click(prepare!);
  const drawer = card.querySelector<HTMLButtonElement>(".progress-drawer button")!;
  expect(drawer.getAttribute("aria-expanded")).toBe("false");
  expect(read!.closest("li")!.getAttribute("aria-current")).toBe("step");
  await userEvent.click(drawer);
  const content = card.querySelector<HTMLElement>(".progress-drawer__content")!;
  expect(content.innerText).toContain("Prepared files");
  expect(content.innerText).toContain("Prepare");
  const current = card.querySelector<HTMLElement>(".progress-steps__current")!;
  expect(current.innerText).toContain("Reading resources");
  expect(getComputedStyle(current).fontWeight).toBe("400");
  await view.rerender(draw({ ...next!, status: "failed", statusLabel: "Failed", summary: "Connection lost" }));
  expect(current.innerText).toContain("Connection lost");
  expect(content.innerText).toContain("Prepared files");
  await userEvent.click(drawer);
  await view.rerender(draw(next!));
  expect(drawer.getAttribute("aria-expanded")).toBe("false");
  await userEvent.click(prepare!);
  expect(prepare!.getAttribute("aria-pressed")).toBe("false");
  await userEvent.click(drawer);
  expect(content.innerText).toContain("Observed resource detail");
});
