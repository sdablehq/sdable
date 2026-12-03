import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { useEffect } from "react";
import { useStore } from "zustand";
import { ProjectGitCollection } from "../../actions/projectGitCollection";
import { getProjectionSignal, subscribeProjectionSignals } from "../../actions/subscriptions";
import { inspectProjectGit, projectScopes } from "../../lib/desktop";
import { useProjectScope } from "../../state/project/useProjectStore";

export const projectGitCollection = new ProjectGitCollection(inspectProjectGit, id => projectScopes.scope(id),
  (projectId, refresh) => {
    const stop = subscribeProjectionSignals(() => {
      const signal = getProjectionSignal();
      if (signal.reason === "visibility" || (signal.reason === "invalidation" && signal.domain === null)
        || (signal.domain === "change" && signal.projectId === projectId)) refresh();
    });
    window.addEventListener("focus", refresh);
    return () => { stop(); window.removeEventListener("focus", refresh); };
  });
projectGitCollection.setPaused(ordinaryProjectionReadsPaused());
subscribeReadAdmission(() => projectGitCollection.setPaused(ordinaryProjectionReadsPaused()));

export function useProjectGit(projectId: string | null) {
  const scope = useProjectScope(projectId);
  const state = useStore(scope.store, data => data.git);
  useEffect(() => {
    if (!projectId) return;
    const release = projectGitCollection.subscribe(projectId, () => {});
    void projectGitCollection.refresh(projectId);
    return release;
  }, [projectId]);
  return state;
}
