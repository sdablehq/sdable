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
  nodeSetup,
  error,
  t,
  onCancel,
  onConfirm,
}: {
  pendingPath: string | null;
  pendingRebindProjectId: string | null;
  registering: boolean;
  pendingIntakePlan: ProjectIntakePlan | null;
  nodeSetup?: { busy: boolean; error: unknown; discover: () => void; choose: () => void } | null;
  error: unknown;
  t: Translation;
  onCancel: () => void;
  onConfirm: (schema?: string) => void;
}) {
  const [pendingGovernanceMode, setPendingGovernanceMode] = useState("");
  const [pendingExternalSchema, setPendingExternalSchema] = useState("");
  if (!pendingPath) return null;
  if (registering) {
    return <ProgressDialog compact title={pendingRebindProjectId ? t.recoverProjectTitle : t.managementTitle}
      closeLabel={t.close} dismissible={false} busy status={t.registering} onClose={() => {}}>
      <code className="project-management-dialog__path">{pendingPath}</code>
    </ProgressDialog>;
  }
  const needsSchema = !pendingRebindProjectId && pendingIntakePlan?.openSpec !== "existing";
  const requiredNodeSetup = !pendingRebindProjectId && pendingIntakePlan ? nodeSetup : null;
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
          { kind: "git", state: pendingIntakePlan.git, label: pendingIntakePlan.git === "existing" ? t.gitExisting : t.projectIntakeAddGit },
          { kind: "openSpec", state: pendingIntakePlan.openSpec, label: pendingIntakePlan.openSpec === "existing" ? t.projectIntakeExistingPlanConfiguration : t.projectIntakeAddOpenSpec },
        ] as const).reduce<Array<{ state: "existing" | "willCreate"; items: Array<{ kind: string; state: "existing" | "willCreate"; label: string }> }>>((groups, item) => {
          const group = groups.find(candidate => candidate.state === item.state);
          if (group) group.items.push(item);
          else groups.push({ state: item.state, items: [item] });
          return groups;
        }, []).map(group => <section className="project-intake-group" data-state={group.state} role="group"
          aria-label={group.state === "existing" ? t.projectIntakeExisting : t.projectIntakeWillCreate} key={group.state}>
          <h3>{group.state === "existing" ? t.projectIntakeExisting : t.projectIntakeWillCreate}</h3>
          {group.items.map(({ kind, state, label }) => <div className="project-intake-effect" data-state={state} key={kind}><b aria-hidden="true">{state === "existing" ? "✓" : "+"}</b><span>{label}</span></div>)}
        </section>)}
        {pendingIntakePlan.openSpec !== "existing" && <label className="project-intake-schema">
          <span>{t.projectIntakeSchemaLabel}</span>
          <select value={pendingGovernanceMode} onChange={event => setPendingGovernanceMode(event.target.value)}>
            <option value="" disabled>{t.projectIntakeSchemaSelect}</option>
            <ProjectSchemaOptions t={t} />
          </select>
          {pendingGovernanceMode === "external" && <input value={pendingExternalSchema} onChange={event => setPendingExternalSchema(event.target.value)} placeholder={t.projectIntakeExternalSchemaPlaceholder} aria-label={t.projectIntakeExternalSchemaPlaceholder} />}
        </label>}
      </div>}
      {requiredNodeSetup && <section className="project-intake-group" aria-label={t.nodeRuntimeTitle}>
        <h3>{t.projectIntakeNodeRequired}</h3>
        <ActionGroup
          primary={<ActionButton purpose="entry" onClick={requiredNodeSetup.discover} disabled={requiredNodeSetup.busy}>{t.projectIntakeFindNode}</ActionButton>}
          secondary={<ActionButton purpose="assist" onClick={requiredNodeSetup.choose} disabled={requiredNodeSetup.busy}>{t.runtimeChoose}</ActionButton>} />
        <ErrorProjection error={requiredNodeSetup.error} fallback={t.unknownError} title={t.errorTitle} />
      </section>}
      <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />
      <ActionGroup className="confirmation-actions"
        secondary={<ActionButton purpose="assist" onClick={onCancel} disabled={registering}>{t.cancel}</ActionButton>}
        primary={<ActionButton purpose="advance" onClick={() => onConfirm(schema)}
          disabled={registering || Boolean(requiredNodeSetup) || (!pendingRebindProjectId && !pendingIntakePlan) || (needsSchema && !schema) || (pendingGovernanceMode === "external" && !pendingExternalSchema.trim())}>
          {registering ? t.registering : pendingRebindProjectId ? t.confirmRecoverProject : t.confirmAndManage}
        </ActionButton>}
      />
    </div>
  </Dialog>;
}
