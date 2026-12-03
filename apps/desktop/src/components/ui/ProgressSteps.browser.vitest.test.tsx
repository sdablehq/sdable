import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render as renderReact } from "vitest-browser-react/pure";
import { ProgressSteps, type ProgressNode } from "./ProgressSteps";
import "../../styles/app.scss";

afterEach(cleanup);

const items: ProgressNode[] = [
  { id: "first", title: "Prepare", status: "success", statusLabel: "Completed", relations: "known" },
  { id: "next", title: "Read progress from a very long named resource ".repeat(8), status: "running", statusLabel: "Running",
    summary: "Observed resource detail", dependsOn: ["first"], relations: "known" },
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
