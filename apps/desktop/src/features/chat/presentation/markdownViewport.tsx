import { useCallback, useLayoutEffect, useRef, type ReactNode } from "react";
import { useVirtualizer, type Virtualizer, type VirtualItem } from "@tanstack/react-virtual";
import { useMarkdownScrollOwner } from "./useMarkdownScrollOwner";
export function MarkdownViewport({
  count,
  getKey,
  estimate,
  render,
  inline = false,
}: {
  count: number;
  getKey: (index: number) => string;
  estimate: (index: number) => number;
  render: (index: number) => ReactNode;
  inline?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const scroll = useMarkdownScrollOwner(ref, count);
  const margin = scroll.margin;
  const virtual = useVirtualizer<HTMLElement, HTMLElement>({
    count,
    enabled: count > 8 && scroll.element !== null,
    getItemKey: getKey,
    estimateSize: estimate,
    overscan: 2,
    initialRect: { width: 800, height: 600 },
    getScrollElement: () => scroll.element,
    initialOffset: scroll.initialOffset,
    scrollMargin: margin,
    useFlushSync: !inline,
    useAnimationFrameWithResizeObserver: true,
  });
  virtual.shouldAdjustScrollPositionOnItemSizeChange = inline
    ? (item, _delta, instance) => item.start < (instance.scrollOffset ?? 0)
    : () => false;
  if (count <= 8)
    return (
      <>
        {Array.from({ length: count }, (_, index) => (
          <span key={getKey(index)} style={{ display: "contents" }}>
            {render(index)}
          </span>
        ))}
      </>
    );
  const rows = virtual.getVirtualItems();
  const style = {
    height: virtual.getTotalSize(),
    position: "relative" as const,
    display: "block",
  };
  if (inline) {
    return <span ref={ref} style={style} data-markdown-window="true">
      <InlineMarkdownWindow virtual={virtual} rows={rows} margin={margin} render={render} />
    </span>;
  }
  const Tag = inline ? "span" : "div";
  return (
    <Tag ref={ref} style={style} data-markdown-window="true">
      {rows.map((row) => (
        <Tag
          key={row.key}
          data-index={row.index}
          ref={virtual.measureElement}
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            width: "100%",
            display: "block",
            transform: `translateY(${row.start - margin}px)`,
          }}
        >
          {render(row.index)}
        </Tag>
      ))}
    </Tag>
  );
}

function InlineMarkdownWindow({ virtual, rows, margin, render }: {
  virtual: Virtualizer<HTMLElement, HTMLElement>;
  rows: VirtualItem[];
  margin: number;
  render: (index: number) => ReactNode;
}) {
  const content = useRef<HTMLSpanElement>(null);
  const measure = useRef<() => void>(() => {});
  const frame = useRef(0);
  const schedule = useCallback(() => {
    if (!frame.current) frame.current = requestAnimationFrame(() => { frame.current = 0; measure.current(); });
  }, []);
  measure.current = () => {
    const element = content.current;
    if (!element) return;
    const bounds = element.getBoundingClientRect();
    const range = document.createRange();
    const boxes = [...element.children].map(node => {
      range.selectNodeContents(node);
      return { index: Number((node as HTMLElement).dataset.index), box: range.getBoundingClientRect() };
    });
    for (let index = 0; index < boxes.length; index++) {
      const current = boxes[index]!;
      const next = boxes[index + 1];
      const top = index === 0 ? bounds.top : current.box.top;
      const height = Math.max(0, (next?.box.top ?? bounds.bottom) - top);
      const row = rows.find(item => item.index === current.index);
      if (row && Math.abs(row.size - height) > 0.5) virtual.resizeItem(current.index, height);
    }
  };
  useLayoutEffect(schedule, [rows[0]?.key, rows.at(-1)?.key, render, schedule]);
  useLayoutEffect(() => {
    const element = content.current;
    if (!element) return;
    const observer = new ResizeObserver(schedule);
    observer.observe(element);
    return () => { observer.disconnect(); cancelAnimationFrame(frame.current); frame.current = 0; };
  }, [rows.length > 0, schedule]);
  const first = rows[0];
  return first ? <span ref={content} style={{ position: "absolute", top: first.start - margin, left: 0, width: "100%", display: "block" }}>
    {rows.map(row => <span key={row.key} data-index={row.index} style={{ display: "contents" }}>{render(row.index)}</span>)}
  </span> : null;
}
