import { useRef } from "react";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { pickProjectFolder, initializeProjectOpenSpec, readProjectOpenSpecGovernance } from "../../lib/desktop";
import { registerManagedProject, refreshRegisteredProjects, unregisterManagedProject, registryTaskKey } from "../../state/application/projectRegistry";
import { readProjectPreparation } from "./useStoragePreparation";
import { toAppResponseError } from "../../lib/errors";
import type { ProjectActionScope } from "./projectActionScope";
import type { ProjectEditIdentity } from "./useProjectEditIdentity";
async function waitForProjectPreparation(projectId: string): Promise<void> {
  const deadline = Date.now() + 120_000;
  while (Date.now() < deadline) {
    const snapshot = await readProjectPreparation(projectId);
    if (snapshot?.status === "ready") return;
    if (snapshot?.status === "removed") throw toAppResponseError("Project was removed before setup", "Project was removed before setup", { projectId });
    if (snapshot?.status === "blocked") throw toAppResponseError(snapshot.error ?? "Project data preparation failed", "Project data preparation failed", { projectId });
    await new Promise(resolve => window.setTimeout(resolve, 250));
  }
  throw new Error("Project data preparation did not finish before setup timed out");
}
export function useProjectRegistry(scope: ProjectActionScope, edits: ProjectEditIdentity) {
  const { desktop, pendingPath, pendingRebindProjectId, removalProject, onProjectSelected } = scope;
  const operations = useApplicationStore(data => data.projectOperations);
  const folderRequest = useRef(0);
  async function chooseFolderFor(projectId: string | null) {
    if (!desktop) return;
    const request = ++folderRequest.current;
    const matches = edits.capture("registry");
    try {
      const path = await pickProjectFolder();
      if (!matches() || request !== folderRequest.current || (projectId && !path)) return;
      edits.advance("registry");
      scope.setPendingRebindProjectId(projectId);
      scope.setPendingPath(path);
    } catch {  }
  }
  async function refreshProjects() {
    if (!desktop) return;
    try { await refreshRegisteredProjects(); } catch {  }
  }
  async function confirmManagement(schema?: string) {
    if (!pendingPath) return;
    const key = registryTaskKey(pendingPath, pendingRebindProjectId);
    if (operations[key]?.pending) return;
    const matches = edits.capture("registry");
    try {
      const project = await registerManagedProject(pendingPath, pendingRebindProjectId);
      if (!matches()) return;
      edits.advance("registry");
      scope.setPendingPath(null);
      scope.setPendingRebindProjectId(null);
      if (pendingRebindProjectId) { onProjectSelected(project); return; }
      onProjectSelected(project, async () => {
        await waitForProjectPreparation(project.id);
        const selectedSchema = schema ?? (await readProjectOpenSpecGovernance(project.id)).schema;
        await initializeProjectOpenSpec(project.id, scope.locale, selectedSchema);
      });
    } catch {  }
  }
  async function confirmRemoveManagement() {
    if (!removalProject) return;
    const project = removalProject;
    const matches = edits.capture("removal");
    try {
      await unregisterManagedProject(project.id);
      if (!matches()) return;
      edits.advance("removal");
      scope.setRemovalProject(null);
      if (edits.latest.current.selectedProjectIdRef.current === project.id) onProjectSelected(null);
    } catch {  }
  }
  return {
    chooseFolder: () => chooseFolderFor(null), chooseFolderForRecovery: chooseFolderFor,
    refreshProjects, confirmManagement, confirmRemoveManagement,
    loading: desktop && (operations.refresh?.pending ?? true),
    registering: Boolean(pendingPath && operations[registryTaskKey(pendingPath, pendingRebindProjectId)]?.pending),
    removing: Boolean(removalProject && operations[`remove:${removalProject.id}`]?.pending),
    projectRegistryError: (pendingPath ? operations[registryTaskKey(pendingPath, pendingRebindProjectId)]?.error : null)
      ?? (removalProject ? operations[`remove:${removalProject.id}`]?.error : null) ?? operations.refresh?.error ?? null,
  };
}
