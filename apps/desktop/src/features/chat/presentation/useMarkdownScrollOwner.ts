import { useLayoutEffect, useState, type RefObject } from "react";
import { observeMarkdownScrollOrigin } from "./markdownScrollOrigin";

export function useMarkdownScrollOwner(anchor: RefObject<HTMLElement | null>, count: number,
  selector = ".assistant-thread__viewport", horizontal = false) {
  const [owner, setOwner] = useState<{ element: HTMLElement | null; margin: number }>({ element: null, margin: 0 });
  useLayoutEffect(() => {
    const node = anchor.current;
    const element = node?.closest<HTMLElement>(selector);
    if (!node || !element) return;
    return observeMarkdownScrollOrigin(node, element, origin => {
      const margin = horizontal ? origin.left : origin.top;
      setOwner(previous => previous.element === element && previous.margin === margin
        ? previous : { element, margin });
    });
  }, [anchor, count, selector, horizontal]);
  return {
    element: owner.element,
    margin: owner.margin,
    initialOffset: () => horizontal ? owner.element?.scrollLeft ?? 0 : owner.element?.scrollTop ?? 0,
  };
}
