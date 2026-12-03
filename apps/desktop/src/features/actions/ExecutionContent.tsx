import type { ReactNode } from "react";
import type { ActionExecution } from "../../types/action";
import { locales, type Locale } from "../../i18n/locales";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { executionFailure } from "../../actions/executionFailure";
import { ExecutionSteps } from "./ExecutionSteps";
import { knownStepDuration } from "../../components/ui/ProgressElapsedTime";
import type { StatusListOrientation } from "../../components/ui/StatusList";
import "./ExecutionContent.scss";
import { gitMaterialChangeFromReceipt, isGitMaterialChange } from "../../lib/lifecycleResult";
import { GitMaterialChangeNotice } from "../../components/ui/GitMaterialChangeNotice";
import { isDependencyBlockedStep } from "./executionStepStatus";

const copy = {
  "zh-CN": { duration: "执行耗时", seconds: "秒", unknown: "未知" },
  "en-US": { duration: "Execution duration", seconds: "s", unknown: "unknown" },
} as const;

export function ExecutionContent({ execution, locale, orientation = "vertical", historicalObservation = false, details, groupParallel = true, showOutputs = true }: { showOutputs?: boolean; groupParallel?: boolean; details?: ReactNode; execution: ActionExecution; locale: Locale; orientation?: StatusListOrientation; historicalObservation?: boolean }) {
  const t = locales[locale]; const c = copy[locale];
  const failed = execution.steps.find(step => step.status === "failed" && !isDependencyBlockedStep(step) && !isGitMaterialChange(step.diagnostic));
  const materialChange = gitMaterialChangeFromReceipt(execution.resultSummary);
  const materialStep = execution.steps.some(step => isGitMaterialChange(step.diagnostic));
  const materialStepKey = materialChange && execution.resultSummary && typeof execution.resultSummary === "object"
    && "step" in execution.resultSummary ? execution.resultSummary.step : null;
  const matchingStep = !materialStep && execution.steps.some(step => step.key === materialStepKey);
  const blocker = execution.blocker ?? "actionExecution.failed";
  const blockerLabel = t.actionExecutionBlocker(blocker);
  const failureSummary = blockerLabel === blocker ? t.desktopCommandFailed : blockerLabel;
  const closePending = execution.status === "needsInput" && execution.resultReason === "accept.closePending";
  const terminal = execution.status === "completed" || execution.status === "failed" || execution.status === "cancelled";
  const duration = terminal ? knownStepDuration(execution.startedAtMs, execution.updatedAtMs) : null;
  return <div className="execution-content" data-execution-id={execution.id}>
    {!historicalObservation && execution.resultReason === "accept.checking" && <p role="status">{t.acceptChecking}</p>}
    {!historicalObservation && execution.resultReason === "accept.finalizing" && <p role="status">{t.acceptFinalizing}</p>}
    {closePending && <p role="status">{t.acceptClosePending}</p>}
    {materialChange && !materialStep && !matchingStep && <GitMaterialChangeNotice change={materialChange} locale={locale} />}
    {execution.steps.length === 0 && details}
    {execution.steps.length > 0 && <ExecutionSteps groupParallel={groupParallel} executionId={execution.id} steps={execution.steps} renderOutput={step => materialChange && matchingStep && step.key === materialStepKey
      ? <GitMaterialChangeNotice change={materialChange} locale={locale} /> : null} locale={locale} orientation={orientation} label={t.actionExecutionTitle(execution.kind)} needsInput={execution.status === "needsInput"} historicalObservation={historicalObservation} observedAtMs={execution.updatedAtMs} summarizedDiagnostic={failed?.diagnostic} output={details} />}
    {terminal && orientation === "vertical" && <p className="execution-content__duration">{c.duration}: {duration == null ? c.unknown : `${duration}${c.seconds}`}</p>}
    {(failed || execution.status === "failed" || (execution.blocker && !closePending)) && <ErrorProjection error={failed?.diagnostic ?? executionFailure(execution, failed?.detail ?? failureSummary)} locale={locale} fallback={failureSummary}
      {...(failed?.diagnostic == null ? { summary: failureSummary } : {})} />}
    {showOutputs && execution.outputs.length > 0 && <div className="execution-content__outputs"><strong>{t.actionExecutionOutputs}</strong><ul>{execution.outputs.map((output, index) => <li key={`${output.kind}:${index}`}>{t.actionExecutionOutputLabel(output.kind, output.label)}</li>)}</ul></div>}

  </div>;
}
