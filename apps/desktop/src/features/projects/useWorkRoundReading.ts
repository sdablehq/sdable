import { useContext, useLayoutEffect, useState } from "react";
import { ChatReadingAreaContext } from "../chat/ChatWorkspace";

export type WorkRoundReading = { scrollTop: number; currentIntervalId: string | null; positioned: boolean };
export const newWorkRoundReading = (): WorkRoundReading => ({ scrollTop: 0, currentIntervalId: null, positioned: false });
export type WorkRoundReadingBoundary = Pick<DOMRect, "x" | "y" | "width" | "height">;

export function useWorkRoundReadingBoundary(open: boolean) {
  const area = useContext(ChatReadingAreaContext);
  const [boundary, setBoundary] = useState<WorkRoundReadingBoundary | null>(null);
  useLayoutEffect(() => {
    if (!open) return;
    const measure = () => {
      const rect = area?.getBoundingClientRect();
      const composer = area?.querySelector<HTMLElement>(".assistant-composer")?.getBoundingClientRect();
      const x = Math.max(8, rect?.left ?? 8);
      const y = Math.max(8, rect?.top ?? 8);
      const right = Math.min(window.innerWidth - 8, rect?.right ?? window.innerWidth - 8);
      const bottom = Math.min(window.innerHeight - 8, rect?.bottom ?? window.innerHeight - 8, composer && composer.height > 0 ? composer.top : Infinity);
      const next = { x, y, width: Math.max(0, right - x), height: Math.max(0, bottom - y) };
      setBoundary(previous => previous && (Object.keys(next) as (keyof typeof next)[]).every(key => previous[key] === next[key]) ? previous : next);
    };
    const resize = new ResizeObserver(measure);
    const observe = () => { resize.disconnect(); if (area) { resize.observe(area); const composer = area.querySelector(".assistant-composer"); if (composer) resize.observe(composer); } measure(); };
    const mutation = new MutationObserver(observe);
    if (area) mutation.observe(area, { childList: true, subtree: true });
    observe();
    window.addEventListener("resize", measure);
    window.addEventListener("scroll", measure, true);
    return () => { resize.disconnect(); mutation.disconnect(); window.removeEventListener("resize", measure); window.removeEventListener("scroll", measure, true); };
  }, [area, open]);
  return boundary;
}

export function revealInWorkRoundTrack(track: HTMLElement, node: HTMLElement) {
  const outer = track.getBoundingClientRect(), inner = node.getBoundingClientRect();
  if (inner.top < outer.top) track.scrollTop -= outer.top - inner.top;
  else if (inner.bottom > outer.bottom) track.scrollTop += inner.bottom - outer.bottom;
}
