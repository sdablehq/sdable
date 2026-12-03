import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { subscribeSessionTurns } from "./useAgentSessionRuntime";

function windowIsForeground() {
  return document.visibilityState === "visible" && document.hasFocus();
}

export function useSessionCompletionReminders(enabled: boolean, foregroundSessionId: string | null) {
  const foregroundSession = useRef(foregroundSessionId);
  const seenCompletions = useRef(new Set<string>());
  const [reminders, setReminders] = useState<ReadonlySet<string>>(() => new Set());

  useLayoutEffect(() => {
    foregroundSession.current = foregroundSessionId;
    if (!enabled || !foregroundSessionId) return;

    const clear = () => {
      if (!windowIsForeground()) return;
      setReminders(current => {
        if (!current.has(foregroundSessionId)) return current;
        const next = new Set(current);
        next.delete(foregroundSessionId);
        return next;
      });
    };
    clear();
    window.addEventListener("focus", clear);
    document.addEventListener("visibilitychange", clear);
    return () => {
      window.removeEventListener("focus", clear);
      document.removeEventListener("visibilitychange", clear);
    };
  }, [enabled, foregroundSessionId]);

  useEffect(() => {
    if (!enabled) return;
    return subscribeSessionTurns(turn => {
      if (turn.phase !== "terminal" || turn.status !== "completed" || turn.outcome !== "completed") return;
      if (seenCompletions.current.has(turn.id)) return;
      seenCompletions.current.add(turn.id);
      if (foregroundSession.current === turn.sessionId && windowIsForeground()) return;
      setReminders(current => current.has(turn.sessionId) ? current : new Set(current).add(turn.sessionId));
    });
  }, [enabled]);

  return reminders;
}
