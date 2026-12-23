import { createContext, useContext, useEffect, useId } from "react";
import { useStore } from "zustand";
import { workspaceProject, workspaceStore, type WorkspaceProjectState } from "./workspaceStore";

export const WorkspaceStoreContext = createContext(workspaceStore);
export function useWorkspaceOwner() { return useContext(WorkspaceStoreContext); }
export function useWorkspaceValue<T>(projectId: string | null, selector: (state: WorkspaceProjectState) => T) {
  const owner = useWorkspaceOwner();
  return useStore(owner.store, data => selector(workspaceProject(data, projectId ?? "")));
}

export function useUnsavedDraft(projectId: string | null | undefined, key: string, dirty: boolean) {
  const owner = useWorkspaceOwner();
  const instance = useId();
  const registrationKey = `${key}:${instance}`;
  useEffect(() => {
    if (!projectId) return;
    owner.setUnsavedDraft(projectId, registrationKey, dirty);
  }, [owner, projectId, registrationKey, dirty]);
  useEffect(() => {
    if (!projectId) return;
    return () => owner.setUnsavedDraft(projectId, registrationKey, false);
  }, [owner, projectId, registrationKey]);
}
