import { conversationIdentity } from "./conversationIdentity";
import { CloseIcon, ConversationIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useProjectScope } from "../../state/project/useProjectStore";
import { useProjectPlanEntry } from "./useProjectPlanEntry";
import { useSessionNavigation } from "./useSessionNavigation";
import { useEffect, useMemo, type ReactNode } from "react";
import type { Locale, Translation } from "../../i18n/locales";
import type { BoardChange } from "../../types/change";
import type { AgentSession, SessionSpace } from "../../types/session";
import { sessionChangeId, sessionSubjectKey } from "../../lib/sessionScope";
import { useSessionActionExecutions } from "./useSessionActionExecutions";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { SubagentDetail } from "./SubagentDetail";
import { ReadOnlyConversation } from "./ReadOnlyConversation";
import { ReviewerReviewPopover } from "../evidence/ReviewerReviewPopover";
import { ReviewerContinuation } from "./ReviewerContinuation";
import { chatWorkspaceHeading } from "./workspaceHeaderPresentation";
import { workspaceStore, type ChatSurfaceState } from "../../state/workspace/workspaceStore";
import { ChangeWorkspaceTabs } from "./WorkspaceNavigation";
import { isEvidenceReviewSession, type EvidenceReviewBySessionId } from "./evidenceReviewPresentation";
import { useWorkRoundProjection } from "./useWorkRoundProjection";
import { useOptionalWorkRoundControl } from "./WorkRoundControlContext";
import { WorkRoundProgress, WorkRoundHistoryDiagnostic } from "./WorkRoundProgress";
import { newWorkRoundReading } from "./useWorkRoundReading";
import { useWorkRoundHistory } from "./useWorkRoundHistory";

type ProjectChatWorkspaceProps = {
  preview?: boolean;
  projectId?: string | undefined;
  embedded?: boolean | undefined;
  active?: boolean;
  chatSurface: ChatSurfaceState;
  selectedSession: AgentSession | null;
  viewedSubagent?: AgentSession | null;
  evidenceReviewBySessionId?: EvidenceReviewBySessionId;
  reviewRevision?: number;
  onReturnFromSubagent?: () => void;
  changes: Pick<BoardChange, "id" | "title">[];
  t: Translation;
  locale: Locale;
  sending: boolean;
  archivingSessionId: string | null;
  content: ReactNode;
  exploreAction?: ReactNode;
  backLabel?: string;
  returnLabel?: string | undefined;
  onBack: (space: SessionSpace) => void;
  onOpenDiscussion: () => void;
  onOpenDetail: () => void;
  onOpenPreview?: (() => void) | undefined;
  onOpenSession?: ((changeId: string, sessionId: string) => void) | undefined;
  onArchive: (session: AgentSession) => void;
};

