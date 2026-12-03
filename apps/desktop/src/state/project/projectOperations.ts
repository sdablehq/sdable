import type { ProjectStore } from "./projectStore";
import type { ChangeLifecycleOperation } from "../../features/projects/changeLifecycle";

const tasks = new WeakMap<ProjectStore, Map<string, Promise<unknown>>>();
const releases = new WeakMap<ProjectStore, Map<string, () => void>>();
export function beginChangeOperation(scope: ProjectStore, changeId: string, operation: ChangeLifecycleOperation) {
  if (scope.store.getState().operations.changes[changeId]) return false;
  let pending = releases.get(scope);
  if (!pending) { pending = new Map(); releases.set(scope, pending); }
  const key = JSON.stringify([changeId, operation]);
  if (pending.has(key)) return false;
  pending.set(key, scope.holdRequest());
  scope.store.setState(state => ({ operations: { ...state.operations, changes: { ...state.operations.changes, [changeId]: operation } } }));
  return true;
}
export function clearChangeOperation(scope: ProjectStore, changeId: string, operation: ChangeLifecycleOperation) {
  if (scope.store.getState().operations.changes[changeId] !== operation) return;
  scope.store.setState(state => {
    const changes = { ...state.operations.changes };
    delete changes[changeId];
    return { operations: { ...state.operations, changes } };
  });
}
export function finishChangeOperation(scope: ProjectStore, changeId: string, operation: ChangeLifecycleOperation) {
  clearChangeOperation(scope, changeId, operation);
  const key = JSON.stringify([changeId, operation]);
  releases.get(scope)?.get(key)?.();
  releases.get(scope)?.delete(key);
}
export function runProjectTask<T>(scope: ProjectStore, identity: string, task: () => Promise<T>): Promise<T> {
  let pending = tasks.get(scope);
  if (!pending) { pending = new Map(); tasks.set(scope, pending); }
  const existing = pending.get(identity);
  if (existing) return existing as Promise<T>;
  const release = scope.holdRequest();
  const publish = (active: boolean, error: unknown) => scope.store.setState(state => ({
    operations: { ...state.operations, tasks: { ...state.operations.tasks, [identity]: { pending: active, error } } },
  }));
  publish(true, null);
  const request = Promise.resolve().then(task).then(value => { publish(false, null); return value; },
    error => { publish(false, error); throw error; }).finally(() => { pending.delete(identity); release(); });
  pending.set(identity, request);
  return request;
}
