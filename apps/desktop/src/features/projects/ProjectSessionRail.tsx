import { Concept } from "../../components/ui/Concept";
import { useSessionNavigationPage } from "./useSessionNavigationPage";
import { useSessionActivity } from "./useSessionActivity";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useRailChangePage, type RailChangeIdentity } from "./useRailChangePage";
import { ChangePageControls } from "./ChangePageControls";
import { AgentIntentPreview } from "../../components/agent/AgentIntentPreview";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type DragEvent, type MouseEventHandler, type PointerEvent, type ReactNode } from "react";
import { NewSessionIcon, SettingsIcon, CheckCircleIcon, CircleHintIcon, CircleIcon, SubtractIcon, PauseIcon, StopFilledIcon, CancelledIcon } from "../../components/ui/icons";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import type { Translation } from "../../i18n/locales";
import type { AgentSession, SessionSpace } from "../../types/session";
import { ActionButton } from "../../components/ui/ActionButton";
import { sessionBelongsTo, sessionChangeId } from "../../lib/sessionScope";
import { SessionRail, useRailScroll } from "./SessionRail";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { GlobalDiscussionRail } from "./GlobalDiscussionRail";
import { RunningChangesRail } from "./RunningChangesRail";
import { changeBelongsInSessionRail, sessionRailIndicator } from "./sessionRailPresentation";
import { changeIdentityStyle, type ChangeIdentityColors } from "./changeIdentityColors";
import { useRecordChangeIdentityColors } from "./useChangeIdentityColors";
import { isEvidenceReviewSession, type EvidenceReviewBySessionId } from "./evidenceReviewPresentation";
import { workRoundRailSummary, type WorkRoundStatusIcon } from "./workRoundPresentation";
import "./workRoundPresentation.scss";

const SESSION_LIMIT = 5;
const PROJECT_SESSION_BATCH_SIZE = 10;

function orderedByIds<T extends { id: string }>(items: T[], order: string[]) {
  const positions = new Map(order.map((id, index) => [id, index]));
  return [...items].sort((left, right) => (positions.get(left.id) ?? Number.MAX_SAFE_INTEGER) - (positions.get(right.id) ?? Number.MAX_SAFE_INTEGER));
}

type ProjectSessionRailProps = {
  activeSpace: SessionSpace;
  behaviorSpace: "specs" | "principles" | null;
  projectId: string;
  sessions: AgentSession[];
  evidenceReviewBySessionId?: EvidenceReviewBySessionId;
  initializedSessions: AgentSession[];
  behaviorSessions: AgentSession[];
  selectedChangeId: string | null;
  identityColors?: ChangeIdentityColors;
  linkedChangeId?: string | null;
  onLinkChange?: (changeId: string | null) => void;
  connectedSessionId: string | null;
  viewedSubagentId?: string | null | undefined;
  completionReminders?: ReadonlySet<string>;
  onUnreadChange?: (unread: boolean) => void;
  pendingSessions?: ReadonlySet<string>;
  permissionCounts?: Record<string, number>;
  changeOrder: string[];
  sessionOrder: Record<string, string[]>;
  collapsedChanges: Record<string, boolean>;
  expandedChanges: Record<string, boolean>;
  t: Translation;
  intentReady: (scene: "changesNewSession" | "changeNewSession" | "specsNewSession" | "principlesNewSession" | "guideNewSession" | "settingsNewSession") => boolean;
  agentConfigurationRequired: boolean;
  onConfigureAgent: () => void;
  openPendingOverallSession: (space: "guide" | "settings") => void;
  openPendingBehaviorSession: MouseEventHandler<HTMLButtonElement>;
  openNewSession: MouseEventHandler<HTMLButtonElement>;
  selectBehaviorSession: (session: AgentSession) => void;
  selectOverallSession: (space: "guide" | "settings", sessionId: string) => void;
  selectProjectSession: (sessionId: string, legacy: boolean) => void;
  selectSubagent?: (session: AgentSession, parent?: Pick<AgentSession, "id" | "subject">) => void;
  selectRailChange: (changeId: string) => void;
  selectRailSession: (changeId: string, sessionId: string) => void;
  onOpenBlocker?: (changeId: string, blockerId: string) => void;
  toggleCollapsed: (changeId: string, collapsed: boolean) => void;
  toggleExpanded: (changeId: string, expanded: boolean) => void;
  startChangeDrag: (event: DragEvent<HTMLElement>, changeId: string) => void;
  startSessionDrag: (event: DragEvent<HTMLElement>, changeId: string, sessionId: string) => void;
  enterChangeDrag: (changeId: string) => void;
  enterSessionDrag: (event: DragEvent<HTMLElement>, changeId: string, sessionId: string, order: string[]) => void;
  dropChange: (event: DragEvent<HTMLElement>) => void;
  dropSession: (event: DragEvent<HTMLElement>) => void;
  endDrag: () => void;
  startNewSessionPointer: (event: PointerEvent<HTMLButtonElement>) => void;
  moveNewSessionPointer: (event: PointerEvent<HTMLButtonElement>) => void;
  finishNewSessionPointer: (event: PointerEvent<HTMLButtonElement>) => void;
  cancelNewSessionPointer: (event: PointerEvent<HTMLButtonElement>) => void;
};

