import { DefinitionRevisionContent } from "../definition/DefinitionRevisionContent";
import { InteractionContinuationStatus } from "./InteractionContinuationStatus";
import {useLayoutEffect, useRef, useState, type ReactNode} from "react";
import { permissionWasCancelled, responseMetadata } from "./interactionTimeline";
import {BusinessInteraction, InteractionDescription, InteractionHistory, interactionTitle, interactionWasIgnored} from "./InteractionContent";
import {openAgentInteractionUrl} from "../../lib/desktop";
import type {AgentInteractionRequest} from "../../types/agentInteraction";
import type {SessionEvent} from "../../types/session";
import {questionAnswersFromEvent, UserMessageQuestionAnswers} from "./UserMessageDisclosure";
import {capabilityViews} from "../../i18n/capabilityViews";
import type {Locale} from "../../i18n/locales";
import {ErrorProjection} from "../../components/ui/ErrorProjection";
import {ActionButton} from "../../components/ui/ActionButton";
import {BlockerHistory, BlockerTime} from "../../components/ui/BlockerHistory";
import {BlockerDecision} from "../../components/ui/BlockerContent";
import {DisclosureSummary} from "../../components/ui/Disclosure";
import {UserInputPanel} from "./UserInputPanel";
import {ElicitationPanel} from "./ElicitationPanel";
import {InteractionPanel} from "./InteractionPanel";
import {PermissionPanel} from "./PermissionPanel";
import {SdableCapabilityCard} from "./SdableCapabilityCard";
import {interactionBelongsToSession, useAgentInteractions, type InteractionReader, type InteractionReaderProps} from "./useAgentInteractions";
import {useDefinitionPlans} from "./DefinitionPlanContext";
import "./agent-interaction-panel.scss";
import "./assistantMessage.scss";

export function DefinitionRevisionActions({ reader, request, locale, showDescription = false }: {
  reader: InteractionReader; request: AgentInteractionRequest; locale: Locale;
  showDescription?: boolean;
}) {
  return <BusinessInteraction locale={locale}
    externalFailure request={request} showDescription={showDescription}
    operationBusy={reader.busy(request.requestId)} operationFailed={reader.failure(request.requestId) != null}
    onRespond={response => reader.respond(request, response)} />;
}

