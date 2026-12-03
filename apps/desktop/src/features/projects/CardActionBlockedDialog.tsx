import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import type { Locale, Translation } from "../../i18n/locales";
import type { ChangeRuntimeBlocker } from "../../types/projection";
import { AcceptanceChecks } from "./AcceptanceChecks";
import { ExecutionUnreadyDialog } from "./ExecutionUnreadyDialog";
import type { CardActionBlock } from "./useCardPreparation";

const reasons: Record<Locale, Record<ChangeRuntimeBlocker, string>> = {
  "zh-CN": {
    inconsistentRuntime: "当前 Change 的运行状态不完整，无法继续该操作。",
    draftPreparationRecoveryRequired: "上次草稿准备尚未完成，需要先恢复。",
    acceptInProgress: "当前 Change 正在验收，请等待结果。",
    acceptRecoveryRequired: "上次验收需要先恢复。",
    attentionRequired: "当前 Change 有待人工处理的事项。",
    executionInProgress: "当前 Change 正在执行，请等待结果。",
    cleanupPending: "当前 Change 有尚未完成的清理。",
    workspaceRecoveryRequired: "当前工作区需要先恢复。",
    changeCommitPending: "当前 Change 有尚未完成的提交。",
  },
  "en-US": {
    inconsistentRuntime: "The Change has inconsistent execution state and cannot perform this action.",
    draftPreparationRecoveryRequired: "Recover the unfinished Draft preparation first.",
    acceptInProgress: "Acceptance is in progress for this Change. Wait for its result.",
    acceptRecoveryRequired: "Recover the previous acceptance first.",
    attentionRequired: "This Change has items awaiting human attention.",
    executionInProgress: "Execution is in progress for this Change. Wait for its result.",
    cleanupPending: "Cleanup is still pending for this Change.",
    workspaceRecoveryRequired: "Recover the current workspace first.",
    changeCommitPending: "This Change has an unfinished commit.",
  },
};

export function CardActionBlockedDialog({ block, t, locale, onClose, onOpenDefinition, onOpenSettings }: {
  block: CardActionBlock;
  t: Translation;
  locale: Locale;
  onClose: () => void;
  onOpenDefinition: () => void;
  onOpenSettings: () => void;
}) {
  const { change, operation, problem } = block;
  const title = {
    approveAndRun: t.startChange, stop: t.stopChange, resume: block.change.stage === "Draft" ? t.startChange : t.workRoundPlay, rework: t.reworkChange,
    accept: t.acceptChange, delete: change.stage === "Cancelled" ? t.removeChange : t.deleteChange,
  }[operation];
  if (problem.kind === "startup" && problem.report.checks.length) {
    return <ExecutionUnreadyDialog {...problem.report} t={t} actionTitle={title} changeTitle={change.title} onClose={onClose}
      onOpenDefinition={onOpenDefinition} onOpenSettings={onOpenSettings} />;
  }
  const retry = problem.kind === "failure" ? problem.retry : undefined;
  const copy = locale === "zh-CN"
    ? { unsupported: "不支持的内容格式", unavailable: "该操作当前不适用于此 Change。", missing: "无法读取当前 Change 的操作状态。" }
    : { unsupported: "Unsupported content format", unavailable: "This action is no longer available for this Change.", missing: "Could not read the current action state for this Change." };
  return <ProgressDialog title={title} context={change.title} busy={false} closeLabel={t.close} onClose={onClose}
    actions={retry && <ActionButton purpose="assist" onClick={retry}>{t.retry}</ActionButton>}>
    {problem.kind === "unsupported" && <p>{copy.unsupported}</p>}
    {problem.kind === "capability" && <p>{"reason" in problem.decision ? reasons[locale][problem.decision.reason] : copy.unavailable}</p>}
    {problem.kind === "failure" && (problem.reason == null ? <p>{copy.missing}</p> : <ErrorProjection error={problem.reason} locale={locale} fallback={t.unknownError} />)}
    {problem.kind === "startup" && (problem.report.failure ? <ErrorProjection error={problem.report.failure} locale={locale} fallback={t.unknownError} /> : <p>{t.executionUnreadyDescription}</p>)}
    {problem.kind === "accept" && <>
      <p>{problem.preflight.blockers.map(t.acceptPreflightBlocker).join(" · ") || t.acceptPreflightUnavailable}</p>
      <AcceptanceChecks checks={problem.preflight.checks} t={t} density="compact" expandable />
    </>}
  </ProgressDialog>;
}
