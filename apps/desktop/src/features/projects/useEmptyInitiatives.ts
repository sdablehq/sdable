import { useEffect, useState } from "react";
import { invoke } from "../../lib/desktop";
import { subscribeBoardSummaries } from "../../actions/boardSummarySubscriptions";
import type { EmptyInitiativeSummary } from "../../types/session";

export function useEmptyInitiatives(projectId: string, enabled: boolean, refreshRevision: number) {
  const [initiatives, setInitiatives] = useState<EmptyInitiativeSummary[]>([]);
  const [error, setError] = useState<unknown>(null);
  const [loading, setLoading] = useState(false);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    setLoading(true);
    void invoke<EmptyInitiativeSummary[]>("read_empty_initiatives", { projectId }, { reportFailure: false })
      .then(value => {
        if (!active) return;
        setInitiatives([...value].sort((left, right) => left.number - right.number));
        setError(null);
      }, reason => {
        if (active) setError(reason);
      })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [projectId, enabled, refreshRevision, revision]);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let dispose: (() => void) | undefined;
    void subscribeBoardSummaries(signal => {
      if (signal.projectId === projectId && signal.membership) setRevision(value => value + 1);
    }).then(stop => { if (active) dispose = stop; else stop(); }).catch(() => undefined);
    return () => { active = false; dispose?.(); };
  }, [projectId, enabled]);
  return { initiatives, error, loading, retry: () => setRevision(value => value + 1) };
}
