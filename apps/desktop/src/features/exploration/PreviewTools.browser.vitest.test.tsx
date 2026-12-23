import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { setup, button, label, read, save, sendEdit, experiment } from "./Experiments.fixture.test";

test("one header, the floating rail and the detached view share the same selection", async () => {
  await setup();
  await button(/Compare/).click();
  const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="B"]');
  await expect.poll(() => frame()?.clientWidth).toBe(900);
  const original = frame()!.contentWindow;
  const header = document.querySelector(".experiment .explore-header")!;
  expect(Math.abs(frame()!.getBoundingClientRect().top - header.getBoundingClientRect().bottom)).toBeLessThan(2);
  expect(button("Finish experiment").query()).toBeNull();
  await button("More actions").click();
  await label("Viewport size").selectOptions("390 × 844");
  await expect.poll(() => frame()?.clientWidth).toBe(390);
  await button("Collapse tools").click();
  await expect.element(button("Mark an area")).not.toBeInTheDocument();
  expect(button("Immersive view").element().getBoundingClientRect().top).toBeGreaterThanOrEqual(button("Expand tools").element().getBoundingClientRect().bottom);
  await button("Immersive view").click();
  await expect.element(button("Exit immersive view")).toBeVisible();
  await button("Expand tools").click();
  await userEvent.keyboard("{ArrowLeft}");
  expect(document.querySelector(".preview-tools")?.getAttribute("data-left")).toBe("true");
  await label("Add to work surface").selectOptions("Findings · V1");
  await expect.element(page.getByRole("heading", { name: "Results" })).toBeVisible();
  await button("More actions").click();
  read.mockResolvedValueOnce(null);
  await button("Open in new window").click();
  expect(read.mock.calls.at(-1)).toEqual([
    "open_work_surface",
    {
      selection: {
        token: expect.any(String),
        projectId: "p",
        space: "s",
        selected: "r",
        zh: false,
        items: [
          { id: "e", kind: "workspace" },
          { id: "r", kind: "artifact" },
        ],
      },
    },
  ]);
  expect(frame()!.contentWindow === original).toBe(true);
  expect(document.querySelector("dialog:modal")).not.toBeNull();
  await userEvent.keyboard("{Escape}");
  await expect.element(button("Immersive view")).toBeVisible();
  expect(frame()!.clientWidth).toBe(390);
  expect(frame()!.contentWindow === original).toBe(true);
  expect(save).not.toHaveBeenCalled();
  expect(sendEdit).not.toHaveBeenCalled();
});

test("the whole toolbar moves freely over the live page and stays in reach as the surface shrinks", async () => {
  await setup();
  await button(/Compare/).click();
  await expect.element(button("Collapse tools")).toBeVisible();
  const rail = document.querySelector<HTMLElement>(".preview-tools")!;
  const host = document.querySelector<HTMLElement>(".work-pair__main")!;
  const original = document.querySelector("iframe")!.contentWindow;
  const bounds = () => rail.getBoundingClientRect();
  const initial = bounds();
  const first = rail.querySelector(".preview-tools__rail > button:first-child");
  expect(first).toBe(button("Collapse tools").element());
  expect(first?.nextElementSibling).toBe(button("Immersive view").element());
  const dragTo = (node: Element, x: number, y: number) =>
    userEvent.dragAndDrop(node, host, { force: true, targetPosition: { x, y }, timeout: 3000 });
  await dragTo(button("Collapse tools").element(), 735, 157);
  expect(bounds().top).toBeGreaterThan(initial.top + 45);
  expect(bounds().left).toBeLessThan(initial.left - 40);
  expect(bounds().left).toBeGreaterThan(host.clientWidth / 2);
  await expect.element(button("Mark an area")).toBeVisible();
  await dragTo(button("Immersive view").element(), 70, 490);
  await expect.element(button("Immersive view")).toBeVisible();
  expect(bounds().left).toBeLessThan(95);
  expect(bounds().bottom).toBeLessThanOrEqual(host.getBoundingClientRect().bottom);
  await button("More actions").click();
  await expect.element(button("Switch toolbar side")).toBeVisible();
  await button("Switch toolbar side").click();
  expect(bounds().left).toBeCloseTo(initial.left, 0);
  await button("Mark an area").click();
  await page.getByRole("group", { name: "Mark an area" }).click();
  await label("Annotation").fill("Keep this text");
  const bar = document.querySelector(".area-note__bar")!;
  const start = bar.getBoundingClientRect();
  await dragTo(bar.querySelector(".floating-grip")!, 48, 181);
  expect(Math.abs(bar.getBoundingClientRect().top - start.top)).toBeGreaterThan(55);
  await expect.element(label("Annotation")).toHaveValue("Keep this text");
  await button("Cancel").click();
  await dragTo(button("Collapse tools").element(), 780, 352);
  const root = host.closest<HTMLElement>(".experiment")!.parentElement!;
  root.style.width = "470px";
  root.style.height = "415px";
  await expect.poll(() => host.clientWidth).toBe(470);
  await expect.poll(() => bounds().right).toBeLessThanOrEqual(host.getBoundingClientRect().right);
  expect(bounds().bottom).toBeLessThanOrEqual(host.getBoundingClientRect().bottom);
  expect(document.querySelector("iframe")!.contentWindow === original).toBe(true);
  expect(save).not.toHaveBeenCalled();
});

test("annotations float independently of chat and only change layout when pinned", async () => {
  await setup(experiment, true, 1000, {
    open: vi.fn(async () => true),
    matches: () => true,
    title: "讨论",
    render: () => <textarea aria-label="Draft" />,
    quote: vi.fn(),
  });
  await button(/Compare/).click();
  const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="B"]')!;
  await expect.poll(() => frame()?.clientWidth).toBe(1000);
  const original = frame().contentWindow;
  const width = () => document.querySelector(".work-pair__main")!.clientWidth;
  await button("打开对话 · Nova").click();
  await label("Draft").fill("讨论草稿");
  expect(width()).toBe(1000);
  await button("收起对话").click();
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("第一处");
  await button("保存批注").click();
  expect(width()).toBe(1000);
  await expect.element(page.getByText("第一处")).toBeVisible();
  await button("停靠").click();
  await expect.poll(width).toBeLessThan(700);
  expect(frame().clientWidth).toBe(1000);
  await button("打开对话 · Nova").click();
  await expect.element(label("Draft")).toHaveValue("讨论草稿");
  await expect.poll(width).toBe(1000);
  await button("批注 · 1").click();
  await expect.poll(width).toBeLessThan(700);
  await button("悬浮").click();
  await expect.poll(width).toBe(1000);
  await button("批注换边").click();
  await button("收起批注").click();
  expect(frame().contentWindow === original).toBe(true);
  expect(sendEdit).not.toHaveBeenCalled();
});
