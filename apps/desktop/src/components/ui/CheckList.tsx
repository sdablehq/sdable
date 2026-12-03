import { useId, useState, type ReactNode } from "react";
import type { CheckItem, CheckReason } from "../../types/checks";
import type { Locale, Translation } from "../../i18n/locales";
import { errorLocale, errorPresentation } from "../../lib/errors";
import { ErrorProjection } from "./ErrorProjection";
import { StatusList, StatusListItem, type StatusListEntry, type StatusListOrientation } from "./StatusList";
import { SourceExplanation } from "./SourceExplanation";
import { DisclosureSummary } from "./Disclosure";
import "./CheckList.scss";

type CheckLabels = Pick<Translation, "statusCheckRunning" | "statusCheckPending" | "statusCheckPassed" | "statusCheckFailed" | "statusCheckBlocked" | "statusCheckNotApplicable" | "statusCheckExpected" | "statusCheckObserved" | "statusCheckDependencies" | "unknownError">;
type Props = {
  expandable?: boolean;
  checks: readonly CheckItem[];
  label: string;
  observationLabel?: ReactNode;
  t: CheckLabels;
  density?: "compact" | "comfortable";
  orientation?: StatusListOrientation;
  title?: (check: CheckItem) => ReactNode;
  reason?: (reason: CheckReason) => ReactNode;
  locale?: Locale | undefined;
};

export function CheckList({ checks, label, t, density = "comfortable", orientation = "vertical", title = check => check.title, reason = value => value.message, locale, observationLabel, expandable = false }: Props) {
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const id = useId();
  const expandableVertical = expandable && orientation === "vertical";
  const reasonDetail = (value: CheckReason, dependencies: readonly string[] = []) => {
    const message = reason(value);
    return <>
      <span>{message}</span>
      {message !== value.message && <SourceExplanation text={value.message} locale={errorLocale(locale)} />}
      {dependencies.length > 0 && <span className="check-list__dependencies">{t.statusCheckDependencies}: {dependencies.map((id, index) => {
        const dependency = checks.find(check => check.id === id);
        return <span key={id}>{index > 0 && " · "}{dependency ? title(dependency) : id}</span>;
      })}</span>}
      {(density === "comfortable" || expandableVertical) && value.details.map((detail, index) => {
        if (detail.kind === "paths") return <div key={index} className="check-list__data"><strong>{detail.label}</strong><ul>{detail.paths.map(path => <li key={path}><code>{path}</code></li>)}</ul></div>;
        if (detail.kind === "comparison") return <div key={index} className="check-list__data"><strong>{detail.label}</strong><dl><dt>{t.statusCheckExpected}</dt><dd><code>{detail.expected}</code></dd><dt>{t.statusCheckObserved}</dt><dd><code>{detail.actual}</code></dd></dl></div>;
        return null;
      })}
    </>;
  };
  const items = checks.map((check): StatusListEntry => {
      const state = check.state;
      const base = { id: check.id, title: title(check) };
      const isExpanded = expanded.has(check.id);
      const detailId = `${id}-${check.id}`;
      const expansion = expandableVertical ? {
        onSelect: () => setExpanded(previous => { const next = new Set(previous); if (next.has(check.id)) next.delete(check.id); else next.add(check.id); return next; }),
        expanded: isExpanded,
        controls: detailId,
      } : {};
      const detail = (content: ReactNode, summary: ReactNode) => expandableVertical
        ? <>{!isExpanded && <span>{summary}</span>}<div id={detailId} hidden={!isExpanded}>{content}</div></> : content;
      if (state.status === "running") return { ...base, status: "running", statusLabel: t.statusCheckRunning };
      if (state.status === "notRun") return { ...base, status: state.dependencies.length ? "dependency-blocked" : "pending", statusLabel: t.statusCheckPending, ...expansion, detail: detail(reasonDetail(state.reason, state.dependencies), reason(state.reason)) };
      const result = state.conclusion;
      if (result.kind === "passed") return { ...base, status: "success", statusLabel: t.statusCheckPassed };
      if (result.kind === "failed") {
        const summary = errorPresentation(result.error, t.unknownError, locale).summary;
        const diagnostic = <ErrorProjection error={result.error} fallback={t.unknownError} {...(locale ? { locale } : {})} announce={false} />;
        return { ...base, status: "failed", statusLabel: t.statusCheckFailed, ...expansion, detail: orientation === "horizontal"
          ? <details className="check-list__error"><DisclosureSummary>{summary}</DisclosureSummary>{diagnostic}</details>
          : detail(density === "compact" && !expandableVertical ? summary : diagnostic, summary) };
      }
      return { ...base, status: result.kind === "blocked" ? "blocked" : "not-applicable",
        statusLabel: result.kind === "blocked" ? t.statusCheckBlocked : t.statusCheckNotApplicable, ...expansion, detail: detail(reasonDetail(result.reason), reason(result.reason)) };
    });
  return <>
    {observationLabel && <p role="status">{observationLabel}</p>}
    {orientation === "horizontal"
      ? <StatusList variant="check" orientation="horizontal" density={density} label={label} items={items} />
      : <StatusList variant="check" density={density} label={label}>{items.map(({ id, ...item }) => <StatusListItem key={id} {...item} />)}</StatusList>}
  </>;
}
