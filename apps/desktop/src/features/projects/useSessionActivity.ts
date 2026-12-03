import { useEffect, useMemo, useRef } from "react";
import { useStore } from "zustand";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { updateSessionData } from "../../state/project/sessionState";
import { refreshProjectActivity, retainProjectActivity, updateProjectActivitySessions } from "../../state/project/sessionRealtime";
import type { ProjectStore } from "../../state/project/projectStore";
import type { SessionActivityRow } from "../../types/sessionRealtime";

function applyActivity(scope: ProjectStore, rows: readonly SessionActivityRow[], complete: boolean) {
  updateSessionData(scope, current => {
    const activity: Record<string, boolean> = complete ? {} : { ...current.activity };
    let changed = complete && Object.keys(current.activity).length > 0;
    for (const row of rows) {
      if (activity[row.sessionId] === row.active) continue;
      activity[row.sessionId] = row.active;
      changed = true;
    }
    if (!changed && current.activityError === null) return current;
    return { ...current, activity, activityError: null };
  });
}

function publishActivityError(scope: ProjectStore, error: unknown) {
  updateSessionData(scope, current => current.activityError === error ? current : { ...current, activityError: error });
}

export function useSessionActivity(scope: ProjectStore, sessionIds: readonly string[]) {
  const idsKey = useMemo(() => [...new Set(sessionIds)].sort().join("\n"), [sessionIds]);
  const ids = useRef(sessionIds);
  ids.current = sessionIds;
  useEffect(() => {
    const release = retainProjectActivity(scope, "session-rail-activity", {
      snapshot: () => {},
      activity: (rows, complete) => applyActivity(scope, rows, complete),
      error: error => publishActivityError(scope, error),
    });
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== scope.projectId
        || signal.domain && signal.domain !== "session") return;
      refreshProjectActivity(scope);
    });
    const stopAdmission = subscribeReadAdmission(() => {
      if (!ordinaryProjectionReadsPaused()) refreshProjectActivity(scope);
    });
    return () => { release(); stopSignals(); stopAdmission(); };
  }, [scope]);
  useEffect(() => {
    updateProjectActivitySessions(scope, ids.current);
  }, [scope, idsKey]);
  const activity = useStore(scope.store, state => state.sessions.activity);
  const error = useStore(scope.store, state => state.sessions.activityError);
  return { activity, error, retry: () => refreshProjectActivity(scope) };
}
