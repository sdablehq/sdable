import { inspectProjectOpenSpec, listProjectPrinciples } from "../../lib/desktop";
import type { ProjectStore } from "../../state/project/projectStore";
import { createProjectionRead } from "../../state/projectionRead";
import { ordinaryProjectionReadsPaused } from "../../actions/readAdmission";
import { isNotAdmitted } from "../../lib/lifecycleResult";

export type ProjectCatalog = "openSpec" | "principles";
type ReadIdentity = `refresh:${ProjectCatalog}`;
function feedback(scope: ProjectStore, identity: ReadIdentity, patch: Partial<{ pending: boolean; error: unknown }>) {
  scope.store.setState(state => ({ operations: { ...state.operations, tasks: {
    ...state.operations.tasks, [identity]: { pending: false, error: null, ...state.operations.tasks[identity], ...patch },
  } } }));
}

const catalogReads = new WeakMap<ProjectStore, Map<ProjectCatalog, ReturnType<typeof createProjectionRead>>>();
function catalogRead(scope: ProjectStore, catalog: ProjectCatalog) {
  let readers = catalogReads.get(scope);
  if (!readers) {
    readers = new Map();
    catalogReads.set(scope, readers);
  }
  const existing = readers.get(catalog);
  if (existing) return existing;

  const task = `refresh:${catalog}` as const;
  const reader = createProjectionRead(
    async () => catalog === "openSpec"
      ? { openSpec: await inspectProjectOpenSpec(scope.projectId) }
      : { principles: await listProjectPrinciples(scope.projectId) },
    value => scope.store.setState(value),
    error => { feedback(scope, task, { error }); throw error; },
    () => {
      const release = scope.holdRequest();
      feedback(scope, task, { pending: true, error: null });
      return () => { feedback(scope, task, { pending: false }); release(); };
    }, () => !ordinaryProjectionReadsPaused(), isNotAdmitted,
  );
  readers.set(catalog, reader);
  return reader;
}

export function refreshProjectCatalog(scope: ProjectStore, catalog: ProjectCatalog, needed?: () => boolean) {
  return catalogRead(scope, catalog).refresh(needed);
}

export function resumeProjectCatalog(scope: ProjectStore, catalog: ProjectCatalog, needed: () => boolean) {
  return catalogRead(scope, catalog).resume(needed);
}
