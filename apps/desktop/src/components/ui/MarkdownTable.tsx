import { useEffect, useRef, useState, type ComponentProps, type KeyboardEvent } from "react";
import { useLocale } from "../../i18n";

type MarkdownNodeProps = { node?: unknown };

const KEY_SCROLL_STEP = 40;

export function MarkdownTable({ node: _node, children, ...props }: ComponentProps<"table"> & MarkdownNodeProps) {
  const { locale } = useLocale();
  const scrollRef = useRef<HTMLDivElement>(null);
  const sizerRef = useRef<HTMLDivElement>(null);
  const [overflowing, setOverflowing] = useState(false);

  useEffect(() => {
    const scroll = scrollRef.current;
    const sizer = sizerRef.current;
    if (!scroll || !sizer) return;
    let frame = 0;
    const measure = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        setOverflowing(scroll.scrollWidth > scroll.clientWidth + 1);
      });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(scroll);
    observer.observe(sizer);
    measure();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, []);

  const handleKeyDown = overflowing
    ? (event: KeyboardEvent<HTMLDivElement>) => {
        const scroll = scrollRef.current;
        if (!scroll || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
        const step = event.altKey ? scroll.clientWidth : KEY_SCROLL_STEP;
        scroll.scrollLeft += event.key === "ArrowLeft" ? -step : step;
        event.preventDefault();
      }
    : undefined;

  return (
    <div
      ref={scrollRef}
      className="markdown-table"
      tabIndex={overflowing ? 0 : undefined}
      role={overflowing ? "region" : undefined}
      aria-label={overflowing ? (locale === "zh-CN" ? "可横向滚动的表格" : "Scrollable table") : undefined}
      onKeyDown={handleKeyDown}
    >
      <div ref={sizerRef} className="markdown-table__sizer">
        <table {...props}>{children}</table>
      </div>
    </div>
  );
}

export function MarkdownTableHeaderCell({ node: _node, children, ...props }: ComponentProps<"th"> & MarkdownNodeProps) {
  return <th {...props}><div className="markdown-table__cell">{children}</div></th>;
}

export function MarkdownTableCell({ node: _node, children, ...props }: ComponentProps<"td"> & MarkdownNodeProps) {
  return <td {...props}><div className="markdown-table__cell">{children}</div></td>;
}
