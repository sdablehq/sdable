import { useEffect, useState, type CSSProperties, type ReactNode } from "react";

export type AnchorRect = { top: number; left: number; width: number; height: number };

function sameRect(left: AnchorRect, right: AnchorRect) {
  return Math.abs(left.top - right.top) < 0.5 && Math.abs(left.left - right.left) < 0.5
    && Math.abs(left.width - right.width) < 0.5 && Math.abs(left.height - right.height) < 0.5;
}

function readRect(selector: string): AnchorRect | null {
  const element = document.querySelector(selector);
  if (!element) return null;
  const rect = element.getBoundingClientRect();
  return { top: rect.top, left: rect.left, width: rect.width, height: rect.height };
}

export function useAnchorRect(selector: string | null, active: boolean): AnchorRect | null {
  const [rect, setRect] = useState<AnchorRect | null>(null);
  useEffect(() => {
    if (!active || !selector) {
      setRect(null);
      return;
    }
    let disposed = false;
    let retryFrame = 0;
    let observed: Element | null = null;
    let resizeObserver: ResizeObserver | null = null;
    const publish = (next: AnchorRect | null) => {
      if (disposed) return;
      setRect((current) => (next && current && sameRect(current, next) ? current : next));
    };
    const observe = (element: Element) => {
      if (observed === element) return;
      resizeObserver?.disconnect();
      observed = element;
      resizeObserver = new ResizeObserver(() => measure());
      resizeObserver.observe(element);
    };
    const measure = () => {
      const next = readRect(selector);
      const element = next ? document.querySelector(selector) : null;
      if (element) observe(element);
      publish(next);
      return next !== null;
    };
    const settle = (attempt: number) => {
      if (disposed) return;
      if (!measure() && attempt < 120) retryFrame = requestAnimationFrame(() => settle(attempt + 1));
    };
    settle(0);
    window.addEventListener("resize", measure);
    document.addEventListener("scroll", measure, true);
    return () => {
      disposed = true;
      cancelAnimationFrame(retryFrame);
      resizeObserver?.disconnect();
      window.removeEventListener("resize", measure);
      document.removeEventListener("scroll", measure, true);
    };
  }, [selector, active]);
  return rect;
}

type MaskProps = { rect: AnchorRect | null; padding?: number };

export function GuideMask({ rect, padding = 6 }: MaskProps) {
  if (!rect) return <div className="first-use-guide-blocker" />;
  const top = Math.max(0, rect.top - padding);
  const bottom = Math.min(window.innerHeight, rect.top + rect.height + padding);
  const left = Math.max(0, rect.left - padding);
  const right = Math.min(window.innerWidth, rect.left + rect.width + padding);
  const height = Math.max(0, bottom - top);
  return <>
    <div className="first-use-guide-blocker" style={{ top: 0, left: 0, right: 0, height: top }} />
    <div className="first-use-guide-blocker" style={{ top: bottom, left: 0, right: 0, bottom: 0 }} />
    <div className="first-use-guide-blocker" style={{ top, left: 0, width: left, height }} />
    <div className="first-use-guide-blocker" style={{ top, left: right, right: 0, height }} />
    <div className="first-use-guide-ring" style={{ top, left, width: Math.max(0, right - left), height }} aria-hidden="true" />
  </>;
}

type BubbleProps = { rect: AnchorRect | null; placement?: "above" | "below"; children: ReactNode };

export function GuideBubble({ rect, placement = "below", children }: BubbleProps) {
  if (!rect) return null;
  const width = Math.min(320, Math.max(220, window.innerWidth - 24));
  const center = rect.left + rect.width / 2;
  const left = Math.min(Math.max(12, center - width / 2), Math.max(12, window.innerWidth - width - 12));
  const style: CSSProperties = placement === "above"
    ? { left, width, top: Math.max(12, rect.top - 12), transform: "translateY(-100%)" }
    : { left, width, top: Math.min(Math.max(12, rect.top + rect.height + 12), Math.max(12, window.innerHeight - 12)) };
  return <div className="first-use-guide-bubble" style={style} role="status">{children}</div>;
}

export function GuideToast({ children }: { children: ReactNode }) {
  return <div className="first-use-guide-toast" role="status">{children}</div>;
}
