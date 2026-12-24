import { listProjects, registerProject, rebindProject, unregisterProject } from "../../lib/desktop";
import type { Project } from "../../types/project";
import { applicationStore, updateApplicationProjects } from "./applicationStore";
import { createProjectionRead } from "../projectionRead";
import { clearTurnErrorPreferences } from "../workspace/turnErrorPreferences";
import { workspaceStore } from "../workspace/workspaceStore";

const pending = new Map<string, Promise<unknown>>();
function feedback(key: string, patch: Partial<{ pending: boolean; error: unknown }>) {
  applicationStore.setState(data => ({ projectOperations: {
    ...data.projectOperations, [key]: { pending: false, error: null, receipt: null, ...data.projectOperations[key], ...patch },
  } }));
}
const registryRead = createProjectionRead(listProjects, updateApplicationProjects,
  error => { feedback("refresh", { error }); throw error; },
  () => {
    feedback("refresh", { pending: true, error: null });
    return () => feedback("refresh", { pending: false });
  });
export const registryTaskKey = (path: string, rebindId: string | null) => JSON.stringify(["register", rebindId, path]);
function runRegistryTask<T>(key: string, execute: () => Promise<T>): Promise<T> {
  const existing = pending.get(key);
  if (existing) return existing as Promise<T>;
  const publish = (active: boolean, error: unknown) => feedback(key, { pending: active, error });
  publish(true, null);
  const request = Promise.resolve().then(execute).then(value => { publish(false, null); return value; },
    error => { publish(false, error); throw error; }).finally(() => pending.delete(key));
  pending.set(key, request);
  return request;
}
function saved(key: string, project: Project | null) {
  applicationStore.setState(data => ({ projectOperations: {
    ...data.projectOperations, [key]: { pending: false, error: null, receipt: project },
  } }));
}
export function publishRegisteredProject(project: Project) {
  registryRead.invalidate();
  updateApplicationProjects(current => current.some(item => item.id === project.id)
    ? current.map(item => item.id === project.id ? project : item) : [...current, project]);
}
export function refreshRegisteredProjects() {
  return registryRead.refresh();
}
export function registerManagedProject(path: string, rebindId: string | null) {
  const key = registryTaskKey(path, rebindId);
  return runRegistryTask(key, async () => {
    const project = rebindId ? await rebindProject(rebindId, path) : await registerProject(path);
    saved(key, project);
    publishRegisteredProject(project);
    return project;
  });
}
export function unregisterManagedProject(projectId: string) {
  const key = `remove:${projectId}`;
  return runRegistryTask(key, async () => {
    await unregisterProject(projectId);
    try { workspaceStore.clearPreview(projectId); } catch { }
    try { clearTurnErrorPreferences(projectId); } catch {  }
    registryRead.invalidate();
    saved(key, null);
    updateApplicationProjects(current => current.filter(project => project.id !== projectId));
  });
}
