import { useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from "react";

type Point = { left: number; top: number };
type Options = { enabled?: boolean; slot?: string; onSide?: (left: boolean) => void };
const clamp = (value: number, limit: number, start = 8) => Math.max(start, Math.min(value, limit - 8));

// Use the actual positioned ancestor, including after a split. Preserve the user's
// requested location while temporarily constrained by a smaller preview.
export function useFloatingPosition<T extends HTMLElement>({ enabled = true, slot = "main", onSide }: Options = {}) {
  const ref = useRef<T>(null);
  const [points, set] = useState<Record<string, Point>>({});
  const [limits, measure] = useState({ x: 0, y: 0, modal: false });
  const drag = useRef<{ id: number; x: number; y: number; origin: Point } | null>(null);
  const moved = useRef(false);
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node || !enabled) return;
    const read = () => {
      const host = node.offsetParent;
      if (!host || !node.offsetWidth) return;
      const x = host.clientWidth - node.offsetWidth;
      const y = host.clientHeight - node.offsetHeight;
      const modal = !!node.closest(":modal");
      measure((last) => (last.x === x && last.y === y && last.modal === modal ? last : { x, y, modal }));
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(node);
    const container = node.offsetParent ?? node.parentElement;
    if (container) observer.observe(container);
    return () => observer.disconnect();
  }, [enabled, slot]);

  const fit = ({ left, top }: Point) => ({
    left: clamp(left, limits.x),
    top: clamp(top, limits.y, limits.modal && left < 96 && limits.y >= 52 ? 44 : 8),
  });
  const point = points[slot];
  const position = point && enabled ? fit(point) : undefined;
  const style = position && { ...position, right: "auto", bottom: "auto", transform: "none" };
  function place(next: Point) {
    const value = fit(next);
    set((last) => ({ ...last, [slot]: value }));
    onSide?.(value.left < limits.x / 2);
  }
  function reset() {
    set((last) => {
      const next = { ...last };
      delete next[slot];
      return next;
    });
  }
  function down(event: PointerEvent<HTMLElement>) {
    const node = ref.current;
    if (!node?.offsetParent || !enabled || !event.isPrimary || event.button !== 0) return;
    const source = event.target as Element;
    if (source.closest("select, input, textarea, label")) return;
    const handle = source.closest("button") ?? event.currentTarget;
    // Capture at the button so an ordinary click still reaches its action.
    handle.setPointerCapture(event.pointerId);
    const parent = node.offsetParent.getBoundingClientRect();
    const rect = node.getBoundingClientRect();
    const origin = { left: rect.left - parent.left, top: rect.top - parent.top };
    moved.current = false;
    drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY, origin };
  }
  function slide(event: PointerEvent<HTMLElement>) {
    const start = drag.current;
    if (start?.id !== event.pointerId) return;
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (!moved.current && Math.hypot(dx, dy) < 4) return;
    moved.current = true;
    place({ left: start.origin.left + dx, top: start.origin.top + dy });
  }
  function key(event: KeyboardEvent<HTMLElement>) {
    const node = ref.current;
    if (!node || !enabled) return;
    const left = position?.left ?? node.offsetLeft;
    const top = position?.top ?? node.offsetTop;
    switch (event.key) {
      case "ArrowLeft":
        place({ left: 14, top });
        break;
      case "ArrowRight":
        place({ left: limits.x - 14, top });
        break;
      case "ArrowUp":
        place({ left, top: top - 28 });
        break;
      case "ArrowDown":
        place({ left, top: top + 28 });
        break;
      case "Home":
        reset();
        break;
      default:
        return;
    }
    event.preventDefault();
  }
  const handle = {
    onPointerDown: down,
    onPointerMove: slide,
    onLostPointerCapture: () => {
      drag.current = null;
    },
    onClickCapture(event: MouseEvent<HTMLElement>) {
      if (moved.current && event.detail) {
        event.preventDefault();
        event.stopPropagation();
      }
      moved.current = false;
    },
  };
  return { ref, style, handle, key, reset, position, limits };
}
