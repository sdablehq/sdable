import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { useEffect, useState } from "react";
import { getAttemptResourceMetrics } from "../../lib/desktop";
import { updateResourceHistory } from "./attemptResourceHistory";
import type { AttemptResourceMetrics } from "../../types/runtime";
import type { AttemptServiceBinding } from "../../types/runtime";
import type { Translation } from "../../i18n/locales";
import "./AttemptResources.scss";

const mib = (bytes: number) => `${(bytes / 1048576).toFixed(1)} MiB`;

function ResourceChart({ label, current, values, format }: { label: string; current: string; values: number[]; format: (value: number) => string }) {
  const ceiling = Math.max(1, ...values) * 1.12;
  const points = values.map((value, index) => ({ x: values.length === 1 ? 320 : index * 320 / (values.length - 1), y: 76 - value * 68 / ceiling }));
  const line = points.map((point, index) => `${index === 0 ? "M" : "L"}${point.x.toFixed(1)} ${point.y.toFixed(1)}`).join(" ");
  const area = points.length > 1 ? `${line} L320 76 L0 76 Z` : "";
  return <div className="attempt-resources__chart">
    <div className="attempt-resources__chart-heading"><strong>{label}</strong><span>{current}</span></div>
    <div className="attempt-resources__plot"><span className="attempt-resources__ceiling">{values.length ? format(ceiling) : "—"}</span>
      <svg viewBox="0 0 320 84" preserveAspectRatio="none" role="img" aria-label={`${label}: ${current}`}>
        <path className="attempt-resources__grid" d="M0 8H320 M0 42H320 M0 76H320" />
        {area && <path className="attempt-resources__area" d={area} />}
        {line && <path className="attempt-resources__line" d={line} />}
        {points[0] && points.length === 1 && <circle className="attempt-resources__point" cx={points[0].x} cy={points[0].y} r="3" />}
      </svg>
      <span className="attempt-resources__zero">0</span>
    </div>
  </div>;
}

export function AttemptResources({ projectId, attemptId, services, t }: { projectId: string; attemptId: string | null; services: AttemptServiceBinding[]; t: Translation }) {
  const [metrics, setMetrics] = useState<AttemptResourceMetrics | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [history, setHistory] = useState<AttemptResourceMetrics[]>([]);
  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout>;
    setMetrics(null); setHistory([]); setError(null);
    if (!attemptId) return () => { cancelled = true; };
    const sampleAttemptId = attemptId;
    async function sample() {
      try {
        const next = await getAttemptResourceMetrics(projectId, sampleAttemptId);
        if (cancelled) return;
        setMetrics(next); setError(null);
        setHistory((values) => updateResourceHistory(values, next));
      } catch (reason) { if (!cancelled) { setMetrics(null); setError(reason); } }
      finally { if (!cancelled) timer = setTimeout(() => void sample(), 2000); }
    }
    void sample();
    return () => { cancelled = true; clearTimeout(timer); };
  }, [projectId, attemptId]);
  const samples = metrics ? (history.length ? history : [metrics]) : [];
  const observedPeak = Math.max(0, ...samples.map((sample) => sample.processRssBytes));
  return <section className="attempt-resources" aria-label={t.environmentResources}>
    <header><strong>{t.environmentResources}</strong><div className="attempt-resources__services">{services.map((service) => <small key={service.serviceId} title={service.lastError ?? undefined}>{service.serviceId} · {t.previewStateLabel(service.state)}{(service.diagnostic || service.lastError) && <ErrorCopyButton error={service.diagnostic ?? service.lastError} />}</small>)}</div>{error != null && <span role="status">{t.environmentMetricsUnavailable}<ErrorCopyButton error={error} /></span>}</header>
      <div className="attempt-resources__charts">
        <ResourceChart label={t.environmentCpu} current={metrics && error == null ? `${metrics.cpuCores.toFixed(2)} ${t.environmentCores}` : "—"} values={samples.map((sample) => sample.cpuCores)} format={(value) => value.toFixed(1)} />
        <ResourceChart label={t.environmentRss} current={metrics && error == null ? mib(metrics.processRssBytes) : "—"} values={samples.map((sample) => sample.processRssBytes)} format={mib} />
      </div>
      {metrics && error == null && <><div className="attempt-resources__meta"><span>{t.environmentTrendWindow} · {samples.length} {t.environmentSamples}</span><span>{t.environmentPeak} {mib(observedPeak)}</span></div>
      <p>{t.environmentMetricsCoverage}</p>
      {metrics.diagnostics.length > 0 && <div className="attempt-resources__diagnostics" role="status"><span>{t.environmentMetricsPartial}</span>{metrics.diagnostics.map((diagnostic, index) => <ErrorCopyButton key={index} error={diagnostic} />)}</div>}
      <details className="attempt-resources__processes"><DisclosureSummary>{t.environmentProcessDetails} ({metrics.processes.length})</DisclosureSummary>
        <div className="attempt-resources__process-scroll" role="region" aria-label={t.environmentProcessDetails} tabIndex={0}>
          <table><thead><tr><th>{t.environmentProcessDetails}</th><th>{t.environmentCpu}</th><th>{t.environmentRss}</th></tr></thead><tbody>{metrics.processes.map((process) => <tr key={process.pid}><td>{process.name} · {process.pid}</td><td>{process.cpuCores.toFixed(2)}</td><td>{mib(process.rssBytes)}</td></tr>)}</tbody></table>
        </div>
      </details>
    </>}
  </section>;
}
