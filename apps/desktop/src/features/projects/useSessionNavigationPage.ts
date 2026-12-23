import { useEffect, useRef } from "react";
import { useStore } from "zustand";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { listen } from "../../lib/events";
import { useProjectScope } from "../../state/project/useProjectStore";
import { readSessionPage } from "./sessionNavigationPage";

export function useSessionNavigationPage(projectId: string, enabled: boolean, latestStarted?: string) {
  const scope = useProjectScope(projectId);
  const read = useStore(scope.store, state => state.sessions.navigationPage);
  const lastScope = useRef<typeof scope | null>(null);
  useEffect(() => {
    if (!enabled) { lastScope.current = null; return; }
    const initial = scope.store.getState().sessions.navigationPage.value;
    let dirty = Boolean(initial && (lastScope.current !== scope ||
      latestStarted && !initial.sessions.some(row => row.session.id === latestStarted)));
    lastScope.current = scope;
    let active = true, refreshing = false;
    const load = async () => {
      if (!active || refreshing || ordinaryProjectionReadsPaused()) return;
      const current = scope.store.getState().sessions.navigationPage;
      if (!dirty && (current.value || current.error)) return;
      refreshing = true;
      const reset = dirty;
      dirty = false;
      if (reset && current.loading) await readSessionPage(scope, current.requestedCursor);
      if (active && !ordinaryProjectionReadsPaused()) await readSessionPage(scope, null, Math.max(1, scope.store.getState().sessions.navigationPage.pageCount));
      refreshing = false;
      if (active && dirty && !scope.store.getState().sessions.navigationPage.error) void load();
    };
    void load();
    const stopAdmission = subscribeReadAdmission(() => {
      if (ordinaryProjectionReadsPaused()) return;
      dirty = true;
      void load();
    });
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectId || signal.domain && signal.domain !== "session") return;
      dirty = true;
      void load();
    });
    const stops: (() => void)[] = [];
    for (const name of ["sdable-subagent-created", "sdable-subagent-updated"] as const) {
      void listen<{ parentSessionId: string }>(name, ({ payload }) => {
        const page = scope.store.getState().sessions.navigationPage;
        if (!active || !page.loading && !page.value?.sessions.some(row => row.session.id === payload.parentSessionId)) return;
        dirty = true;
        void load();
      }).then(stop => { if (active) stops.push(stop); else stop(); }, () => {});
    }
    return () => { active = false; stopSignals(); stopAdmission(); stops.forEach(stop => stop()); };
  }, [scope, projectId, enabled, latestStarted]);
  return { ...read,
    next: () => read.value?.nextCursor ? readSessionPage(scope, read.value.nextCursor) : Promise.resolve(),
    retry: () => readSessionPage(scope, read.requestedCursor, read.requestedPages),
  };
}
