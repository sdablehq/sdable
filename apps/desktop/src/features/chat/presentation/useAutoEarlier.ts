import { useCallback, useEffect, useRef, type RefObject } from "react";
import type { SessionEvent } from "../../../types/session";

const AUTO_EARLIER_TOP_PX = 240;
const AUTO_EARLIER_PAGE_BUDGET = 6;
const AUTO_EARLIER_RETRY_BASE_MS = 250;
const AUTO_EARLIER_RETRY_MAX_MS = 4_000;


export function useAutoEarlier({ viewportRef, storedEvents, presentationScope, sessionViewActive,
  hasEarlier, loadingEarlier, earlierError, onLoadEarlier }: {
  viewportRef: RefObject<HTMLDivElement | null>;
  storedEvents: SessionEvent[];
  presentationScope: string;
  sessionViewActive: boolean;
  hasEarlier: boolean;
  loadingEarlier: boolean;
  earlierError: string | null;
  onLoadEarlier?: (() => Promise<boolean>) | undefined;
}) {
  const windowReadiness = useRef<(() => boolean) | null>(null);
  const windowReadyListener = useRef<(() => void) | null>(null);
  const onWindowReady = useCallback(() => windowReadyListener.current?.(), []);
  const autoEarlier = useRef({ scope: "", pages: 0, pending: false, signature: "", failedAt: 0, failures: 0 });
  const windowSignature = `${storedEvents.length}\u0000${storedEvents[0]?.eventId ?? ""}\u0000${storedEvents.at(-1)?.eventId ?? ""}`;
  const requestEarlier = () => {
    const state = autoEarlier.current;
    if (state.pending || !onLoadEarlier) return;
    state.pending = true;
    const failed = () => {
      state.pending = false;
      state.failedAt = Date.now();
      state.failures = Math.min(state.failures + 1, 8);
    };
    void onLoadEarlier().then(merged => {
      state.pending = false;
      if (merged) { state.failedAt = 0; state.failures = 0; }
      else failed();
    }, failed);
  };
  useEffect(() => {
    if (earlierError !== null) return;
    autoEarlier.current.failedAt = 0;
    autoEarlier.current.failures = 0;
  }, [earlierError]);
  useEffect(() => {
    if (!sessionViewActive) return;
    const viewport = viewportRef.current;
    if (!viewport || !hasEarlier || !onLoadEarlier) return;
    let disposed = false;
    let armed = false;
    let waitingNatural = false;
    const maybeLoad = (natural: boolean) => {
      if (disposed || !armed) return;
      const state = autoEarlier.current;
      if (state.pending) return;
      const underfilled = viewport.scrollHeight <= viewport.clientHeight + 2;
      const nearTop = viewport.scrollTop <= AUTO_EARLIER_TOP_PX;
      if (!underfilled && !nearTop) {
        waitingNatural = false;
        if (viewport.scrollTop > AUTO_EARLIER_TOP_PX * 2) state.pages = 0;
        return;
      }
      if (storedEvents.length > 0 && !windowReadiness.current?.()) {
        waitingNatural ||= natural;
        return;
      }
      natural ||= waitingNatural;
      waitingNatural = false;
      if (state.scope !== presentationScope) {
        state.scope = presentationScope; state.pages = 0; state.signature = "";
        state.failedAt = 0; state.failures = 0;
      }
      if (earlierError !== null || state.failedAt) {
        if (!natural) return;
        if (state.failedAt) {
          const wait = Math.min(AUTO_EARLIER_RETRY_BASE_MS * 2 ** Math.max(0, state.failures - 1), AUTO_EARLIER_RETRY_MAX_MS);
          if (Date.now() - state.failedAt < wait) return;
        }
        state.pages = 0;
        state.failedAt = Date.now();
        state.failures = Math.max(1, state.failures);
      }
      if (loadingEarlier) return;
      if (state.signature === windowSignature && !natural) return;
      if (state.pages >= AUTO_EARLIER_PAGE_BUDGET) return;
      state.signature = windowSignature;
      state.pages += 1;
      requestEarlier();
    };
    const ready = () => maybeLoad(waitingNatural);
    windowReadyListener.current = ready;
    let scrollFrame = 0;
    const onScroll = () => {
      if (!scrollFrame) scrollFrame = requestAnimationFrame(() => { scrollFrame = 0; maybeLoad(true); });
    };
    viewport.addEventListener("scroll", onScroll, { passive: true });
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => maybeLoad(false));
    observer?.observe(viewport);
    const windowNode = viewport.querySelector<HTMLElement>(".assistant-message-window");
    if (windowNode) observer?.observe(windowNode);
    const frame = requestAnimationFrame(() => { armed = true; maybeLoad(false); });
    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      cancelAnimationFrame(scrollFrame);
      if (windowReadyListener.current === ready) windowReadyListener.current = null;
      viewport.removeEventListener("scroll", onScroll);
      observer?.disconnect();
    };
  }, [presentationScope, hasEarlier, loadingEarlier, earlierError, onLoadEarlier, windowSignature, sessionViewActive]);

  return { windowReadiness, onWindowReady };
}
