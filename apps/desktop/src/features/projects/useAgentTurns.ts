import { useCallback, useEffect, useRef } from "react";
import { useStore } from "zustand";
import { useShallow } from "zustand/react/shallow";
import { listAgentTurns } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { useProjectScope } from "../../state/project/useProjectStore";
import { publishSessionTurn, readSessionTurns, retainSessionTurnRead, updateSessionData } from "../../state/project/sessionState";
import { subscribeSessionTurns } from "./useAgentSessionRuntime";

export function useAgentTurns(sessionIds: readonly string[], refreshKey: string, errorMessage: string, projectId: string | null) {
  const project = useProjectScope(projectId);
  const ids = [...new Set(sessionIds)].sort();
  const identity = JSON.stringify(ids);
  const reads = useStore(project.store, useShallow(state => ids.map(id => state.sessions.turns[id])));
  const readRef = useRef<((sessionId: string) => void) | null>(null);
  useEffect(() => {
    const releases = ids.map(id => retainSessionTurnRead(project, id));
    return () => releases.forEach(release => release());
  }, [project, identity]);
  useEffect(() => {
    if (!ids.length) return;
    let active = true;
    const sequences = new Map<string, number>();
    const read = async (id: string) => {
      if (!ids.includes(id)) return;
      const request = (sequences.get(id) ?? 0) + 1;
      sequences.set(id, request);
      const publish = (loading: boolean, error: unknown) => updateSessionData(project, state => ({ ...state,
        turns: { ...state.turns, [id]: { ...(state.turns[id] ?? { turns: [], latest: null }), error, loading } },
      }));
      publish(true, null);
      try {
        const turns = await readSessionTurns(project, id, () => listAgentTurns(id));
        if (!active || sequences.get(id) !== request) return;
        turns.forEach(turn => { if (turn.sessionId === id) publishSessionTurn(project, turn); });
        publish(false, null);
      } catch (error) { if (active && sequences.get(id) === request) publish(false, error); }
    };
    readRef.current = id => { void read(id); };
    const stop = subscribeSessionTurns(turn => { if (active && ids.includes(turn.sessionId)) publishSessionTurn(project, turn); });
    ids.forEach(id => { void read(id); });
    const focus = () => ids.forEach(id => { void read(id); });
    const visible = () => { if (document.visibilityState === "visible") focus(); };
    window.addEventListener("focus", focus);
    document.addEventListener("visibilitychange", visible);
    return () => { active = false; readRef.current = null; stop(); window.removeEventListener("focus", focus); document.removeEventListener("visibilitychange", visible); };
  }, [project, identity, refreshKey]);
  const retry = useCallback((id: string) => readRef.current?.(id), []);
  return {
    turns: reads.flatMap(read => read?.turns ?? []),
    loading: Object.fromEntries(ids.map((id, i) => [id, reads[i]?.loading ?? !reads[i]])),
    errors: Object.fromEntries(ids.flatMap((id, i) => reads[i]?.error ? [[id, toAppResponseError(reads[i]!.error, errorMessage)]] : [])),
    retry,
  };
}
