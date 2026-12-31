import { OperationDiagnostics } from "./OperationDiagnostics";
import { HostDiagnosticLog } from "./HostDiagnosticLog";
import type { Locale } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import type { Project } from "../../types/project";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { executionFailure } from "../../actions/executionFailure";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { AppResponseError, diagnosticIncident, diagnosticIncidentIdFromMessage, formatActionError, type ApplicationCommandError } from "../../lib/errors";

type DiagnosticsDialogProps = {
  open: boolean;
  onClose: () => void;
  locale: Locale;
  error: string | ApplicationCommandError | null;
  project: Project | null;
  executions: ActionExecution[];
  executionId?: string | null;
};

function codeFrom(message: string | null): number | null {
  const match = message?.match(/^\[(\d+)(?: · [^\]]+)?]/);
  return match ? Number(match[1]) : null;
}

export function DiagnosticsDialog({ open, onClose, locale, error, project, executions, executionId }: DiagnosticsDialogProps) {
  if (!open) return null;
  const incident = error instanceof AppResponseError ? error.diagnostic : diagnosticIncident(diagnosticIncidentIdFromMessage(typeof error === "string" ? error : null));
  const data = incident?.data && typeof incident.data === "object" ? incident.data as Record<string, unknown> : null;
  const boundExecutionId = executionId
    ?? (typeof data?.actionExecutionId === "string" ? data.actionExecutionId : null);
  const failed = boundExecutionId
    ? executions.find((execution) => execution.id === boundExecutionId) ?? null
    : null;
  const failedStep = failed?.steps.find((step) => step.status === "failed") ?? null;
  const incidentDetail = typeof data?.technicalDetail === "string"
    ? data.technicalDetail
    : null;
  const diagnostic = {
    incidentId: incident?.id ?? null,
    code: failed?.errorCode ?? incident?.code ?? codeFrom(typeof error === "string" ? error : null),
    phase: failedStep?.key ?? (failed ? `${failed.kind}.terminal` : "command.boundary"),
    actionExecutionId: boundExecutionId,
    projectId: project?.id ?? null,
    changeId: failed?.changeId ?? null,
    attemptId: failed?.attemptId ?? null,
    sessionId: failed?.sessionId ?? null,
    message: error ? formatActionError(error, "", locale) : null,
    errorData: failed?.resultSummary ?? incident?.data ?? null,
    occurredAtMs: failed?.updatedAtMs ?? incident?.occurredAtMs ?? Date.now(),
  };
  const copy = locale === "zh-CN"
    ? { title: "诊断详情", code: "错误码", phase: "阶段", context: "上下文", detail: "技术详情", close: "关闭" }
    : { title: "Diagnostic details", code: "Code", phase: "Phase", context: "Context", detail: "Technical detail", close: "Close" };

  return <Dialog className="diagnostics-dialog">
    <div className="confirmation-card diagnostics-card" role="dialog" aria-modal="true" aria-labelledby="diagnostics-title">
      <DialogCloseButton label={copy.close} onClick={onClose} />
      <h2 id="diagnostics-title">{copy.title}</h2>
      <DialogBody>
        <dl className="diagnostics-grid">
          <div><dt>{copy.code}</dt><dd><code>{diagnostic.code ?? "—"}</code></dd></div>
          <div><dt>{copy.phase}</dt><dd><code>{diagnostic.phase}</code></dd></div>
        </dl>
        <h3>{copy.context}</h3>
        <pre>{JSON.stringify({ incidentId: diagnostic.incidentId, actionExecutionId: diagnostic.actionExecutionId, projectId: diagnostic.projectId, changeId: diagnostic.changeId, attemptId: diagnostic.attemptId, sessionId: diagnostic.sessionId }, null, 2)}</pre>
        <h3>{copy.detail}</h3>
        <ErrorProjection error={failed ? executionFailure(failed, failedStep?.detail ?? failed.blocker ?? "—") : error ?? incidentDetail ?? "—"} locale={locale} />
        <OperationDiagnostics locale={locale} errorId={incident?.errorId ?? null} />
        <HostDiagnosticLog locale={locale} />
      </DialogBody>
    </div>
  </Dialog>;
}
