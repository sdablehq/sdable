import { projectReturnRisk, type ProjectReturnRisk } from "./projectReturnRisk";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ActionButton } from "../../components/ui/ActionButton";
import { useState } from "react";
import { Dialog } from "../../components/ui/Dialog";
import type { Project } from "../../types/project";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";

export function useProjectReturnConfirmation(model: ProjectEntryModel, selectedProject: Project | null, pendingOperations: boolean, onReturnProject?: (project: Project) => void) {
  const workspaceOwner = useWorkspaceOwner();
  const { t } = model.application;
  const [returnConfirmation, setReturnConfirmation] = useState<{ trigger: HTMLElement | null; risk: ProjectReturnRisk } | null>(null);

  function requestProjectReturn(trigger: HTMLElement | null) {
    if (!selectedProject || !onReturnProject) return;
    const state = workspaceOwner.read(selectedProject.id);
    const risk = projectReturnRisk({
      composerDrafts: state.composerDrafts,
      reviewerInputs: state.reviewerInputs,
      changeCreationDraft: state.changeCreationDraft,
      unsavedDrafts: { ...state.unsavedDrafts, previewNotes: state.previewSaveFailed },
      activeTurns: model.conversation.activeAgentTurns,
      hasLiveAgentSessions: model.project.hasLiveAgentSessions,
      pendingAccept: Object.keys(model.acceptance.pendingAcceptCommands).length > 0 || model.acceptance.acceptRecoveryPending,
      pendingOperations,
    });
    if (!risk.activeWork && !risk.unsavedInput) {
      onReturnProject(selectedProject);
      return;
    }
    setReturnConfirmation({ trigger, risk });
  }

  const projectReturnDialog = returnConfirmation && selectedProject && (
      <Dialog className="project-return-dialog">
        <div className="confirmation-card project-management-dialog__card" role="dialog" aria-modal="true" aria-labelledby="project-return-title">
          <h2 id="project-return-title">{t.projectReturnConfirmTitle}</h2>
          <strong>{selectedProject.name}</strong>
          <code className="project-management-dialog__path">{selectedProject.sourcePath}</code>
          <p className="project-management-dialog__description">{t.projectReturnImpact}</p>
          {returnConfirmation.risk.activeWork && <p role="status">{t.projectReturnActiveWork}</p>}
          {returnConfirmation.risk.unsavedInput && <p role="status">{t.projectReturnUnsavedInput}</p>}
          <ActionGroup className="confirmation-actions"
            secondary={<ActionButton autoFocus purpose="assist" onClick={() => {
              const trigger = returnConfirmation.trigger;
              setReturnConfirmation(null);
              if (trigger?.isConnected) trigger.focus({ preventScroll: true });
              else document.querySelector<HTMLElement>('[data-project-access-active="true"]')?.focus({ preventScroll: true });
            }}>{t.cancel}</ActionButton>}
            primary={<ActionButton purpose="manage" onClick={() => {
              const target = selectedProject;
              setReturnConfirmation(null);
              if (target) onReturnProject?.(target);
            }}>{t.backToProjects}</ActionButton>} />
        </div>
      </Dialog>
  );
  return { requestProjectReturn, projectReturnDialog };
}
