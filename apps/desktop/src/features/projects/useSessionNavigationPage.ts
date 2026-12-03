import { useEffect } from "react";
import { useStore } from "zustand";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { useProjectScope } from "../../state/project/useProjectStore";
import { readSessionPage } from "./sessionNavigationPage";

export function useSessionNavigationPage(projectId: string, enabled: boolean, latestStarted?: string) {
  const scope = useProjectScope(projectId);
  const read = useStore(scope.store, state => state.sessions.navigationPage);
  useEffect(() => {
    if (!enabled) return;
    const initial = scope.store.getState().sessions.navigationPage.value;
    let dirty = Boolean(initial && latestStarted && !initial.sessions.some(row => row.session.id === latestStarted));
    let active = true, refreshing = false;
    const load = async () => {
      if (!active || refreshing || ordinaryProjectionReadsPaused()) return;
      const current = scope.store.getState().sessions.navigationPage;
      if (!dirty && (current.value || current.error)) return;
      refreshing = true;
      const reset = dirty;
      dirty = false;
      if (reset && current.loading) await readSessionPage(scope, current.requestedCursor);
      if (active) await readSessionPage(scope, null, Math.max(1, scope.store.getState().sessions.navigationPage.pageCount));
      refreshing = false;
      if (active && dirty && !scope.store.getState().sessions.navigationPage.error) void load();
    };
    void load();
    const stopAdmission = subscribeReadAdmission(() => {
      if (ordinaryProjectionReadsPaused()) return;
      if (refreshing && !scope.store.getState().sessions.navigationPage.value) dirty = true;
      void load();
    });
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectId || signal.domain && signal.domain !== "session") return;
      dirty = true;
      void load();
    });
    return () => { active = false; stopSignals(); stopAdmission(); };
  }, [scope, projectId, enabled, latestStarted]);
  return { ...read,
    next: () => read.value?.nextCursor ? readSessionPage(scope, read.value.nextCursor) : Promise.resolve(),
    retry: () => readSessionPage(scope, read.requestedCursor, read.requestedPages),
  };
}