function SessionIndicator({ active, completionPending = false, legacy = false, attention = false, pending = false, t }: {
  active: boolean; completionPending?: boolean; legacy?: boolean; attention?: boolean; pending?: boolean; t: Translation;
}) {
  const indicator = sessionRailIndicator(active, completionPending);
  const notice = pending ? t.agentAwaitingHuman : attention ? t.sessionNeedsAttention : null;
  if (!indicator && !legacy && !notice) return null;
  return <span className="global-work-item__indicator">
    {indicator ? <span className={`global-work-item__${indicator}`} title={indicator === "running" ? t.sessionRunning : t.sessionCompletionPending} aria-label={indicator === "running" ? t.sessionRunning : t.sessionCompletionPending} /> : legacy ? <span className="global-work-item__legacy" title={t.legacySessions} aria-label={t.legacySessions} /> : null}
    {notice && <span className="global-work-item__attention" title={notice} aria-label={notice} />}
  </span>;
}

function ApprovalCount({ count, t }: { count: number; t: Translation }) {
  return count > 0 ? <small className="global-work-item__approval" aria-label={t.pendingApprovals(count)}>{t.pendingApprovals(count)}</small> : null;
}

function ActivityReadError({ error, retry, t }: { error: unknown; retry: () => void; t: Translation }) {
  return error == null ? null : <div role="alert">
    <ErrorProjection compact error={error} fallback={t.unknownError} />
    <ActionButton purpose="assist" onClick={retry}>{t.changePageRetry}</ActionButton>
  </div>;
}

function WorkRoundStatusMark({ icon }: { icon: WorkRoundStatusIcon }) {
  const shape = icon === "loading"
    ? <span className="chat-change-group__work-round-spinner" />
    : icon === "pending" ? <CircleHintIcon size={12} />
    : icon === "notSubmitted" ? <SubtractIcon size={12} />
    : icon === "awaitingReview" ? <CircleIcon size={12} />
    : icon === "pass" ? <CheckCircleIcon size={12} />
    : icon === "pause" ? <PauseIcon size={12} />
    : icon === "stop" ? <StopFilledIcon size={12} />
    : <CancelledIcon size={12} />;
  return <span className="chat-change-group__work-round-icon" data-work-round-icon={icon} aria-hidden="true">{shape}</span>;
}

