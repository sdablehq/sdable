import { AgentIntentPreview } from "../../components/agent/AgentIntentPreview";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { NewSessionIcon } from "../../components/ui/icons";
import { AcceptAction } from "./AcceptAction";
import type { AcceptTarget } from "./AcceptInteraction";
import type { Locale, Translation } from "../../i18n/locales";
import type { ChangeRuntimeSummary } from "../../types/projection";
import { capabilityIsAllowed, capabilityIsApplicable, type ChangeLifecycleOperation } from "./changeLifecycle";
import type { ReactNode } from "react";

type ChangeLifecycleActionsProps = {
  change: AcceptTarget;
  runtime: Pick<ChangeRuntimeSummary, "integrity" | "state" | "capabilities"> | null;
  t: Translation;
  locale?: Locale;
  draftRunnable: boolean;
  deleting?: boolean;
  creatingDraft?: boolean;
  onCreateDraft?: () => void;
  pendingOperation: ChangeLifecycleOperation | null;
  onDelete?: () => void;
  onStart: () => void;
  onRecoverStartup: () => void;
  onNewSession?: () => void;
  onRework?: () => void;
  acceptAction?: ReactNode;
  runningControls?: ReactNode;
};

export function ChangeLifecycleActions({
  change, runtime, t, locale = "zh-CN", draftRunnable, deleting = false, creatingDraft = false, onCreateDraft, pendingOperation,
  onDelete, onStart, onRecoverStartup, onNewSession, onRework, acceptAction, runningControls,
}: ChangeLifecycleActionsProps) {
  if (!runtime) return runningControls ?? null;
  const { capabilities, state } = runtime;
  if (state.stage === "done") return null;
  const busy = pendingOperation !== null;
  const removal = capabilityIsApplicable(capabilities.remove);
  const deleteAction = onDelete && (capabilityIsApplicable(capabilities.delete) || removal)
    ? <ActionButton purpose="remove" onClick={onDelete} busy={deleting || pendingOperation === "delete"} busyLabel={removal ? t.removingChange : t.deleting}
      disabled={creatingDraft || busy || !capabilityIsAllowed(removal ? capabilities.remove : capabilities.delete)}>{removal ? t.removeChange : t.deleteChange}</ActionButton>
    : null;

  if (state.stage === "cancelled") return <>
    {deleteAction && <div className="detail-workspace__delete-actions">{deleteAction}</div>}
    <div className="detail-workspace__primary-actions">
      {onCreateDraft && <ActionButton purpose="advance" onClick={onCreateDraft} busy={creatingDraft} busyLabel={t.creatingDraftFromCancelledPlan} disabled={busy || deleting}>
        {t.createDraftFromCancelledPlan}
      </ActionButton>}
    </div>
  </>;

  const recoveryLabel = locale === "zh-CN" ? "恢复启动" : "Recover startup";
  const starting = pendingOperation === "approveAndRun";
  const draftRecovery = state.stage === "draft" && state.activity === "recoverableStartup";
  const accept = state.stage === "ready" && capabilityIsApplicable(capabilities.accept) && (acceptAction ?? <AcceptAction target={change} t={t} label={state.acceptance.kind === "recoverable" ? t.recoverAccept : t.acceptChange} />);
  const stageActions = state.stage === "draft"
    ? capabilityIsApplicable(capabilities.approveAndRun) && (draftRecovery
      ? <ActionButton purpose="advance" onClick={onRecoverStartup} busy={starting} busyLabel={t.approvingAndRunning} disabled={busy || !capabilityIsAllowed(capabilities.approveAndRun)}>{recoveryLabel}</ActionButton>
      : <AgentIntentPreview trigger="approveAndRun"><ActionButton purpose="advance" onClick={onStart} busy={starting} busyLabel={t.approvingAndRunning} disabled={!capabilityIsAllowed(capabilities.approveAndRun) || !draftRunnable || busy} title={!draftRunnable ? t.draftStartNeedsPlan : undefined}>{t.startChange}</ActionButton></AgentIntentPreview>)
    : state.stage === "running" ? runningControls
    : <>{onRework && capabilityIsApplicable(capabilities.rework) && <AgentIntentPreview trigger="rerun"><ActionButton purpose="assist" onClick={onRework} busy={pendingOperation === "rework"} busyLabel={t.reworkingChange} disabled={!capabilityIsAllowed(capabilities.rework) || busy}>{t.reworkChange}</ActionButton></AgentIntentPreview>}{accept}</>;

  return <>
    {deleteAction && <div className="detail-workspace__delete-actions">{deleteAction}</div>}
    <div className="detail-workspace__primary-actions">
      {onNewSession && <IconButton purpose="entry" onClick={onNewSession} label={t.newSession}><NewSessionIcon size={15} aria-hidden="true" /></IconButton>}
      {stageActions}
    </div>
  </>;
}
