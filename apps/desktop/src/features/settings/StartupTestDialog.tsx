import { useState } from "react";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { Dialog } from "../../components/ui/Dialog";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { StartupTestView } from "../../types/runtime";
import { StartupTestNotice } from "./StartupTestToolbar";
import { StartupTestProgress } from "./StartupTestProgress";

type Props = {
  view: StartupTestView | null; running: boolean; cancelling: boolean; error: unknown; t: Translation;
  initialStep: "branch" | "execution"; targetRefs: string[]; targetRef: string;
  onStart: (target: string) => void; onClose: () => void; onCancel: () => void;
};
export function StartupTestDialog({ view, running, cancelling, error, t, initialStep, targetRefs, targetRef, onStart, onClose, onCancel }: Props) {
  const [step, setStep] = useState(initialStep);
  const [branch, setBranch] = useState(targetRef);
  const [previousId, setPreviousId] = useState<string | null>(null);
  const run = view?.run;
  const awaiting = previousId !== null && (!run || run.id === previousId);
  const displayed = awaiting ? null : run;
  if (step === "execution") return <ProgressDialog title={t.startupTestLabel} context={displayed?.targetRef ?? branch}
    {...(displayed && (running || displayed.finishedAtMs != null)
      ? { startedAtMs: displayed.startedAtMs, finishedAtMs: displayed.finishedAtMs ?? undefined } : {})}
    closeLabel={t.close} busy={running || awaiting} onClose={onClose}
    status={cancelling ? t.startupTestCancelling
      : displayed ? displayed.status === "running" && !running ? t.workspaceTestUnsettled : t.workspaceTestStatus(displayed.status)
        : t.workspaceTestWaiting}
    actions={running && <ActionButton purpose="destructive" busy={cancelling} disabled={!displayed} onClick={onCancel}>{t.cancel}</ActionButton>}>
    {displayed && <StartupTestProgress run={displayed} running={running} t={t} />}
    <StartupTestNotice view={awaiting ? null : view} t={t} />
    {(error || displayed?.diagnostic || displayed?.error) && <ErrorProjection error={error || displayed?.diagnostic || displayed?.error} summary={t.workspaceTestStatus("failed")} />}
  </ProgressDialog>;
  return <Dialog><section className="confirmation-card startup-test-dialog" role="dialog" aria-modal="true" aria-labelledby="startup-test-title">
    <header className="startup-test-dialog__header"><h2 id="startup-test-title">{t.startupTestLabel}</h2></header>
    <div className="startup-test-dialog__body">
      <label className="startup-test__branch">{t.servicePreparationBranch}<select autoFocus value={branch} onChange={event => setBranch(event.target.value)}>{[...new Set([targetRef, ...targetRefs])].map(ref => <option key={ref}>{ref}</option>)}</select></label>
      <p className="startup-test__hint">{t.startupTestBranchHint}</p>
      <StartupTestNotice view={view} t={t} />
    </div>
    <ActionGroup as="footer" className="startup-test-dialog__footer"
      secondary={<ActionButton purpose="assist" onClick={onClose}>{t.cancel}</ActionButton>}
      primary={<ActionButton purpose="advance" disabled={!branch || running || Boolean(view?.blockedReason)} onClick={() => { setPreviousId(run?.id ?? ""); setStep("execution"); onStart(branch); }}>{t.actionExecutionNext}</ActionButton>} />
  </section></Dialog>;
}