type NewSessionProps = Pick<ProjectSessionRailProps, "t" | "intentReady" | "agentConfigurationRequired" | "onConfigureAgent"
  | "startNewSessionPointer" | "moveNewSessionPointer" | "finishNewSessionPointer" | "cancelNewSessionPointer"> & {
  trigger: Parameters<ProjectSessionRailProps["intentReady"]>[0];
  onClick: MouseEventHandler<HTMLButtonElement>;
  pointer: boolean;
  primary?: boolean;
};

export function NewSessionButton(props: NewSessionProps) {
  const { t, trigger, pointer, onClick } = props;
  const className = props.primary ? "chat-rail-new-session button-cmp--flat" : "chat-rail-new-session";
  if (props.agentConfigurationRequired || !props.intentReady(trigger)) {
    return <ActionButton type="button" className={className} purpose="entry" onClick={props.onConfigureAgent}
      title={t.configureAgent} aria-label={t.configureAgent}>
      <SettingsIcon size={16} aria-hidden="true" /><span>{t.configureAgent}</span>
    </ActionButton>;
  }
  return <AgentIntentPreview trigger={trigger}>
    <ActionButton type="button" className={className} purpose="entry" onClick={onClick}
      title={t.newSession} aria-label={t.newSession} data-draggable={pointer || undefined}
      onPointerDown={pointer ? props.startNewSessionPointer : undefined} onPointerMove={pointer ? props.moveNewSessionPointer : undefined}
      onPointerUp={pointer ? props.finishNewSessionPointer : undefined} onPointerCancel={pointer ? props.cancelNewSessionPointer : undefined}>
      <NewSessionIcon size={16} aria-hidden="true" /><span>{t.newSession}</span>
    </ActionButton>
  </AgentIntentPreview>;
}

