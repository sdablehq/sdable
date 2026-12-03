import { useEffect, useState, type ReactNode } from "react";
import type { AcceptObservation } from "../../types/acceptObservation";
import type { AcceptPendingCommand } from "../projects/acceptExecution";
import { gitMaterialChangeFromReceipt, isGitMaterialChange } from "../../lib/lifecycleResult";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { AcceptExecution } from "../../types/change";
import { acceptReceiptCommand, findAcceptAction, type AcceptDialogTarget } from "../projects/acceptancePresentation";
import { acceptObservationInterrupted } from "../projects/acceptObservation";
import { AcceptanceProgressContent } from "../projects/AcceptanceProgressContent";
import type { ActionExecution } from "../../types/action";
import type { Locale } from "../../i18n/locales";
import { locales } from "../../i18n/locales";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { ActionButton } from "../../components/ui/ActionButton";
import { DefinitionOperationProgress } from "./DefinitionOperationProgress";
import { ExecutionProgress } from "./ExecutionProgress";
import { closeAction, isActionRequestObservation, readActionRequest, useActionPresentation } from "./actionPresentation";
import { useProjectScope } from "../../state/project/useProjectStore";
import { reportError } from "../../lib/errorReporting";
import { HistoricalAcceptDialog } from "../projects/HistoricalAcceptDialog";

type ActionExecutionDialogProps = {
  inspection?: AcceptDialogTarget | null;
  projectId?: string | null;
  onCloseInspection?: () => void;
  executions: ActionExecution[];
  locale: Locale;
  onOpenDiagnostics: (executionId: string) => void;
  acceptObservations?: AcceptObservation[];
  onForceAccept?: ((observation: AcceptObservation) => Promise<void>) | undefined;
  pendingAcceptCommands?: AcceptPendingCommand[];
  onRefreshAccept?: (command: AcceptPendingCommand) => Promise<void>;
  acceptRequestFor?: (receiptCommandId: string) => string | undefined;
  acceptExecutionFor?: (commandId: string) => AcceptExecution | null;
  renderAcceptRecovery?: (projectId: string, changeId: string, executionId: string | null, commandId: string) => ReactNode;
  onOpenChange?: (changeId: string) => void;
};

