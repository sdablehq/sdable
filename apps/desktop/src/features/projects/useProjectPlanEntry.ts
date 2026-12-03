import { useCallback, useEffect, useState } from "react";
import { useStore } from "zustand";
import { invoke } from "../../lib/desktopInvoke";
import type { ProjectStore } from "../../state/project/projectStore";
import { retainSessionDefinition } from "../../state/project/sessionRealtime";
import { updateSessionData } from "../../state/project/sessionState";
import type { AgentSession, ProjectPlanEntryFact, ProjectPlanEntrySnapshot } from "../../types/session";

export function useProjectPlanEntry(project: ProjectStore, session: AgentSession | null, active: boolean) {
  const sessionId = session?.id;
  const entry = useStore(project.store, state => sessionId ? state.sessions.planEntries[sessionId] : undefined);
  const [attempt, setAttempt] = useState(0);
  const retry = useCallback(() => setAttempt(value => value + 1), []);
  useEffect(() => {
    if (!active || !sessionId) return;
    let current = true;
    let epoch: string | undefined;
    let revision = -1;
    let pending = false;
    let dirty = false;
    const publish = (fact: ProjectPlanEntryFact) => {
      updateSessionData(project, state => ({ ...state, planEntries: { ...state.planEntries, [sessionId]: fact } }));
    };
    const fail = (error: unknown) => {
      if (current) publish({ available: false, ...project.store.getState().sessions.planEntries[sessionId], error });
    };
    const read = async () => {
      dirty = true;
      if (pending) return;
      pending = true;
      while (current && dirty) {
        dirty = false;
        const startEpoch = epoch;
        const startRevision = revision;
        try {
          const snapshot = await invoke<ProjectPlanEntrySnapshot>("read_project_plan_entry", { projectId: project.projectId, sessionId });
          if (!current) break;
          if (epoch !== undefined && (snapshot.epoch !== epoch || snapshot.sessionRevision < revision)) {
            dirty = epoch !== startEpoch || revision !== startRevision;
            continue;
          }
          epoch = snapshot.epoch;
          revision = snapshot.sessionRevision;
          dirty = false;
          publish({ ...snapshot, error: null });
        } catch (error) {
          if (!dirty) fail(error);
        }
      }
      pending = false;
    };
    const release = retainSessionDefinition(project, sessionId, "project-plan-entry", (nextEpoch, nextRevision, _missed, publication) => {
      if (epoch === nextEpoch && nextRevision <= revision) return;
      const initialMarker = !publication && epoch === undefined;
      epoch = nextEpoch;
      revision = nextRevision;
      if (initialMarker && pending) return;
      const previous = project.store.getState().sessions.planEntries[sessionId];
      if (publication?.cause === "projectPlanBound") {
        const { materialRef: planId, planVersionSequence } = publication;
        if (planId && planVersionSequence != null && planVersionSequence > (previous?.latestVersions?.[planId] ?? 0)) {
          publish({
            ...previous, available: true, complete: false,
            latestVersions: { ...previous?.latestVersions, [planId]: planVersionSequence },
            anchors: (previous?.anchors ?? []).filter(anchor => anchor.planId !== planId),
          });
        } else if (!previous?.available || planVersionSequence == null) {
          publish({ ...previous, available: true, complete: false });
        }
      }
      if (publication?.cause === "planGeneration") {
        if (previous?.complete) publish({ ...previous, complete: false });
      }
      void read();
    }, fail, () => { if (!pending) void read(); });
    void read();
    return () => { current = false; release(); };
  }, [project, sessionId, active, attempt]);
  return sessionId ? { available: false, ...entry, retry } : undefined;
}
