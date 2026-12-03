import { ActionButton } from "../../components/ui/ActionButton";
import type { ActionExecution } from "../../types/action";
import type { ChangeRuntimeView } from "../../types/projection";
import type { Translation } from "../../i18n/locales";
import { ERROR_CODES } from "../../lib/errorCatalog";
import { latestAcceptAction, type AcceptDialogTarget } from "./acceptancePresentation";
import type { AcceptPendingCommand } from "./acceptExecution";
import "./acceptance-summary.scss";

export function AcceptanceSummary({ runtime, actions, pending = [], t, onViewDetails }: {
  runtime: ChangeRuntimeView | null;
  actions: ActionExecution[];
  pending?: AcceptPendingCommand[];
  t: Translation;
  onViewDetails: (target: AcceptDialogTarget) => void;
}) {
  if (!runtime && pending.length === 0) return null;
  if (runtime && (runtime.state.stage === "done" || runtime.acceptProgress?.done)) return null;
  const execution = runtime?.acceptExecution ?? null;
  const progress = runtime?.acceptProgress ?? null;
  const source = progress ?? execution;
  if (!source && pending.length === 0) return null;
  const receiptCommand = progress?.commandId ?? execution?.commandId;
  const action = source ? latestAcceptAction(actions, source, receiptCommand) : undefined;
  const target = source && { projectId: source.projectId, changeId: source.changeId, commandId: execution?.commandId ?? progress?.commandId ?? source.commandId };
  const interrupted = action?.status === "cancelled" || action?.errorCode === ERROR_CODES.acceptExecutionStopped
    || action?.blocker === "actionExecution.interrupted";
  const activeNow = Boolean(execution);
  const recovered = !activeNow && action?.status === "completed";
  const status = activeNow ? (execution?.stopFailure ? "failed" : "running")
    : interrupted ? "incomplete"
    : !recovered && (action?.status === "failed" || progress?.failed) ? "failed" : "incomplete";
  return <section className="acceptance-summary" aria-label={t.acceptSummaryLabel}>
    {target && <div className="acceptance-summary__copy" role="status" aria-live="polite" aria-atomic="true">
      <span className="acceptance-summary__label">{t.acceptSummaryLabel}：</span>
      <strong className={`acceptance-summary__status acceptance-summary__status--${status}`}>{t.acceptSummaryState(status)}</strong>
      <ActionButton purpose="assist" type="button" className="acceptance-summary__action" aria-haspopup="dialog" onClick={() => onViewDetails(target)}>{t.acceptViewDetails}</ActionButton>
    </div>}
    {pending.map(command => <div className="acceptance-summary__copy" role="status" aria-live="polite" aria-atomic="true" key={command.commandId}>
      <span className="acceptance-summary__label">{t.acceptSummaryLabel}：</span>
      <strong className="acceptance-summary__status acceptance-summary__status--incomplete">{t.acceptSummaryState("incomplete")}</strong>
      <ActionButton purpose="assist" type="button" className="acceptance-summary__action" aria-haspopup="dialog" onClick={() => onViewDetails({ projectId: command.projectId, changeId: command.changeId, commandId: command.commandId })}>{t.acceptViewDetails}</ActionButton>
    </div>)}
  </section>;
}
