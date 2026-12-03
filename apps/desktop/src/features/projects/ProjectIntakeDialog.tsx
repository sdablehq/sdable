import { ProjectSchemaOptions, selectedProjectSchema } from "./ProjectSchemaOptions";
import { useState } from "react";
import type { Translation } from "../../i18n/locales";
import type { ProjectIntakePlan } from "../../types/project";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";

export function ProjectIntakeDialog({
  pendingPath,
  pendingRebindProjectId,
  registering,
  pendingIntakePlan,
  error,
  t,
  onCancel,
  onConfirm,
}: {
  pendingPath: string | null;
  pendingRebindProjectId: string | null;
  registering: boolean;
  pendingIntakePlan: ProjectIntakePlan | null;
  error: unknown;
  t: Translation;
  onCancel: () => void;
  onConfirm: (schema?: string) => void;
}) {
  const [pendingGovernanceMode, setPendingGovernanceMode] = useState("");
  const [pendingExternalSchema, setPendingExternalSchema] = useState("");
  if (!pendingPath) return null;
  if (registering) {
    return <ProgressDialog title={pendingRebindProjectId ? t.recoverProjectTitle : t.managementTitle}
      closeLabel={t.close} dismissible={false} busy status={t.registering} onClose={() => {}}>
      <code className="project-management-dialog__path">{pendingPath}</code>
    </ProgressDialog>;
  }
  const needsSchema = !pendingRebindProjectId && pendingIntakePlan?.openSpec !== "existing";
  const schema = needsSchema ? selectedProjectSchema(pendingGovernanceMode, pendingExternalSchema) || undefined : undefined;
  return <Dialog className="project-entry-dialog">
    <div className="confirmation-card confirmation-card--project-entry project-management-dialog__card" role="dialog" aria-modal="true" aria-labelledby="management-title">
      <h2 id="management-title">{pendingRebindProjectId ? t.recoverProjectTitle : t.managementTitle}</h2>
      <code className="project-management-dialog__path">{pendingPath}</code>
      <p className="project-management-dialog__description">{pendingRebindProjectId ? t.recoverProjectDescription : t.managementDescription}</p>
      {!pendingRebindProjectId && pendingIntakePlan && <div className="project-intake-plan">
        {pendingIntakePlan.directoryState === "empty" && <div className="notice notice--info"><strong>{t.projectIntakeEmptyTitle}</strong><span>{t.projectIntakeEmptyDescription}</span></div>}
        {([
          { kind: "sdable", state: pendingIntakePlan.sdable, label: "/.sdable/" },
          { kind: "git", state: pendingIntakePlan.git, label: pendingIntakePlan.git === "existing" ? "Git" : t.projectIntakeAddGit },
          { kind: "openSpec", state: pendingIntakePlan.openSpec, label: pendingIntakePlan.openSpec === "existing" ? t.projectIntakeExistingPlanConfiguration : t.projectIntakeAddOpenSpec },
        ] as const).map(({ kind, state, label }) => <div className="project-intake-effect" data-state={state} key={kind}><b aria-hidden="true">{state === "existing" ? "✓" : "+"}</b><span>{label}</span></div>)}
        {pendingIntakePlan.openSpec !== "existing" && <label className="project-intake-schema">
          <span>{t.projectIntakeSchemaLabel}</span>
          <select value={pendingGovernanceMode} onChange={event => setPendingGovernanceMode(event.target.value)}>
            <option value="" disabled>{t.projectIntakeSchemaSelect}</option>
            <ProjectSchemaOptions t={t} />
          </select>
          {pendingGovernanceMode === "external" && <input value={pendingExternalSchema} onChange={event => setPendingExternalSchema(event.target.value)} placeholder={t.projectIntakeExternalSchemaPlaceholder} aria-label={t.projectIntakeExternalSchemaPlaceholder} />}
        </label>}
      </div>}
      <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />
      <ActionGroup className="confirmation-actions"
        secondary={<ActionButton purpose="assist" onClick={onCancel} disabled={registering}>{t.cancel}</ActionButton>}
        primary={<ActionButton purpose="advance" onClick={() => onConfirm(schema)} disabled={registering || (!pendingRebindProjectId && !pendingIntakePlan) || (needsSchema && !schema) || (pendingGovernanceMode === "external" && !pendingExternalSchema.trim())}>
          {registering ? t.registering : pendingRebindProjectId ? t.confirmRecoverProject : t.confirmAndManage}
        </ActionButton>}
      />
    </div>
  </Dialog>;
}
