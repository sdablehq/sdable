import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { Controller, Point } from "./data";

const HOLD = 3000;
type Target = { element: HTMLElement; action: object };

export function useIdeaDrop(points: Point[], store: Controller, zh: boolean) {
  const stop = useRef<(() => void) | undefined>(undefined);
  const suppress = useRef(false);
  const [status, setStatus] = useState("");
  useEffect(() => () => stop.current?.(), [points]);
  useEffect(() => {
    if (!status) return;
    const timeout = window.setTimeout(() => setStatus(""), 1800);
    return () => clearTimeout(timeout);
  }, [status]);

  const begin = (event: ReactPointerEvent<HTMLElement>) => {
    if (!event.isPrimary || event.button !== 0 || store.writing || !(event.target instanceof Element)) return;
    const from = event.target.closest<HTMLElement>("[data-point]");
    if (!from || event.target.closest("input,label,.idea-inspect")) return;
    const source = points.find((p) => p.id === from.dataset.point);
    if (!source) return;
    stop.current?.();
    suppress.current = false;
    const area = event.currentTarget;
    const { pointerId, clientX, clientY } = event;
    let target: Target | undefined;
    let armed = false;
    let holding = 0;
    let dragging = false;
    const resolve = (e: PointerEvent): Target | undefined => {
      const element = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest<HTMLElement>("[data-point],[data-topic]");
      if (!element || !area.contains(element)) return;
      const { topic, point } = element.dataset;
      if (topic && !source.topics.includes(topic))
        return { element, action: { kind: "membership", topic, members: [source.id], linked: true } };
      if (point && point !== source.id && !source.related.includes(point))
        return { element, action: { kind: "link", point: source.id, other: point, linked: true } };
      return undefined;
    };
    const reset = () => {
      clearTimeout(holding);
      armed = false;
      if (target) {
        delete target.element.dataset.drop;
        delete target.element.dataset.dropLabel;
      }
      target = undefined;
    };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      if (!dragging) {
        if (Math.hypot(e.clientX - clientX, e.clientY - clientY) < 6) return;
        dragging = true;
        suppress.current = true;
        setStatus("");
        area.dataset.dragging = "true";
        from.dataset.dragSource = "true";
        if (area.hasPointerCapture(pointerId) === false && e.isTrusted) area.setPointerCapture(pointerId);
      }
      const next = resolve(e);
      if (target?.element === next?.element) return;
      reset();
      if (!next) return;
      target = next;
      const el = next.element;
      el.dataset.drop = "hold";
      el.dataset.dropLabel = el.dataset.topic ? (zh ? "加入方向" : "Join topic") : zh ? "关联" : "Link";
      holding = window.setTimeout(() => {
        armed = true;
        el.dataset.drop = "ready";
        el.dataset.dropLabel = zh ? "松开" : "Drop";
      }, HOLD);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        e.preventDefault();
        cancel();
      }
    };
    const cancel = () => {
      reset();
      delete area.dataset.dragging;
      delete from.dataset.dragSource;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      window.removeEventListener("keydown", key, true);
      if (area.hasPointerCapture(pointerId)) area.releasePointerCapture(pointerId);
      stop.current = undefined;
      if (dragging)
        window.setTimeout(() => {
          suppress.current = false;
        }, 0);
    };
    const end = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      const drop = armed && target && target.element === resolve(e)?.element ? target : undefined;
      cancel();
      if (drop)
        void store
          .submit(drop.action)
          .then((ok) =>
            setStatus(
              ok
                ? drop.element.dataset.topic
                  ? zh
                    ? "已加入方向"
                    : "Added to topic"
                  : zh
                    ? "已关联"
                    : "Linked"
                : zh
                  ? "未能保存，请重试"
                  : "Could not save. Try again.",
            ),
          );
    };
    stop.current = cancel;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", key, true);
  };
  return {
    status,
    handlers: {
      onPointerDown: begin,
      onClickCapture: (event: React.MouseEvent) => {
        if (suppress.current) {
          event.stopPropagation();
          event.preventDefault();
          suppress.current = false;
        }
      },
    },
  };
}
