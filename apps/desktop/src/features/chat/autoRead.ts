import { useEffect, useRef, useState, type RefObject } from "react";
import type { AgentContentRangeRef } from "../../types/session";

export const AUTO_READ_MAX_CONCURRENT = 3;
const RETRY_BASE_MS = 250;
const RETRY_MAX_MS = 4_000;

let active = 0;
const inFlight = new Map<string, Promise<unknown>>();
const waiting: (() => void)[] = [];

export function scheduleAutoRead<T>(key: string, run: () => Promise<T>): Promise<T> {
  const existing = inFlight.get(key);
  if (existing) return existing as Promise<T>;
  const promise = new Promise<T>((resolve, reject) => {
    const finish = () => {
      active -= 1;
      inFlight.delete(key);
      waiting.shift()?.();
    };
    const execute = () => {
      active += 1;
      Promise.resolve().then(run).then(
        value => { finish(); resolve(value); },
        error => { finish(); reject(error); },
      );
    };
    if (active < AUTO_READ_MAX_CONCURRENT) execute();
    else waiting.push(execute);
  });
  inFlight.set(key, promise);
  return promise;
}

export function resetAutoReadScheduler(): void {
  active = 0;
  inFlight.clear();
  waiting.length = 0;
}

export function contentReadTarget(sessionId: string | undefined, range: AgentContentRangeRef): string {
  return [sessionId ?? "", range.eventId, range.partId ?? "", range.field, range.index ?? ""].join("\n");
}

export function contentReadIdentity(sessionId: string | undefined, range: AgentContentRangeRef): string {
  return [contentReadTarget(sessionId, range), range.historySnapshotGeneration, range.revision].join("\n");
}

function messageOf(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

type AutoReadOptions = {
  identity: string;
  enabled: boolean;
  read: () => Promise<boolean>;
  onNaturalTrigger?: () => void;
  retryBaseMs?: number;
};

export type AutoReadState = {
  ref: RefObject<HTMLDivElement | null>;
  loading: boolean;
  error: string | null;
};

export function useAutoRead({ identity, enabled, read, onNaturalTrigger, retryBaseMs = RETRY_BASE_MS }: AutoReadOptions): AutoReadState {
  const ref = useRef<HTMLDivElement>(null);
  const readRef = useRef(read);
  readRef.current = read;
  const triggerCallbackRef = useRef(onNaturalTrigger);
  triggerCallbackRef.current = onNaturalTrigger;
  const trigger = () => {
    triggerRef.current += 1;
    triggerCallbackRef.current?.();
    void pumpRef.current();
  };
  const identityRef = useRef(identity);
  identityRef.current = identity;
  const enabledRef = useRef(enabled);
  enabledRef.current = enabled;
  const visibleRef = useRef(false);
  const mountedRef = useRef(true);
  const runningRef = useRef(false);
  const triggerRef = useRef(0);
  const failureRef = useRef<{ trigger: number; at: number; count: number } | null>(null);
  const retryBaseRef = useRef(retryBaseMs);
  retryBaseRef.current = retryBaseMs;
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => { mountedRef.current = false; };
  }, []);

  const pumpRef = useRef<() => Promise<void>>(async () => {});
  pumpRef.current = async () => {
    if (runningRef.current || !enabledRef.current || !visibleRef.current) return;
    const failure = failureRef.current;
    if (failure) {
      if (triggerRef.current <= failure.trigger) return;
      const wait = Math.min(retryBaseRef.current * 2 ** Math.max(0, failure.count - 1), RETRY_MAX_MS);
      if (Date.now() - failure.at < wait) return;
    }
    const startedAt = identityRef.current;
    runningRef.current = true;
    setLoading(true);
    setError(null);
    try {
      await scheduleAutoRead(startedAt, async () => {
        for (;;) {
          if (!mountedRef.current || identityRef.current !== startedAt
            || !enabledRef.current || !visibleRef.current) return;
          if (!(await readRef.current())) return;
          await new Promise<void>(resolve => setTimeout(resolve, 0));
        }
      });
      if (identityRef.current === startedAt) failureRef.current = null;
    } catch (reason) {
      if (identityRef.current === startedAt && mountedRef.current) {
        setError(messageOf(reason));
        const previous = failureRef.current;
        failureRef.current = {
          trigger: triggerRef.current,
          at: Date.now(),
          count: Math.min((previous?.count ?? 0) + 1, 8),
        };
      }
    } finally {
      runningRef.current = false;
      if (identityRef.current === startedAt && mountedRef.current) setLoading(false);
    }
  };

  const previousIdentityRef = useRef(identity);
  useEffect(() => {
    if (previousIdentityRef.current !== identity) {
      previousIdentityRef.current = identity;
      failureRef.current = null;
      setError(null);
    }
    if (!enabled) return;
    trigger();
  }, [enabled, identity]);

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const viewport = element.closest<HTMLElement>(".assistant-thread__viewport");
    const observer = typeof IntersectionObserver === "undefined" ? null : new IntersectionObserver(entries => {
      const entry = entries.at(-1);
      if (!entry) return;
      visibleRef.current = entry.isIntersecting;
      if (entry.isIntersecting) trigger();
    }, { root: viewport, rootMargin: "240px 0px 240px 0px" });
    if (observer) observer.observe(element);
    else visibleRef.current = true;
    const onScroll = () => {
      if (!visibleRef.current) return;
      trigger();
    };
    const onVisible = () => {
      if (document.visibilityState !== "visible") return;
      trigger();
    };
    viewport?.addEventListener("scroll", onScroll, { passive: true });
    document.addEventListener("visibilitychange", onVisible);
    trigger();
    return () => {
      observer?.disconnect();
      viewport?.removeEventListener("scroll", onScroll);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [identity]);

  return { ref, loading, error };
}
