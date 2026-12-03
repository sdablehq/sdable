import { errorIsReportable, sessionAccessInUse } from "../../lib/sessionAccessProjection";
import { DisclosureSummary } from "./Disclosure";
import { useMemo, type CSSProperties } from "react";
import type { Locale } from "../../i18n/locales";
import { isNotAdmitted, errorLocale, errorOccurrenceObservation, errorPresentation, type ErrorCauseProjection } from "../../lib/errors";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import { GitMaterialChangeNotice } from "./GitMaterialChangeNotice";
import { ErrorCopyButton } from "./ErrorCopyButton";
import { errorFeedback } from "./errorFeedback";
import "./ErrorProjection.scss";

type ErrorProjectionProps = {
  error: unknown;
  compact?: boolean;
  fallback?: string;
  title?: string;
  summary?: string;
  locale?: Locale;
  width?: CSSProperties["width"];
  maxHeight?: CSSProperties["maxHeight"];
  additionalDiagnostics?: readonly unknown[];
  announce?: boolean;
};

function fitCauseNodes(causes: readonly ErrorCauseProjection[], budget: { remaining: number; omitted: boolean }, omittedMessage: string): ErrorCauseProjection[] {
  const visible: ErrorCauseProjection[] = [];
  for (const cause of causes) {
    if (budget.remaining <= 0) {
      if (!budget.omitted) {
        budget.omitted = true;
        visible.push({ name: "Error", message: omittedMessage, code: null, errorId: null, stack: null, causes: [], handlingErrors: [] });
      }
      break;
    }
    budget.remaining -= 1;
    visible.push({ ...cause, causes: fitCauseNodes(cause.causes, budget, omittedMessage), handlingErrors: fitCauseNodes(cause.handlingErrors, budget, omittedMessage) });
  }
  return visible;
}

function Cause({ cause, rawLabel, causesLabel, handlingLabel }: { cause: ErrorCauseProjection; rawLabel: string; causesLabel: string; handlingLabel: string }) {
  return <details className="error-projection__cause">
    <DisclosureSummary><span>{cause.name}</span>{cause.message}</DisclosureSummary>
    <div className="error-projection__cause-body">
      {cause.code !== null && <code className="error-projection__cause-code">{String(cause.code)}</code>}
      {cause.errorId && <code className="error-projection__cause-id">{cause.errorId}</code>}
      {cause.stack && <pre>{cause.stack}</pre>}
      {cause.diagnosticData && <details className="error-projection__raw"><DisclosureSummary>{rawLabel}</DisclosureSummary><pre>{cause.diagnosticData}</pre></details>}
      {cause.causes.length > 0 && <section className="error-projection__tree"><h4>{causesLabel}</h4>{cause.causes.map((nested, index) => <Cause cause={nested} rawLabel={rawLabel} causesLabel={causesLabel} handlingLabel={handlingLabel} key={`${nested.name}-${nested.message}-${index}`} />)}</section>}
      {cause.handlingErrors.length > 0 && <section className="error-projection__tree"><h4>{handlingLabel}</h4>{cause.handlingErrors.map((nested, index) => <Cause cause={nested} rawLabel={rawLabel} causesLabel={causesLabel} handlingLabel={handlingLabel} key={`${nested.errorId}-${nested.name}-${nested.message}-${index}`} />)}</section>}
    </div>
  </details>;
}

export function ErrorProjection(props: ErrorProjectionProps) {
  if (isGitMaterialChange(props.error)) return <GitMaterialChangeNotice change={props.error} locale={props.locale} announce={props.announce} />;
  return <FailureProjection {...props} />;
}

