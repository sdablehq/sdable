import { acceptClosingPhaseLabels, enumLabel } from "../../i18n/enumLabels";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import type { AcceptObservation } from "../../types/acceptObservation";
import { useState } from "react";
import type { AcceptExecution, AcceptProgress } from "../../types/change";
import type { Locale, Translation } from "../../i18n/locales";
import { stopAcceptChange } from "../../lib/desktop";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import type { ActionExecution } from "../../types/action";
import { ExecutionContent } from "../actions/ExecutionContent";
import { ExecutionSteps } from "../actions/ExecutionSteps";
import "../actions/ExecutionContent.scss";
import { isGitMaterialChange, gitMaterialChangeMessage } from "../../lib/lifecycleResult";
import { ErrorProjection } from "../../components/ui/ErrorProjection";

export function AcceptanceProgressContent({ execution, progress, t, actionExecution, locale = "zh-CN", observation, onRead, onForce, dialog = false }: {
  dialog?: boolean;
  execution: AcceptExecution | null; progress: AcceptProgress | null; t: Translation; actionExecution?: ActionExecution | undefined; locale?: Locale; observation?: AcceptObservation | undefined; onRead?: (() => Promise<void> | undefined) | undefined; onForce?: ((view: AcceptObservation) => Promise<void>) | undefined;
}) {
  const currentOwner = Boolean(execution && actionExecution?.sourceCommandId && execution.commandId === actionExecution.sourceCommandId && execution.projectId === actionExecution.projectId && execution.changeId === actionExecution.changeId);
  const currentReceiptOwner = Boolean(execution && progress && execution.projectId === progress.projectId && execution.changeId === progress.changeId &&
    (observation
      ? observation.requestCommandId === execution.commandId && observation.progress.projectId === progress.projectId && observation.progress.changeId === progress.changeId && observation.progress.commandId === progress.commandId
      : execution.commandId === progress.commandId));
  const receiptDiagnostic = progress?.failed ? progress.steps.find(item => item.state === "failed" && item.diagnostic != null)?.diagnostic : undefined;
  const materialChanged = isGitMaterialChange(receiptDiagnostic)
    || actionExecution?.steps.some(step => isGitMaterialChange(step.diagnostic)) === true;
  const integrated = progress?.steps.some(step => step.step === "fastForwardDestination" && step.state === "completed");
  const integrationUnconfirmed = progress?.steps.some(step => step.step === "fastForwardDestination"
    && (step.state === "active" || step.state === "failed" && !isGitMaterialChange(step.diagnostic)));
  const effectsComplete = Boolean(progress?.steps.length && progress.steps.every(item => item.state === "completed" || item.state === "skipped"));
  return <>
    {!dialog && <h3 className={progress?.done ? "acceptance-result--completed" : undefined}>{execution && progress?.failed ? t.acceptRunning : materialChanged ? (locale === "zh-CN" ? "验收材料已变化" : "Acceptance material changed") : progress?.failed ? t.acceptFailed : progress?.done ? t.acceptCompleted : effectsComplete && execution ? t.acceptFinalizing : execution && execution.step == null && !progress ? t.acceptChecking : execution ? t.acceptRunning : locale === "zh-CN" ? "验收历史观察" : "Acceptance historical observation"}</h3>}
    {materialChanged && !actionExecution?.steps.length && <ErrorProjection error={receiptDiagnostic} locale={locale} compact />}
    {materialChanged && integrated && <p role="status">{locale === "zh-CN" ? "目标分支已写入。已完成的步骤保留在下方。" : "The target branch was updated. Completed steps remain below."}</p>}
    {materialChanged && !integrated && integrationUnconfirmed && <p role="status">{locale === "zh-CN" ? "目标分支的写入效果待核对。" : "The effect on the target branch is unconfirmed."}</p>}
    {!dialog && progress && <AcceptSource progress={progress} locale={locale} />}
    {!dialog && execution?.step && <p role="status">{t.acceptStepLabel(execution.step)}</p>}
    {actionExecution?.steps.length ? <ExecutionContent execution={actionExecution} locale={locale} historicalObservation={!currentOwner} details={dialog && progress ? <AcceptSource progress={progress} locale={locale} /> : undefined} /> : progress && <>
      <ExecutionSteps executionId={`accept:${progress.projectId}:${progress.changeId}:${progress.commandId}`} locale={locale} label={t.acceptChange} historicalObservation={!currentReceiptOwner}
        renderOutput={step => { const item = progress.steps.find(item => item.step === step.key); return item?.diagnostic != null ? <ErrorProjection error={item.diagnostic} locale={locale} compact /> : null; }}
        steps={progress.steps.map(item => { const change = isGitMaterialChange(item.diagnostic);
          const detail = change ? gitMaterialChangeMessage(locale) : typeof item.error === "string" ? item.error : item.result;
          return { key: item.step, label: t.acceptStepLabel(item.step), status: change ? "skipped" : item.state, ...(detail ? { detail } : {}) }; })} />
      {progress.failed && (receiptDiagnostic != null && !isGitMaterialChange(receiptDiagnostic) || !materialChanged && progress.failure) && <ErrorProjection error={receiptDiagnostic ?? progress.failure} locale={locale} fallback={t.acceptFailed}
        {...(!receiptDiagnostic ? { summary: t.acceptFailed } : {})} compact />}
    </>}
    {observation && (observation.closingState === "awaitingDecision" || observation.closingState === "failed") && <AcceptClosingControls observation={observation} locale={locale} onRead={onRead} onForce={onForce} />}
    {execution && <AcceptanceStopControl execution={execution} t={t} />}
  </>;
}

