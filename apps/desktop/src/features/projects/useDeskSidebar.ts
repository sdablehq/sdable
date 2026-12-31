import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { DeskRoot } from "./useDeskLocation";

const compactQuery = "(max-width: 960px)";
export function useDeskSidebar(enabled: boolean) {
  const [compact, setCompact] = useState(() => window.matchMedia(compactQuery).matches);
  const [pinned, pin] = useState(true);
  useEffect(() => {
    const query = window.matchMedia(compactQuery);
    const resize = () => setCompact(query.matches);
    query.addEventListener("change", resize);
    return () => query.removeEventListener("change", resize);
  }, []);
  return { enabled, folded: !enabled || compact || !pinned, compact, pin };
}

export function useDirectory(sidebar: ReturnType<typeof useDeskSidebar>, active: DeskRoot, location: string) {
  const { compact, folded, pin, enabled } = sidebar;
  const directory = useRef<HTMLElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const id = useId();
  const [floating, float] = useState(false);
  const visible = enabled && (!folded || floating);
  const togglePanel = () => compact ? float(!floating) : pin(folded);
  useLayoutEffect(() => { float(false); }, [location]);
  useLayoutEffect(() => { float(compact && active === "settings"); }, [compact, active]);
  useEffect(() => {
    if (!floating) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || document.querySelector("dialog:modal,[role=dialog]")) return;
      event.preventDefault();
      float(false);
      toggle.current?.focus();
    };
    const outside = (event: Event) => {
      if (event.target instanceof Node && !directory.current?.contains(event.target) && !toggle.current?.contains(event.target)) float(false);
    };
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => { document.removeEventListener("keydown", escape); document.removeEventListener("pointerdown", outside); };
  }, [floating]);
  return { directory, id, visible, toggle, togglePanel, dismiss: () => float(false) };
}