export function ActionExecutionDialog({ projectId, executions, locale, onOpenDiagnostics, acceptObservations = [], onForceAccept, pendingAcceptCommands = [], onRefreshAccept, acceptRequestFor, acceptExecutionFor, renderAcceptRecovery, inspection = null, onCloseInspection, onOpenChange }: ActionExecutionDialogProps) {
  const acceptResults = acceptObservations.map(view => view.progress);
  const presentation = useActionPresentation();
  const target = presentation && (projectId === undefined || presentation.projectId === projectId) ? presentation : null;
  const acceptTarget = inspection ?? (target?.operation === "accept" ? target : null);
  const acceptScope = useProjectScope(acceptTarget?.projectId ?? null);
  const acceptChangeId = acceptTarget?.changeId;
  useEffect(() => acceptChangeId ? acceptScope.retainChangeDemand(acceptChangeId) : undefined, [acceptScope, acceptChangeId]);
  const presentedCommand = target?.commandId ?? null;
  const rawExecution = inspection ? findAcceptAction(executions, inspection, acceptRequestFor?.(inspection.commandId)) : target ? executions.find(item => (item.presentation === "dialog" || target.definition?.kind === "save" || target.definition?.kind === "draftCreation") && isActionRequestObservation(target, item)) : undefined;
  const receiptCommandId = rawExecution && acceptReceiptCommand(rawExecution);
  const matchesScope = (item: { projectId: string; changeId: string }) => inspection ? item.projectId === inspection.projectId && item.changeId === inspection.changeId : !!target && item.projectId === target.projectId && item.changeId === target.changeId;
  const directReceipt = acceptResults.find(item => matchesScope(item) && (acceptRequestFor?.(item.commandId) ?? item.commandId) === presentedCommand);
  const commandId = rawExecution?.kind === "acceptChange" ? receiptCommandId : inspection?.commandId ?? directReceipt?.commandId ?? presentedCommand;
  const requestCommandId = inspection ? acceptRequestFor?.(inspection.commandId) ?? inspection.commandId : presentedCommand ?? rawExecution?.sourceCommandId ?? (commandId ? acceptRequestFor?.(commandId) ?? commandId : null);
  const pair = acceptObservations.find(view => matchesScope(view.progress) && view.requestCommandId === requestCommandId);
  const execution = pair ? pair.actionExecution ?? undefined
    : rawExecution?.kind === "acceptChange" && !gitMaterialChangeFromReceipt(rawExecution.resultSummary) ? undefined : rawExecution;
  const progress = pair?.progress ?? null;
  const uncertain = pendingAcceptCommands.find(command => command.commandId === requestCommandId && matchesScope(command));
  const observedActivity = requestCommandId ? acceptExecutionFor?.(requestCommandId) ?? null : null;
  const activity = !progress?.done && observedActivity && observedActivity.commandId === requestCommandId && matchesScope(observedActivity) && (!pair || observedActivity.projectId === pair.progress.projectId && observedActivity.changeId === pair.progress.changeId) ? observedActivity : null;
  const t = locales[locale];
  const close = () => {
    if (presentedCommand && target) closeAction(target.projectId, presentedCommand);
    if (inspection) onCloseInspection?.();
  };
  const acceptContent = <>{uncertain && <PendingAcceptResult command={uncertain} locale={locale} onRefresh={onRefreshAccept} />}<AcceptanceProgressContent dialog execution={activity} progress={progress} t={t} locale={locale} actionExecution={execution} observation={pair} onRead={pair ? () => onRefreshAccept?.({ projectId: pair.progress.projectId, changeId: pair.progress.changeId, commandId: pair.requestCommandId, diagnostic: null }) : undefined} onForce={onForceAccept} />
    {progress && !progress.done && !activity && (progress.failed || pair && acceptObservationInterrupted(pair) || pair?.closingState === "awaitingDecision" || pair?.closingState === "failed") && renderAcceptRecovery?.(progress.projectId, progress.changeId, execution?.id ?? null, pair?.requestCommandId ?? progress.commandId)}</>;
  if (!inspection && target?.definition) return <DefinitionOperationProgress key={JSON.stringify([target.projectId, target.commandId])} target={{ ...target, definition: target.definition }} execution={execution} locale={locale} onClose={close} onOpenChange={onOpenChange} />;
  if (inspection?.executionId) return <HistoricalAcceptDialog key={JSON.stringify([inspection.projectId, inspection.changeId, inspection.executionId])} target={inspection} locale={locale} onClose={close} onForceAccept={onForceAccept} />;
  if (execution) return <ExecutionProgressDialog execution={execution} locale={locale} onClose={close} onOpenDiagnostics={onOpenDiagnostics} acceptOwnerActive={execution.kind === "acceptChange" ? Boolean(activity && activity.projectId === execution.projectId && activity.changeId === execution.changeId && activity.commandId === execution.sourceCommandId) : undefined}>
    {execution.kind === "acceptChange" && (progress || activity) ? acceptContent : <ExecutionProgress execution={execution} locale={locale} />}
    {target && execution.status === "active" && (target.observationPending || target.unknown) &&
      <ActionButton purpose="assist" onClick={() => { void readActionRequest(target.projectId, target.commandId).catch(reportError); }}>{locale === "zh-CN" ? "读取结果" : "Read result"}</ActionButton>}
  </ExecutionProgressDialog>;
  if (!progress && uncertain) return <ProgressDialog title={t.acceptChange} busy={Boolean(activity)} closeLabel={t.close} dismissible onClose={close}><PendingAcceptResult command={uncertain} locale={locale} onRefresh={onRefreshAccept} /></ProgressDialog>;
  if (target?.unknown) return <ProgressDialog title={locale === "zh-CN" ? "操作结果未知" : "Operation result unknown"} busy closeLabel={t.close} dismissible onClose={close}>
    <p>{locale === "zh-CN" ? "请求结果尚未确认，可按原请求读取结果。" : "The request outcome is not confirmed. Read its result using the original request."}</p>
    <ErrorProjection error={target.readError} locale={locale} compact />
    <ActionButton purpose="assist" onClick={() => { void readActionRequest(target.projectId, target.commandId).catch(reportError); }}>{locale === "zh-CN" ? "读取结果" : "Read result"}</ActionButton>
  </ProgressDialog>;
  if (isGitMaterialChange(target?.readError)) return <ProgressDialog title={locale === "zh-CN" ? "材料已变化" : "Material changed"} busy={false} closeLabel={t.close} dismissible onClose={close}>
    <ErrorProjection error={target.readError} locale={locale} compact />
  </ProgressDialog>;
  if (target?.readError) return <ProgressDialog title={locale === "zh-CN" ? "读取操作记录失败" : "Failed to read the operation record"} busy closeLabel={t.close} dismissible onClose={close}>
    <p>{locale === "zh-CN" ? "已确认的请求保持不变；可按原请求重新读取对应操作记录。" : "The confirmed request is unchanged; read its operation record again using the original request."}</p>
    <ErrorProjection error={target.readError} locale={locale} compact />
    <ActionButton purpose="assist" onClick={() => { void readActionRequest(target.projectId, target.commandId).catch(reportError); }}>{locale === "zh-CN" ? "重试读取" : "Retry loading the result"}</ActionButton>
  </ProgressDialog>;
  if (target?.observationPending) return <ProgressDialog title={locale === "zh-CN" ? "读取操作进度" : "Loading operation progress"} busy closeLabel={t.close} dismissible onClose={close}>
    <p>{locale === "zh-CN" ? "命令已返回，正在等待对应的操作记录。" : "The command returned; its operation record is not yet available."}</p>
    <ErrorProjection error={target.readError} locale={locale} compact />
    <ActionButton purpose="assist" onClick={() => { void readActionRequest(target.projectId, target.commandId).catch(reportError); }}>{locale === "zh-CN" ? "读取结果" : "Read result"}</ActionButton>
  </ProgressDialog>;
  if (progress || activity) return <ProgressDialog title={t.acceptChange} busy={Boolean(activity)} closeLabel={t.close} dismissible onClose={close}>{acceptContent}</ProgressDialog>;
  if (target?.operation) {
    const title = target.operation === "integratePreview" ? t.actionExecutionTitle("integratePreview")
      : target.operation === "accept" ? t.acceptChange
      : target.operation === "rework" ? t.reworkChange
      : target.operation === "resume" ? t.actionExecutionTitle("resumeChange") : t.actionExecutionTitle("approveAndRun");
    return <ProgressDialog title={title} busy closeLabel={t.close} dismissible onClose={close}>
      <p role="status">{locale === "zh-CN" ? "已发出请求，正在等待操作状态。" : "Request sent. Waiting for operation status."}</p>
    </ProgressDialog>;
  }
  return null;
}