export function ProjectChatWorkspace(props: ProjectChatWorkspaceProps) {
  const { chatSurface, selectedSession, changes, t, viewedSubagent, locale, reviewRevision = 0 } = props;
  const scope = useProjectScope(props.projectId ?? selectedSession?.projectId ?? null);
  useSessionActionExecutions(scope, props.preview && props.active ? selectedSession?.id ?? null : null);
  const projectPlanEntry = useProjectPlanEntry(scope, chatSurface.kind === "established" ? selectedSession : null, props.active !== false && !viewedSubagent);
  const navigation = useSessionNavigation(scope, chatSurface.kind === "established" ? chatSurface.sessionId : null, props.active !== false);
  const embeddedRound = useOptionalWorkRoundControl();
  const selectedChangeId = selectedSession && sessionChangeId(selectedSession);
  const roundScope = props.active !== false && !viewedSubagent && selectedSession && selectedChangeId &&
    navigation.value?.session.id === selectedSession.id && navigation.value.workRound
    ? { projectId: selectedSession.projectId, changeId: selectedChangeId } : undefined;
  const layerRound = useWorkRoundProjection(roundScope?.projectId ?? null, roundScope?.changeId ?? null,
    selectedSession?.revision ?? 0, null, !!props.returnLabel && !!roundScope);
  const workRound = embeddedRound ?? layerRound;
  const history = useWorkRoundHistory(roundScope?.projectId, roundScope?.changeId);
  const readingKey = selectedSession && selectedChangeId
    ? JSON.stringify([selectedSession.projectId, selectedChangeId, selectedSession.id]) : null;
  const reading = useMemo(() => {
    if (!readingKey) return newWorkRoundReading();
    let position = workspaceStore.workRoundReadings.get(readingKey);
    if (!position) {
      position = newWorkRoundReading();
      workspaceStore.workRoundReadings.set(readingKey, position);
    }
    return position;
  }, [readingKey]);
  useEffect(() => {
    if (props.active !== false && navigation.value?.session.id === selectedSession?.id && !navigation.value?.workRound) {
      Object.assign(reading, newWorkRoundReading());
    }
  }, [props.active, navigation.value, selectedSession?.id, reading, readingKey]);
  const control = workRound?.scope?.projectId === roundScope?.projectId && workRound?.value?.changeId === roundScope?.changeId ? workRound?.value ?? null : null;
  const workRoundProgress = roundScope && Boolean(history.value?.history.length)
    ? <WorkRoundProgress t={t} history={history} control={control} reading={reading}
      onOpenSession={(sessionId) => props.onOpenSession?.(roundScope.changeId, sessionId)} />
    : undefined;
  const workRoundDiagnostic = roundScope && history.error != null ? <WorkRoundHistoryDiagnostic t={t} history={history} /> : undefined;
  const sessionViews = navigation.value?.sessionViews;
  const pendingSession = chatSurface.kind === "draft" ? chatSurface.draft : null;
  const lifecycle = chatSurface.kind === "draft" ? "draft" : selectedSession ? "established" : "empty";
  const reviewer = selectedSession && (navigation.value?.evidenceReview || isEvidenceReviewSession(selectedSession, props.evidenceReviewBySessionId ?? {})) ? selectedSession : null;
  const sessionWarning = navigation.value?.workRound?.historical && !reviewer
    ? (locale === "zh-CN" ? "这是已完成工作轮次的历史会话；普通对话可用，但 ready/blocker 命令会被拦截，不会推进当前轮次。" : "This is a historical Session from a completed work round. Normal conversation remains available, but ready/blocker commands are intercepted and cannot advance the current round.")
    : undefined;
  const reviewerChangeId = reviewer ? sessionChangeId(reviewer) : null;
  const sessionTitle = reviewer ? t.evidenceReviewSession : lifecycle === "draft" ? t.newSession : selectedSession?.title ?? null;
  const sessionSpace = selectedSession?.sessionSpace ?? pendingSession?.sessionSpace ?? "changes";
  const subject = selectedSession?.subject ?? pendingSession?.subject ?? null;
  const independentContext = sessionSubjectKey(subject) ?? (sessionSpace === "specs" ? t.allSpecs : sessionSpace === "principles" ? t.allPrinciples : sessionSpace === "guide" ? t.scenarioGuide : sessionSpace === "settings" ? t.settingsTitle : null);
  const ownerChange = changes.find((change) => change.id === (subject?.kind === "change" ? subject.changeId : null)) ?? null;
  const instanceKey = conversationIdentity(scope, selectedSession?.id ?? null, pendingSession);
  const heading = chatWorkspaceHeading(ownerChange ? { title: ownerChange.title } : null, sessionTitle, t.discussion, independentContext);
  const tabs = ownerChange ? <ChangeWorkspaceTabs active="chat" change={ownerChange} canOpenChat t={t} onOpenDetail={props.onOpenDetail} onOpenChat={props.onOpenDiscussion} onOpenPreview={props.onOpenPreview} /> : null;
  const back = props.returnLabel
    ? <span className="conversation-mark"><ConversationIcon aria-hidden="true" />{t.conversationTitle}</span>
    : <button type="button" className="workspace-view-back" onClick={() => props.onBack(sessionSpace)} aria-label={props.backLabel ?? t.backToBoard} title={props.backLabel ?? t.backToBoard}><span aria-hidden="true">←</span></button>;
  const tools = tabs ?? props.exploreAction;
  const headerActions = props.returnLabel ? <div className="conversation-actions">
    {tools}
    <button type="button" className="conversation-close" title={props.returnLabel} aria-label={props.returnLabel}
      onClick={() => props.onBack(sessionSpace)}><CloseIcon size={16} aria-hidden="true" /><span>{props.returnLabel}</span></button>
  </div> : tools;
  return <div className="subagent-conversation-switch">
    {!viewedSubagent && navigation.error != null && <div role="status"><ErrorProjection error={navigation.error} locale={props.locale} /><ActionButton purpose="assist" disabled={navigation.loading} onClick={() => void navigation.retry()}>{props.locale === "zh-CN" ? "重试读取会话视图" : "Retry reading conversation views"}</ActionButton></div>}
    <div hidden={Boolean(viewedSubagent)}><ChatWorkspace active={props.active !== false && !viewedSubagent} embedded={props.embedded} key={instanceKey} scope={ownerChange ? "change" : "global"} changeContext={heading.context} changeContextTitle={heading.contextTitle} title={heading.title} chatLabel={t.discussion} backNavigation={back} viewTabs={headerActions} lifecycle={lifecycle} archiveDisabled={props.sending || Boolean(selectedSession && props.archivingSessionId === selectedSession.id)} archiveLabel={selectedSession && props.archivingSessionId === selectedSession.id ? t.archivingAgentSession : t.archiveAgentSession} compactSides={props.preview || !!props.returnLabel} onArchive={selectedSession && !props.preview ? () => props.onArchive(selectedSession) : undefined} projectPlanEntry={projectPlanEntry} sessionViews={sessionViews ?? []} workRoundProgress={workRoundProgress} workRoundLabel={t.workRoundProgress} actionsLabel={t.sessionActions} closeLabel={t.close}
      ideaScope={selectedSession && !reviewer && navigation.value?.session.id === selectedSession.id
        ? { project: selectedSession.projectId, session: selectedSession.id, zh: locale === "zh-CN" } : undefined}
      workRoundDiagnostic={workRoundDiagnostic} sessionWarning={sessionWarning} reviewAction={reviewer && <ReviewerReviewPopover reviewSessionId={reviewer.id} revision={reviewRevision} locale={locale} />}>
      {reviewer ? <ReadOnlyConversation session={reviewer} locale={locale} t={t}
        idleStatus={locale === "zh-CN" ? "无活动 Turn" : "No active Turn"}
        continuation={reviewerChangeId ? (refresh) => <ReviewerContinuation session={reviewer} changeId={reviewerChangeId}
          revision={reviewRevision + ":" + reviewer.revision} locale={locale} t={t} onRefresh={refresh} /> : undefined} /> : props.content}
    </ChatWorkspace></div>
    {viewedSubagent && <SubagentDetail active={props.active !== false} key={viewedSubagent.id} session={viewedSubagent}
      locale={locale} t={t} onReturn={props.onReturnFromSubagent ?? (() => {})} />}
  </div>;
}
