import type { BoardCard, PendingWorkRoundBlockers } from "../../types/projection";
import { useBoardScrollPosition } from "./useBoardScrollPosition";
import { getChangeProjection } from "../../lib/desktop";
import { OrchestrationControls } from "../orchestration/OrchestrationControls";
import type { AdoptionCandidate } from "../orchestration/store";
import { useDeskSurface } from "./useDeskSurface";
import { useDeskSidebar } from "./useDeskSidebar";
import type { WorkspacePlace } from "./useDeskLocation";
import { ProjectNavigation } from "./ProjectNavigation";
import { ProjectWork, type Work } from "../exploration/work";
import { BoardOverview } from "./BoardOverview";
import { ProjectChangeList } from "./ProjectChangeList";
import { BoardTimeFilter, useBoardTimeFilter } from "./BoardTimeFilter";
import "./board-query.scss";
import { WorkspacePanels } from "./WorkspaceRail";

import type { ApplicationCommandError } from "../../lib/errors";
import { useRef, useState, useEffect, useLayoutEffect, type ReactNode } from "react";
import { CloseIcon } from "../../components/ui/icons";
import { ProjectAccessMenu } from "./ProjectAccessMenu";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ChangeBoard, type ChangeBoardView } from "./ChangeBoard";
import type { CardActionRun } from "./useCardPreparation";
import type { Locale, Translation } from "../../i18n/locales";
import type { SessionSpace } from "../../types/session";
import type { BoardChange as Change, ChangeStage } from "../../types/change";
import type { Project } from "../../types/project";
import { type ChangeLifecycleOperationMap } from "./changeLifecycle";
import type { ChangeIdentityColors } from "./changeIdentityColors";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";

