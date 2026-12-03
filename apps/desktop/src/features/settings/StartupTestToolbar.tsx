import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import type { StartupTestView } from "../../types/runtime";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import "./StartupTest.scss";

type Props = { t: Translation; view: StartupTestView | null; running: boolean; busy: boolean; hasTargets: boolean; onTest: () => void; onDetails: () => void };
export function StartupTestNotice({ view, t }: { view: StartupTestView | null; t: Translation }) {
  return <>
    {view?.run && !view.configurationCurrent && <p className="startup-test__warning">{t.startupTestStale}</p>}
    {view?.configurationCurrent && view.run?.status === "passed" && view.warnings.map(warning => <p className="startup-test__warning" key={warning.serviceId}>{view.run?.nodes.find(node => node.service.id === warning.serviceId)?.service.name}: {t.startupTestWarning(warning.testedVersion, warning.currentVersion)}</p>)}
    {view?.blockedDiagnostic ? <ErrorProjection error={view.blockedDiagnostic} compact /> : view?.blockedReason && <ErrorProjection error={view.blockedReason} summary={t.startupTestBlocked} compact />}
  </>;
}
export function StartupTestToolbar({ t, view, running, busy, hasTargets, onTest, onDetails }: Props) {
  const run = view?.run;
  return <div className="startup-test__toolbar">
    <div className="startup-test__row">
      <strong>{t.startupTestLabel}</strong>
      <div className="startup-test__actions">
        {run ? <button type="button" className="startup-test__summary" data-status={run.status} onClick={onDetails} aria-label={t.workspaceTestDetails}>{run.status === "running" && !running ? t.workspaceTestUnsettled : t.workspaceTestStatus(run.status)}</button> : <span className="startup-test__summary">{t.startupTestNotRun}</span>}
        <ActionButton purpose="advance" disabled={busy || !hasTargets} onClick={running ? onDetails : onTest}>{t.startupTestLabel}</ActionButton>
      </div>
    </div>
    {!hasTargets && <p>{t.startupTestNoTargets}</p>}
    <StartupTestNotice view={view} t={t} />
  </div>;
}
