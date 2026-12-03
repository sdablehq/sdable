import { useLayoutEffect, useState, type RefObject } from "react";

const meaningfulOutput = [
  ".assistant-markdown p", ".assistant-markdown h1", ".assistant-markdown h2", ".assistant-markdown h3",
  ".assistant-markdown h4", ".assistant-markdown h5", ".assistant-markdown h6",
  ".assistant-markdown pre", ".assistant-markdown table", ".assistant-markdown li", ".assistant-markdown img",
  ".assistant-markdown hr", ".assistant-markdown blockquote",
  ".assistant-tool", ".assistant-activity", ".assistant-activity__item", ".assistant-plan-activity", "[data-turn-interaction]", "[data-turn-tool-summary]",
].join(",");

export function useRenderedTurnOutput(viewport: RefObject<HTMLDivElement | null>, owner: string | null, scope: object): boolean {
  const [rendered, setRendered] = useState<{ owner: string; scope: object } | null>(null);
  const ready = owner !== null && rendered?.owner === owner && rendered.scope === scope;
  useLayoutEffect(() => {
    const root = viewport.current;
    if (!root || !owner || ready) return;
    const check = () => {
      const rows = root.querySelectorAll(`[data-turn-output="${CSS.escape(owner)}"]`);
      for (const row of rows) {
        for (const content of row.querySelectorAll(meaningfulOutput)) {
          if (content.closest("[data-reasoning]")) continue;
          if (!content.textContent?.trim() && !content.matches("img,hr")) continue;
          const collapsed = content.closest("details:not([open])");
          if (collapsed && collapsed !== content && !content.closest("summary")) continue;
          observer.disconnect();
          setRendered({ owner, scope });
          return;
        }
      }
    };
    const observer = new MutationObserver(check);
    observer.observe(root, { childList: true, characterData: true, attributes: true, attributeFilter: ["open", "data-turn-tool-summary"], subtree: true });
    check();
    return () => observer.disconnect();
  }, [viewport, owner, scope, ready]);
  return ready;
}