type ProjectBoardProps = {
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
  onOpenSettings: () => void;
  activeSessionSpace: SessionSpace;
  onOpenBehavior: (panel: "specs" | "principles") => void;
  onCloseBehavior: () => void;
  behaviorPanel: "specs" | "principles" | null;
  behaviorCount: number | null;
  behaviorLoading?: boolean;
  behaviorHeaderActions: ReactNode;
  behaviorContent: ReactNode;
  workspaceContent?: ReactNode;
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

export function ProjectBoard({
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
  onOpenSettings,
  activeSessionSpace,
  onOpenBehavior,
  onCloseBehavior,
  behaviorPanel,
  behaviorCount,
  behaviorLoading = true,
  behaviorHeaderActions,
  behaviorContent,
  workspaceContent,
  pendingApprovals = 0,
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
}: ProjectBoardProps) {
  const workspace = useWorkspaceOwner();
  const changeBoardView = useWorkspaceValue(project.id, state => state.board.view);
  const time = useBoardTimeFilter(project.id);
  const { canvasRef, rememberCard } = useBoardScrollPosition(project.id, JSON.stringify([changeBoardView, time.selection.start, time.selection.end]), !behaviorPanel);
  const [cancelledHeader, setCancelledHeader] = useState<HTMLDivElement | null>(null);
  const [boardRefresh, setBoardRefresh] = useState(0);
  const [adoptionDrag, setAdoptionDrag] = useState<AdoptionCandidate | null>(null);
  const [projectMenuOpen, setProjectMenuOpen] = useState(false);
  const sidebar = useDeskSidebar();
  const [drawer,setDrawer]=useState(false);
  const closeDrawerButton = useRef<HTMLButtonElement>(null);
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
  const [listOpen, setListOpen] = useState(false);
  const route=useWorkspaceValue(project.id,state=>state.route);
  const location = JSON.stringify([
    project.id, route.space, route.view, behaviorPanel, exploring ? work?.current : null,
    route.view === "board" ? (listOpen ? "all" : changeBoardView) : selectedChangeId,
  ]);
  const surface = useDeskSurface(location);
  const detailRead=useRef(0);
  useLayoutEffect(() => { setProjectMenuOpen(false); }, [sidebar.folded]);
  useLayoutEffect(() => {
    // If the destination took focus (e.g. the composer), leave it there. Otherwise
    // return focus before hiding a just-selected row from keyboard navigation.
    const active = document.activeElement;
    if (active instanceof HTMLElement && closeDrawerButton.current?.closest(".desk-drawer")?.contains(active)) {
      const origin = drawerOrigin.current;
      if (origin?.isConnected) origin.focus({ preventScroll: true });
      if (document.activeElement === active) active.blur();
    }
    setDrawer(false);
    setProjectMenuOpen(false);
  }, [route, project.id, work?.current.shelf, work?.current.experiment, work?.current.space]);
  useEffect(()=>{
    if(!drawer)return;
    closeDrawerButton.current?.focus({ preventScroll: true });
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented && !document.querySelector("dialog:modal,[role=dialog]")) closeDrawer();
    };
    document.addEventListener("keydown",escape);
    return ()=>document.removeEventListener("keydown",escape);
  },[drawer]);
  async function openChangeById(id: string) {
    const request = ++detailRead.current;
    const isCurrent = workspace.captureNavigation(project.id);
    const { change } = await getChangeProjection(project.id, id);
    if (request === detailRead.current && workspace.store.getState().selectedProjectId === project.id && isCurrent()) {
      onOpenChange(change);
    }
  }

  function openChangeBoard(view: ChangeBoardView) {
    workspace.chooseBoardView(project.id, view);
    setBoardRefresh((entry) => entry + 1);
    onCloseBehavior();
  }

  const boardVisible = activeSessionSpace === "changes" && !workspaceContent && !settingsOpen && !behaviorPanel;
  const listVisible = boardVisible && listOpen && changeBoardView === "current";
  function closeList() {
    setListOpen(false);
    const trigger = document.querySelector<HTMLElement>('.desk-level:not([inert]) [aria-controls="project-change-list-panel"]')
      ?? document.querySelector<HTMLElement>('.desk-rail [data-section="ship"]');
    trigger?.focus({ preventScroll: true });
  }
  const activeProjectTrigger = () => document.querySelector<HTMLElement>('[data-project-access-active="true"]');
  const projectAccess = <ProjectAccessMenu
    project={project}
    compact={sidebar.folded}
    open={projectMenuOpen}
    onOpenChange={setProjectMenuOpen}
    onReturn={() => { setProjectMenuOpen(false); onReturnRequest?.(activeProjectTrigger()); }}
    t={t}
  />;
  const filter = <BoardTimeFilter selection={time.selection} onChange={selection => {
    time.setSelection(selection);
    setBoardRefresh(entry => entry + 1);
  }} t={t} projectId={project.id} />;

  return (
    <ProjectWork.Provider value={work}>
    <section data-desk="true" data-desk-locale={locale} data-folded={sidebar.folded} className={`board-shell board-shell--${activeSessionSpace}`} data-space-focus={inSpace} data-board={boardVisible && !listVisible && changeBoardView === "current"} aria-label={`${project.name} ${t.board}`}>
      <WorkspacePanels projectId={project.id} focused={!!inSpace}>
        <ProjectNavigation {...{project:project.id,projectName:project.name,locale,t,work,area:activeSessionSpace,exploring:!!exploring,cancelled:changeBoardView==="cancelled",
          projectAccess,create:newConversation,settings:onOpenSettings,settingsDirectory,pendingApprovals,book:onOpenBehavior,board:(view) => { setListOpen(false); openChangeBoard(view); },
          resume:onResume,sidebar,menuOpen:projectMenuOpen,sessions:toggleDrawer,opened:drawer,
          listOpen: listVisible,
          all: () => { openChangeBoard("current"); setListOpen(true); },
          managed:<OrchestrationControls key={project.id} projectId={project.id} adoptionDrag={adoptionDrag} onAdoptionSettled={()=>setAdoptionDrag(null)} onOpenChange={openChangeById}/>
        }}/>
        <div className="board-workspace-surface" {...surface}>
          <main className={`board-main${listVisible ? " board-main--list" : ""}${workspaceContent ? " board-main--workspace" : ""}${settingsOpen ? " board-main--settings" : ""}`}>
            {settingsOpen ? settingsContent : (workspaceContent ? <div className="board-workspace-view">
            <div className={`board-main__feedback-slot${workspaceError || workspaceFeedback ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
              <ErrorProjection compact error={workspaceError} fallback={t.unknownError} title={t.errorTitle} />
              {workspaceFeedback}
            </div>
            <div className="board-workspace-view__content">{workspaceContent}</div>
          </div> : <>{behaviorPanel ? <header className="board-main__header workspace-page-header" data-tauri-drag-region>
            <div><h1 className="workspace-page-title">{behaviorPanel === "specs" ? t.specs : t.principles}</h1><span className="board-main__count">{behaviorCount ?? (behaviorLoading ? t.loading : "—")}</span></div>
            <div className="board-main__header-actions">{behaviorHeaderActions}</div>
          </header> : <header className="board-main__header workspace-page-header" data-tauri-drag-region>
            {changeBoardView === "cancelled"
              ? <div ref={setCancelledHeader}><h1 className="workspace-page-title">{changeStageLabel("Cancelled")}</h1></div>
              : <>
                <div><h1 className="workspace-page-title">{t.board}</h1></div>
                <div className="board-main__header-actions"><BoardOverview />{filter}</div>
              </>}
          </header>}
          <div className={`board-main__feedback-slot${error ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
            <ErrorProjection compact error={error} fallback={t.unknownError} title={t.errorTitle} />
          </div>
          <div className="board-main__content">
            {boardVisible && changeBoardView === "cancelled" && filter}
          <div ref={canvasRef} className={`board-main__canvas${behaviorPanel ? "" : " board-main__canvas--changes"}`}>
            {behaviorPanel ? behaviorContent : loadingChanges ? <div className="board-loading" aria-live="polite">{t.loading}</div> : <ChangeBoard
              locale={locale}
              refreshRevision={boardRefresh}
              view={changeBoardView}
              cancelledHeader={cancelledHeader}
              projectId={project.id}
              range={time.selection}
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
              onOpenChange={change => { rememberCard(change.id); onOpenChange(change); }}
              onOpenChangeById={openChangeById}
              onOpenBlocker={onOpenBlocker && ((id, blocker) => { rememberCard(id, true); onOpenBlocker(id, blocker); })}
              sessionDropChangeId={sessionDropChangeId}
              changeStageLabel={changeStageLabel}
              onInitialPage={onInitialBoardPage}
              onAdoptionDrag={setAdoptionDrag}
              t={t}
            />}
            </div></div></>)}
            <ProjectChangeList visible={listVisible} onClose={closeList} projectId={project.id} onOpenChange={onOpenChange} stageLabel={changeStageLabel} t={t} />
          </main>
          <div className="desk-edge" aria-hidden="true" />
          {drawer&&<button type="button" className="desk-dismiss" aria-label={t.close} tabIndex={-1} onClick={closeDrawer}/>}
          <div className="desk-drawer" role="region" aria-label={t.discussion} aria-hidden={!drawer} inert={!drawer}>
            <header><strong>{t.discussion}</strong><button ref={closeDrawerButton} type="button" aria-label={t.close} onClick={closeDrawer}><CloseIcon/></button></header>
            {chatRail}
          </div>
        </div>
      </WorkspacePanels>
      {overlays}
    </section></ProjectWork.Provider>
  );
}
