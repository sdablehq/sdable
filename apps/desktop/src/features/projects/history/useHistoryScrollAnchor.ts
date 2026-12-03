import { useLayoutEffect, useRef, type RefObject } from "react";

export function useHistoryScrollAnchor(root: RefObject<HTMLElement | null>, active: boolean) {
  const anchor = useRef<{ id: string; offset: number; container: HTMLElement } | null>(null);
  function capture() {
    if (!active || anchor.current) return;
    const container = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (!container) return;
    const bounds = container.getBoundingClientRect();
    const node = [...(root.current?.querySelectorAll<HTMLElement>("[data-reading-id]") ?? [])].find(el => {
      const box = el.getBoundingClientRect(); return box.bottom > bounds.top && box.top < bounds.bottom;
    });
    if (node?.dataset.readingId) anchor.current = { id: node.dataset.readingId, offset: node.getBoundingClientRect().top - bounds.top, container };
  }
  useLayoutEffect(() => {
    const saved = anchor.current; anchor.current = null;
    if (!saved || !active) return;
    const node = root.current?.querySelector<HTMLElement>(`[data-reading-id="${CSS.escape(saved.id)}"]`);
    if (node) saved.container.scrollTo({ top: saved.container.scrollTop + node.getBoundingClientRect().top - saved.container.getBoundingClientRect().top - saved.offset, behavior: "instant" });
  });
  return capture;
}
