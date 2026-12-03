import {
  createElement,
  useRef,
  type ReactNode,
  type RefCallback,
} from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useMarkdownScrollOwner } from "./useMarkdownScrollOwner";

export function MarkdownFlowViewport({
  parent,
  count,
  estimate,
  render,
  columns = 1,
}: {
  parent: string;
  count: number;
  estimate: (index: number) => number;
  render: (index: number, measure: RefCallback<HTMLElement>) => ReactNode;
  columns?: number;
}) {
  const anchor = useRef<HTMLElement | null>(null);
  const horizontal = parent === "tr";
  const selector = horizontal
    ? ".markdown-table"
    : ".assistant-thread__viewport";
  const scroll = useMarkdownScrollOwner(anchor, count, selector, horizontal);
  const margin = scroll.margin;
  const virtual = useVirtualizer({
    count,
    enabled: scroll.element !== null,
    horizontal,
    estimateSize: estimate,
    overscan: 2,
    getScrollElement: () => scroll.element,
    initialOffset: scroll.initialOffset,
    initialRect: { width: 800, height: 600 },
    scrollMargin: margin,
    useAnimationFrameWithResizeObserver: true,
  });
  if (!horizontal)
    virtual.shouldAdjustScrollPositionOnItemSizeChange = () => false;
  const rows = virtual.getVirtualItems();
  const first = rows[0],
    last = rows.at(-1);
  const leading = first ? Math.max(0, first.start - margin) : 0;
  const trailing = last
    ? Math.max(0, virtual.getTotalSize() - (last.end - margin))
    : virtual.getTotalSize();
  const spacer = (
    key: string,
    size: number,
    ref?: RefCallback<HTMLElement>,
  ) => {
    const style = {
      padding: 0,
      border: 0,
      ...(horizontal ? { width: size, minWidth: size } : { height: size }),
    };
    const props = {
      key,
      ref,
      "aria-hidden": true,
      style,
      "data-markdown-spacer": true,
    };
    if (parent === "tbody" || parent === "thead" || parent === "tfoot")
      return createElement(
        "tr",
        props,
        createElement("td", { colSpan: columns, style }),
      );
    if (parent === "tr") return createElement("td", props);
    if (parent === "ul" || parent === "ol")
      return createElement("li", {
        ...props,
        style: { ...style, listStyle: "none" },
      });
    return createElement("div", props);
  };
  return (
    <>
      {spacer("before", leading, (node) => {
        anchor.current = node;
      })}
      {rows.map((row) => render(row.index, virtual.measureElement))}
      {spacer("after", trailing)}
    </>
  );
}
