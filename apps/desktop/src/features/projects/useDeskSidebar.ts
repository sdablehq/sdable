import { useEffect, useId, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import type { DeskRoot, Section } from "./useDeskLocation";

const compactQuery = "(max-width: 960px)";
const hoverDelay = 320;
const leaveDelay = 175;
type Peek = { section: DeskRoot; temporary: boolean };

export function useDeskSidebar() {
  const [compact, setCompact] = useState(() => window.matchMedia(compactQuery).matches);
  const [pinned, pin] = useState(true);
  useEffect(() => {
    const query = window.matchMedia(compactQuery);
    const resize = () => setCompact(query.matches);
    query.addEventListener("change", resize);
    return () => query.removeEventListener("change", resize);
  }, []);
  return { folded: compact || !pinned, compact, pin };
}

export function useDirectory(
  sidebar: ReturnType<typeof useDeskSidebar>,
  active: DeskRoot,
  enter: (section: Section) => void,
  location: string,
  blocked: boolean,
) {
  const { compact, folded, pin } = sidebar;
  const directory = useRef<HTMLElement>(null);
  const rail = useRef<HTMLElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const id = useId();
  const [peek, setPeek] = useState<Peek | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const previous = useRef(active);
  const root = peek?.section ?? active;
  const visible = !folded || !!peek;
  const stop = () => window.clearTimeout(timer.current);
  const dismiss = () => {
    stop();
    setPeek(null);
  };
  const inDialog = () => document.querySelector("dialog:modal,[role=dialog],[role=menu]");
  const returnFocus = () => {
    const button = rail.current?.querySelector<HTMLButtonElement>('[data-section="' + root + '"]');
    (button ?? toggle.current)?.focus({ preventScroll: true });
  };
  useLayoutEffect(() => {
    if (folded && directory.current?.contains(document.activeElement)) toggle.current?.focus({ preventScroll: true });
    if (active === "settings" && previous.current !== active && folded && !blocked) {
      stop();
      setPeek({section: active, temporary: false});
    } else dismiss();
    previous.current = active;
    return stop;
  }, [location, blocked, compact]);

  useLayoutEffect(() => {
    if (directory.current) directory.current.scrollTop = 0;
  }, [root]);

  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || inDialog()) return;
      stop();
      if (!peek) return;
      event.preventDefault();
      if (directory.current?.contains(document.activeElement)) returnFocus();
      dismiss();
    };
    const outside = (event: Event) => {
      const target = event.target;
      if (
        !(target instanceof Node) ||
        inDialog() ||
        directory.current?.contains(target) ||
        rail.current?.contains(target)
      )
        return;
      if (peek) dismiss();
      else stop();
    };
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("focusin", outside);
    return () => {
      document.removeEventListener("keydown", escape);
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("focusin", outside);
    };
  }, [peek, root]);

  function leave() {
    stop();
    if (!peek?.temporary) return;
    timer.current = window.setTimeout(() => {
      if (!directory.current?.contains(document.activeElement) && !inDialog()) setPeek(null);
    }, leaveDelay);
  }

  function inspect(section: Section) {
    stop();
    setPeek({ section, temporary: false });
    requestAnimationFrame(() => {
      const nav = directory.current;
      if (!nav || nav.inert) return;
      (
        nav.querySelector<HTMLElement>("[aria-current]") ??
        nav.querySelector<HTMLElement>(".board-nav__link,.desk-entry") ??
        nav.querySelector<HTMLElement>("button:not(:disabled)")
      )?.focus({ preventScroll: true });
    });
  }

  function togglePanel() {
    stop();
    if (compact) setPeek(peek ? null : { section: active, temporary: false });
    else {
      pin(folded);
      if (!folded || root === active) setPeek(null);
      else setPeek({ section: root, temporary: false });
    }
  }

  function activate(section: Section) {
    stop();
    if (section === active && (!peek || peek.section === active)) togglePanel();
    else {
      dismiss();
      if (section !== active) enter(section);
    }
  }

  return {
    root,
    peek,
    visible,
    directory,
    toggle,
    rail,
    id,
    leave,
    stop,
    activate,
    inspect,
    togglePanel,
    dismiss,
    returnFocus,
    hover(event: PointerEvent, section: DeskRoot) {
      stop();
      if (!folded || blocked || event.pointerType !== "mouse" || (peek && !peek.temporary)) return;
      timer.current = window.setTimeout(() => {
        if (!inDialog()) setPeek({ section, temporary: true });
      }, hoverDelay);
    },
    hold() {
      stop();
      if (peek?.temporary) setPeek({ section: root, temporary: false });
    },
  };
}
