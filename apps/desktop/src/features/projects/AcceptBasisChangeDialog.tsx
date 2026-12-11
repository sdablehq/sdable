import { AcceptanceChecks } from "./AcceptanceChecks";
import { AcceptFinalMessage } from "./AcceptFinalMessage";
import { useEffect, useId, useRef } from "react";
import { createPortal } from "react-dom";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { AcceptanceStopControl } from "./AcceptanceProgressContent";
import type { AcceptExecution } from "../../types/change";
import type { Translation } from "../../i18n/locales";
import "./changeReviewEditor.scss";
import type { AcceptChangeFlow, AcceptInteractionOwner } from "./AcceptInteraction";
import { shortCommit } from "../../lib/commitIdentity";

export function AcceptBasisChangeDialog({ flow, owner, t, execution }: {
  flow: AcceptChangeFlow; owner: AcceptInteractionOwner; t: Translation; execution: AcceptExecution | null;
}) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const trigger = document.activeElement;
    dialog.current?.showModal();
    return () => {
      dialog.current?.close();
      if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus({ preventScroll: true });
    };
  }, []);
  const preparation = flow.preparation;
  const destinationHead = preparation?.destinationHead ?? flow.preflight.destinationObservation?.head;
  const paths = preparation?.currentSpecPaths ?? flow.preflight.basisChanges?.currentSpecPaths ?? [];
  const clean = Boolean(preparation?.preparationId && !preparation.conflicts.length);
  return createPortal(<dialog ref={dialog} className="change-review-dialog" aria-labelledby={`${id}-title`}
    onCancel={event => { event.preventDefault(); owner.closeFlow(); }}>
    <header><h2 id={`${id}-title`}>{t.acceptChangesTitle}</h2><DialogCloseButton label={t.close} disabled={flow.accepting} onClick={owner.closeFlow} /></header>
    <p>{t.acceptChangesDescription}</p>
    <AcceptFinalMessage message={flow.preflight.finalCommitMessage} t={t} />
    <AcceptanceChecks checks={flow.preflight.checks} t={t} />
    <p><code>{preparation?.destinationRef ?? flow.preflight.destinationRef}</code>{destinationHead && <> · <code title={destinationHead}>{shortCommit(destinationHead)}</code></>}</p>
    {paths.length > 0 && <section className="change-review-dialog__items"><h3>{t.acceptChangesSpec}</h3><ul>{paths.map(path => <li key={path}><code>{path}</code></li>)}</ul></section>}
    {preparation && preparation.conflicts.length > 0 && <section className="change-review-dialog__items" role="status"><h3>{t.acceptGitConflicts}</h3><ul>{preparation.conflicts.map(path => <li key={path}><code>{path}</code></li>)}</ul></section>}
    {clean && <div role="status"><p>{t.acceptGitClean}</p><p>{t.acceptMergeLimitation}</p></div>}
    {flow.error != null && <ErrorProjection error={flow.error} fallback={t.unknownError} />}
    {!flow.canCheck && <p>{t.acceptPreparationInvalidated}</p>}
    {execution && <AcceptanceStopControl execution={execution} t={t} />}
    <ActionGroup as="footer" secondary={<>
      <ActionButton purpose="assist" disabled={flow.accepting} onClick={owner.closeFlow}>{t.cancel}</ActionButton>
      {owner.canReworkFlow() && <ActionButton purpose="assist" onClick={owner.reworkFlow}>{t.reworkChange}</ActionButton>}
    </>} primary={clean
      ? <ActionButton purpose="advance" busy={flow.accepting} disabled={flow.busy || !flow.canCheck} onClick={() => { void owner.confirmFlow(); }}>{t.acceptAnyway}</ActionButton>
      : <ActionButton purpose="assist" busy={flow.busy && !flow.accepting} busyLabel={t.acceptGitChecking} disabled={flow.busy || !flow.canCheck} onClick={() => { void owner.checkFlow(); }}>{t.acceptGitCheck}</ActionButton>} />
  </dialog>, document.body);
}
