import { afterEach, expect, test, vi } from "vitest";
import { act, useState } from "react";
import { cleanup, render } from "vitest-browser-react/pure";
import { ACTIVITY_TITLE_IDLE_MS, ACTIVITY_TITLE_SWEEP_MS, useActivityTitleCycle, useActivityTitleMotion } from "./activityTitleMotion";

type Candidate = { id: string; label: string };

function Harness({ candidate, fallback, eligible }: { candidate: Candidate | null; fallback: Candidate | null; eligible: boolean }) {
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  const animating = useActivityTitleMotion(element, eligible);
  const displayed = useActivityTitleCycle<Candidate | null>(candidate, fallback, eligible, animating);
  return <div ref={setElement} data-testid="title" data-active={animating ? "true" : "false"}>{displayed?.label}</div>;
}

afterEach(async () => {
  await cleanup();
  vi.useRealTimers();
  document.documentElement.removeAttribute("data-reduced-motion");
});

test("扫光期间保留当前标题，扫完接管最新候选，静置期间立即接管", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const a = { id: "a", label: "A" };
  const b = { id: "b", label: "B" };
  const c = { id: "c", label: "C" };
  const view = await render(<Harness candidate={a} fallback={a} eligible />);
  await act(async () => {});
  const title = view.container.querySelector<HTMLElement>('[data-testid="title"]')!;
  expect(title.textContent).toBe("A");
  expect(title.dataset.active).toBe("true");

  await view.rerender(<Harness candidate={b} fallback={b} eligible />);
  expect(title.textContent).toBe("A");

  await act(async () => { await vi.advanceTimersByTimeAsync(ACTIVITY_TITLE_SWEEP_MS); });
  expect(title.textContent).toBe("B");

  await act(async () => { await vi.advanceTimersByTimeAsync(ACTIVITY_TITLE_IDLE_MS / 2); });
  await view.rerender(<Harness candidate={c} fallback={c} eligible />);
  expect(title.textContent).toBe("C");
});

test("无活跃候选或减少动态效果时立即静态显示", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const a = { id: "a", label: "A" };
  const view = await render(<Harness candidate={a} fallback={a} eligible />);
  await act(async () => {});
  const title = view.container.querySelector<HTMLElement>('[data-testid="title"]')!;
  expect(title.dataset.active).toBe("true");

  await view.rerender(<Harness candidate={null} fallback={a} eligible={false} />);
  expect(title.textContent).toBe("A");
  expect(title.dataset.active).toBe("false");

  document.documentElement.setAttribute("data-reduced-motion", "true");
  await view.rerender(<Harness candidate={a} fallback={a} eligible />);
  expect(title.dataset.active).toBe("false");
});
