import type { BoardCard, PendingWorkRoundBlockers } from "../../types/projection";
import type { BoardOrigin } from "./useBoardScrollPosition";
import { getChangeProjection } from "../../lib/desktop";
import { OrchestrationControls } from "../orchestration/OrchestrationControls";
import type { AdoptionCandidate } from "../orchestration/store";
import { useDeskSurface } from "./useDeskSurface";
import { useDeskSidebar } from "./useDeskSidebar";
import type { WorkspacePlace } from "./useDeskLocation";
import { ProjectNavigation } from "./ProjectNavigation";
import type { Work } from "../exploration/work";
import { ProjectWorkProvider } from "../exploration/WorkMention";
import { ProjectBoard } from "./ProjectBoard";
import { WorkspacePanels } from "./WorkspaceRail";

import type { ApplicationCommandError } from "../../lib/errors";
import { useRef, useState, useEffect, useLayoutEffect, type ReactNode } from "react";
import { ProjectVision } from "./ProjectVision";
import { ConversationIcon, PrincipleIcon, SpecIcon, GuideIcon, PersonIcon } from "../../components/ui/icons";
import { ProjectAccessMenu } from "./ProjectAccessMenu";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { CardActionRun } from "./useCardPreparation";
import type { Locale, Translation } from "../../i18n/locales";
import type { SessionSpace } from "../../types/session";
import type { BoardChange as Change, ChangeStage } from "../../types/change";
import type { ChangeListPage, Project } from "../../types/project";
import { type ChangeLifecycleOperationMap } from "./changeLifecycle";
import type { ChangeIdentityColors } from "./changeIdentityColors";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";

type ProjectDeskProps = {
  project: Project;
  work?: Work;
  onResume?: (place: WorkspacePlace) => boolean;
  newConversation?: ReactNode;
  loadingChanges: boolean;
  selectedChangeId: string | null;
  identityColors?: ChangeIdentityColors;
  linkedChangeId?: string | null;
  onLinkChange?: (changeId: string | null) => void;
  changeStageLabel: (stage: ChangeStage) => string;
  onSelectChange: (changeId: string) => void;
  pendingChangeOperations: ChangeLifecycleOperationMap;
  isDraftRunnable: (change: Change) => boolean;
  onAdvanceDraft: (change: Change) => void;
  onWorkRoundPlayback: (item: BoardCard, playing: boolean, commandId: string) => Promise<unknown>;
  onPrepareAccept: (change: Change, run: CardActionRun) => void;
  onOpenChange: (change: Change) => void;
  onOpenBlocker?: ((changeId: string, blocker: PendingWorkRoundBlockers) => void) | undefined;
  sessionDropChangeId: string | null;
  onCreateChange: () => void;
  onExplore?: (() => void) | undefined;
  exploring?: boolean;
  inSpace?: boolean;
  resources?: ReactNode;
  onOpenSettings: () => void;
  activeSessionSpace: SessionSpace;
  onOpenBehavior: (panel: "specs" | "principles") => void;
  onOpenChangeList: (view: ChangeListPage) => void;
  behaviorPanel: "specs" | "principles" | null;
  behaviorCount: number | null;
  behaviorLoading?: boolean;
  behaviorHeaderActions: ReactNode;
  behaviorContent: ReactNode;
  workspaceContent?: ReactNode;
  conversation?: ReactNode;
  unread?: boolean;
  pendingApprovals?: number;
  chatRail: ReactNode;
  settingsOpen: boolean;
  settingsDirectory?: ReactNode;
  settingsContent?: ReactNode;
  onReturnRequest?: ((trigger: HTMLElement | null) => void) | undefined;
  onInitialBoardPage?: ((stage: ChangeStage, error: unknown | null) => void) | undefined;
  overlays?: ReactNode;
  error?: string | ApplicationCommandError | null;
  workspaceError?: string | ApplicationCommandError | null;
  workspaceFeedback?: ReactNode;
  t: Translation;
  locale?: Locale;
};

