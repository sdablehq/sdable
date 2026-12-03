import { useStore } from "zustand";
import { useStartupRuntime } from "../settings/useStartupRuntime";
import { initializeProjectOpenSpec, readProjectOpenSpecGovernance, uninstallProjectOpenSpec, revealProject, revealAttemptWorktree } from "../../lib/desktop";
import { runNodeRuntimeAction } from "../../state/application/nodeRuntime";
import { runProjectTask } from "../../state/project/projectOperations";
import type { ChangeSummary } from "../../types/change";
import type { Project } from "../../types/project";
import type { ProjectActionScope } from "./projectActionScope";
import { useProjectEditIdentity } from "./useProjectEditIdentity";
import { useProjectRegistry } from "./useProjectRegistry";
import { useProjectDraftEditors } from "./useProjectDraftEditors";
import { useProjectPrinciples } from "./useProjectPrinciples";
import { refreshProjectCatalog } from "./projectActionReads";

export function useProjectEntryProjectActions(scope: ProjectActionScope) {
  const { selectedProject, selectedChange, selectedAttempt, projectScope: target } = scope;
  const edits = useProjectEditIdentity(scope);
  const registry = useProjectRegistry(scope, edits);
  const drafts = useProjectDraftEditors(scope, edits);
  const principles = useProjectPrinciples(scope, edits);
  const tasks = useStore(target.store, data => data.operations.tasks);
  useStartupRuntime({ desktop: scope.desktop, runtimeRequestRevision: scope.runtimeRequestRevision, unknownError: scope.t.unknownError });

  async function nodeAction(kind: "refresh" | "select" | "choose", command: string | null = null) {
    scope.runtimeRequestRevision.current += 1;
    const matches = edits.capture("selection");
    try {
      const admitted = await runNodeRuntimeAction(kind, command, scope.t.unknownError);
      if (admitted && matches()) await scope.refreshExecutionReadiness();
    } catch {  }
  }
  async function initializeOpenSpec() {
    if (!selectedProject || target.store.getState().operations.tasks.initializeOpenSpec?.pending) return;
    try {
      await runProjectTask(target, "initializeOpenSpec", async () => {
        const selection = await readProjectOpenSpecGovernance(target.projectId);
        await initializeProjectOpenSpec(target.projectId, scope.locale, selection.schema);
      });
      await refreshProjectCatalog(target, "openSpec");
    } catch {  }
  }
  async function uninstallOpenSpec() {
    if (!selectedProject || target.store.getState().operations.tasks.uninstallOpenSpec?.pending) return;
    const matches = edits.capture("selection");
    try {
      await runProjectTask(target, "uninstallOpenSpec", () => uninstallProjectOpenSpec(target.projectId));
      if (matches()) scope.setConfirmingOpenSpecRemoval(false);
      await refreshProjectCatalog(target, "openSpec");
    } catch {  }
  }
  async function openProjectFolder() {
    if (!selectedProject?.available) return;
    try { await runProjectTask(target, "reveal", () => revealProject(target.projectId)); } catch {  }
  }
  async function openAttemptWorktree() {
    if (!selectedProject || !selectedAttempt) return;
    try { await runProjectTask(target, `revealWorktree:${selectedAttempt.id}`, () => revealAttemptWorktree(target.projectId, selectedAttempt.id)); } catch {  }
  }
  async function selectProject(project: Project) {
    if (project.id === selectedProject?.id) return;
    drafts.resetChangeEditor();
    scope.onProjectSelected(project);
  }
  async function reworkChangeFor(change: ChangeSummary) {
    if (!scope.continueReadyChange) throw new Error(scope.t.reviewReworkUnavailable);
    await scope.continueReadyChange(change);
  }
  return {
    ...registry, ...drafts, ...principles,
    initializeOpenSpec, uninstallOpenSpec, openProjectFolder, openAttemptWorktree, selectProject, reworkChangeFor,
    reworkSelectedChange: async () => { if (selectedChange) await reworkChangeFor(selectedChange); },
    refreshNodeRuntime: () => nodeAction("refresh"), changeNodeRuntime: (command: string | null) => nodeAction("select", command), pickNodeRuntime: () => nodeAction("choose"),
    initializingOpenSpec: tasks.initializeOpenSpec?.pending ?? false,
    uninstallingOpenSpec: tasks.uninstallOpenSpec?.pending ?? false,
    revealing: tasks.reveal?.pending ?? false,
    revealingWorktree: Boolean(selectedAttempt && tasks[`revealWorktree:${selectedAttempt.id}`]?.pending),
    projectActionError: [selectedChange ? `draft:${selectedChange.id}` : "create",
      `delete:${scope.changeDeleteConfirmation?.change.id}`, `principle:${scope.principleEditorKey}`,
      `draftFromPlan:${selectedChange?.id}`, `creationServices:${selectedChange?.id}`, `revealWorktree:${selectedAttempt?.id}`, "reveal",
      "initializeOpenSpec", "uninstallOpenSpec"]
      .map(key => tasks[key]?.error).find(Boolean) ?? null,
  };
}
export type ProjectEntryProjectActions = ReturnType<typeof useProjectEntryProjectActions>;
