import { useEffect } from "react";
import { useStore } from "zustand";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { hasBoundChange, sessionChangeId } from "../../lib/sessionScope";
import { retainSessionRealtime } from "../../state/project/sessionRealtime";
import type { ProjectStore } from "../../state/project/projectStore";
import { readSessionNavigation, retainSessionNavigation } from "./sessionNavigationRead";

export function useSessionNavigation(scope: ProjectStore, sessionId: string | null, enabled = true) {
  const receipt = useStore(scope.store, state => state.facts.sessions.find(row => row.id === sessionId));
  const read = useStore(scope.store, state => sessionId ? state.sessions.navigation[sessionId] : undefined);
  useEffect(() => {
    if (!enabled || !sessionId || !scope.projectId) return;
    const release = retainSessionNavigation(scope, sessionId);
    const loadMissing = () => {
      const state = scope.store.getState();
      if (!ordinaryProjectionReadsPaused() && !state.sessions.navigation[sessionId]) void readSessionNavigation(scope, sessionId);
    };
    const stop = subscribeReadAdmission(loadMissing);
    let definitionRevision = 0;
    const refresh = () => void readSessionNavigation(scope, sessionId, true);
    const observeDefinition = (revision: number) => {
      if (revision === definitionRevision || ordinaryProjectionReadsPaused()) return;
      definitionRevision = revision;
      refresh();
    };
    const stopDefinition = retainSessionRealtime(scope, { sessionId }, "navigation-definition", {
      snapshot: snapshot => {
        const state = scope.store.getState();
        const session = state.sessions.navigation[sessionId]?.value?.session ?? state.facts.sessions.find(row => row.id === sessionId);
        if ((!session || hasBoundChange(session)) && snapshot.definition) observeDefinition(snapshot.definition.sessionRevision);
      },
      definition: publication => {
        if (publication.cause === "projectPlanBound" || publication.cause === "projectPlanChanged" ||
          publication.cause === "planGeneration") return;
        observeDefinition(publication.sessionRevision);
      },
    });
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== scope.projectId ||
        ordinaryProjectionReadsPaused()) return;
      if (signal.coordinatorOnly) {
        if (signal.workRoundHistory?.boundSessionId === sessionId) refresh();
        return;
      }
      const state = scope.store.getState();
      const current = state.sessions.navigation[sessionId]?.value?.session ?? state.facts.sessions.find(session => session.id === sessionId);
      const observesSession = signal.domain === "session" && (!signal.resourceId || signal.resourceId === sessionId);
      const observesChange = signal.domain === "change" && current && signal.resourceId === sessionChangeId(current);
      if (!signal.domain || observesSession || observesChange) refresh();
    }, loadMissing, { workRoundBindingSessionId: sessionId });
    return () => { stopDefinition(); stopSignals(); stop(); release(); };
  }, [scope, sessionId, enabled]);
  const value = read?.value && receipt && receipt.revision > read.value.session.revision
    ? { ...read.value, session: receipt } : read?.value;
  return {
    value: value ?? null,
    error: read?.error ?? null,
    loading: read?.loading ?? false,
    retry: () => sessionId ? readSessionNavigation(scope, sessionId) : Promise.resolve(),
  };
}
