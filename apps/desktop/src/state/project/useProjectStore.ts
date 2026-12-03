import { useEffect, useMemo } from "react";
import { useStore } from "zustand";
import { projectScopes } from "../../lib/desktop";
import { createProjectStore, type ProjectData } from "./projectStore";

const empty = createProjectStore("");

export function useProjectScope(projectId: string | null) {
  const scope = useMemo(() => projectId ? projectScopes.scope(projectId) : empty, [projectId]);
  useEffect(() => projectId ? scope.retain() : undefined, [scope, projectId]);
  return scope;
}

export function useProjectData<T>(projectId: string | null, selector: (data: ProjectData) => T) {
  return useStore(useProjectScope(projectId).store, selector);
}
