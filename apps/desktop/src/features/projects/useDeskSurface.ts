import { useLayoutEffect, useRef, type MouseEvent } from "react";

type Card = {
  selector: string;
  rect: DOMRect;
  from: string;
  scroll: number;
};

const headerSelector = "header.workspace-page-header, header.explore-header, .project-guide > header";
const contentSelector = [
  ".board-main__content",
  ".project-change-list__rows",
  ".change-workspaces__view",
  ".detail-workspace__body",
  ".change-drawer__body",
  ".settings-frame__body",
  ".chat-workspace__conversation",
  ".work-index",
  ".experiment-work",
  ".space-home",
  ".explore-scroll",
  ".explore-sky",
  ".guide-workspace",
].join(",");

function visibleChild(parent: Element, selector: string) {
  return Array.from(parent.querySelectorAll<HTMLElement>(selector)).find((item) => item.getClientRects().length);
}

function reduced() {
  const setting = document.documentElement.dataset.reducedMotion;
  return setting ? setting === "true" : window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

// Use the actual card bounds. Nothing is cloned, including the Preview iframe.
// Moving between sections without opening a card just fades the new content.
function enter(element: HTMLElement, rect?: DOMRect, reverse = false) {
  const css = getComputedStyle(element);
  const duration = parseFloat(css.getPropertyValue(rect ? "--motion-overlay" : "--motion-control"));
  if (!duration || !element.animate) return;
  const easing = css.getPropertyValue("--desk-ease").trim() || "ease-out";
  if (!rect) return element.animate([{ opacity: 0.65 }, { opacity: 1 }], { duration, easing });
  const box = element.getBoundingClientRect();
  if (rect.bottom <= box.top || rect.top >= box.bottom || rect.right <= box.left || rect.left >= box.right) return;
  const cuts = [rect.top - box.top, box.right - rect.right, box.bottom - rect.bottom, rect.left - box.left];
  const inset = cuts.map((n) => Math.max(0, n) + "px").join(" ");
  const radius = css.getPropertyValue("--radius-card");
  const fill = reverse ? { backgroundColor: css.getPropertyValue("--color-editor") } : {};
  return element.animate(
    [
      { clipPath: "inset(" + inset + " round " + radius + ")", opacity: reverse ? 0 : 0.7, ...fill },
      { clipPath: "inset(0px round 0px)", opacity: reverse ? 0.68 : 1, ...fill },
    ],
    { duration, easing, direction: reverse ? "reverse" : "normal" },
  );
}

export function useDeskSurface(location: string) {
  const ref = useRef<HTMLDivElement>(null);
  const previous = useRef(location);
  const clicked = useRef<Card | undefined>(undefined);
  const returnTo = useRef<Card | undefined>(undefined);

  function onClickCapture(event: MouseEvent) {
    const button = event.target instanceof Element && event.target.closest(".experiment-open,.board-card");
    if (!button) return;
    const trial = button.closest<HTMLElement>("[data-experiment-id]")?.dataset.experimentId;
    const change = button.closest<HTMLElement>("[data-session-drop-change-id]")?.dataset.sessionDropChangeId;
    const selector = trial
      ? '[data-experiment-id="' + CSS.escape(trial) + '"] .experiment-open'
      : change
        ? '[data-session-drop-change-id="' + CSS.escape(change) + '"] .board-card'
        : null;
    if (!selector) return;
    const card = {
      selector,
      rect: button.getBoundingClientRect(),
      from: location,
      scroll: button.closest(".work-index")?.scrollTop ?? 0,
    };
    clicked.current = card;
    // A cancelled click must never lend its origin to an unrelated navigation.
    requestAnimationFrame(() => {
      if (clicked.current === card) clicked.current = undefined;
    });
  }

  useLayoutEffect(() => {
    const surface = ref.current;
    const main = surface?.querySelector("main.board-main");
    if (!surface || !main) return;
    const moved = previous.current !== location;
    previous.current = location;
    const origin = clicked.current;
    clicked.current = undefined;
    if (origin) returnTo.current = origin;
    const back = returnTo.current?.from === location ? returnTo.current : undefined;
    if (back) returnTo.current = undefined;

    const measure = () => {
      const header = visibleChild(main, headerSelector);
      if (!header) return;
      const top = header.getBoundingClientRect().bottom - surface.getBoundingClientRect().top;
      surface.style.setProperty("--desk-edge", top + "px");
      return header;
    };
    // A route can first show a loading state, or have a wrapping header.
    let observed: HTMLElement | undefined;
    const observeHeader = () => {
      const header = measure();
      if (header === observed && header) return;
      resize.disconnect();
      observed = header;
      if (header) {
        waiting.disconnect();
        resize.observe(header);
      } else {
        waiting.observe(main, { childList: true, subtree: true });
      }
    };
    const resize = new ResizeObserver(observeHeader);
    const waiting = new MutationObserver(observeHeader);
    observeHeader();
    const animations: (Animation | undefined)[] = [];
    if (moved) {
      const card = back && main.querySelector<HTMLElement>(back.selector);
      if (card && back) {
        const list = card.closest(".work-index");
        if (list) list.scrollTop = back.scroll;
        if (list && document.activeElement === document.body) card.focus({ preventScroll: true });
      }
      if (!reduced()) {
        const view = visibleChild(main, contentSelector);
        if (view && (origin || !view.matches(".change-workspaces__view"))) animations.push(enter(view, origin?.rect));
        // On the way back only animate the raised edge. The old page and its
        // live inputs are already gone, and the result is immediately clickable.
        const edge = surface.querySelector<HTMLElement>(".desk-edge");
        if (edge && card) animations.push(enter(edge, card.getBoundingClientRect(), true));
      }
    }
    return () => {
      resize.disconnect();
      waiting.disconnect();
      surface.style.removeProperty("--desk-edge");
      animations.forEach((motion) => motion?.cancel());
    };
  }, [location]);
  return { ref, onClickCapture };
}
