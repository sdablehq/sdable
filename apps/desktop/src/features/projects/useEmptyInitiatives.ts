import { useEffect, useState } from "react";
import { invoke } from "../../lib/desktop";
import { subscribeBoardSummaries } from "../../actions/boardSummarySubscriptions";
import type { EmptyInitiativeSummary } from "../../types/session";

export function useEmptyInitiatives(projectId: string, enabled: boolean, refreshRevision: number) {
  const [initiatives, setInitiatives] = useState<EmptyInitiativeSummary[]>([]);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (!enabled) { setInitiatives([]); return; }
    let active = true;
    void invoke<EmptyInitiativeSummary[]>("read_empty_initiatives", { projectId }, { reportFailure: false })
      .then(value => { if (active) setInitiatives([...value].sort((left, right) => left.number - right.number)); }, () => { if (active) setInitiatives([]); });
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
  return initiatives;
}
