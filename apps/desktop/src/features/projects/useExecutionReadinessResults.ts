import { useCallback, type SetStateAction } from "react";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { publishReadiness } from "../../state/project/projectStore";
import type { ProjectExecutionReadinessMap } from "../../types/runtime";

export function useExecutionReadinessResults(projectId: string | null) {
  const scope = useProjectScope(projectId);
  const executionReadinessByChangeId = useStore(scope.store, data => data.readiness);
  const setExecutionReadinessByChangeId = useCallback((value: SetStateAction<ProjectExecutionReadinessMap>) => {
    publishReadiness(scope, typeof value === "function" ? value(scope.store.getState().readiness) : value);
  }, [scope]);
  return { executionReadinessByChangeId, setExecutionReadinessByChangeId };
}