export function ProjectSessionRail(props: ProjectSessionRailProps) {
  const [collapsedProjectGroups, setCollapsedProjectGroups] = useState<Record<string, boolean>>({});
  const workspace = useWorkspaceOwner();
  const search = useWorkspaceValue(props.projectId, state => state.railSearch);
  const scroll = useRailScroll(props.projectId, props.activeSpace);
  const [runningAreaCollapsed, setRunningAreaCollapsed] = useState(false);
  const [runningHeight, setRunningHeight] = useState<number | null>(null);
  const [expandedSubagents, setExpandedSubagents] = useState<Record<string, boolean>>({});
  const [visibleSubagents, setVisibleSubagents] = useState<Record<string, number>>({});
  const observedChildCounts = useRef<Record<string, number>>({});
  const touchedSubagents = useRef<Set<string>>(new Set());
  const projectGroupCollapsed = collapsedProjectGroups[props.projectId] ?? false;
  const changeQuery = useRailChangePage(props.projectId, props.activeSpace === "changes");
  const sessionPage = useSessionNavigationPage(props.projectId, props.activeSpace === "changes", props.sessionOrder.project?.[0]);
  useEffect(() => {
    setRunningAreaCollapsed(false);
    setRunningHeight(null);
  }, [props.projectId]);
  const recordIdentityColors = useRecordChangeIdentityColors(props.projectId);
  useEffect(() => {
    if (changeQuery.page) recordIdentityColors(changeQuery.page.items.map(item => item.change));
  }, [changeQuery.page, recordIdentityColors]);
  const { activeSpace, behaviorSpace, sessions, initializedSessions, behaviorSessions, selectedChangeId, connectedSessionId, completionReminders, changeOrder, sessionOrder, collapsedChanges, expandedChanges, t } = props;
  const railPage = changeQuery.page;
  const railSessions = useMemo(() => {
    const rows = new Map((railPage?.sessions ?? []).map(row => [row.session.id, row]));
    for (const session of sessions) {
      const row = rows.get(session.id);
      if (row && session.revision >= row.session.revision) rows.set(session.id, { ...row, session });
    }
    return rows;
  }, [railPage, sessions]);
  const reviews = props.evidenceReviewBySessionId ?? {};
  const isReview = (session: AgentSession) => railSessions.get(session.id)?.evidenceReview || isEvidenceReviewSession(session, reviews);
  const railInitialized = [...railSessions.values()].map(row => row.session);
  const groupsById = new Map(railPage?.items.map(item => [item.change.id, item]));
  const boundWorkRoundSessionIds = new Set<string>();
  for (const { workRound } of groupsById.values()) for (const sessionId of workRound?.boundSessionIds ?? []) boundWorkRoundSessionIds.add(sessionId);
  const localRailSessions = useRef<{ projectId: string; seen: Set<string> } | null>(null);
  useEffect(() => {
    if (activeSpace !== "changes" || !railPage) return;
    if (localRailSessions.current?.projectId !== props.projectId) {
      localRailSessions.current = { projectId: props.projectId, seen: new Set() };
    }
    const seen = localRailSessions.current.seen;
    const changes = new Set(railPage.items.map(item => item.change.id));
    const represented = new Set(railPage.sessions.map(row => row.session.id));
    for (const { workRound } of railPage.items) {
      for (const id of workRound?.boundSessionIds ?? []) represented.add(id);
    }
    let refresh = false;
    const published = new Map(sessions.map(session => [session.id, session]));
    const established = new Set(initializedSessions.map(session => session.id));
    for (const session of sessions) {
      if (!established.has(session.id) && !session.parentSessionId) continue;
      const parent = session.parentSessionId ? published.get(session.parentSessionId) : session;
      const changeId = parent && sessionChangeId(parent);
      if (!changeId || !changes.has(changeId) || seen.has(session.id)) continue;
      if (parent && (isEvidenceReviewSession(parent, reviews) || boundWorkRoundSessionIds.has(parent.id))) continue;
      seen.add(session.id);
      if (!represented.has(session.id)) refresh = true;
    }
    if (refresh) changeQuery.retry();
  }, [activeSpace, props.projectId, railPage, initializedSessions, sessions, changeQuery.retry]);
  const childrenByParent = new Map<string, AgentSession[]>();
  const pageRows = sessionPage.value?.sessions ?? [];
  const visibleFamilyRows = activeSpace === "changes"
    ? [...railInitialized, ...pageRows.flatMap(row => row.children ?? [])]
    : sessions;
  for (const session of visibleFamilyRows) {
    const parentId = session.parentSessionId;
    if (!parentId) continue;
    if (session.status === "archived" || boundWorkRoundSessionIds.has(session.id) || isReview(session)) continue;
    const children = childrenByParent.get(parentId) ?? [];
    children.push(session);
    childrenByParent.set(parentId, children);
  }
  for (const children of childrenByParent.values()) children.sort((a, b) =>
    (a.delegatedOrder ?? Number.MAX_SAFE_INTEGER) - (b.delegatedOrder ?? Number.MAX_SAFE_INTEGER) || a.id.localeCompare(b.id));
  const scope = useProjectScope(props.projectId);
  const overallSessions = useMemo(
    () => activeSpace === "guide" || activeSpace === "settings"
      ? initializedSessions.filter((session) => !session.parentSessionId && sessionBelongsTo(session, activeSpace, null))
      : [],
    [activeSpace, initializedSessions],
  );
  const railChangeIds = useMemo(
    () => new Set((changeQuery.page?.items ?? []).map((item) => item.change).filter(changeBelongsInSessionRail).map((change) => change.id)),
    [changeQuery.page],
  );
  const activitySessionIds = useMemo(() => {
    const ids = new Set<string>();
    const includeFamily = (session: { id: string }) => {
      ids.add(session.id);
      for (const child of childrenByParent.get(session.id) ?? []) ids.add(child.id);
    };
    if (activeSpace === "guide" || activeSpace === "settings") {
      for (const session of overallSessions) includeFamily(session);
    } else if (behaviorSpace && activeSpace === behaviorSpace) {
      for (const session of behaviorSessions) includeFamily(session);
    } else {
      for (const row of pageRows) includeFamily(row.session);
      for (const session of railInitialized) {
        const changeId = sessionChangeId(session);
        if (!changeId || !railChangeIds.has(changeId) || session.parentSessionId || session.status === "archived") continue;
        if (boundWorkRoundSessionIds.has(session.id) || isReview(session)) continue;
        includeFamily(session);
      }
    }
    return [...ids];
  }, [activeSpace, behaviorSpace, overallSessions, behaviorSessions, pageRows, railInitialized, railChangeIds, boundWorkRoundSessionIds, isReview, childrenByParent]);
  const { activity: sessionActivity, error: activityError, retry: retryActivity } = useSessionActivity(scope, activitySessionIds);
  // Completion events are app-wide. Only promote reminders belonging to this project's rail.
  const hasUnread = activitySessionIds.some(id => completionReminders?.has(id) &&
    !sessionActivity[id] && !childrenByParent.get(id)?.some(child => sessionActivity[child.id]) &&
    !visibleFamilyRows.some(item => item.id === id && item.parentSessionId));
  const { onUnreadChange } = props;
  useLayoutEffect(() => { onUnreadChange?.(hasUnread); }, [hasUnread, onUnreadChange]);
  const activeSession = (id: string) => Boolean(sessionActivity[id] || childrenByParent.get(id)?.some(child => sessionActivity[child.id]));
  const currentSessionId = connectedSessionId ? props.viewedSubagentId ?? connectedSessionId : null;
  const rowProps = (id: string, modifier = "") => ({
    className: `global-work-item${modifier}${currentSessionId === id ? " global-work-item--current" : ""}`,
    "aria-current": currentSessionId === id ? "page" as const : undefined,
  });
  useEffect(() => {
    const next: Record<string, number> = {};
    for (const [parentId, children] of childrenByParent) {
      next[parentId] = children.length;
      if (!observedChildCounts.current[parentId] && children.length && connectedSessionId === parentId && !touchedSubagents.current.has(parentId)) {
        setExpandedSubagents((current) => ({ ...current, [parentId]: true }));
      }
    }
    observedChildCounts.current = next;
  }, [sessions, railSessions, sessionPage.value, activeSpace, connectedSessionId]);
  const withSubagents = (parent: Pick<AgentSession, "id"> & Partial<Pick<AgentSession, "subject">>, row: ReactNode) => {
    const children = childrenByParent.get(parent.id) ?? [];
    if (!children.length) return <div key={parent.id}>{row}</div>;
    const expanded = expandedSubagents[parent.id] ?? false;
    const visibleCount = visibleSubagents[parent.id] ?? PROJECT_SESSION_BATCH_SIZE;
    return <div className="subagent-rail-group" key={parent.id}>
      <div className="subagent-rail-group__parent">{row}<button type="button" className="subagent-rail-group__toggle" aria-expanded={expanded} aria-label={expanded ? t.collapseSessions : t.expandSessions} onClick={() => { touchedSubagents.current.add(parent.id); setExpandedSubagents((current) => ({ ...current, [parent.id]: !expanded })); }}><DisclosureChevron /></button></div>
      {expanded && <div className="subagent-rail-group__children">{children.slice(0, visibleCount).map((child) => {
        const title = child.delegatedTask ?? child.title ?? t.untitledSession;
        return <button type="button" key={child.id} {...rowProps(child.id, " global-work-item--subagent")} onClick={() => props.selectSubagent?.(child, parent.subject === undefined ? undefined : { id: parent.id, subject: parent.subject })} title={title}>
        <span className="global-work-item__title"><span className="subagent-rail-group__icon" aria-hidden="true">↳</span><span>{title}</span></span>
        <SessionIndicator active={activeSession(child.id)} attention={Boolean(child.lastError)} t={t} />
      </button>; })}{children.length > visibleCount && <button type="button" className="chat-change-group__more" onClick={() => setVisibleSubagents((current) => ({ ...current, [parent.id]: visibleCount + PROJECT_SESSION_BATCH_SIZE }))}>{t.showMoreSessions}</button>}</div>}
    </div>;
  };
  const createSession = (trigger: NewSessionProps["trigger"], onClick: NewSessionProps["onClick"], pointer: boolean) =>
    <NewSessionButton {...props} trigger={trigger} pointer={pointer} onClick={onClick} />;
  if (activeSpace === "guide" || activeSpace === "settings") {
    const title = activeSpace === "guide" ? t.scenarioGuide : t.settingsTitle;
    const create = createSession(activeSpace === "settings" ? "settingsNewSession" : "guideNewSession", () => props.openPendingOverallSession(activeSpace), false);
    return <SessionRail space={activeSpace} label={`${title} ${t.discussion}`} newSessionControl={create}>
      <div ref={scroll} className={`chat-session-scroll${overallSessions.length === 0 ? " chat-session-scroll--empty" : ""}`}><ActivityReadError error={activityError} retry={retryActivity} t={t} />{overallSessions.length > 0 && <div className="chat-session-rail__items">{overallSessions.map((session) => {
        return withSubagents(session, <button type="button" {...rowProps(session.id)} onClick={() => props.selectOverallSession(activeSpace, session.id)}>
          <span className="global-work-item__title"><span>{session.title ?? t.untitledSession}</span></span>
          <ApprovalCount count={props.permissionCounts?.[session.id] ?? 0} t={t} /><SessionIndicator active={activeSession(session.id)} completionPending={completionReminders?.has(session.id) ?? false} attention={Boolean(session.lastError)} t={t} />
        </button>);
      })}</div>}</div>
    </SessionRail>;
  }
  if (behaviorSpace && activeSpace === behaviorSpace) {
    const title = behaviorSpace === "specs" ? t.specs : t.principles;
    const create = createSession(behaviorSpace === "specs" ? "specsNewSession" : "principlesNewSession", props.openPendingBehaviorSession, true);
    return <SessionRail space={behaviorSpace} label={`${title} ${t.discussion}`} newSessionControl={create}>
      <div ref={scroll} className={`chat-session-scroll${behaviorSessions.length === 0 ? " chat-session-scroll--empty" : ""}`}><ActivityReadError error={activityError} retry={retryActivity} t={t} />{behaviorSessions.length > 0 && <div className="chat-session-rail__items">{behaviorSessions.map((session) => {
        return withSubagents(session, <button type="button" {...rowProps(session.id)} onClick={() => props.selectBehaviorSession(session)}>
          <span className="global-work-item__title" title={session.title ?? t.untitledSession}><span>{session.title ?? t.untitledSession}</span></span>
          <ApprovalCount count={props.permissionCounts?.[session.id] ?? 0} t={t} /><SessionIndicator active={activeSession(session.id)} completionPending={completionReminders?.has(session.id) ?? false} attention={Boolean(session.lastError)} t={t} />
        </button>);
      })}</div>}</div>
    </SessionRail>;
  }

  const orderedChanges = orderedByIds([...groupsById.values()].map(item => item.change).filter(changeBelongsInSessionRail), changeOrder);
  const pinnedChanges: RailChangeIdentity[] = [];
  const scrollChanges: RailChangeIdentity[] = [];
  let pendingReplies = 0;
  for (const change of orderedChanges) {
    const workRound = groupsById.get(change.id)?.workRound;
    if (change.stage === "Running" && workRound?.round && workRound.round.role !== "closed"
      && (workRound.working || workRound.awaitingHuman || workRound.executorWait)) {
      pinnedChanges.push(change);
      pendingReplies += workRound.pendingBlockers?.count ?? 0;
    } else {
      scrollChanges.push(change);
    }
  }
  const hasChangeGroups = orderedChanges.length > 0;
  const globalSessions = orderedByIds(pageRows.map(row => row.session), sessionOrder.project ?? []);
  const create = <div className="chat-new-session-control" data-guide-anchor="new-session">{createSession("changesNewSession", props.openNewSession, true)}</div>;
  const renderChangeGroup = (change: RailChangeIdentity) => {
    const workRound = groupsById.get(change.id)?.workRound ?? null;
    const boundSessionIds = new Set(workRound?.boundSessionIds ?? []);
    const allSessions = orderedByIds(railInitialized.filter((session) => !session.parentSessionId && !isReview(session) && sessionChangeId(session) === change.id && session.status !== "archived" && !boundSessionIds.has(session.id)), sessionOrder[change.id] ?? []);
    const collapsed = collapsedChanges[change.id] ?? false;
    const expanded = expandedChanges[change.id] ?? false;
    const visibleSessions = expanded ? allSessions : allSessions.slice(0, SESSION_LIMIT);
    const identityColor = props.identityColors?.[change.id];
    return <section className={`chat-change-group${selectedChangeId === change.id ? " chat-change-group--selected" : ""}${props.linkedChangeId === change.id ? " change-identity--linked" : ""}`} draggable key={change.id} data-change-identity={identityColor} style={changeIdentityStyle(identityColor)} onMouseEnter={() => props.onLinkChange?.(change.id)} onMouseLeave={() => props.onLinkChange?.(null)} onFocusCapture={() => props.onLinkChange?.(change.id)} onBlurCapture={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) props.onLinkChange?.(null); }} onDragStart={(event) => props.startChangeDrag(event, change.id)} onDragOver={(event) => event.preventDefault()} onDragEnter={() => props.enterChangeDrag(change.id)} onDrop={props.dropChange} onDragEnd={props.endDrag}>
      <div className="chat-change-group__header">
        <button type="button" className="chat-change-group__title" aria-expanded={!collapsed} onClick={() => props.toggleCollapsed(change.id, collapsed)} title={change.title}>
          <span className="chat-change-group__title-text"><Concept kind="change" display="icon" />{change.title}</span>
          <span className="chat-change-group__grip" aria-hidden="true">⠿</span>
        </button>
      </div>
      {workRound && (() => {
        const status = workRoundRailSummary(t, workRound);
        if (!status) return null;
        const { review, target } = status;
        const current = target?.kind === "session" && currentSessionId === target.sessionId;
        const open = target?.kind === "blocker" ? () => props.onOpenBlocker?.(change.id, target.blockerId)
          : target?.kind === "executor" ? props.onConfigureAgent
          : target?.kind === "session" ? () => props.selectRailSession(change.id, target.sessionId) : undefined;
        return <button type="button" className="chat-change-group__work-round"
          aria-current={current ? "page" : undefined} disabled={!open} onClick={open}
          data-activity={status.kind} data-working={status.working || undefined}
          title={workRound.pendingBlockers?.firstTitle ?? status.activity.accessibleLabel}
          aria-label={`${status.activity.accessibleLabel}, ${review.accessibleLabel}`}>
          <span className="chat-change-group__work-round-column" data-work-round-column="activity">
            <WorkRoundStatusMark icon={status.activity.icon} />
            <span className="chat-change-group__work-round-text">{status.activity.label}</span>
          </span>
          {" "}
          <span className="chat-change-group__work-round-column" data-work-round-column="review">
            <WorkRoundStatusMark icon={review.icon} />
            <span className="chat-change-group__work-round-text">{review.label}</span>
          </span>
        </button>;
      })()}
      {!collapsed && allSessions.length > 0 && <div className="chat-session-rail__items">{visibleSessions.map((session) => {
        const title = session.title ?? t.untitledSession;
        return withSubagents(session, <button type="button" draggable {...rowProps(session.id)} onClick={() => props.selectRailSession(change.id, session.id)} onDragStart={(event) => props.startSessionDrag(event, change.id, session.id)} onDragOver={(event) => { event.preventDefault(); event.stopPropagation(); }} onDragEnter={(event) => props.enterSessionDrag(event, change.id, session.id, allSessions.map((item) => item.id))} onDrop={props.dropSession} onDragEnd={props.endDrag}>
          <span className="global-work-item__title"><span style={{ opacity: session.createdStage && session.createdStage !== change.stage ? 0.6 : 1 }} title={title}>{title}</span></span>
          <ApprovalCount count={props.permissionCounts?.[session.id] ?? 0} t={t} /><SessionIndicator active={activeSession(session.id)} completionPending={completionReminders?.has(session.id) ?? false} attention={Boolean(session.lastError)} t={t} />
        </button>);
      })}</div>}
      {!collapsed && allSessions.length > SESSION_LIMIT && <button type="button" className="chat-change-group__more" onClick={() => props.toggleExpanded(change.id, expanded)}>{expanded ? t.showFewerSessions : t.showAllSessions(allSessions.length)}</button>}
    </section>;
  };
  return <SessionRail space="changes" label={t.discussion} newSessionControl={create}>
    <div className="changes-rail-content">
      {pinnedChanges.length > 0 && <RunningChangesRail key={props.projectId} title={t.railCurrentWork}
        projectId={props.projectId} height={runningHeight} setHeight={setRunningHeight}
        pending={pendingReplies > 0 ? t.railPendingReplies(pendingReplies) : null} resizeHint={t.railResizeWork}
        collapsed={runningAreaCollapsed} onToggle={() => setRunningAreaCollapsed((collapsed) => !collapsed)}>
        {pinnedChanges.map(renderChangeGroup)}
      </RunningChangesRail>}
      <div ref={scroll} className="chat-session-scroll" aria-busy={changeQuery.loading}>
        <ActivityReadError error={activityError} retry={retryActivity} t={t} />
        {scrollChanges.length > 0 && <div className="chat-change-list">{scrollChanges.map(renderChangeGroup)}</div>}
        <ChangePageControls query={changeQuery} t={t} />
        <GlobalDiscussionRail key={props.projectId} t={t} page={sessionPage} sessions={globalSessions}
          search={search} setSearch={next => workspace.searchRail(props.projectId, next)}
          separated={hasChangeGroups} collapsed={projectGroupCollapsed} scroll={scroll}
          onToggle={() => setCollapsedProjectGroups(current => ({ ...current, [props.projectId]: !projectGroupCollapsed }))}
          surfaceEdit={id => connectedSessionId === id || activeSession(id) || props.pendingSessions?.has(id) ||
            Boolean(props.permissionCounts?.[id]) || Boolean(childrenByParent.get(id)?.some(child =>
              child.id === currentSessionId || child.lastError || props.permissionCounts?.[child.id]))}
          editIndicator={edits => <SessionIndicator active={false}
            completionPending={edits.some(edit => completionReminders?.has(edit.id))} t={t} />}
          renderSession={session => {
            const legacy = session.sessionSpace === null;
            const title = session.title ?? t.untitledSession;
            return withSubagents({ id: session.id, subject: null }, <button type="button"
              {...rowProps(session.id, legacy ? " global-work-item--legacy" : "")}
              onClick={() => props.selectProjectSession(session.id, legacy)}>
              <span className="global-work-item__title" title={title}><span>{title}</span></span>
              <ApprovalCount count={props.permissionCounts?.[session.id] ?? 0} t={t} />
              <SessionIndicator active={activeSession(session.id)} completionPending={completionReminders?.has(session.id) ?? false} legacy={legacy} attention={Boolean(session.lastError)} pending={props.pendingSessions?.has(session.id) ?? false} t={t} />
            </button>);
          }} />
      </div>
    </div>
  </SessionRail>;
}
