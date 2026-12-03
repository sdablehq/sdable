import { useCallback, useEffect, useRef, type RefObject } from "react";
import type { ChatViewState } from "./viewState";


type Point = { element: HTMLElement; offset: number };

export function useResizeReadingAnchor(viewport: RefObject<HTMLDivElement | null>, viewState?: ChatViewState) {
  const points = useRef<Point[]>([]);
  const sizes = useRef(new WeakMap<Element, number>());
  const observer = useRef<ResizeObserver | null>(null);
  const frame = useRef(0);
  const pending = useRef(false);
  const navigatingDown = useRef(false);

  const capture = useCallback(() => {
    const element = viewport.current;
    if (!element || pending.current || element.hasAttribute("data-restoring-reading")) return;
    if (viewState?.following) { points.current = []; viewState.anchor = null; return; }
    const bounds = element.getBoundingClientRect();
    const visible = (node: HTMLElement) => {
      const rect = node.getBoundingClientRect();
      return rect.height > 0 && rect.bottom > bounds.top && rect.top < bounds.bottom;
    };
    const message = Array.from(element.querySelectorAll<HTMLElement>("[data-reading-message]")).find(visible);
    if (message && viewState) viewState.anchor = {
      messageId: message.dataset.readingMessage!, offset: message.getBoundingClientRect().top - bounds.top,
    };
    points.current = ["[data-reading-part] p", "[data-reading-part] pre", "[data-reading-part]", "[data-reading-message]"]
      .flatMap(selector => {
        const candidates = Array.from(element.querySelectorAll<HTMLElement>(selector)).filter(visible);
        const node = candidates.find(item => item.getBoundingClientRect().top >= bounds.top) ?? candidates[0];
        return node ? [{ element: node, offset: node.getBoundingClientRect().top - bounds.top }] : [];
      }).sort((left, right) => Math.abs(left.offset) - Math.abs(right.offset));
  }, [viewport, viewState]);

  const schedule = useCallback(() => {
    if ((!points.current.length && !viewState?.following) || pending.current) return;
    pending.current = true;
    const restore = () => {
      const view = viewport.current;
      if (view?.hasAttribute("data-restoring-reading")) { frame.current = requestAnimationFrame(restore); return; }
      const previousTop = view?.scrollTop;
      const anchor = view && !viewState?.following
        ? points.current.find(point => point.element.isConnected && view.contains(point.element)) : undefined;
      if (view && viewState?.following) view.scrollTop = view.scrollHeight;
      else if (view && anchor) view.scrollTop += anchor.element.getBoundingClientRect().top - view.getBoundingClientRect().top - anchor.offset;
      const moved = view && view.scrollTop !== previousTop;
      if (moved) view.dispatchEvent(new Event("scroll"));
      if (moved && anchor?.element.isConnected
        && Math.abs(anchor.element.getBoundingClientRect().top - view.getBoundingClientRect().top - anchor.offset) > 0.5) {
        frame.current = requestAnimationFrame(restore);
        return;
      }
      pending.current = false;
      capture();
    };
    frame.current = requestAnimationFrame(restore);
  }, [capture, viewport, viewState]);

  const observe = useCallback((element: HTMLElement) => {
    if (!observer.current) observer.current = new ResizeObserver(entries => {
      let changed = false;
      for (const entry of entries) {
        const height = entry.borderBoxSize[0]?.blockSize ?? entry.target.getBoundingClientRect().height;
        const previous = sizes.current.get(entry.target);
        sizes.current.set(entry.target, height);
        if (previous !== undefined && Math.abs(previous - height) > 0.5) changed = true;
      }
      if (changed) schedule();
      if (!points.current.length) capture();
    });
    if (viewport.current?.hasAttribute("data-restoring-reading") && !points.current.length && viewState?.anchor && !viewState.following) {
      const message = element.querySelector<HTMLElement>("[data-reading-message]");
      if (message?.dataset.readingMessage === viewState.anchor.messageId) {
        points.current = [{ element: message, offset: viewState.anchor.offset }];
        schedule();
      }
    }
    const height = element.getBoundingClientRect().height;
    const previous = sizes.current.get(element);
    sizes.current.set(element, height);
    if (viewState?.following || (previous !== undefined && Math.abs(height - previous) > 0.5)) schedule();
    observer.current.observe(element);
    if (!points.current.length) capture();
    return () => observer.current?.unobserve(element);
  }, [schedule, viewState, viewport, capture]);

  useEffect(() => {
    const element = viewport.current;
    if (!element) return;
    const navigate = (down: boolean) => {
      cancelAnimationFrame(frame.current);
      pending.current = false;
      navigatingDown.current = down;
      if (viewState) viewState.following = false;
      points.current = [];
    };
    const wheel = (event: WheelEvent) => navigate(event.deltaY > 0);
    const touch = () => navigate(true);
    const key = (event: KeyboardEvent) => {
      if (["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End", " "].includes(event.key)) {
        navigate(["ArrowDown", "PageDown", "End", " "].includes(event.key));
      }
    };
    const scroll = () => {
      if (pending.current || element.hasAttribute("data-restoring-reading")) return;
      if (viewState && navigatingDown.current && element.scrollHeight - element.clientHeight - element.scrollTop < 24) {
        viewState.following = true;
        navigatingDown.current = false;
      }
      capture();
    };
    element.addEventListener("scroll", scroll, { passive: true });
    element.addEventListener("wheel", wheel, { passive: true });
    element.addEventListener("touchstart", touch, { passive: true });
    element.addEventListener("pointerdown", touch, { passive: true });
    element.addEventListener("keydown", key);
    capture();
    return () => {
      cancelAnimationFrame(frame.current);
      observer.current?.disconnect();
      observer.current = null;
      element.removeEventListener("scroll", scroll);
      element.removeEventListener("wheel", wheel);
      element.removeEventListener("touchstart", touch);
      element.removeEventListener("pointerdown", touch);
      element.removeEventListener("keydown", key);
    };
  }, [capture, viewport, viewState]);
  return observe;
}
