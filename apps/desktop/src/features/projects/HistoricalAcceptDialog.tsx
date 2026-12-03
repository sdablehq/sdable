import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { locales, type Locale } from "../../i18n/locales";
import type { AcceptObservation } from "../../types/acceptObservation";
import { ExecutionProgress } from "../actions/ExecutionProgress";
import { AcceptanceProgressContent } from "./AcceptanceProgressContent";
import { AcceptRecoveryAction } from "./AcceptRecoveryAction";
import { useAcceptOperationObservation } from "./useAcceptOperationObservation";
import type { AcceptDialogTarget } from "./acceptancePresentation";

export function HistoricalAcceptDialog({ target, locale, onClose, onForceAccept }: {
  target: AcceptDialogTarget; locale: Locale; onClose: () => void;
  onForceAccept?: ((observation: AcceptObservation) => Promise<void>) | undefined;
}) {
  const { projectId, changeId } = target;
  const read = useAcceptOperationObservation(target);
  const retry = read.retry;
  const t = locales[locale];
  const receipt = read.value?.receipt;
  const receiptError = read.error ?? read.value?.receiptDiagnostic;
  const action = read.value?.actionExecution ?? receipt?.actionExecution;
  if (!action && receipt) return <ProgressDialog title={t.acceptChange} busy={false} closeLabel={t.close} dismissible onClose={onClose}>
    <AcceptanceProgressContent dialog execution={null} progress={receipt.progress} observation={receipt} locale={locale} t={t} />
  </ProgressDialog>;
  if (!action) return <ProgressDialog title={t.acceptChange} busy={read.loading} closeLabel={t.close} dismissible onClose={onClose}>
    {receiptError ? <><ErrorProjection error={receiptError} locale={locale} compact /><ActionButton purpose="assist" onClick={retry}>{t.retry}</ActionButton></> : <span role="status">{read.loading ? t.loading : (locale === "zh-CN" ? "未找到验收记录。" : "Acceptance record unavailable.")}</span>}
  </ProgressDialog>;
  const active = read.value?.active;
  const receiptForAction = receipt?.requestCommandId === action.sourceCommandId ? receipt : null;
  const execution = active && active.commandId === action.sourceCommandId && active.projectId === projectId && active.changeId === changeId && !receipt?.progress.done ? active : null;
  const completedElsewhere = Boolean(receipt?.progress.done) && action.status !== "completed";
  const continuedElsewhere = Boolean(receipt) && (!receiptForAction || Boolean(active && active.commandId !== action.sourceCommandId));
  const ownResultOnly = completedElsewhere || continuedElsewhere;
  const terminal = action.status === "completed" || action.status === "failed" || action.status === "cancelled";
  return <ProgressDialog title={t.actionExecutionTitle(action.kind)} busy={Boolean(execution)}
    {...(execution || terminal ? { startedAtMs: action.startedAtMs } : {})} finishedAtMs={terminal ? action.updatedAtMs : undefined}
    closeLabel={t.close} dismissible onClose={onClose}>
    {ownResultOnly ? <><ExecutionProgress execution={action} locale={locale} /><p role="status">{completedElsewhere ? (locale === "zh-CN" ? "当前验收已完成；原操作结果保持不变。" : "The current acceptance is complete; the original operation result remains unchanged.") : (locale === "zh-CN" ? "该验收已由后续恢复继续；原操作结果保持不变。" : "A later recovery continues this acceptance; the original operation result remains unchanged.")}</p></>
      : receiptForAction || execution ? <AcceptanceProgressContent dialog execution={execution} progress={receiptForAction?.progress ?? null} actionExecution={receiptForAction?.actionExecution ?? action} observation={receiptForAction ?? undefined} locale={locale} t={t} onRead={async () => retry()} onForce={onForceAccept} /> : <ExecutionProgress execution={action} locale={locale} />}
    {!receipt && !receiptError && <div role="status">{action.sourceCommandId ? (locale === "zh-CN" ? "尚未读取到原验收回执。" : "The original acceptance receipt is not available.") : (locale === "zh-CN" ? "原记录缺少请求身份，无法读取验收回执。" : "The original request identity is unavailable.")}{action.sourceCommandId && <ActionButton purpose="assist" onClick={retry}>{t.retry}</ActionButton>}</div>}
    <AcceptRecoveryAction projectId={projectId} changeId={changeId} executionId={action.id} t={t} observed={read} />
  </ProgressDialog>;
}
