import { createContext, useContext } from "react";
import { useStore } from "zustand";
import { workspaceProject, workspaceStore, type WorkspaceProjectState } from "./workspaceStore";

export const WorkspaceStoreContext = createContext(workspaceStore);
export function useWorkspaceOwner() { return useContext(WorkspaceStoreContext); }
export function useWorkspaceValue<T>(projectId: string | null, selector: (state: WorkspaceProjectState) => T) {
  const owner = useWorkspaceOwner();
  return useStore(owner.store, data => selector(workspaceProject(data, projectId ?? "")));
}
