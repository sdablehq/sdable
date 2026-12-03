import { useEffect, useRef, useState } from "react";

export const ACTIVITY_TITLE_SWEEP_MS = 1_000;
export const ACTIVITY_TITLE_IDLE_MS = 3_000;

export type ActivityTitleCandidate = {
  readonly id: string;
  readonly label: string;
  readonly icon?: string | null;
};

function reducedMotionRequested(): boolean {
  if (typeof document === "undefined") return false;
  const configured = document.documentElement.dataset.reducedMotion;
  if (configured === "true") return true;
  if (configured === "false") return false;
  return typeof window !== "undefined" && typeof window.matchMedia === "function"
    && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function useActivityTitleMotion(element: Element | null, eligible: boolean): boolean {
  const [pageVisible, setPageVisible] = useState(() => typeof document === "undefined" || document.visibilityState !== "hidden");
  const [intersecting, setIntersecting] = useState(true);
  const [reduced, setReduced] = useState(reducedMotionRequested);

  useEffect(() => {
    if (typeof document === "undefined") return;
    const sync = () => setPageVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", sync);
    return () => document.removeEventListener("visibilitychange", sync);
  }, []);

  useEffect(() => {
    if (typeof document === "undefined" || typeof window === "undefined") return;
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => setReduced(reducedMotionRequested());
    const observer = typeof MutationObserver === "undefined" ? null : new MutationObserver(sync);
    observer?.observe(document.documentElement, { attributes: true, attributeFilter: ["data-reduced-motion"] });
    media.addEventListener?.("change", sync);
    sync();
    return () => {
      observer?.disconnect();
      media.removeEventListener?.("change", sync);
    };
  }, []);

  useEffect(() => {
    if (!element || typeof IntersectionObserver === "undefined") {
      setIntersecting(true);
      return;
    }
    const viewport = element.closest<HTMLElement>(".assistant-thread__viewport");
    const observer = new IntersectionObserver(entries => {
      const entry = entries.at(-1);
      if (entry) setIntersecting(entry.isIntersecting);
    }, { root: viewport });
    observer.observe(element);
    return () => observer.disconnect();
  }, [element]);

  return eligible && pageVisible && intersecting && !reduced;
}

export function useActivityTitleCycle<T extends ActivityTitleCandidate | null>(
  candidate: T, fallback: T, eligible: boolean, animating: boolean,
): T {
  const [displayed, setDisplayed] = useState<T>(eligible ? candidate : fallback);
  const candidateRef = useRef(candidate);
  candidateRef.current = candidate;
  const fallbackRef = useRef(fallback);
  fallbackRef.current = fallback;
  const [phase, setPhase] = useState<"sweep" | "idle">("idle");
  const phaseRef = useRef(phase);
  phaseRef.current = phase;
  const candidateSignature = candidate ? `${candidate.id}\n${candidate.label}\n${candidate.icon ?? ""}` : "";
  const fallbackSignature = fallback ? `${fallback.id}\n${fallback.label}\n${fallback.icon ?? ""}` : "";

  useEffect(() => {
    if (!eligible) {
      setDisplayed(fallbackRef.current);
      setPhase("idle");
      return;
    }
    if (!animating) {
      setDisplayed(candidateRef.current);
      setPhase("idle");
      return;
    }
    setDisplayed(candidateRef.current);
    setPhase("sweep");
  }, [eligible, animating]);

  useEffect(() => {
    if (!eligible) {
      setDisplayed(fallbackRef.current);
      return;
    }
    if (!animating || phaseRef.current === "idle") setDisplayed(candidateRef.current);
  }, [candidateSignature, fallbackSignature, eligible, animating]);

  useEffect(() => {
    if (!eligible || !animating) return;
    const delay = phase === "sweep" ? ACTIVITY_TITLE_SWEEP_MS : ACTIVITY_TITLE_IDLE_MS;
    const timer = setTimeout(() => {
      setDisplayed(candidateRef.current);
      setPhase(phase === "sweep" ? "idle" : "sweep");
    }, delay);
    return () => clearTimeout(timer);
  }, [eligible, animating, phase]);

  return displayed;
}
