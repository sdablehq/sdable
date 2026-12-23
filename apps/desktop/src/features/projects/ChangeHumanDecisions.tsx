import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "../../lib/desktopInvoke";
import { decideWorkRoundBlocker, type RuntimeWorkRoundBlocker } from "../../lib/workRoundBlockers";
import { subscribeProjectionSignals, ordinaryProjectionReadsPaused } from "../../actions/subscriptions";
import { createProjectionRead } from "../../state/projectionRead";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { BlockerCard } from "./WorkRoundBlockerCard";
import { observesWorkRound } from "./useWorkRoundProjection";
import { ChangeRevisionDecision } from "./ChangeRevisionDecision";
import type { Locale } from "../../i18n/locales";
import "./workRoundBlockerPanel.scss";

type Decision = { kind: "workRoundBlocker"; blocker: RuntimeWorkRoundBlocker }
  | { kind: "definitionRevision"; proposalRevision: number; planId?: string | null; versionId?: string | null; pending: boolean; turnStartedAtMs: number | null };
type Projection = { waiting: { workRoundBlocker: boolean; definitionRevision: number | null }; items: Decision[] };

const ignorePresentation = () => {};
export function ChangeHumanDecisions({ projectId, changeId, locale, target, onPresentation = ignorePresentation }: {
  projectId: string; changeId: string; locale: Locale; target?: { blockerId: string } | null;
  onPresentation?: (value: { visible: boolean; highlight: boolean }) => void;
}) {
  const [projection, setProjection] = useState<Projection | null>(null);
  const [error, setError] = useState<unknown>(null);
  const targetCard = useRef<HTMLElement>(null);
  const reader = useMemo(() => createProjectionRead(
    () => invoke<Projection>("get_change_human_decisions", { projectId, changeId }),
    value => { setProjection(value); setError(null); },
    cause => { if (!isNotAdmitted(cause)) setError(cause); },
    undefined, () => !ordinaryProjectionReadsPaused(), isNotAdmitted,
  ), [projectId, changeId]);
  useEffect(() => {
    const refresh = () => { void reader.refresh(); };
    const dispose = subscribeProjectionSignals(signal => {
      if (observesWorkRound(signal, projectId, changeId)) refresh();
    }, refresh, { workRoundHistory: true });
    return () => { dispose(); reader.supersede(); };
  }, [reader, projectId, changeId]);
  const visible = Boolean(projection?.items.length || error);
  const pending = Boolean(projection?.waiting.workRoundBlocker || projection?.waiting.definitionRevision != null);
  useLayoutEffect(() => { onPresentation({ visible, highlight: pending }); }, [onPresentation, visible, pending]);
  useLayoutEffect(() => () => onPresentation({ visible: false, highlight: false }), [onPresentation]);
  useEffect(() => {
    if (!target || !targetCard.current) return;
    const frame = requestAnimationFrame(() => { targetCard.current?.focus({ preventScroll: true }); targetCard.current?.scrollIntoView({ block: "nearest" }); });
    return () => cancelAnimationFrame(frame);
  }, [target, projection]);
  const retry = () => { void reader.refresh(); };
  const orderedItems = [...(projection?.items ?? [])].sort((left, right) => {
    const priority = (item: Decision) => item.kind === "workRoundBlocker" ? 0 : 1;
    const turnOf = (item: Decision) => item.kind === "definitionRevision" ? item.turnStartedAtMs : null;
    return priority(left) - priority(right) || (turnOf(right) ?? -1) - (turnOf(left) ?? -1);
  });
  return <div className="work-round-blockers">
    {error != null && <><ErrorProjection error={error} locale={locale} /><ActionButton purpose="assist" onClick={retry}>{locale === "zh-CN" ? "重试" : "Retry"}</ActionButton></>}
    <div className="work-round-blockers__items">{orderedItems.map(item => {
      if (item.kind === "workRoundBlocker") return <BlockerCard key={item.blocker.id} item={item.blocker} locale={locale} projectId={projectId}
        cardRef={target?.blockerId === item.blocker.id ? targetCard : undefined}
        save={async (command, decision) => { await decideWorkRoundBlocker(projectId, item.blocker, command, decision); await reader.refresh(); }} />;
      return <ChangeRevisionDecision key={`${changeId}:${item.planId ?? item.proposalRevision}`} projectId={projectId} changeId={changeId}
        revision={item.proposalRevision} planId={item.planId} versionId={item.versionId} turnStartedAtMs={item.turnStartedAtMs} pending={item.pending} locale={locale} />;
    })}</div>
  </div>;
}
