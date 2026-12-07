import { useProjectScope } from "../../state/project/useProjectStore";
import type { ReactNode } from "react";
import { agentTurnStateLabels, enumLabel } from "../../i18n/enumLabels";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation, Locale } from "../../i18n/locales";
import type { AgentSession } from "../../types/session";
import { projectExecutionFeedback } from "../chat/executionFeedback";
import { AgentHistoryStatus } from "../chat/AgentHistoryStatus";
import { AssistantThread } from "../chat/AssistantThread";
import { SessionViews } from "./SessionViews";
import { useAgentHistory } from "./useAgentHistory";
import { useAgentTurns } from "./useAgentTurns";
import "./subagentDetail.scss";

type Props = {
  session: AgentSession;
  locale: Locale;
  t: Translation;
  delegation?: { parentSessionId: string; task: string | null } | undefined;
  idleStatus?: string;
  continuation?: ((refresh: () => void) => ReactNode) | undefined;
};

export function ReadOnlyConversation({ session, locale, t, delegation, idleStatus, continuation }: Props) {
  const projectScope = useProjectScope(session.projectId);
  const { turns, errors } = useAgentTurns([session.id], String(session.revision), t.unknownError, session.projectId);
  const error = errors[session.id] ?? null;
  const history = useAgentHistory({
    projectScope,
    session,
    enabled: true,
    refreshKey: String(session.revision),
    visibleSessionId: () => session.id,
    onGovernanceRead: async () => {},
  });
  const visibleTurns = turns.filter((turn) => turn.sessionId === session.id);
  const latest = [...visibleTurns].sort((a, b) => b.startedAtMs - a.startedAtMs)[0];
  const running = latest && ["starting", "running", "cancelling"].includes(latest.status);
  const status = latest ? enumLabel(agentTurnStateLabels, latest.status, locale) : session.lastError ? enumLabel(agentTurnStateLabels, "failed", locale) : idleStatus ?? enumLabel(agentTurnStateLabels, "starting", locale);
  const failure = error ?? latest?.error ?? session.lastError;
  const executionFeedback = projectExecutionFeedback({ sessionId: session.id, turn: latest,
    submissionPending: false, isRunning: Boolean(running), history: history.history });
  const thread = <div className="subagent-detail__thread"><AssistantThread executionFeedback={executionFeedback} projectId={session.projectId} sessionId={session.id} readOnly delegatedParentSessionId={delegation?.parentSessionId} events={history.events} contextPreparation={history.contextPreparation} internalRetry={history.internalRetry} governanceEvents={history.visibleGovernanceEvents} historyContent={() => <AgentHistoryStatus hideEstablishing={executionFeedback.hideEstablishing} hideLoading={executionFeedback.ownsWaiting || history.events.length > 0} hideNotStarted={executionFeedback.ownsWaiting || history.events.length > 0} history={history.history} readError={history.readError} governanceEvents={[]} locale={locale} onRetry={history.retry} />} hideEmptyHistory={history.history?.kind !== "loaded"} hasEarlier={history.hasMore} loadingEarlier={history.loadingEarlier} earlierError={history.earlierError} onLoadEarlier={history.loadEarlier} onLoadMessageParts={history.loadMessageParts} onCopyMessage={history.copyMessageText} turns={visibleTurns} turn={latest} emptyLabel={t.chatEmpty} inputPlaceholder="" sendLabel={t.agentSend} planLabel={t.agentPlan} toolRunningLabel={t.agentToolRunning} toolCompleteLabel={t.agentToolComplete} stopLabel={t.agentStop} composerIdentity={`readonly:${session.id}`} composerKey={`readonly:${session.id}`} isRunning={Boolean(running)} editLabel={t.agentEditMessage} editCancelLabel={t.agentEditCancel} agents={[]} agent={session.adapter} agentLabel={t.agentPicker} onAgentChange={() => {}} model={session.model ?? ""} modelLabel={t.agentModel} reasoningEffort={session.reasoningEffort ?? ""} reasoningEffortLabel={t.agentReasoningEffort} speedLabel={t.agentSpeed} standardSpeedLabel={t.agentStandardSpeed} fastSpeedLabel={t.agentFastSpeed} permissionMode="requestApproval" permissionModeLabel={t.agentPermissionMode} requestApprovalLabel={t.agentPermissionRequestApproval} approveForMeLabel={t.agentPermissionApproveForMe} fullAccessLabel={t.agentPermissionFullAccess} onPermissionModeChange={() => {}} attachmentLabel={t.chatAttachment} removeAttachmentLabel={t.chatRemoveAttachment} copyLabel={t.copy} locale={locale} />{continuation?.(() => void history.refreshMaterials())}</div>;
  return <>
    <div><div className="subagent-detail__meta"><span>{session.adapter} · {session.model ?? t.agentModel}</span><span role="status">{status}</span></div>
      {delegation?.task && <p className="subagent-detail__task">{delegation.task}</p>}
      {failure && <ErrorProjection error={failure} locale={locale} compact />}</div>
    <SessionViews definition={{ records: history.definitionPlans, identity: session.projectId + ":" + session.id, locale,
      revisionEvents: history.events, revisionTurns: visibleTurns, readOnly: true,
      revisionSource: { projectId: session.projectId, sessionId: session.id },
      materialRead: history.materialRead, retainMaterials: history.retainMaterials, retryMaterials: history.retryMaterials, refreshMaterials: history.refreshMaterials,
      initiativeMaterials: history.initiativeMaterials,
      renderActions: () => <small>{locale === "zh-CN" ? "此会话中的方案记录只供阅读。" : "Proposal records in this conversation are read only."}</small> }}>
      {thread}
    </SessionViews>
  </>;
}
