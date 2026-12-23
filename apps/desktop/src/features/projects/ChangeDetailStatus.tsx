import { DisclosureSummary } from "../../components/ui/Disclosure";
import { useEffect, useState } from "react";
import type { Change } from "../../types/change";
import type { ChangeReadProjection, ChangeRuntimeView } from "../../types/projection";
import type { Locale } from "../../i18n/locales";
import type { ChangeDetailTabId } from "./changeDetailPresentation";
import { changeDetailStatus, changeDetailTerminal, DETAIL_STATUS_HOLD_MS, terminalCopy } from "./changeDetailStatusPresentation";
import { useOptionalWorkRoundControl } from "./WorkRoundControlContext";
import "./ChangeDetailStatus.scss";

type Props = {
  change: Change; runtime?: ChangeRuntimeView | null; locale: Locale;
  onNavigate?: (tab: ChangeDetailTabId) => void;
  proof?: ChangeReadProjection | null;
};

export function ChangeDetailStatus(props: Props) {
  return <ObservedChangeDetailStatus key={props.change.id} {...props} />;
}

function ObservedChangeDetailStatus({ change, runtime, locale, onNavigate, proof }: Props) {
  const round = useOptionalWorkRoundControl();
  const roundAwaitingHuman = round?.awaitingHuman;
  const working = round?.working ?? (runtime?.state.stage === "running" && runtime.state.activity.kind === "executing");
  const current = changeDetailStatus(change, runtime, locale, roundAwaitingHuman, proof);
  const signature = JSON.stringify([runtime?.state, runtime?.integrity.status, roundAwaitingHuman, working, Boolean(change.definitionRevision?.proposal && !change.definitionRevision.approved)]);
  const [observed, setObserved] = useState({ signature, runtime, working, terminal: null as { key: keyof typeof terminalCopy } | null });
  if (observed.signature !== signature) {
    const key = current ? null : changeDetailTerminal(observed.runtime, runtime, observed.working, working);
    setObserved({ signature, runtime, working, terminal: key ? { key } : null });
  }
  const terminal = observed.terminal;
  useEffect(() => {
    if (!terminal) return;
    const timer = window.setTimeout(() => setObserved((value) => value.terminal === terminal ? { ...value, terminal: null } : value), DETAIL_STATUS_HOLD_MS);
    return () => window.clearTimeout(timer);
  }, [terminal]);

  const status = current ?? (terminal ? { text: terminalCopy[terminal.key][locale === "zh-CN" ? 0 : 1], proof: "", reason: null, attention: false, tab: null } : null);
  if (!status) return null;
  const labels = locale === "zh-CN"
    ? { definition: "定义", requirements: "需求与验收", runtime: "运行", history: "记录" }
    : { definition: "Definition", requirements: "Requirements & review", runtime: "Runtime", history: "History" };
  const target = status.tab;
  const reasonIdentity = JSON.stringify([runtime?.state.stage === "running" ? runtime.state.attention?.interactionIds : null, status.reason]);
  return <div className="change-detail-status" data-attention={status.attention || undefined}>
    <div className="change-detail-status__copy">
      {status.reason ? <details className="change-detail-status__disclosure" key={reasonIdentity}>
        <DisclosureSummary><strong role="status">{status.text}</strong></DisclosureSummary>
        <div className="change-detail-status__reason">{status.reason}</div>
      </details> : <strong role="status">{status.text}</strong>}
      {status.proof && <span>{status.proof}</span>}
    </div>
    {target && onNavigate && <button className="change-detail-status__navigate" type="button" onClick={() => onNavigate(target)}>{locale === "zh-CN" ? "查看" : "View "}<span className="change-detail-status__target">{labels[target]}</span> <span aria-hidden="true">→</span></button>}
  </div>;
}