export function ProjectDesk({
  project,
  loadingChanges,
  selectedChangeId,
  identityColors,
  linkedChangeId,
  onLinkChange,
  changeStageLabel,
  onSelectChange,
  pendingChangeOperations,
  isDraftRunnable,
  onAdvanceDraft,
  onWorkRoundPlayback,
  onPrepareAccept,
  onOpenChange,
  onOpenBlocker,
  sessionDropChangeId,
  onCreateChange,
  work, onResume, newConversation, exploring, inSpace,
  resources, onOpenSettings,
  activeSessionSpace,
  onOpenBehavior,
  onOpenChangeList,
  behaviorPanel,
  behaviorCount,
  behaviorLoading = true,
  behaviorHeaderActions,
  behaviorContent,
  workspaceContent,
  conversation, unread = false, pendingApprovals = 0,
  chatRail,
  settingsOpen,
  settingsDirectory,
  settingsContent,
  onReturnRequest,
  onInitialBoardPage,
  overlays,
  error,
  workspaceError,
  workspaceFeedback,
  t,
  locale = "zh-CN",
}: ProjectDeskProps) {
  const workspace = useWorkspaceOwner();
  const boardOrigin = useRef<BoardOrigin | null>(null);
  const [adoptionDrag, setAdoptionDrag] = useState<AdoptionCandidate | null>(null);
  const [projectMenuOpen, setProjectMenuOpen] = useState(false);
  const shelf = exploring ? work?.current.shelf : undefined;
  const sidebar = useDeskSidebar(settingsOpen || !!inSpace || shelf === "sky" || shelf === "archived" || shelf === "all");
  const [drawer,setDrawer]=useState(false);
  const drawerOrigin = useRef<HTMLElement | null>(null);
  const closeDrawer = () => {
    setDrawer(false);
    const origin = drawerOrigin.current;
    if (origin?.isConnected) origin.focus({ preventScroll: true });
  };
  const toggleDrawer = () => {
    if (drawer) return closeDrawer();
    drawerOrigin.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setDrawer(true);
  };
  const route=useWorkspaceValue(project.id,state=>state.route);
  const layer = useWorkspaceValue(project.id, state => state.conversation);
  const conversationOrigin = useRef<HTMLElement | null>(null);
  const conversationPanel = useRef<HTMLElement>(null);
  const covered = Boolean(layer);
  useLayoutEffect(() => {
    if (covered) {
      const active = document.activeElement;
      if (active instanceof HTMLElement && active.closest("main.board-main, .desk-create")) {
        conversationOrigin.current = active;
      } else if (active?.closest(".desk-drawer")) {
        conversationOrigin.current = drawerOrigin.current;
      }
      if (!conversationPanel.current?.contains(active)) conversationPanel.current?.focus({ preventScroll: true });
    } else {
      if (document.activeElement === document.body && conversationOrigin.current?.isConnected)
        conversationOrigin.current.focus({ preventScroll: true });
      conversationOrigin.current = null;
    }
  }, [covered]);
  const location = JSON.stringify([
    project.id, route.space, route.view, behaviorPanel, exploring ? work?.current : null,
    selectedChangeId,
  ]);
  const surface = useDeskSurface(location);
  const detailRead=useRef(0);
  useLayoutEffect(() => { setProjectMenuOpen(false); }, [sidebar.folded]);
  useLayoutEffect(() => {
    if (sidebar.compact) setDrawer(false);
    setProjectMenuOpen(false);
  }, [route, layer, project.id, work?.current.shelf, work?.current.experiment, work?.current.space]);
  useEffect(()=>{
    if(!drawer)return;

    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !document.querySelector("[role=menu],[role=listbox]") && !event.defaultPrevented && !event.isComposing && !document.querySelector("dialog:modal,[role=dialog]")) {
        event.preventDefault();
        closeDrawer();
      }
    };
    document.addEventListener("keydown",escape);
    return ()=>document.removeEventListener("keydown",escape);
  },[drawer]);
  useEffect(() => {
    if (!layer || drawer) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing || event.repeat ||
        document.querySelector("dialog:modal, [role=dialog], [role=menu], [role=listbox]")) return;
      const current = workspace.read(project.id);
      if (current.conversation !== layer) return;
      event.preventDefault();
      if (current.chatSurface.kind === "established" && current.chatSurface.subagent) {
        workspace.selectChat(project.id, { kind: "established", sessionId: current.chatSurface.sessionId });
      } else {
        workspace.closeConversation(project.id);
      }
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [workspace, project.id, layer, drawer]);
  async function openChangeById(id: string) {
    const request = ++detailRead.current;
    const isCurrent = workspace.captureNavigation(project.id);
    const { change } = await getChangeProjection(project.id, id);
    if (request === detailRead.current && workspace.store.getState().selectedProjectId === project.id && isCurrent()) {
      onOpenChange(change);
    }
  }

  const boardVisible = activeSessionSpace === "changes" && route.view === "board" && !workspaceContent && !settingsOpen && !behaviorPanel;
  const activeProjectTrigger = () => document.querySelector<HTMLElement>('[data-project-access-active="true"]');
  const zh = locale === "zh-CN";
  const needsReply = work?.catalog.conversations.some(item => item.pending);
  const discussionLabel = [t.conversationTitle, pendingApprovals ? t.pendingApprovals(pendingApprovals) :
    needsReply && (zh ? "待我处理" : "Needs me"), unread && t.sessionCompletionPending].filter(Boolean).join(" · ");
  const projectItem = (label: string, icon: ReactNode, action: () => void) =>
    <button type="button" className="project-access-menu__return" onClick={() => { setProjectMenuOpen(false); action(); }}>
      {icon}<span>{label}</span>
    </button>;
  const projectAccess = <ProjectAccessMenu
    project={project}
    compact={sidebar.folded}
    open={projectMenuOpen}
    onOpenChange={setProjectMenuOpen}
    onReturn={() => { setProjectMenuOpen(false); onReturnRequest?.(activeProjectTrigger()); }}
    t={t}>
    <ProjectVision key={project.id} projectId={project.id} locale={locale} t={t} />
    {projectItem(t.principles, <PrincipleIcon />, () => onOpenBehavior("principles"))}
    {projectItem(t.specs, <SpecIcon />, () => onOpenBehavior("specs"))}
    {work && projectItem(t.scenarioGuide, <GuideIcon />, () => work.go({ shelf: "guide" }))}
    {work && projectItem(zh ? "合作者" : "Collaborators", <PersonIcon />, () => work.go({ shelf: "profiles" }))}
  </ProjectAccessMenu>;
  const feedback = <div className={`board-main__feedback-slot${error ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
    <ErrorProjection compact error={error} fallback={t.unknownError} title={t.errorTitle} />
  </div>;

  function renderPage() {
    if (settingsOpen) return settingsContent;
    if (workspaceContent) return (
      <div className="board-workspace-view">
        <div className={`board-main__feedback-slot${workspaceError || workspaceFeedback ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
          <ErrorProjection compact error={workspaceError} fallback={t.unknownError} title={t.errorTitle} />
          {workspaceFeedback}
        </div>
        <div className="board-workspace-view__content">{workspaceContent}</div>
      </div>
    );
    if (behaviorPanel) return <>
      <header className="board-main__header workspace-page-header" data-tauri-drag-region>
        <div>
          <h1 className="workspace-page-title">{behaviorPanel === "specs" ? t.specs : t.principles}</h1>
          <span className="board-main__count">{behaviorCount ?? (behaviorLoading ? t.loading : "—")}</span>
        </div>
        <div className="board-main__header-actions">{behaviorHeaderActions}</div>
      </header>
      {feedback}
      <div className="board-main__content">
        <div className="board-main__canvas">{behaviorContent}</div>
      </div>
    </>;
    return (
      <ProjectBoard
        listOpen={route.view === "allChanges"}
        onList={open => onOpenChangeList(open ? "allChanges" : "board")}
        managed={<OrchestrationControls key={project.id} projectId={project.id} adoptionDrag={adoptionDrag}
          onAdoptionSettled={() => setAdoptionDrag(null)} onOpenChange={openChangeById} />}
        view={route.view === "cancelled" ? "cancelled" : "current"}
        origin={boardOrigin}
        loading={loadingChanges}
        feedback={feedback}
        locale={locale}
        projectId={project.id}
        selectedChangeId={selectedChangeId}
        identityColors={identityColors}
        linkedChangeId={linkedChangeId}
        onLinkChange={onLinkChange}
        onCreateChange={onCreateChange}
        onSelectChange={onSelectChange}
        pendingChangeOperations={pendingChangeOperations}
        isDraftRunnable={isDraftRunnable}
        onAdvanceDraft={onAdvanceDraft}
        onWorkRoundPlayback={onWorkRoundPlayback}
        onPrepareAccept={onPrepareAccept}
        onOpenChange={onOpenChange}
        onOpenChangeById={openChangeById}
        onOpenBlocker={onOpenBlocker}
        sessionDropChangeId={sessionDropChangeId}
        changeStageLabel={changeStageLabel}
        onInitialPage={onInitialBoardPage}
        onAdoptionDrag={setAdoptionDrag}
        t={t}
      />
    );
  }

  return (
    <ProjectWorkProvider value={work}>
    <section data-desk="true" data-desk-locale={locale} data-folded={sidebar.folded} className={`board-shell board-shell--${activeSessionSpace}`} data-space-focus={inSpace} data-board={boardVisible} aria-label={project.name}>
      <WorkspacePanels projectId={project.id} focused={!!inSpace}>
        <ProjectNavigation {...{project:project.id,projectName:project.name,locale,t,work,area:activeSessionSpace,exploring:!!exploring,
          resources,projectAccess,create:newConversation,settings:onOpenSettings,settingsDirectory,
          openChangeList:onOpenChangeList,resume:onResume,sidebar
        }}/>
        <div className="board-workspace-surface" data-sessions={drawer || undefined} {...surface}>
          <main inert={!!conversation} className={`board-main${workspaceContent ? " board-main--workspace" : ""}${settingsOpen ? " board-main--settings" : ""}`}>
            {renderPage()}
          </main>
          {conversation && <section ref={conversationPanel} tabIndex={-1} className="board-main board-main--workspace conversation-layer" aria-label={t.conversationTitle}>
            {conversation}
          </section>}
          <div className="desk-edge" aria-hidden="true" />
          <button type="button" className="desk-conversations" data-conversations-trigger
            data-pending={pendingApprovals > 0 || needsReply || undefined} data-unread={unread || undefined}
            title={discussionLabel} aria-label={discussionLabel} aria-expanded={drawer} aria-controls="project-sessions"
            onClick={toggleDrawer}><ConversationIcon size={18} /></button>
          {drawer && sidebar.compact && <button type="button" className="desk-dismiss" aria-label={t.close} tabIndex={-1} onClick={closeDrawer}/>}
          <div id="project-sessions" className="desk-drawer" role="region" aria-label={t.conversationTitle} aria-hidden={!drawer} inert={!drawer}>
            <header><strong>{t.conversationTitle}</strong></header>
            {chatRail}
          </div>
        </div>
      </WorkspacePanels>
      {overlays}
    </section></ProjectWorkProvider>
  );
}
