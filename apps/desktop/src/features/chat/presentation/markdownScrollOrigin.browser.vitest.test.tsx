import { expect, test, vi } from "vitest";
import { observeMarkdownScrollOrigin } from "./markdownScrollOrigin";

test("nested windows track preceding layout and scrolling, and dispose independently", async () => {
  const viewport = document.body.appendChild(document.createElement("div"));
  viewport.style.cssText = "height:120px;width:400px;overflow:auto;padding:20px;box-sizing:border-box";
  const before = viewport.appendChild(document.createElement("div"));
  before.style.height = "80px";
  const parent = viewport.appendChild(document.createElement("div"));
  const first = parent.appendChild(document.createElement("div"));
  first.style.height = "60px";
  const second = parent.appendChild(document.createElement("div"));
  second.style.height = "300px";
  const firstOffsets: number[] = [], secondOffsets: number[] = [];
  let stopFirst = observeMarkdownScrollOrigin(first, viewport, origin => firstOffsets.push(origin.top));
  const stopSecond = observeMarkdownScrollOrigin(second, viewport, origin => secondOffsets.push(origin.top));
  try {
    await vi.waitFor(() => expect(secondOffsets.at(-1)).toBe(160));
    before.style.height = "140px";
    await vi.waitFor(() => {
      expect(firstOffsets.at(-1)).toBe(160);
      expect(secondOffsets.at(-1)).toBe(220);
    });
    viewport.scrollTop = 100;
    viewport.dispatchEvent(new Event("scroll"));
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    expect(secondOffsets.at(-1)).toBe(220);
    stopFirst();
    stopFirst = () => {};
    const firstCount = firstOffsets.length;
    before.style.height = "200px";
    await vi.waitFor(() => expect(secondOffsets.at(-1)).toBe(280));
    expect(firstOffsets).toHaveLength(firstCount);
  } finally {
    stopFirst();
    stopSecond();
    viewport.remove();
  }
});
