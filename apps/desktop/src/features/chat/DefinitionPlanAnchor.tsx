import type { InitiativePlanAnchorSummary, ProjectPlanAnchorSummary } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { SpecIcon } from "../../components/ui/icons";
import { definitionReviewStatus } from "./definitionReviewPresentation";
import type { DefinitionPlan } from "./definitionPlanHistory";
import { useDefinitionPlans } from "./DefinitionPlanContext";
import type { DefinitionSaveCommand } from "../../types/session";
import { definitionPlanIdentity } from "./definitionPlanHistory";
import { definitionRevisionDecisionLabel } from "../definition/DefinitionRevisionContent";
import type { AgentInteractionRequest } from "../../types/agentInteraction";

export function DefinitionRevisionAnchor({ request, locale, onOpen }: {
  request: AgentInteractionRequest; locale: Locale; onOpen?: () => void;
}) {
  const reader = useDefinitionPlans();
  if (!onOpen && !reader?.revisions.some(item => item.requestId === request.requestId)) return null;
  const zh = locale === "zh-CN";
  const title = request.definitionProposal?.title ?? request.definitionProposal?.preparedTitle;
  const revision = request.payload.kind === "definitionRevision" ? request.payload.arguments.proposalRevision : undefined;
  const revisionLabel = revision == null ? undefined : (zh ? `方案修订 #${revision}` : `Revision #${revision}`);
  return <DefinitionPlanPill locale={locale} title={title}
    {...(revisionLabel == null ? {} : { label: revisionLabel })}
    reference={request.requestId}
    status={definitionRevisionDecisionLabel(request.definitionProposal?.decision, locale) ?? (request.processed ? (zh ? "已处理" : "Processed") : (zh ? "待处理" : "Pending"))}
    onOpen={onOpen ?? (() => reader?.openRevision(request))} />;
}

export function DefinitionPlanPill({ locale, title, status, reference, proposal, label: labelText, onOpen }: {
  locale: Locale; title?: string | null | undefined; status: string; reference?: string; proposal?: string; label?: string; onOpen: () => void;
}) {
  const label = labelText ?? (locale === "zh-CN" ? "方案" : "Proposal");
  const accessibleLabel = title ? `${label} · ${title}` : label;
  return <div className="definition-plan-anchor" data-interaction-id={reference} data-proposal-reference={proposal}>
    <ActionButton purpose="assist" className="definition-plan-anchor__button" onClick={onOpen} aria-haspopup="dialog" title={accessibleLabel} aria-label={accessibleLabel}><SpecIcon aria-hidden="true" /><span>{label}</span></ActionButton>
    <small>{status}</small>
  </div>;
}

export function DefinitionPlanAnchor({ plan, locale, result = false }: { plan: DefinitionPlan; locale: Locale; result?: boolean }) {
  const reader = useDefinitionPlans();
  if (!reader?.plans.some(item => item.id === plan.id)) return null;
  const label = locale === "zh-CN" ? "方案" : "Proposal";
  const event = result ? locale === "zh-CN" ? "确认与保存" : "Confirmation and save" : label;
  const state = reader.status(plan) ?? definitionReviewStatus(plan.projection, locale);
  return <DefinitionPlanPill locale={locale} title={plan.review.title} proposal={plan.proposalEventId}
    status={event === state ? state : `${event} · ${state}`} onOpen={() => reader.open(plan)} />;
}

export function DefinitionCommandAnchor({ command, locale }: { command: DefinitionSaveCommand; locale: Locale }) {
  const reader = useDefinitionPlans();
  const plan = reader?.plans.find(item => item.id === definitionPlanIdentity(command.proposal.eventId, command.proposal.review));
  return plan ? <DefinitionPlanAnchor plan={plan} locale={locale} result /> : null;
}


export function ProjectPlanAnchor({ plan, locale }: { plan: ProjectPlanAnchorSummary; locale: Locale }) {
  const reader = useDefinitionPlans();
  const current = reader?.projectAnchors?.find(anchor => anchor.proposalEventId === plan.proposalEventId);
  if (reader?.projectAnchors && !current) return null;
  const anchor = current ?? plan;
  const grouped = anchor.initiative;
  const state = grouped ? (locale === "zh-CN" ? "属于专项" : "In an initiative")
    : anchor.confirmed ? (locale === "zh-CN" ? "此版本已确认" : "Version confirmed")
    : (locale === "zh-CN" ? "已登记" : "Registered");
  return <DefinitionPlanPill locale={locale} title={anchor.title} proposal={anchor.proposalEventId}
    status={state} onOpen={() => {
      if (grouped) reader?.openInitiativePlan?.(grouped.initiativeId, { planId: anchor.planId, kind: grouped.kind });
      else reader?.openProjectAnchor?.(anchor);
    }} />;
}

export function InitiativePlanAnchor({ anchor, locale }: {
  anchor: InitiativePlanAnchorSummary; locale: Locale;
}) {
  const reader = useDefinitionPlans();
  const zh = locale === "zh-CN";
  return <DefinitionPlanPill locale={locale} label={zh ? "专项" : "Initiative"}
    title={anchor.title} reference={anchor.requestId}
    status={anchor.registered ? (zh ? "已登记" : "Registered") : (zh ? "已送审" : "Submitted")}
    onOpen={() => reader?.openInitiativePlan?.(anchor.reviewIdentity)} />;
}
