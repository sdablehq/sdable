import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { useRef } from "react";
import { useAutoEarlier } from "./useAutoEarlier";

afterEach(async () => { await cleanup(); vi.useRealTimers(); });

test("failed earlier pages wait for reading scroll through visibility and cached reentry", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  let reads = 0;
  const load = async () => { reads++; return false; };
  function Reader({ error }: { error: string | null }) {
    const viewportRef = useRef<HTMLDivElement>(null);
    useAutoEarlier({ viewportRef, storedEvents: [], presentationScope: "same-session", sessionViewActive: true,
      hasEarlier: true, loadingEarlier: false, earlierError: error, onLoadEarlier: load });
    return <div ref={viewportRef} style={{ height: 200, overflow: "auto" }}><div style={{ height: 800 }} /></div>;
  }
  const view = await render(<Reader error={null} />);
  await expect.poll(() => reads).toBe(1);
  await view.rerender(<Reader error="earlier page unavailable" />);
  vi.advanceTimersByTime(350);
  document.dispatchEvent(new Event("visibilitychange"));
  window.dispatchEvent(new Event("focus"));
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  expect(reads).toBe(1);
  await view.unmount();
  const { container } = await render(<Reader error="earlier page unavailable" />);
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  expect(reads).toBe(1);
  const viewport = container.firstElementChild as HTMLDivElement;
  viewport.dispatchEvent(new Event("scroll"));
  await expect.poll(() => reads).toBe(2);
});
