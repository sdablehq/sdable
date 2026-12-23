import { errorIsReportable } from "./sessionAccessProjection.ts";
import { isGitMaterialChange, isNotAdmitted } from "./lifecycleResult.ts";
import type { Locale } from "../i18n/locales";
import { failureNeedsError, type FailureSeverity } from "./failureSeverity.ts";
import { AppResponseError, errorLocale, errorPresentation, toAppResponseError } from "./errors.ts";
export { errorLocale } from "./errors.ts";

export function isAgentConnectionFailure(data: unknown) {
  if (!data || typeof data !== "object" || !("context" in data)) return false;
  if ("handlingErrors" in data && Array.isArray(data.handlingErrors) && data.handlingErrors.length > 0) return false;
  const context = data.context;
  if (!context || typeof context !== "object" || !("agentConnectionStage" in context)) return false;
  const stage = context.agentConnectionStage;
  return stage === "runtime" || stage === "authentication" || stage === "component" || stage === "protocol";
}

export type ErrorReportOptions = {
  title?: string;
  locale?: Locale;
  fallback?: string;
  severity?: FailureSeverity;
  observationKey?: string;
};
export type ErrorReport = {
  id: string;
  error: unknown;
  additionalDiagnostics: unknown[];
  title: string;
  locale: Locale;
  fallback: string;
  dismissed: boolean;
  severity: FailureSeverity;
};
type Entry = { report: ErrorReport; observations: Set<string> };

function notificationTitle(severity: FailureSeverity, locale: Locale): string {
  if (severity === "warning") return locale === "zh-CN" ? "警告" : "Warning";
  return locale === "zh-CN" ? "发生错误" : "Error";
}

export class ErrorReporter {
  private sequence = 0;
  private readonly entries = new Map<string, Entry>();
  private readonly sources = new Map<string, Entry>();
  private readonly observations = new Map<string, Entry>();
  private readonly objects = new WeakMap<object, Entry>();
  private readonly listeners = new Set<(report: ErrorReport) => void>();

  private relatedObject(error: unknown): Entry | undefined {
    const seen = new Set<object>();
    while (error && typeof error === "object" && !seen.has(error)) {
      const entry = this.objects.get(error);
      if (entry) return entry;
      seen.add(error);
      error = error instanceof Error ? error.cause : undefined;
    }
    return undefined;
  }

  private deliver(listener: (report: ErrorReport) => void, report: ErrorReport) {
    try { listener(report); }
    catch (failure) { console.error("Error presentation failed", failure, report.error); }
  }

  private publish(report: ErrorReport) {
    for (const listener of this.listeners) this.deliver(listener, report);
  }

  report(error: unknown, options: ErrorReportOptions = {}): string | null {
    if (isNotAdmitted(error) || isGitMaterialChange(error)) return null;
    if (error === null || error === undefined || error === "") return null;
    const locale = options.locale ?? errorLocale();
    const fallback = options.fallback ?? (locale === "zh-CN" ? "发生了未知错误" : "An unknown error occurred");
    const original = typeof error === "string" || error instanceof AppResponseError ? error : toAppResponseError(error, fallback);
    if (!errorIsReportable(original)) return null;
    const { incidentId: _localId, technicalDetail: _renderedDetail, ...projection } = errorPresentation(original, fallback, locale);
    const entry = projection.errorId ? this.sources.get(projection.errorId)
      : options.observationKey ? this.observations.get(options.observationKey) : this.relatedObject(error);
    const requestedSeverity = failureNeedsError(projection.scenario, projection.handlingErrors.length > 0) ? "error" : options.severity;
    const severity = entry?.report.severity === "error" ? "error" : requestedSeverity ?? entry?.report.severity ?? "error";
    const signature = JSON.stringify({ ...projection, sourceMessage: original instanceof Error ? original.message : original });
    if (entry) {
      if (error && typeof error === "object") this.objects.set(error, entry);
      if (original && typeof original === "object") this.objects.set(original, entry);
      const newObservation = !entry.observations.has(signature);
      if (newObservation || severity !== entry.report.severity) {
        entry.observations.add(signature);
        const title = severity !== entry.report.severity && entry.report.title === notificationTitle(entry.report.severity, entry.report.locale)
          ? notificationTitle(severity, entry.report.locale) : entry.report.title;
        entry.report = { ...entry.report, severity, title,
          additionalDiagnostics: newObservation ? [...entry.report.additionalDiagnostics, original] : entry.report.additionalDiagnostics };
        this.publish(entry.report);
      }
      return entry.report.id;
    }
    const report: ErrorReport = {
      id: `error-notification-${++this.sequence}`,
      error: original,
      additionalDiagnostics: [],
      title: options.title ?? notificationTitle(severity, locale),
      locale, fallback, severity, dismissed: false,
    };
    const next = { report, observations: new Set([signature]) };
    this.entries.set(report.id, next);
    if (projection.errorId) this.sources.set(projection.errorId, next);
    else if (options.observationKey) this.observations.set(options.observationKey, next);
    if (error && typeof error === "object") this.objects.set(error, next);
    if (original && typeof original === "object") this.objects.set(original, next);
    this.publish(report);
    return report.id;
  }

  dismiss(id: string | null) {
    const entry = id ? this.entries.get(id) : undefined;
    if (!entry || entry.report.dismissed) return;
    entry.report = { ...entry.report, dismissed: true };
    this.publish(entry.report);
  }

  subscribe(listener: (report: ErrorReport) => void): () => void {
    this.listeners.add(listener);
    for (const { report } of this.entries.values()) if (!report.dismissed) this.deliver(listener, report);
    return () => { this.listeners.delete(listener); };
  }
}

export const errorReporter = new ErrorReporter();
export const reportError = (error: unknown, options?: ErrorReportOptions) => errorReporter.report(error, options);
export const dismissError = (id: string | null) => errorReporter.dismiss(id);

export async function reportedOperation<T>(operation: () => T | Promise<T>, options?: ErrorReportOptions): Promise<T> {
  try { return await operation(); }
  catch (error) { reportError(error, options); throw error; }
}