function AcceptSource({progress, locale}: {progress: AcceptProgress; locale: Locale}) {
  const source = progress.presentedBasis?.executionSource;
  const zh = locale === "zh-CN";
  if (!source) return <p>{zh ? "验收授权来源：历史未知" : "Acceptance authorization: historically unknown"}</p>;
  if (source.kind === "human") return <p>{zh ? "验收授权来源：Human 明确验收" : "Acceptance authorization: explicit Human acceptance"}</p>;
  return <details><summary>{zh ? "验收授权来源：Human 委托执行" : "Acceptance authorization: Human delegation"}</summary><dl>
    <dt>{zh ? "授权" : "Authorization"}</dt><dd>{source.authorizationId}</dd><dt>{zh ? "范围" : "Policy"}</dt><dd>{source.policy}</dd>
    <dt>{zh ? "授权时间" : "Granted at"}</dt><dd>{new Date(source.grantedAtMs).toLocaleString(locale)}</dd>
    <dt>{zh ? "托管任务" : "Managed task"}</dt><dd>{source.taskId}</dd><dt>{zh ? "原请求" : "Original request"}</dt><dd>{source.operationId}</dd>
  </dl></details>;
}

export function AcceptanceStopControl({ execution, t }: { execution: AcceptExecution; t: Translation }) {
  return <ExecutionStopInteraction key={execution.executionId} execution={execution} t={t} />;
}

function ExecutionStopInteraction({ execution, t }: { execution: AcceptExecution; t: Translation }) {
  const [pending, setPending] = useState(false);
  const [requestError, setRequestError] = useState<unknown>(null);
  const failure = execution.stopFailure ?? requestError;
  async function stop() {
    if (pending) return;
    setPending(true); setRequestError(null);
    try { await stopAcceptChange(execution.projectId, execution.changeId, execution.executionId); }
    catch (reason) { setRequestError(reason); }
    finally { setPending(false); }
  }
  const waiting = pending || execution.stopping && failure == null;
  return <div>
    <ActionButton purpose="assist" busy={waiting} busyLabel={t.acceptStopping} onClick={() => void stop()}>{t.acceptStop}</ActionButton>
    <ErrorProjection error={failure} />
  </div>;
}


function AcceptClosingControls({ observation, locale, onRead, onForce }: {
  observation: AcceptObservation; locale: Locale; onRead: (() => Promise<void> | undefined) | undefined; onForce: ((view: AcceptObservation) => Promise<void>) | undefined;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const copy = locale === "zh-CN" ? { waiting: "资源关闭尚未确认", read: "继续等待", force: "强制关闭剩余资源", recover: "最新资源观察没有剩余项；仍需明确恢复原验收，完成记录、工作区清理和最终结算。", finish: "验收仍待明确恢复" } : { waiting: "Resource closure remains unconfirmed", read: "Continue waiting", force: "Force close remaining resources", recover: "The latest resource observation has no remaining items. Explicitly recover the original acceptance to finish records, workspace cleanup and settlement.", finish: "Acceptance still requires explicit recovery" };
  const remaining = observation.closingObservation?.remaining ?? [];
  const forceable = remaining.filter(item => item.phase !== "ownershipUnknown" && item.instanceId && item.observationId);
  async function run(operation: () => Promise<void> | undefined) {
    if (busy) return; setBusy(true); setError(null);
    try { await operation(); } catch (reason) { setError(reason); } finally { setBusy(false); }
  }
  return <section aria-label={copy.waiting}><p role="status">{remaining.length ? copy.waiting : copy.finish}</p>
    {remaining.length === 0 && <p>{copy.recover}</p>}
    {remaining.map(item => {
      const summary = enumLabel(acceptClosingPhaseLabels, item.phase, locale, copy.waiting);
      return <div key={`${item.sessionId}:${item.instanceId}:${item.observationId}`}>
        {item.diagnostic != null
          ? <ErrorProjection error={item.diagnostic} summary={summary} locale={locale} compact announce={false} />
          : <p>{summary}</p>}
        <SourceExplanation text={item.reason} locale={locale} />
      </div>;
    })}
    <ActionGroup secondary={onRead && <ActionButton purpose="assist" disabled={busy} onClick={() => void run(onRead)}>{copy.read}</ActionButton>}
      primary={onForce && forceable.length > 0 && <ActionButton purpose="destructive" disabled={busy} onClick={() => void run(() => onForce({ ...observation, closingObservation: { ...observation.closingObservation!, remaining: forceable } }))}>{copy.force}</ActionButton>} />
    <ErrorProjection error={error} locale={locale} />
  </section>;
}