function FailureProjection({ error, fallback, title, summary, locale, width, maxHeight, compact = false, additionalDiagnostics = [], announce = true }: ErrorProjectionProps) {
  const language = errorLocale(locale);
  const copy = language === "zh-CN"
    ? { title: "操作失败", fallback: "发生了未知错误", details: "查看详情", code: "错误码", incident: "本地诊断编号", source: "错误来源", occurrence: "源错误 ID", causes: "错误原因", handling: "处理失败", raw: "原始诊断 JSON", additional: "其他观察", omitted: "另有诊断超出界面显示上限" }
    : { title: "Action failed", fallback: "An unknown error occurred", details: "View details", code: "Code", incident: "Local diagnostic ID", source: "Error source", occurrence: "Source error ID", causes: "Causes", handling: "Handling failures", raw: "Raw diagnostic JSON", additional: "Additional observations", omitted: "Further diagnostics omitted from view" };
  const projection = useMemo(() => error === null || error === undefined || error === ""
    ? null : { ...errorPresentation(error, fallback ?? copy.fallback, language), additionalDiagnostics: additionalDiagnostics.map(value => errorOccurrenceObservation(value, language)) }, [error, fallback, copy.fallback, language, additionalDiagnostics]);
  if (!projection) return null;
  if (isNotAdmitted(error)) return <div className="notice notice--info" role={announce ? "status" : undefined}>{projection.summary}</div>;
  const inUse = sessionAccessInUse(error);
  const expectedBlock = inUse && !errorIsReportable(error);
  const accessTitle = language === "zh-CN" ? "会话被占用" : "Session in use";
  const accessSummary = language === "zh-CN" ? "Provider 报告此会话正被其他运行实例占用，本次访问未完成。" : "The Provider reported that another instance is using this session. This access did not complete.";
  const feedback = errorFeedback(projection, language, inUse);
  const zh = language === "zh-CN";
  const style = width !== undefined || maxHeight !== undefined ? { width, maxHeight } : undefined;
  const treeBudget = { remaining: 127, omitted: false };
  const visibleCauses = fitCauseNodes(projection.causes, treeBudget, copy.omitted);
  const visibleHandlingErrors = fitCauseNodes(projection.handlingErrors, treeBudget, copy.omitted);
  const visibleAdditionalDiagnostics = fitCauseNodes(projection.additionalDiagnostics, treeBudget, copy.omitted);

  return <section className={compact ? "error-projection error-projection--compact" : "error-projection"} role={announce ? expectedBlock ? "status" : "alert" : undefined} style={style}>
    <div className="error-projection__message">
      <div className="error-projection__heading"><strong>{title ?? (inUse ? accessTitle : copy.title)}</strong>
        {projection.code !== null && <code className="error-projection__code" aria-label={`${copy.code}: ${projection.code}`}>{projection.code}</code>}
      </div>
      <span className="error-projection__summary">{summary ?? (inUse ? accessSummary : projection.summary)}</span>
    </div>
    <ErrorCopyButton projection={projection} locale={language} compact />
    <details className="error-projection__details">
      <DisclosureSummary>
        <span className="error-projection__reported-state">{feedback.state}</span>
        <span className="error-projection__expand-label">{copy.details}</span>
        <span className="error-projection__collapse-label">{zh ? "收起详情" : "Hide details"}</span>
      </DisclosureSummary>
      <div className="error-projection__detail-body">
        <dl className="error-projection__facts">
          <div><dt>{zh ? "报告来源" : "Reported source"}</dt><dd>{feedback.source}</dd></div>
          <div><dt>{zh ? "报告时状态" : "Reported state"}</dt><dd>{feedback.state}</dd></div>
        </dl>
        <aside className="error-projection__guidance"><strong>{zh ? "你可以怎么做" : "What you can do"}</strong><p>{feedback.guidance}</p></aside>
        {projection.gitWriteWait && <dl>{projection.gitWriteWait.map(field => <div key={field.label}><dt>{field.label}</dt><dd>{field.value}</dd></div>)}</dl>}
        {(projection.code !== null || projection.incidentId || projection.errorId) && <dl>
          {projection.code !== null && <div><dt>{copy.code}</dt><dd><code>{projection.code}</code></dd></div>}
          {projection.incidentId && <div><dt>{copy.incident}</dt><dd><code>{projection.incidentId}</code></dd></div>}
          {projection.errorId && <div><dt>{copy.occurrence}</dt><dd><code>{projection.errorId}</code></dd></div>}
        </dl>}
        {projection.originalMessage && <pre>{projection.originalMessage}</pre>}
        {projection.technicalDetail && <pre>{projection.technicalDetail}</pre>}
        {projection.diagnosticData !== "null" && projection.diagnosticData && <details className="error-projection__raw"><DisclosureSummary>{copy.raw}</DisclosureSummary><pre>{projection.diagnosticData}</pre></details>}
        {visibleCauses.length > 0 && <section className="error-projection__tree"><h4>{copy.causes}</h4>{visibleCauses.map((cause, index) => <Cause cause={cause} rawLabel={copy.raw} causesLabel={copy.causes} handlingLabel={copy.handling} key={`${cause.name}-${cause.message}-${index}`} />)}</section>}
        {visibleHandlingErrors.length > 0 && <section className="error-projection__tree"><h4>{copy.handling}</h4>{visibleHandlingErrors.map((cause, index) => <Cause cause={cause} rawLabel={copy.raw} causesLabel={copy.causes} handlingLabel={copy.handling} key={`${cause.errorId}-${cause.name}-${cause.message}-${index}`} />)}</section>}
        {visibleAdditionalDiagnostics.length > 0 && <section className="error-projection__tree"><h4>{copy.additional}</h4>{visibleAdditionalDiagnostics.map((cause, index) => <Cause cause={cause} rawLabel={copy.raw} causesLabel={copy.causes} handlingLabel={copy.handling} key={`${cause.errorId}-${cause.name}-${cause.message}-${index}`} />)}</section>}
      </div>
    </details>
  </section>;
}
