import { createProjectStore, type ProjectStore } from "./projectStore";

export function createProjectScopes() {
  const scopes = new Map<string, ProjectStore>();
  return {
    scope(projectId: string): ProjectStore {
      const existing = scopes.get(projectId);
      if (existing) return existing;
      for (const [id, scope] of scopes) {
        if (scopes.size < 8) break;
        if (scope.canRelease()) scopes.delete(id);
      }
      const scope = createProjectStore(projectId);
      scopes.set(projectId, scope);
      return scope;
    },
  };
}

export const projectScopes = createProjectScopes();