type BlockerPresentation = (state: { visible: boolean; highlight: boolean }) => void;
type ViewProps = {onBlockerPresentation?: BlockerPresentation | undefined; includeBlockers?: boolean; showReadError?: boolean; statusOnly?: boolean; anchoredResult?: boolean; responseEvents?: ReadonlyMap<string, SessionEvent>; reader: InteractionReader; locale: Locale; surface: "chat" | "detail" | "composer" | "revision"; sessionId?: string | undefined; subagentTitles?: Record<string,string> | undefined; filter?: ((request: AgentInteractionRequest) => boolean) | undefined};
export function AgentInteractionView({reader, locale, surface, sessionId, includeBlockers = false, subagentTitles = {}, filter, showReadError = false, statusOnly = false, anchoredResult = false, responseEvents, onBlockerPresentation}: ViewProps) {
  const zh = locale === "zh-CN";
  const plans = useDefinitionPlans();
  const visible = reader.requests.filter(request => (!((surface === "chat" || surface === "composer") && plans?.ownsRevision(request))) && (!sessionId || interactionBelongsToSession(request, sessionId, subagentTitles)) && (!filter || filter(request)) && (surface === "revision" || (surface === "composer" ? !request.processed && (request.presentation === "modal" || includeBlockers && request.presentation === "blocker") : request.processed || request.presentation === "blocker")));
  if (surface === "detail" && !statusOnly) visible.sort((left, right) =>
    (right.turnStartedAtMs ?? -1) - (left.turnStartedAtMs ?? -1) || left.sessionId.localeCompare(right.sessionId) ||
    (right.createdSequence ?? -1) - (left.createdSequence ?? -1) || left.requestId.localeCompare(right.requestId));
  const marker = useRef<HTMLSpanElement>(null);
  const sampled = useRef(false);
  const latest = useRef({loaded: reader.loaded, pending: false});
  latest.current = {loaded: reader.loaded, pending: visible.some(request => !request.processed)};
  const [highlight, setHighlight] = useState(false);
  useLayoutEffect(() => {
    if (surface !== "detail" || statusOnly) return;
    const panel = marker.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (!panel) return;
    const update = () => {
      if (panel.hidden) { sampled.current = false; setHighlight(false); }
      else if (!sampled.current && latest.current.loaded) { sampled.current = true; setHighlight(latest.current.pending); }
    };
    const observer = new MutationObserver(update);
    observer.observe(panel, {attributes: true, attributeFilter: ["hidden"]});
    update();
    return () => { observer.disconnect(); sampled.current = false; };
  }, [surface, statusOnly]);
  useLayoutEffect(() => {
    const panel = marker.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (surface === "detail" && !statusOnly && panel && !panel.hidden && !sampled.current && reader.loaded) {
      sampled.current = true;
      setHighlight(latest.current.pending);
    }
  }, [surface, statusOnly, reader.loaded]);
  const pending = visible.some(request => !request.processed);
  useLayoutEffect(() => {
    if (surface === "detail" && !pending) setHighlight(false);
  }, [surface, pending]);
  const showBlockers = visible.length > 0 || Boolean(showReadError && reader.error);
  useLayoutEffect(() => { onBlockerPresentation?.({ visible: showBlockers, highlight }); }, [onBlockerPresentation, showBlockers, highlight]);
  function input(request: AgentInteractionRequest) {
    const blocker = request.presentation === "blocker" || request.payload.kind === "definitionRevision" && surface !== "composer", draft = reader.draft(request.requestId);
    const common = {locale, blocker, onDismiss: request.projectId && !blocker ? () => reader.updateDraft(request.requestId, { collapsed: true }) : undefined, canContinue: Boolean(request.sessionId), draft, onDraftChange: (patch: Parameters<typeof reader.updateDraft>[1]) => reader.updateDraft(request.requestId, patch), onRespond: (response: Parameters<typeof reader.respond>[1], continueSession = false) => reader.respond(request, response, continueSession)};
    if (request.payload.kind === "questions") return <UserInputPanel {...common} request={{...request, questions: request.payload.arguments.questions}}/>;
    if (request.payload.kind === "permission") return <PermissionPanel locale={locale} payload={request.payload} onRespond={response => reader.respond(request, response)}/>;
    if (request.payload.kind === "definitionRevision") {
      const busy = reader.busy(request.requestId);
      const content = <DefinitionRevisionActions reader={reader} request={request} locale={locale}
        showDescription={!blocker || surface === "composer"} />;
      return blocker ? content : <InteractionPanel title={interactionTitle(request, locale)} busy={busy}>{content}</InteractionPanel>;
    }
    return <ElicitationPanel {...common} payload={request.payload} onOpenUrl={() => openAgentInteractionUrl(sessionId ?? request.sessionId, request.requestId)}/>;
  }
  if (!showBlockers) return surface === "detail" && !statusOnly ? <span ref={marker} hidden/> : null;
  const items = visible.map(request => {
    if (surface === "composer") {
      if (request.projectId && request.presentation === "modal" && reader.draft(request.requestId).collapsed) {
        return <div key={request.requestId} data-interaction-id={request.requestId}><ActionButton purpose="assist" onClick={() => reader.updateDraft(request.requestId, { collapsed: false })}>{zh ? "回答问题" : "Answer request"} · {interactionTitle(request, locale)}</ActionButton></div>;
      }
      const controls = <>{request.sessionId !== sessionId && <p className="agent-interaction-source">{request.parentSessionId ? (zh ? "子 Agent" : "Subagent") : (zh ? "来源 Session" : "Source Session")} · {request.sourceTitle ?? subagentTitles[request.sessionId] ?? request.sessionId}</p>}
        {input(request)}{reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}</>;
      if (request.presentation === "blocker") return <details key={request.requestId} className="composer-interaction-blocker" data-interaction-id={request.requestId}
        open={reader.draft(request.requestId).expanded ?? true} onToggle={event => {
          const expanded = event.currentTarget.open;
          if (expanded !== (reader.draft(request.requestId).expanded ?? true)) reader.updateDraft(request.requestId, { expanded });
        }}>
        <DisclosureSummary>{interactionTitle(request, locale)}</DisclosureSummary>{controls}
      </details>;
      return <div key={request.requestId} data-interaction-id={request.requestId}>{controls}</div>;
    }
    if (surface === "revision") return <section key="latest-revision" className="runtime-interaction" data-interaction-id={request.requestId}>
      <DefinitionRevisionContent proposal={request.definitionProposal} locale={locale} hideTitle />
      {request.processed ? <>
        <InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)} showDescription={false} />
        <InteractionContinuationStatus request={request} locale={locale} />
        {request.definitionProposal?.canContinueDraft && (!request.continuation || request.continuation.error != null) &&
          <ActionButton purpose="advance" disabled={reader.busy(request.requestId)}
            onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>
            {request.continuation?.error != null
              ? (zh ? "仅重试接续" : "Retry continuation only")
              : (zh ? "继续来源会话" : "Continue source session")}
          </ActionButton>}
      </> : <DefinitionRevisionActions key={request.requestId} reader={reader} request={request} locale={locale} />}
      {request.continuation?.error != null && <ErrorProjection error={request.continuation.error} locale={locale} />}
      {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale} />}
    </section>;
    const source = <p className="agent-interaction-source">{zh ? "来源 Session" : "Source Session"} · {request.sourceTitle ?? request.sessionId}</p>;
    const title = interactionTitle(request, locale);
    const canRetry = request.payload.kind !== "definitionRevision";
    const status = request.processed ? request.continuation?.error ? (zh ? "接续失败" : "Continuation failed") : (zh ? "已处理" : "Processed") : (zh ? "待处理" : "Pending");
    if (statusOnly) return <div key={request.requestId} data-interaction-id={request.requestId}>
      {surface === "detail" && <><header><h4>{interactionTitle(request, locale)}</h4><span>{zh ? "处理后发生错误" : "Error after processing"}</span></header>{source}<InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)}/></>}
      {request.continuation?.error != null ? <><ErrorProjection error={request.continuation.error} locale={locale}/>{canRetry && <ActionButton purpose="advance" disabled={!request.sessionId || reader.busy(request.requestId)} onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>{zh ? "仅重试接续" : "Retry continuation only"}</ActionButton>}</>
        : <InteractionContinuationStatus request={request} locale={locale} />}
      {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}
    </div>;
    const ordinary = request.payload.kind === "questions" || request.payload.kind === "form" || request.payload.kind === "url";
    if (surface === "detail" && ordinary && request.processed && request.presentation === "blocker" && request.continuation?.error == null && reader.failure(request.requestId) == null) {
      const saved = reader.saved(request.requestId);
      const historyStatus = request.result === "withdrawn" ? (zh ? "已撤回" : "Withdrawn")
        : interactionWasIgnored(request, saved) ? (zh ? "已忽略，未作答" : "Ignored without answering") : status;
      return <section key={request.requestId} className="runtime-interaction" data-interaction-id={request.requestId}>
        <BlockerHistory title={title} status={historyStatus}
          time={<BlockerTime at={request.turnStartedAtMs} locale={locale} />}>
          <div className="work-round-blocker__detail">
            <InteractionHistory request={request} locale={locale} saved={saved} />
            {request.payload.kind === "url" && <p>{request.payload.arguments.url}</p>}
          </div>
        </BlockerHistory>
      </section>;
    }
    if (surface === "detail" && ordinary && request.processed && request.presentation === "blocker") {
      return <section key={request.requestId} className="runtime-interaction" data-interaction-id={request.requestId}>
        <header><div className="work-round-blocker__heading-title"><h4 title={title}>{title}</h4>
          <BlockerTime at={request.turnStartedAtMs} locale={locale} /></div><span role="status">{status}</span></header>
        {source}
        <InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)} />
        {request.continuation?.error != null && <><ErrorProjection error={request.continuation.error} locale={locale}/>
          <ActionButton purpose="advance" disabled={!request.sessionId || reader.busy(request.requestId)} onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>{zh ? "仅重试接续" : "Retry continuation only"}</ActionButton></>}
        {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}
      </section>;
    }
    if (ordinary && request.processed) {
      const response = responseEvents?.get(request.requestId);
      return <section key={request.requestId} className="runtime-interaction" data-interaction-id={request.requestId}>
        {request.sessionId !== sessionId && <p className="agent-interaction-source">{request.parentSessionId ? (zh ? "子 Agent" : "Subagent") : (zh ? "来源 Session" : "Source Session")} · {request.sourceTitle ?? subagentTitles[request.sessionId] ?? request.sessionId}</p>}
        {anchoredResult && !interactionWasIgnored(request, reader.saved(request.requestId)) ? (response ? <InteractionResultContent event={response}/> : <InteractionResultSurface><InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)} showDescription={false} hideResultTitle/></InteractionResultSurface>) : <details>
          <DisclosureSummary>{zh ? "查看处理结果" : "View saved result"}</DisclosureSummary>
          {!anchoredResult && <p>{zh ? "原交互位置暂不可用" : "Original interaction position unavailable"}</p>}
          {response ? <InteractionResultContent event={response}/> : <InteractionResultSurface><InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)} hideResultTitle/></InteractionResultSurface>}
        </details>}
        <InteractionContinuationStatus request={request} locale={locale} />
        {request.presentation === "modal" && request.continuation && !request.continuation.turnId && request.continuation.error == null && <ActionButton purpose="advance" disabled={!request.sessionId || reader.busy(request.requestId)} onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>{zh ? "重试发送" : "Retry sending"}</ActionButton>}
        {request.continuation?.error != null && <><ErrorProjection error={request.continuation.error} locale={locale}/><ActionButton purpose="advance" disabled={!request.sessionId || reader.busy(request.requestId)} onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>{zh ? "仅重试接续" : "Retry continuation only"}</ActionButton></>}
        {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}
      </section>;
    }
    if (surface === "chat" && ordinary) return <section key={request.requestId} className="runtime-interaction" data-interaction-id={request.requestId}>
      {request.sessionId !== sessionId && <p className="agent-interaction-source">{request.parentSessionId ? (zh ? "子 Agent" : "Subagent") : (zh ? "来源 Session" : "Source Session")} · {request.sourceTitle ?? subagentTitles[request.sessionId] ?? request.sessionId}</p>}
      <p>{zh ? "来源位置未确认" : "Source position not confirmed"}</p>
      <details open={reader.draft(request.requestId).expanded ?? true} onToggle={event => { const expanded = event.currentTarget.open; if (expanded !== (reader.draft(request.requestId).expanded ?? true)) reader.updateDraft(request.requestId, {expanded}); }}>
        <DisclosureSummary>{interactionTitle(request, locale)} · {status}</DisclosureSummary>
        {input(request)}
        {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}
      </details>
    </section>;
    const content = <>
      {surface === "chat" && <h4 className="interaction-item-title">{interactionTitle(request, locale)}</h4>}
      <div className="blocker-content">
        <details className="blocker-content__section" open={reader.draft(request.requestId).expanded ?? true} onToggle={event => { const expanded = event.currentTarget.open; if (expanded !== (reader.draft(request.requestId).expanded ?? true)) reader.updateDraft(request.requestId, {expanded}); }}>
          <DisclosureSummary>{surface === "chat" ? capabilityViews[locale].blockerDescription : zh ? "说明" : "Description"}</DisclosureSummary><InteractionDescription request={request} locale={locale}/>
        </details>
        <BlockerDecision locale={locale}>
          {request.processed ? <><InteractionHistory request={request} locale={locale} saved={reader.saved(request.requestId)} showDescription={false}/>
            {request.continuation?.error != null ? <><ErrorProjection error={request.continuation.error} locale={locale}/>{canRetry && <ActionButton purpose="advance" disabled={!request.sessionId || reader.busy(request.requestId)} onClick={() => void reader.respond(request, null, true).catch(() => undefined)}>{zh ? "仅重试接续" : "Retry continuation only"}</ActionButton>}</>
              : <InteractionContinuationStatus request={request} locale={locale} />}
          </> : input(request)}
          {reader.failure(request.requestId) != null && <ErrorProjection error={reader.failure(request.requestId)} locale={locale}/>}
        </BlockerDecision>
      </div>
    </>;
    return surface === "chat" ? <SdableCapabilityCard key={request.requestId} title={capabilityViews[locale].executionResult} status={status} className="interaction-blocker-card" data-interaction-id={request.requestId}>{content}</SdableCapabilityCard>
      : <section key={request.requestId} className="runtime-interaction" data-interaction-id={request.requestId}><header>{surface === "detail" ? <div className="work-round-blocker__heading-title">
        <h4 title={title}>{title}</h4><BlockerTime at={request.turnStartedAtMs} locale={locale} />
      </div> : <h4>{interactionTitle(request,locale)}</h4>}<span role="status">{status}</span></header>{content}</section>;
  });
  if (surface === "composer") return <>{items}</>;
  if (surface === "detail" && statusOnly) return <section className="change-runtime-errors" aria-label={zh ? "交互错误" : "Interaction errors"}>{items}</section>;
  if (surface === "detail" && onBlockerPresentation) return <><span ref={marker} hidden/><div className="runtime-interaction-blockers">{showReadError && reader.error != null && <ErrorProjection error={reader.error} locale={locale}/>}
      {items}</div></>;
  return <>{surface === "detail" && <span ref={marker} hidden/>}<section className={surface === "detail" ? "change-runtime-attention" : "chat-interaction-cards"} data-enter-highlight={surface === "detail" && highlight || undefined} aria-label={zh ? "阻塞" : "Blockers"}>
    {surface === "detail" && <h3 className="change-card-detail__title">{zh ? "阻塞" : "Blockers"}</h3>}
    {showReadError && reader.error != null && <ErrorProjection error={reader.error} locale={locale}/>}{items}
  </section></>;
}
export function RuntimeInteractionErrors({reader, locale, filter, showReadError = true}: {reader: InteractionReader; locale: Locale; filter?: ((request: AgentInteractionRequest) => boolean) | undefined; showReadError?: boolean}) {
  return <>{showReadError && reader.error != null && <section className="change-runtime-errors"><ErrorProjection error={reader.error} locale={locale}/></section>}<AgentInteractionView statusOnly reader={reader} locale={locale} surface="detail" filter={request => request.processed && (!filter || filter(request)) && (request.continuation?.error != null || reader.failure(request.requestId) != null)}/></>;
}
export function AgentInteraction({children, panel, subagentTitles, surface, filter, runtimeErrors = false, onBlockerPresentation, ...props}: InteractionReaderProps & {children?: ReactNode; panel?: ReactNode; surface?: "chat" | "detail"; subagentTitles?: Record<string,string> | undefined; filter?: (request: AgentInteractionRequest) => boolean; runtimeErrors?: boolean; onBlockerPresentation?: BlockerPresentation}) {
  const reader = useAgentInteractions(props);
  const visible = reader.requests.filter(request => !filter || filter(request));
  const viewSurface = surface ?? (props.changeId ? "detail" : "chat");
  const runtimeBlocker = (request: AgentInteractionRequest) => request.presentation === "blocker" && !!request.projectId &&
    (request.payload.kind === "questions" || request.payload.kind === "form" || request.payload.kind === "url") &&
    request.continuation?.error == null && reader.failure(request.requestId) == null;

  const runtimeFilter = (request: AgentInteractionRequest) => (!request.processed || runtimeBlocker(request)
    || Boolean(onBlockerPresentation && request.presentation === "blocker" && (request.continuation?.error != null || reader.failure(request.requestId) != null))) && (!filter || filter(request));
  return <><AgentInteractionView onBlockerPresentation={onBlockerPresentation} showReadError={!runtimeErrors || Boolean(onBlockerPresentation)} reader={reader} locale={props.locale} surface={viewSurface} sessionId={props.sessionId} subagentTitles={subagentTitles} filter={runtimeErrors ? runtimeFilter : filter}/>{runtimeErrors && <RuntimeInteractionErrors reader={reader} locale={props.locale} showReadError={!onBlockerPresentation}
    filter={request => (!onBlockerPresentation || request.presentation !== "blocker") && (!filter || filter(request))}/>}{(children || panel) && <div className="assistant-input-stack" data-expanded={visible.some(request => !request.processed && request.presentation === "modal") || Boolean(panel)}>{(visible.some(request => !request.processed && request.presentation === "modal") || Boolean(panel)) && <div className="assistant-input-stack__extension"><AgentInteractionView reader={reader} locale={props.locale} surface="composer" sessionId={props.sessionId} subagentTitles={subagentTitles} filter={filter}/>{panel}</div>}<div className="assistant-input-stack__composer">{children}</div></div>}</>;
}

export function InteractionResultContent({event}: {event: SessionEvent}) {
  const metadata = responseMetadata(event);
  if (permissionWasCancelled(metadata)) return null;
  const pairs = questionAnswersFromEvent(event, metadata);
  return <InteractionResultSurface>{pairs ? <UserMessageQuestionAnswers pairs={pairs}/> : <div style={{whiteSpace: "pre-wrap", overflowWrap: "anywhere"}}>{event.parts[0]?.text ?? event.content}</div>}</InteractionResultSurface>;
}
function InteractionResultSurface({children}: {children: ReactNode}) {
  return <div className="assistant-message__user-bubble interaction-result-surface"><div className="assistant-message__user-content">{children}</div></div>;
}
