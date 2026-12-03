import { useEffect } from "react";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { invoke } from "../../lib/desktop";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import type { ProjectStore } from "../../state/project/projectStore";
import { createProjectionRead } from "../../state/projectionRead";
import { reconcileSessionActivity } from "../../state/project/sessionState";
import type { SessionProjection } from "../../types/projection";
import type { SessionSpace } from "../../types/session";

export function useWorkspaceSessionNavigation(scope: ProjectStore, space: SessionSpace, enabled: boolean) {
  useEffect(() => {
    if (!enabled || space === "changes") return;
    const projectId = scope.projectId;
    let active = true;
    const needed = () => active;
    const reader = createProjectionRead(
      () => invoke<{ sessions: SessionProjection[] }>("get_project_related_projection", {
        projectId, domain: "session", sessionSpace: space,
      }),
      ({ sessions }) => {
        scope.store.setState(state => {
          const facts = state.facts;
          const roots = new Set(facts.sessions.filter(session => session.sessionSpace === space && !session.parentSessionId).map(session => session.id));
          const removed = new Set(facts.sessions.filter(session => roots.has(session.id)
            || session.parentSessionId && roots.has(session.parentSessionId)).map(session => session.id));
          const prior = new Map(facts.sessions.map(session => [session.id, session]));
          const admitted = sessions.filter(row => row.session.projectId === projectId);
          const rows = admitted.filter(row => (prior.get(row.session.id)?.revision ?? -1) <= row.session.revision);
          for (const row of admitted) removed.add(row.session.id);
          const current = admitted.map(row => (prior.get(row.session.id)?.revision ?? -1) > row.session.revision
            ? prior.get(row.session.id)! : row.session);
          const active = new Set(facts.activeSessionIds.filter(id => !removed.has(id)));
          const eventCounts = { ...facts.eventCounts };
          const unreadCounts = { ...facts.unreadCounts };
          for (const row of rows) {
            if (row.activeTurn) active.add(row.session.id);
            eventCounts[row.session.id] = row.eventCount;
            unreadCounts[row.session.id] = row.unreadCount;
          }
          return {
            sessions: reconcileSessionActivity(state.sessions, rows),
            facts: { ...facts, sessions: [...facts.sessions.filter(session => !removed.has(session.id)), ...current],
              activeSessionIds: [...active], eventCounts, unreadCounts },
          };
        });
      },
      () => {  },
      () => scope.holdRequest(),
      () => !ordinaryProjectionReadsPaused(),
      isNotAdmitted,
    );
    const stop = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectId
        || signal.domain && signal.domain !== "session") return;
      void reader.refresh(needed);
    }, () => { void reader.refresh(needed); });
    const stopAdmission = subscribeReadAdmission(() => { void reader.resume(needed); });
    return () => { active = false; reader.supersede(); stop(); stopAdmission(); };
  }, [scope, space, enabled]);
}
