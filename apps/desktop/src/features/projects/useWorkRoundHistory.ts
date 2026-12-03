import { useEffect, useMemo, useState } from "react";
import { ordinaryProjectionReadsPaused } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { getWorkRoundProjection, type WorkRoundProjection } from "../../lib/desktop";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { createProjectionRead } from "../../state/projectionRead";
import { observesWorkRound } from "./useWorkRoundProjection";

export function useWorkRoundHistory(projectId: string | undefined, changeId: string | undefined, currentOnly = false) {
  const scope = JSON.stringify([projectId, changeId, currentOnly]);
  const [snapshot, setSnapshot] = useState<{ scope: string; value: WorkRoundProjection | null; error: unknown }>({ scope, value: null, error: null });
  const history = useMemo(() => {
    let baseline: WorkRoundProjection | null = null;
    let fullRead = true;
    const pending = new Set<string>();
    const observed = new Map<string, number>();
    const reader = createProjectionRead(
      () => getWorkRoundProjection(projectId!, changeId!, currentOnly ? [] : fullRead ? undefined : [...pending]),
      next => {
        if (fullRead || !baseline) {
          baseline = next;
        } else {
          baseline = { ...next, history: applyHistoryItems(baseline.history, next.history) };
        }
        fullRead = false;
        pending.clear();
        setSnapshot({ scope, value: baseline, error: null });
      },
      cause => { if (!isNotAdmitted(cause)) setSnapshot(previous => ({ scope, value: previous.scope === scope ? previous.value : null, error: cause })); },
      undefined, () => !ordinaryProjectionReadsPaused(), isNotAdmitted,
    );

    return {
      refresh: () => {
        fullRead = true;
        return reader.refresh();
      },
      observe: (roundIds: string[], revision: number) => {
        let changed = false;
        for (const id of roundIds) {
          if (revision <= (observed.get(id) ?? -1)) continue;
          observed.set(id, revision);
          pending.add(id);
          changed = true;
        }
        if (changed) void reader.refresh();
      },
      supersede: () => {
        reader.supersede();
        baseline = null;
        fullRead = true;
        pending.clear();
        observed.clear();
      },
    };
  }, [projectId, changeId, currentOnly, scope]);

  useEffect(() => {
    setSnapshot({ scope, value: null, error: null });
    if (!projectId || !changeId) return;
    const refresh = () => { void history.refresh(); };
    const dispose = subscribeProjectionSignals(signal => {
      if (!observesWorkRound(signal, projectId, changeId)) return;
      if (!signal.domain) refresh();
      else if (signal.workRoundHistory) history.observe(signal.workRoundHistory.roundIds, signal.workRoundHistory.revision);
      else if (currentOnly && signal.workRoundSummary) refresh();
    }, refresh, { workRoundHistory: true });
    return () => {
      dispose();
      history.supersede();
    };
  }, [projectId, changeId, history, currentOnly, scope]);

  return { value: snapshot.scope === scope ? snapshot.value : null, error: snapshot.scope === scope ? snapshot.error : null, retry: history.refresh };
}

function compareRounds(left: WorkRoundProjection["history"][number], right: WorkRoundProjection["history"][number]) {
  if (left.ordinal !== right.ordinal) return left.ordinal - right.ordinal;
  return left.roundId < right.roundId ? -1 : left.roundId === right.roundId ? 0 : 1;
}

function applyHistoryItems(history: WorkRoundProjection["history"], updates: WorkRoundProjection["history"]) {
  const changed = new Map(updates.map(round => [round.roundId, round]));
  const next = history.map(round => {
    const replacement = changed.get(round.roundId);
    changed.delete(round.roundId);
    return replacement ?? round;
  });
  for (const round of changed.values()) {
    const index = next.findIndex(item => compareRounds(round, item) < 0);
    if (index === -1) next.push(round);
    else next.splice(index, 0, round);
  }
  return next;
}
