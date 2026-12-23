import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import { sections, type Section } from "./useDeskLocation";

const start = '.project-navigation [data-guide-anchor="new-session"] button.chat-rail-new-session';
const margin = 12;

function visibleButton(selector: string) {
  return Array.from(document.querySelectorAll<HTMLButtonElement>(selector)).find(button =>
    !button.closest("[inert], [hidden]") && button.getClientRects().length > 0);
}

type Props = { t: Translation; onSkip: () => void };

export function WorkspaceTour({ t, onSkip }: Props) {
  const [index, setIndex] = useState(-1);
  const panel = useRef<HTMLElement>(null);
  const primary = useRef<HTMLButtonElement>(null);
  const ring = useRef<HTMLDivElement>(null);
  const [label, setLabel] = useState("");
  const section = sections[index];
  const descriptions: Record<Section, string> = {
    home: t.firstUseGuideHome,
    try: t.firstUseGuideExplore,
    ship: t.firstUseGuideDeliver,
    space: t.firstUseGuideSpaces,
    book: t.firstUseGuideHandbook,
  };
  const selector = section ? `.project-navigation button[data-section="${section}"]` : start;

  useLayoutEffect(() => {
    const bubble = panel.current;
    const spotlight = ring.current;
    if (!bubble || !spotlight) return;
    const target = visibleButton(selector);
    const layout = () => {
      const rect = target?.getBoundingClientRect();
      const { innerWidth, innerHeight } = window;
      const width = bubble.offsetWidth;
      const height = bubble.offsetHeight;
      if (!rect?.width || !rect.height) {
        spotlight.hidden = true;
        bubble.style.left = bubble.style.top = margin + "px";
        return;
      }
      spotlight.hidden = false;
      Object.assign(spotlight.style, {
        left: rect.left - 4 + "px", top: rect.top - 4 + "px",
        width: rect.width + 8 + "px", height: rect.height + 8 + "px",
      });
      const beside = rect.right + 2 * margin + width <= innerWidth;
      const x = beside ? rect.right + margin : Math.min(rect.left, innerWidth - width - margin);
      const y = beside ? rect.top + rect.height / 2 - height / 2 : rect.bottom + margin;
      bubble.style.left = Math.max(margin, x) + "px";
      bubble.style.top = Math.max(margin, Math.min(y, innerHeight - height - margin)) + "px";
    };
    setLabel(target?.getAttribute("aria-label") ?? t.firstUseGuideTour);
    target?.scrollIntoView({ block: "nearest", inline: "nearest" });
    layout();
    const observer = new ResizeObserver(layout);
    observer.observe(bubble);
    if (target) observer.observe(target);
    window.addEventListener("resize", layout);
    document.addEventListener("scroll", layout, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", layout);
      document.removeEventListener("scroll", layout, true);
    };
  }, [selector, t]);

  useEffect(() => {
    const button = visibleButton(start);
    (section ? primary.current : button ?? primary.current)?.focus({ preventScroll: true });
  }, [section]);

  useEffect(() => {
    const keyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || document.querySelector("dialog:modal")) return;
      if (event.key === "Escape") {
        event.preventDefault();
        onSkip();
      }
      if (event.key === "Tab" && !event.shiftKey && event.target === visibleButton(start)) {
        event.preventDefault();
        primary.current?.focus();
      }
    };
    const outside = (event: MouseEvent) => {
      if (!(event.target instanceof Element) || panel.current?.contains(event.target)
        || event.target.closest(start) || document.querySelector("dialog:modal")) return;
      if (event.target.closest('button, a[href], input, textarea, select, [role="menuitem"]')) onSkip();
    };
    document.addEventListener("keydown", keyDown);
    document.addEventListener("click", outside, true);
    return () => {
      document.removeEventListener("keydown", keyDown);
      document.removeEventListener("click", outside, true);
    };
  }, [onSkip]);

  return <>
    <div className="first-use-guide-ring" ref={ring} aria-hidden="true" />
    <aside className="first-use-guide-bubble" ref={panel} aria-labelledby="guide-tour-title">
      <div aria-live="polite" aria-atomic="true">
        {section && <small>{t.firstUseGuideProgress(index + 1, sections.length)}</small>}
        <h2 id="guide-tour-title">{section ? label : t.firstUseGuideStart}</h2>
        <p>{section ? descriptions[section] : t.firstUseGuideBoardStep}</p>
      </div>
      <footer>
        <ActionButton type="button" purpose="advance" ref={primary}
          onClick={() => setIndex(index === sections.length - 1 ? -1 : index + 1)}>
          {!section ? t.firstUseGuideTour : index === sections.length - 1 ? t.firstUseGuideReturn : t.nextGuide}
        </ActionButton>
        {section && <button type="button" className="first-use-guide__back" onClick={() => setIndex(index - 1)}>{t.firstUseGuideBack}</button>}
        <button type="button" className="first-use-guide__skip" onClick={onSkip}>{t.firstUseGuideSkip}</button>
      </footer>
    </aside>
  </>;
}
