import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { BlockerHistory, BlockerTime } from "../../components/ui/BlockerHistory";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { observesWorkRound } from "./useWorkRoundProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { locales, type Locale } from "../../i18n/locales";
import { decideDefinitionRevision, readDefinitionRevision, type RevisionApplication, type RevisionDecision } from "../../lib/definitionRevision";
import { toAppResponseError } from "../../lib/errors";
import { definitionRevisionDecisionLabel } from "../definition/DefinitionRevisionContent";
import { ProjectDefinitionRevision } from "./ProjectDefinitionRevision";
import { DefinitionPlanDialog } from "../chat/DefinitionPlanDialog";

export function ChangeRevisionDecision({ projectId, changeId, revision, pending, locale, turnStartedAtMs, inline = false, planId, versionId }: {
  projectId: string; changeId: string; revision: number; pending: boolean; locale: Locale; inline?: boolean; turnStartedAtMs?: number | null; planId?: string | null | undefined; versionId?: string | null | undefined;
}) {
  const zh = locale === "zh-CN";
  const [open, setOpen] = useState(false);
  const [version, setVersion] = useState(0);
  const [data, setData] = useState<RevisionApplication | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const row = useRef<HTMLElement>(null);
  const summary = useRef<HTMLElement>(null);
  const restoreFocus = useRef(false);
  useEffect(() => {
    let current = true;
    readDefinitionRevision(projectId, changeId, revision, planId, versionId).then(value => {
      if (current) { setData(value); setError(null); }
    }, cause => { if (current) setError(cause); });
    return () => { current = false; };
  }, [projectId, changeId, revision, pending, version, planId, versionId]);

  const observe = open || data?.status === "projectionPending";
  useEffect(() => {
    if (!observe) return;
    const refresh = () => setVersion(value => value + 1);
    return subscribeProjectionSignals(signal => {
      if (observesWorkRound(signal, projectId, changeId)) refresh();
    }, refresh);
  }, [observe, projectId, changeId]);
  useLayoutEffect(() => {
    if (data?.decision && restoreFocus.current) {
      restoreFocus.current = false;
      if (document.activeElement === document.body) summary.current?.focus({ preventScroll: true });
    }
  }, [data?.decision]);

  async function decide(action: RevisionDecision | "resume") {
    if (!data || busy) return;
    restoreFocus.current = row.current?.contains(document.activeElement) ?? false;
    setBusy(true);
    try {
      await decideDefinitionRevision(projectId, changeId, revision, data.fingerprint, action, data.planId ?? planId, data.versionId ?? versionId);
      setVersion(value => value + 1);
    } catch (cause) { restoreFocus.current = false; setError(cause); }
    finally { setBusy(false); }
  }
  const controls = pending && data && !data.decision && <>
    <ActionButton purpose="advance" disabled={busy || !data.proposal.actionable} onClick={() => void decide("accept")}>{zh ? "确认采纳" : "Confirm adoption"}</ActionButton>
    <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("decline")}>{zh ? "拒绝" : "Decline"}</ActionButton>
    <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("cancel")}>{zh ? "忽略" : "Ignore"}</ActionButton>
  </>;
  const title = data?.proposal.title ?? data?.proposal.preparedTitle;
  const itemTitle = title
    ? `${title} · #${revision}`
    : (zh ? `方案修订 #${revision}` : `Definition revision #${revision}`);
  const status = data?.status === "projectionPending" ? (zh ? "准备中" : "Preparing")
    : definitionRevisionDecisionLabel(data?.decision, locale)
    ?? (pending ? (zh ? "待决策" : "Awaiting decision") : (zh ? "已失效" : "No longer current"));
  const feedback = error != null && <><ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />
    <ActionButton purpose="assist" onClick={() => setVersion(value => value + 1)}>{locales[locale].retry}</ActionButton></>;
  const retry = data?.status === "projectionPending" && <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("resume")}>{locales[locale].definitionRetry}</ActionButton>;
  const detail = <div className="work-round-blocker__detail">
    <button type="button" className="runtime-revision-item__read" aria-haspopup="dialog" onClick={() => setOpen(true)}>
      {zh ? "查看修订详情" : "View revision details"}
    </button>
    {retry}{controls}{feedback}
  </div>;
  const dialog = open && <DefinitionPlanDialog locale={locale} title={itemTitle} onClose={() => setOpen(false)}>
    <ProjectDefinitionRevision projectId={projectId} proposal={data?.proposal ?? null} locale={locale} />
  </DefinitionPlanDialog>;
  if (inline) return <section className="runtime-revision-decision">
    {turnStartedAtMs != null && <BlockerTime at={turnStartedAtMs} locale={locale} />}
    <ProjectDefinitionRevision projectId={projectId} proposal={data?.proposal ?? null} locale={locale} />
    {retry}{controls}{feedback}
    {dialog}
  </section>;
  const time = <BlockerTime at={turnStartedAtMs} locale={locale} />;
  return <>
    <article className="interaction-blocker-card work-round-blocker runtime-revision-item" tabIndex={-1} aria-label={itemTitle}
      ref={element => { row.current = element; }}>
      {!pending || data?.decision ? <BlockerHistory summaryRef={summary} title={itemTitle} status={status} time={time}>{detail}</BlockerHistory> : <>
        <header className="work-round-blocker__heading">
          <div className="work-round-blocker__heading-title"><h4 title={itemTitle}>{itemTitle}</h4>{time}</div>
          <span className="work-round-blocker__status">{status}</span>
        </header>
        {detail}
      </>}
    </article>
    {dialog}
  </>;
}