function PendingAcceptResult({ command, locale, onRefresh }: {
  command: AcceptPendingCommand; locale: Locale; onRefresh: ((command: AcceptPendingCommand) => Promise<void>) | undefined;
}) {
  const t = locales[locale];
  const [reading, setReading] = useState(false);
  return <section role="status"><h3>{t.acceptResultUnknown}</h3><p>{t.acceptResultUnknownDescription}</p>
    <ErrorProjection error={command.diagnostic} locale={locale} compact />
    {onRefresh && <ActionButton purpose="assist" busy={reading} onClick={() => {
      setReading(true); void onRefresh(command).finally(() => setReading(false));
    }}>{t.acceptReadResult}</ActionButton>}
  </section>;
}

export function ExecutionProgressDialog({ execution, locale, onClose, onOpenDiagnostics, children, acceptOwnerActive }: {
  children: ReactNode;
  acceptOwnerActive?: boolean | undefined;
  execution: ActionExecution;
  locale: Locale;
  onClose: () => void;
  onOpenDiagnostics?: (executionId: string) => void;
}) {
  const terminal = execution.status === "completed" || execution.status === "failed" || execution.status === "cancelled";
  const t = locales[locale];

  return <ProgressDialog title={t.actionExecutionTitle(execution.kind)} {...(terminal || acceptOwnerActive !== false ? { startedAtMs: execution.startedAtMs } : {})} {...(terminal ? { finishedAtMs: execution.updatedAtMs } : {})} {...(acceptOwnerActive !== undefined ? { busy: acceptOwnerActive } : {})} closeLabel={t.close} dismissible onClose={onClose}
    status={execution.status === "completed" ? (locale === "zh-CN" ? "已完成" : "Completed")
      : execution.status === "active" && acceptOwnerActive !== false ? (locale === "zh-CN" ? "进行中…" : "In progress…") : undefined}
    actions={terminal && execution.status === "failed" && onOpenDiagnostics ? <ActionButton purpose="assist" onClick={() => onOpenDiagnostics(execution.id)}>{t.details}</ActionButton> : null}>
    <div key={execution.id}>{children}</div>
  </ProgressDialog>;
}
