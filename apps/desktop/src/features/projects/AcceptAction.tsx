import { errorLocale } from "../../lib/errors";
import { ResourceSummary, ResourceRecovery } from "../settings/ProjectResources";
import { useEffect, useId, useRef, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { AcceptButton } from "./AcceptButton";
import { AcceptanceChecks } from "./AcceptanceChecks";
import { AcceptanceObservations } from "./AcceptanceObservations";
import { AcceptFinalMessage } from "./AcceptFinalMessage";
import { ActionButton } from "../../components/ui/ActionButton";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { useAcceptInteraction, type AcceptTarget } from "./AcceptInteraction";
import "./accept-action.scss";

export function AcceptAction({ target, t, label = t.acceptChange }: { target: AcceptTarget; t: Translation; label?: string }) {
  const id = useId();
  const trigger = useRef<HTMLSpanElement>(null);
  const returningFocus = useRef(false);
  const restoreKeyboardFocus = useRef(false);
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  const [pinned, setPinned] = useState(false);
  const owner = useAcceptInteraction();
  const { projectId, id: changeId, revision } = target;
  useEffect(() => owner.enter({ projectId, id: changeId, revision }), [owner.enter, projectId, changeId, revision]);
  const executing = owner.isExecuting(target);
  useEffect(() => { restoreKeyboardFocus.current = false; setOpen(false); setPinned(false); }, [projectId, changeId, revision, executing]);
  const summary = <ResourceSummary key={projectId + ":" + changeId + ":" + revision} projectId={projectId} changeId={changeId}
    revision={revision} locale={errorLocale()} executing={executing} />;
  if (executing) return <span className="accept-action">{summary}<AcceptButton t={t} label={label} executing /></span>;
  const decision = owner.decision(target);
  const facts = decision.preflight;
  const retry = decision.retry || decision.error != null || Boolean(facts?.checks.some(check => check.state.status === "settled" && check.state.conclusion.kind === "failed"));
  const close = (keyboard: boolean) => { restoreKeyboardFocus.current = keyboard; setOpen(false); setPinned(false); };
  return <span className="accept-action">
    {summary}
    <Popover.Root open={open} triggerId={id} modal={false} onOpenChange={(next, details) => {
      if (details.reason === "trigger-press") { details.cancel(); return; }
      if (!next && pinned && (details.reason === "trigger-hover" || details.reason === "focus-out")) { details.cancel(); return; }
      setOpen(next);
      if (!next) { restoreKeyboardFocus.current = details.reason === "escape-key"; setPinned(false); }
    }}>
      <Popover.Trigger id={id} nativeButton={false} openOnHover delay={200} closeDelay={150}
        render={<span ref={trigger} className="accept-action__trigger" tabIndex={0} role="button" aria-label={decision.reason ? `${t.acceptChecks}: ${decision.reason}` : t.acceptChecks}
          onFocus={() => { if (returningFocus.current) { returningFocus.current = false; return; } setOpen(true); }}
          onKeyDown={event => {
            if (event.target !== event.currentTarget) return;
            if (event.key === "Enter" || event.key === " ") { event.preventDefault(); setPinned(true); setOpen(true); }
          }}>
          <AcceptButton t={t} label={label} executing={false} checking={decision.checking} disabled={!decision.eligible}
            onClick={event => { event.stopPropagation(); void owner.accept(target).catch(() => undefined); }} />
        </span>} />
      <Popover.Portal {...popup}><Popover.Positioner side="top" sideOffset={7} positionMethod="fixed" collisionPadding={8} className="accept-action__positioner">
        <Popover.Popup className="accept-action__checks-popup" role="dialog" aria-label={t.acceptChecks} initialFocus={false} finalFocus={() => {
          if (!restoreKeyboardFocus.current) return false;
          returningFocus.current = document.activeElement !== trigger.current;
          return trigger.current;
        }}>
          <header><strong>{t.acceptChecks}</strong><ActionButton purpose="assist" aria-pressed={pinned} onClick={() => setPinned(true)}>{t.acceptPinChecks}</ActionButton><ActionButton purpose="assist" onClick={event => close(event.detail === 0)}>{t.close}</ActionButton></header>
          {decision.reason && <p>{decision.reason}</p>}
          {decision.historical && <p role="status">{t.acceptPreviousObservation}</p>}
          {!isGitMaterialChange(decision.error) && <ErrorProjection error={decision.error} fallback={t.unknownError} announce={false} />}
          {facts && <><AcceptFinalMessage message={facts.finalCommitMessage} t={t} /><AcceptanceChecks key={`${projectId}:${changeId}:${revision}`} checks={facts.checks} t={t} density="compact" expandable />
            <AcceptanceObservations key={"observations:" + projectId + ":" + changeId + ":" + revision} facts={facts} t={t} /></>}
          {(retry || decision.reason) && pinned && <>
            <ResourceRecovery projectId={projectId} locale={errorLocale()}/>
            <ResourceRecovery projectId={projectId} changeId={changeId} revision={revision} locale={errorLocale()}/>
          </>}
          {retry && <footer><ActionButton purpose="assist" busy={decision.checking} busyLabel={t.statusCheckRunning} onClick={() => { void owner.refresh(target).catch(() => undefined); }}>{t.retry}</ActionButton></footer>}
        </Popover.Popup>
      </Popover.Positioner></Popover.Portal>
    </Popover.Root>
    {isGitMaterialChange(decision.error) && <span>
      <ErrorProjection error={decision.error} />
      <ActionButton purpose="assist" disabled={decision.checking} onClick={() => void owner.refresh(target).catch(() => undefined)}>{t.retry}</ActionButton>
    </span>}
  </span>;
}
