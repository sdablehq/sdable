import { useEffect, useState } from "react";
import { BlockerTime } from "../../components/ui/BlockerHistory";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { observesWorkRound } from "./useWorkRoundProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { locales, type Locale } from "../../i18n/locales";
import { decideDefinitionRevision, readDefinitionRevision, type RevisionApplication, type RevisionDecision } from "../../lib/definitionRevision";
import { toAppResponseError } from "../../lib/errors";
import { DefinitionRevisionContent, definitionRevisionDecisionLabel } from "../definition/DefinitionRevisionContent";
import { DefinitionPlanPill } from "../chat/DefinitionPlanAnchor";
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

  async function decide(action: RevisionDecision | "resume") {
    if (!data || busy) return;
    setBusy(true);
    try {
      await decideDefinitionRevision(projectId, changeId, revision, data.fingerprint, action, data.planId ?? planId, data.versionId ?? versionId);
      setVersion(value => value + 1);
    } catch (cause) { setError(cause); }
    finally { setBusy(false); }
  }
  const controls = pending && data && !data.decision && <>
    <ActionButton purpose="advance" disabled={busy || !data.proposal.actionable} onClick={() => void decide("accept")}>{zh ? "确认采纳" : "Confirm adoption"}</ActionButton>
    <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("decline")}>{zh ? "拒绝" : "Decline"}</ActionButton>
    <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("cancel")}>{zh ? "忽略" : "Ignore"}</ActionButton>
  </>;
  const title = data?.proposal.title ?? data?.proposal.preparedTitle ?? (zh ? "方案修订" : "Definition revision");
  const status = definitionRevisionDecisionLabel(data?.decision, locale)
    ?? (pending ? (zh ? "待决策" : "Awaiting decision") : (zh ? "已失效" : "No longer current"));
  const feedback = error != null && <><ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />
    <ActionButton purpose="assist" onClick={() => setVersion(value => value + 1)}>{locales[locale].retry}</ActionButton></>;
  return <section className="runtime-revision-decision">
    {turnStartedAtMs != null && <BlockerTime at={turnStartedAtMs} locale={locale} />}
    {inline ? <DefinitionRevisionContent proposal={data?.proposal ?? null} locale={locale} /> :
      <DefinitionPlanPill title={title} status={status} locale={locale} onOpen={() => setOpen(true)} />}
    {data?.status === "projectionPending" && <ActionButton purpose="assist" disabled={busy} onClick={() => void decide("resume")}>{locales[locale].definitionRetry}</ActionButton>}
    {controls}{feedback}
    {open && <DefinitionPlanDialog locale={locale} title={title} onClose={() => setOpen(false)}>
      <DefinitionRevisionContent proposal={data?.proposal ?? null} locale={locale} />
      {controls}{feedback}
    </DefinitionPlanDialog>}
  </section>;
}
