import { useState } from "react";
import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import "../../styles/app.scss";
import { WorkPair } from "./WorkPair";

afterEach(cleanup);
const press = (name: string) => page.getByRole("button", { name, exact: true }).click();
function Example() {
  const [open, show] = useState(false);
  return (
    <>
      <button onClick={() => show(true)}>Open</button>
      <div style={{ display: "flex", width: 1040, height: 660 }} id="pair-test">
        <WorkPair zh title="Nova" open={open} onClose={() => show(false)} companion={<textarea aria-label="Draft" />}>
          <iframe srcDoc="<input>" title="Preview" />
        </WorkPair>
      </div>
    </>
  );
}

test("switching sides, widening, floating, hiding and reflowing retain the live page and conversation", async () => {
  await page.viewport(1120, 760);
  await render(<Example />);
  const iframe = document.querySelector("iframe")!;
  await expect.poll(() => !!iframe.contentDocument?.querySelector("input")).toBe(true);
  const input = iframe.contentDocument!.querySelector("input")!;
  input.value = "ongoing work";
  const panel = () => document.querySelector(".work-pair__panel")!.getBoundingClientRect();
  const primary = () => document.querySelector(".work-pair__main")!.getBoundingClientRect();
  await expect.poll(() => primary().width).toBe(1040);
  await press("Open");
  await expect.poll(() => panel().width).toBe(404);
  expect(primary().width).toBe(1040);
  await press("停靠");
  await expect.poll(() => panel().width).toBe(390);
  expect(panel().left).toBeCloseTo(primary().right, 0);
  const draft = page.getByLabelText("Draft");
  await draft.fill("Retain this draft");
  await press("对话换边");
  await expect.poll(() => panel().right).toBeCloseTo(primary().left, 0);
  await press("加宽对话");
  await expect.poll(() => panel().width).toBeGreaterThan(550);
  await press("还原宽度");
  await expect.poll(() => panel().width).toBe(390);
  // Ant draws a pointer mask over the iframe while dragging. Drop at the panel coordinates through the mask.
  await userEvent.dragAndDrop(
    document.querySelector(".work-pair .ant-splitter-bar-dragger")!,
    document.querySelector(".work-pair__main")!,
    { timeout: 2500, force: true },
  );
  await expect.poll(() => panel().width).toBeGreaterThan(420);
  await press("悬浮");
  await expect.poll(() => primary().width).toBe(1040);
  expect(panel().width).toBe(404);
  expect(panel().left).toBeCloseTo(primary().left + 12, 0);
  await userEvent.dragAndDrop(
    document.querySelector(".work-pair__handle")!,
    document.querySelector(".work-pair__main")!,
    { timeout: 2500, force: true },
  );
  await expect.poll(() => panel().left).toBeGreaterThan(primary().left + 20);
  await press("对话换边");
  await expect
    .poll(() => Math.min(Math.abs(panel().left - primary().left - 12), Math.abs(panel().right - primary().right + 12)))
    .toBeCloseTo(0, 0);
  await press("停靠");
  await press("收起对话");
  await expect.poll(() => primary().width).toBe(1040);
  await press("Open");
  document.getElementById("pair-test")!.style.width = "640px";
  await expect.poll(() => panel().height).toBe(330);
  expect(primary().bottom).toBeCloseTo(panel().top, 0);
  expect(primary().height + panel().height).toBeCloseTo(660, 0);
  document.getElementById("pair-test")!.style.width = "1090px";
  await expect.poll(() => panel().height).toBe(660);
  await expect.poll(() => primary().width + panel().width).toBeCloseTo(1090, 0);
  await press("收起对话");
  await expect.poll(() => primary().width).toBe(1090);
  await press("Open");
  await expect.element(draft).toHaveValue("Retain this draft");
  expect(document.querySelector("iframe")?.contentDocument?.querySelector("input")?.value).toBe("ongoing work");
});
