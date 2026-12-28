import { presentAction } from "../actions/actionPresentation";
import {useState} from "react";
import type {AgentInteractionRequest, AgentInteractionResponse} from "../../types/agentInteraction";
import {type Locale} from "../../i18n/locales";
import {ErrorProjection} from "../../components/ui/ErrorProjection";
import {MarkdownView} from "../../components/ui/MarkdownView";
import {ActionButton} from "../../components/ui/ActionButton";
import {ActionGroup} from "../../components/ui/ActionGroup";
import {definitionRevisionDecisionLabel} from "../definition/DefinitionRevisionContent";
import { ProjectDefinitionRevision } from "../projects/ProjectDefinitionRevision";

export function interactionTitle(request: AgentInteractionRequest, locale: Locale): string {
  if (request.payload.kind === "definitionRevision") return locale === "zh-CN" ? "Definition 修改提案" : "Definition revision proposal";
  if (request.payload.kind === "form" || request.payload.kind === "url") return request.payload.arguments.message;
  if (request.payload.kind === "permission") return request.payload.arguments.toolCall.title
    || (locale === "zh-CN" ? "权限请求" : "Permission request");
  return request.payload.arguments.questions[0]?.question || (locale === "zh-CN" ? "待处理问题" : "Pending question");
}
export function InteractionDescription({request, locale}: {request: AgentInteractionRequest; locale: Locale}) {
  const payload = request.payload, proposal = request.definitionProposal;
  if (payload.kind === "questions") return <>{payload.arguments.questions.map(question => <p key={question.id}>{question.question}</p>)}</>;
  if (payload.kind === "form" || payload.kind === "url") return <MarkdownView content={payload.arguments.message}/>;
  if (payload.kind !== "definitionRevision") return null;
  return <ProjectDefinitionRevision projectId={request.projectId} key={payload.arguments.proposalFingerprint} proposal={proposal} locale={locale}/>;
}
function DefinitionProgressButton({request, locale, busy = false}: {request: AgentInteractionRequest; locale: Locale; busy?: boolean}) {
  const { projectId } = request;
  const changeId = request.definitionProposal?.changeId;
  if (request.payload.kind !== "definitionRevision" || !projectId || !changeId) return null;
  const { proposalRevision: revision, planId, versionId } = request.payload.arguments;
  const requestId = `definition-decision:${changeId}:${revision}:accept`;
  return <ActionButton purpose="assist" onClick={() => presentAction({
    projectId, changeId, commandId: requestId,
    definition: { kind: "revision", requestId, revision, planId, versionId, busy, readOnOpen: true },
  })}>{locale === "zh-CN" ? "查看处理进度" : "View operation progress"}</ActionButton>;
}

export function BusinessInteraction({request, locale, onRespond, showDescription = true, externalFailure = false, operationBusy = false, operationFailed = false}: {
  request: AgentInteractionRequest; locale: Locale; onRespond: (response: AgentInteractionResponse) => Promise<void>;
  showDescription?: boolean; externalFailure?: boolean; operationBusy?: boolean; operationFailed?: boolean;
}) {
  const [submitting, setSubmitting] = useState(false), [failure, setFailure] = useState<unknown>(null);
  const busy = submitting || operationBusy;
  const zh = locale === "zh-CN";
  async function submit(response: AgentInteractionResponse) {
    if (busy) return;
    setSubmitting(true); setFailure(null);
    try { await onRespond(response); } catch (error) { setFailure(error); } finally { setSubmitting(false); }
  }
  const response: AgentInteractionResponse = {action: "accept", content: null};
  const disabled = busy || request.processed || !request.definitionProposal?.actionable;
  const processAction = <ActionButton purpose="advance" disabled={disabled} onClick={() => void submit(response)}>{zh ? "确认采纳" : "Confirm adoption"}</ActionButton>;
  return <section className="business-interaction" aria-label={interactionTitle(request, locale)}>
    {showDescription && <InteractionDescription request={request} locale={locale}/>}
    {!externalFailure && failure != null && <ErrorProjection error={failure} locale={locale}/>}
    <ActionGroup as="footer" secondary={<>
      {(busy || operationFailed || failure != null) && <DefinitionProgressButton request={request} locale={locale} busy={busy} />}
      <ActionButton purpose="assist" disabled={busy} onClick={() => void submit({action: "decline", content: null})}>{zh ? "拒绝" : "Decline"}</ActionButton>
      <ActionButton purpose="assist" disabled={busy} onClick={() => void submit({action: "cancel", content: null})}>{zh ? "忽略" : "Ignore"}</ActionButton>
    </>} primary={processAction} />
  </section>;
}
export function InteractionHistory({request, locale, saved, showDescription = true, hideResultTitle = false}: {request: AgentInteractionRequest; locale: Locale; saved?: AgentInteractionResponse | undefined; showDescription?: boolean; hideResultTitle?: boolean}) {
  const text = definitionRevisionDecisionLabel(request.definitionProposal?.decision, locale) ?? request.historyText ?? (saved ? "cancelled" in saved ? saved.cancelled ? (locale === "zh-CN" ? "已忽略，未作答" : "Ignored without answering") : Object.entries(saved.answers).map(([id, answer]) => `${id}: ${answer.answers.join(", ")}`).join("\n") : "action" in saved ? `${saved.action}${saved.content ? `: ${JSON.stringify(saved.content)}` : ""}` : saved.outcome : "");
  return <div className="interaction-saved-result">{showDescription && <InteractionDescription request={request} locale={locale}/>} {!hideResultTitle && <h4>{locale === "zh-CN" ? "已保存结果" : "Saved result"}</h4>}<p>{text}</p>
    <DefinitionProgressButton request={request} locale={locale} />
  </div>;
}

export function interactionWasIgnored(request: AgentInteractionRequest, saved?: AgentInteractionResponse): boolean {
  return request.result === "ignored" || request.result === "withdrawn"
    || Boolean(saved && ("cancelled" in saved && saved.cancelled || "action" in saved && ["cancel", "decline"].includes(saved.action)));
}
