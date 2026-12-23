import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { ChangeDeleteConfirmation } from "./projectActionScope";
import type { CleanupProgress } from "../../types/cleanup";
import { changeDeletionCopy } from "./changeDeletionCopy";
import { deletionProgressCopy, deletionSteps } from "./changeDeletionProgress";
import { ProgressSteps } from "../../components/ui/ProgressSteps";

export function ChangeDeletionDialog({ state, progress, t, english, onClose, onConfirm }: {
  state: ChangeDeleteConfirmation;
  progress?: CleanupProgress | null | undefined;
  t: Translation;
  english: boolean;
  onClose: () => void;
  onConfirm: () => void;
}) {
  const { status, cleanupStatusUnknown } = state;
  const remainingWorkspaceFailure = state.remainingWorkspaceFailure || progress?.workspaceCleanup?.remainingFailure;
  const copy = changeDeletionCopy(t, state.originalCleanup ? state.originalCleanup.kind === "remove" : state.change.stage === "Cancelled");
  const stepsCopy = deletionProgressCopy(english);
  if (status === "failed" && state.change.stage === "Done") return <ProgressDialog compact
    title={copy.deleteChangeTitle} closeLabel={t.close} busy={false} onClose={onClose}>
    <p>{english ? "Acceptance completed before cleanup. The delivered Change has been kept." : "验收已完成，已保留交付记录。"}</p>
  </ProgressDialog>;
  if (status === "confirming") return <Dialog className="draft-delete-dialog">
    <div className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="change-delete-title">
      <h2 id="change-delete-title">{copy.deleteChangeTitle}</h2>
      <p className="muted">{copy.deleteChangeDescription}</p>
      {state.impact?.completes && <p className="muted">{english
        ? `Deleting this Change also removes it from “${state.impact.title}” and completes that initiative.`
        : `删除该 Change 将同时解除「${state.impact.title}」的成员关系并使专项完成。`}</p>}
      {state.error != null && <ErrorProjection error={state.error} fallback={t.unknownError} />}
      <ActionGroup className="confirmation-actions"
        secondary={<ActionButton purpose="assist" onClick={onClose}>{t.cancel}</ActionButton>}
        primary={<ActionButton purpose="destructive" onClick={onConfirm}>{copy.confirmDeleteChange}</ActionButton>} />
    </div>
  </Dialog>;
  const cleanupNotice = cleanupStatusUnknown ? (english ? "Deleted · cleanup status unavailable" : "已删除，回收状态未确认")
    : remainingWorkspaceFailure ? (english ? "Deleted · cleanup pending" : "已删除，仍有资源待回收") : undefined;
  return <ProgressDialog compact title={copy.deleteChangeTitle} closeLabel={t.close}
    busy={status === "deleting"} onClose={onClose}
    status={status === "deleted" ? cleanupNotice : status === "deleting" ? (english ? "In progress…" : "进行中…") : undefined}
    actions={(status === "failed" || remainingWorkspaceFailure || cleanupStatusUnknown) && state.change.stage !== "Done" &&
      <ActionButton purpose="destructive" onClick={onConfirm}>{t.retry}</ActionButton>}>
      <ProgressSteps label={copy.deleting} locale={english ? "en-US" : "zh-CN"}
        identity={`cleanup:${state.change.id}:${progress?.expectedRevision ?? state.change.revision}:${progress?.kind ?? "delete"}`}
        items={deletionSteps(progress, status, Boolean(remainingWorkspaceFailure), cleanupStatusUnknown).map(({ step, status: stepStatus, dependsOn }) => ({
          id: step, title: stepsCopy[step], status: stepStatus === "active" ? "running" : stepStatus === "completed" ? "success" : stepStatus,
          statusLabel: stepsCopy[stepStatus], dependsOn, relations: "known",
          ...(stepStatus === "failed" && (remainingWorkspaceFailure || progress?.failure) ? { detail: <ErrorProjection error={remainingWorkspaceFailure || progress?.failure} locale={english ? "en-US" : "zh-CN"} summary={copy.deleteChangeFailedTitle} compact /> } : {}),
        }))} />
      {status === "failed" && <ErrorProjection locale={english ? "en-US" : "zh-CN"} error={state.error} fallback={t.unknownError} title={copy.deleteChangeFailedTitle} />}
  </ProgressDialog>;
}
