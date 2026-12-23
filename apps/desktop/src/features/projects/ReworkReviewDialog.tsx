import { useEffect, useMemo, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import type { Translation } from "../../i18n/locales";
import type { ChangeSummary } from "../../types/change";
import { ChangeReviewEditor } from "./ChangeReviewEditor";
import { readReworkReviewBasis, type ReworkReviewBasis } from "../../lib/changeOperationReads";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { isNotAdmitted } from "../../lib/errors";
import { createProjectionRead } from "../../state/projectionRead";

type Target = { change: ChangeSummary; scope: string };

export function useReworkReview(scope: string) {
  const [target, setTarget] = useState<Target | null>(null);
  const current = useRef({ scope, target });
  current.current = { scope, target };
  useEffect(() => { setTarget(value => value && value.scope !== scope ? null : value); }, [scope]);
  function open(change: ChangeSummary) {
    setTarget({ change, scope });
  }
  function close() { current.current.target = null; setTarget(null); }
  function isCurrent(value: Target) { return current.current.scope === value.scope && current.current.target === value; }
  return { target: target?.scope === scope ? target : null, open, close, isCurrent };
}

export function ReworkReviewDialog({ target, t, onClose, onRework }: {
  target: Target; t: Translation; onClose: () => void; onRework: (change: ChangeSummary) => Promise<void>;
}) {
  const { change: original } = target;
  const [observation, setObservation] = useState<{ target: Target; value: ReworkReviewBasis | null; error: unknown }>();
  const scene = useRef({ target, reviewable: false, closed: false });
  if (scene.current.target !== target) scene.current = { target, reviewable: false, closed: false };
  const reader = useMemo(() => createProjectionRead(
    () => readReworkReviewBasis(original.projectId, original.id),
    value => setObservation({ target, value, error: null }),
    error => setObservation(previous => ({ target, value: previous?.target === target ? previous.value : null, error })),
    undefined,
    () => !ordinaryProjectionReadsPaused(),
    isNotAdmitted,
  ), [target, original.projectId, original.id]);
  useEffect(() => {
    const stop = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.coordinatorOnly || signal.workflowControl
        || (signal.domain && signal.domain !== "change")
        || (signal.projectId && signal.projectId !== original.projectId)
        || (signal.resourceId && signal.resourceId !== original.id)) return;
      void reader.refresh();
    });
    const resume = subscribeReadAdmission(() => { void reader.resume(); });
    void reader.refresh();
    return () => { stop(); resume(); reader.supersede(); };
  }, [reader, original.projectId, original.id]);

  const read = observation?.target === target ? observation : null;
  const value = read?.value;
  const current = value?.projectId === original.projectId && value.changeId === original.id && value.revision >= original.revision
    ? value : null;
  const compatible = current?.stage === "Ready" && current.candidateBasis === original.candidateBasis;
  const change = compatible ? { ...original, stage: current.stage, revision: current.revision, requirementKeys: current.requirementKeys } : null;
  if (change) scene.current.reviewable = true;
  const closing = Boolean(current && scene.current.reviewable && current.stage !== "Ready");
  useEffect(() => {
    if (!closing || scene.current.closed) return;
    scene.current.closed = true;
    onClose();
  }, [closing, onClose]);
  if (closing) return null;
  if (!change) return <ProgressDialog title={t.reviewDraftTitle} busy={!read} closeLabel={t.close} onClose={onClose}>
    {read?.error ? <ErrorProjection error={read.error} compact /> : read ? <p>{t.reviewReworkUnavailable}</p> : <span role="status">{t.loading}</span>}
    {read && <ActionButton purpose="assist" onClick={() => void reader.refresh()}>{t.retry}</ActionButton>}
  </ProgressDialog>;
  return <ChangeReviewEditor basis={current ?? undefined} change={change} t={t} onRework={onRework} dialogOpen onCloseDialog={onClose} renderRequirement={() => null} dialogOnly />;
}
