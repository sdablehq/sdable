import { sessionAccessInUse } from "../../lib/sessionAccessProjection";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { ApplicationCommandError } from "../../lib/errors";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { locales, type Locale } from "../../i18n/locales";
import type { AgentHistoryState, SessionEvent } from "../../types/session";
import { InteractionMessageDetails } from "./InteractionMessageDetails";
import { permissionWasCancelled, responseMetadata } from "./interactionTimeline";
import { questionAnswersFromEvent, UserMessageQuestionAnswers } from "./UserMessageDisclosure";
import { classifyGovernanceEvent, governanceDisplayKey, necessaryGovernanceEvents } from "./governancePresentation";
import "./agentHistoryStatus.scss";

type Props = {
  history: AgentHistoryState | null;
  hideEstablishing?: boolean;
  hideLoading?: boolean;
  hideNotStarted?: boolean;
  readError?: ApplicationCommandError | null;
  governanceEvents: SessionEvent[];
  locale: Locale;
  onRetry: () => void;
  renderEventCapabilities?: (eventId: string) => import("react").ReactNode;
};

export function AgentHistoryStatus({ hideEstablishing = false, hideLoading = false, hideNotStarted = false, history, readError, governanceEvents, locale, onRetry, renderEventCapabilities }: Props) {
  const t = locales[locale];
  const records = necessaryGovernanceEvents(governanceEvents);
  const stopRequested = locale === "zh-CN" ? "已请求停止" : "Stop requested";
  const hasStopRequest = records.some(event => classifyGovernanceEvent(event).kind === "stopRequested");
  const inUse = history?.kind === "unavailable" && sessionAccessInUse(readError);
  const establishing = history?.kind === "establishing";
  const loading = history === null || establishing;
  const notice = history === null ? hideLoading ? null : t.agentHistoryLoading
    : establishing ? hideEstablishing ? null : t.agentHistoryEstablishing
    : history.kind === "notStarted" ? hideNotStarted ? null : t.agentHistoryNotStarted
    : history.kind === "partial" ? locale === "zh-CN"
      ? "已显示保存在本机的消息。更早的记录还需从原会话读取。"
      : "Showing messages saved on this device. Check the original session for earlier messages."
    : history.kind === "resumeOnly" ? t.agentHistoryResumeOnly
    : history.kind === "unavailable" ? inUse
      ? locale === "zh-CN" ? "Provider 报告此会话正被其他运行实例占用，暂时无法读取历史。占用释放后，可重试读取原会话。"
        : "The Provider reported that another instance is using this session. Retry reading the original session after it is released."
      : t.agentHistoryUnavailable
    : null;
  if (!notice && records.length === 0) return null;
  return <section className="agent-history" aria-label={t.agentHistoryLabel}>
    {notice && <div className={loading ? "agent-history__loading" : "agent-history__notice"} role="status">
      <span>{notice}{loading && <span className="assistant-generation__dots agent-history__ellipsis" aria-hidden="true"><i /><i /><i /></span>}</span>
      {history?.kind === "partial" && <ActionButton purpose="assist" onClick={onRetry}>
        {locale === "zh-CN" ? "读取早期记录" : "Load earlier history"}
      </ActionButton>}
      {history?.kind === "unavailable" && <>
        {(readError || history.reason) && <ErrorProjection error={readError ?? history.reason} fallback={notice}
          {...(!readError ? { summary: notice } : {})} locale={locale} compact />}
        {history.retryable && <ActionButton purpose="assist" onClick={onRetry}>{inUse ? locale === "zh-CN" ? "重试读取" : "Retry reading" : t.retry}</ActionButton>}
      </>}
    </div>}
    {records.length > 0 && <details className="agent-history__governance">
      <DisclosureSummary>{t.agentGovernanceRecords} <span>{records.length}</span>{hasStopRequest && <span> · {stopRequested}</span>}</DisclosureSummary>
      <p>{t.agentGovernanceSeparate}</p>
      {records.map((event) => {
        const presentation = classifyGovernanceEvent(event);
        const response = presentation.kind === "interaction";
        const metadata = responseMetadata(event);
        const answers = questionAnswersFromEvent(event, metadata);
        const key = governanceDisplayKey(event);
        return <article key={key} className={`agent-history__record${response ? " agent-history__record--response" : ""}`}>
          {presentation.kind === "stopRequested" ? <>
            <h4>{stopRequested}</h4>
            <p>{locale === "zh-CN" ? "停止请求已保存；这不证明执行已经停止。" : "The stop request was saved; this does not confirm execution has stopped."}</p>
            {!presentation.targetKnown && <small>{locale === "zh-CN" ? "请求未记录具体目标轮次。" : "The request did not record a specific target turn."}</small>}
          </> : permissionWasCancelled(metadata) ? <InteractionMessageDetails event={event} kind="result" locale={locale}/>
            : response ? <div className="assistant-message__user-bubble"><div className="assistant-message__user-content">
            {answers ? <UserMessageQuestionAnswers pairs={answers} />
              : <div className="agent-history__response-literal">{event.parts.filter(part => part.kind === "text").map(part => part.text).join("") || event.content}</div>}
          </div></div> : <>
            <h4>{event.kind === "humanCommand" || event.kind === "userMessage" ? t.agentGovernanceHuman : t.agentGovernanceNotice}</h4>
            {presentation.kind === "unknown" && <small className="agent-history__unknown">{locale === "zh-CN"
              ? "历史内容的类型或完整语义尚未确认；保留原文。" : "Historical type or complete meaning is unconfirmed; original text is preserved."}</small>}
            <small className="agent-history__source">{locale === "zh-CN" ? "来源" : "Source"}: {event.source ?? (locale === "zh-CN" ? "未知" : "Unknown")}</small>
            {presentation.kind === "confirmation"
              ? <div className="agent-history__response-literal">{event.parts.filter(part => part.kind === "text").map(part => part.text).join("") || event.content}</div>
              : <MarkdownView content={event.content} />}
          </>}
          {renderEventCapabilities?.(event.eventId)}
        </article>;
      })}
    </details>}
  </section>;
}
