import type { BoardCard, PendingWorkRoundBlockers } from "../../types/projection";
import { useBoardScrollPosition } from "./useBoardScrollPosition";
import { getChangeProjection } from "../../lib/desktop";
import { OrchestrationControls } from "../orchestration/OrchestrationControls";
import type { AdoptionCandidate } from "../orchestration/store";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ProjectChangeList } from "./ProjectChangeList";
import { BoardTimeFilter, useBoardTimeFilter } from "./BoardTimeFilter";
import "./board-query.scss";
import { WorkspaceRail } from "./WorkspaceRail";
import type { ApplicationCommandError } from "../../lib/errors";
import { useState, type ReactNode } from "react";
import { DocumentAddIcon, BoardIcon, CancelledIcon, PrincipleIcon, SpecIcon, SettingsIcon } from "../../components/ui/icons";
import { IconButton } from "../../components/ui/IconButton";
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
  chatRail: ReactNode;
  settingsOpen: boolean;
  settingsContent?: ReactNode;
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
  chatRail,
  settingsOpen,
  settingsContent,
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
  const boardScroll = useBoardScrollPosition(project.id, JSON.stringify([changeBoardView, time.selection.start, time.selection.end]), !behaviorPanel);
  const [boardRefresh, setBoardRefresh] = useState(0);
  const [adoptionDrag, setAdoptionDrag] = useState<AdoptionCandidate | null>(null);

  function openChangeBoard(view: ChangeBoardView) {
    workspace.chooseBoardView(project.id, view);
    setBoardRefresh((entry) => entry + 1);
    onCloseBehavior();
  }

  return (
    <section className={`board-shell board-shell--${activeSessionSpace}${settingsOpen ? " board-shell--settings" : ""}`} aria-label={`${project.name} ${t.board}`}>
      <div className="board-shell__body">
        <WorkspaceRail side="left" label={t.projectWorkspace} closeLabel={t.close}><aside className="board-nav" aria-label={t.projectWorkspace} data-tauri-drag-region>
          <div className="board-nav__brand">
            <img className="sdable-brand-mark" src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" aria-hidden="true" />
            <strong>{t.brand}</strong>
          </div>
          <nav className="board-nav__links" aria-label={t.board}>
            <details className="board-nav__group" open>
              <DisclosureSummary className="board-nav__section-label"><span>{t.changes}</span></DisclosureSummary>
              <button type="button" data-guide-anchor="board" className={`board-nav__link${activeSessionSpace === "changes" && changeBoardView === "current" ? " board-nav__link--active" : ""}`} onClick={() => openChangeBoard("current")}><BoardIcon aria-hidden="true" /><span>{t.board}</span></button>
              <button type="button" className={`board-nav__link${activeSessionSpace === "changes" && changeBoardView === "cancelled" ? " board-nav__link--active" : ""}`} onClick={() => openChangeBoard("cancelled")}><CancelledIcon aria-hidden="true" /><span>{changeStageLabel("Cancelled")}</span></button>
            </details>
            <details className="board-nav__group" open>
              <DisclosureSummary className="board-nav__section-label"><span>{t.projectBehavior}</span></DisclosureSummary>
              <button type="button" className={`board-nav__link${activeSessionSpace === "principles" ? " board-nav__link--active" : ""}`} onClick={() => onOpenBehavior("principles")}><PrincipleIcon aria-hidden="true" /><span>{t.principles}</span></button>
              <button type="button" className={`board-nav__link${activeSessionSpace === "specs" ? " board-nav__link--active" : ""}`} onClick={() => onOpenBehavior("specs")}><SpecIcon aria-hidden="true" /><span>{t.specs}</span></button>
            </details>
          </nav>
          <div className="board-nav__footer">
            <OrchestrationControls key={project.id} projectId={project.id} adoptionDrag={adoptionDrag} onAdoptionSettled={() => setAdoptionDrag(null)} onOpenChange={id => getChangeProjection(project.id, id).then(projection => onOpenChange(projection.change))} />
            <button type="button" className={`board-nav__link${activeSessionSpace === "settings" ? " board-nav__link--active" : ""}`} onClick={onOpenSettings}><SettingsIcon aria-hidden="true" /><span>{t.settings}</span></button>
          </div>
        </aside></WorkspaceRail>
        <div className="board-workspace-surface">
          <main className={`board-main${workspaceContent ? " board-main--workspace" : ""}${settingsContent ? " board-main--settings" : ""}`}>
            {settingsContent ?? (workspaceContent ? <div className="board-workspace-view">
            <div className={`board-main__feedback-slot${workspaceError || workspaceFeedback ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
              <ErrorProjection compact error={workspaceError} fallback={t.unknownError} title={t.errorTitle} />
              {workspaceFeedback}
            </div>
            <div className="board-workspace-view__content">{workspaceContent}</div>
          </div> : <>{behaviorPanel ? <header className="board-main__header workspace-page-header">
            <div><h1 className="workspace-page-title">{behaviorPanel === "specs" ? t.specs : t.principles}</h1><span className="board-main__count">{behaviorCount ?? (behaviorLoading ? t.loading : "—")}</span></div>
            <div className="board-main__header-actions">{behaviorHeaderActions}</div>
          </header> : <header className="board-main__header workspace-page-header">
            <div><h1 className="workspace-page-title">{changeBoardView === "cancelled" ? changeStageLabel("Cancelled") : t.board}</h1></div>
            <div className="board-main__header-actions board-main__header-actions--changes">
              {changeBoardView === "current" && <IconButton purpose="assist" label={t.createChange} onClick={onCreateChange}><DocumentAddIcon size={16} aria-hidden="true" /></IconButton>}
            </div>
          </header>}
          <div className={`board-main__feedback-slot${error ? " board-main__feedback-slot--active" : ""}`} aria-live="polite">
            <ErrorProjection compact error={error} fallback={t.unknownError} title={t.errorTitle} />
          </div>
          <div className={`board-main__content${behaviorPanel ? "" : " board-main__content--changes"}`}>
            {!behaviorPanel && <BoardTimeFilter selection={time.selection} onChange={selection => { time.setSelection(selection); setBoardRefresh((entry) => entry + 1); }} t={t} />}
          <div ref={boardScroll} className={`board-main__canvas${behaviorPanel ? "" : " board-main__canvas--changes"}`}>
            {behaviorPanel ? behaviorContent : loadingChanges ? <div className="board-loading" aria-live="polite">{t.loading}</div> : <ChangeBoard
              locale={locale}
              refreshRevision={boardRefresh}
              view={changeBoardView}
              projectId={project.id}
              range={time.selection}
              selectedChangeId={selectedChangeId}
              identityColors={identityColors}
              linkedChangeId={linkedChangeId}
              onLinkChange={onLinkChange}
              onSelectChange={onSelectChange}
              pendingChangeOperations={pendingChangeOperations}
              isDraftRunnable={isDraftRunnable}
              onAdvanceDraft={onAdvanceDraft}
              onWorkRoundPlayback={onWorkRoundPlayback}
              onPrepareAccept={onPrepareAccept}
              onOpenChange={onOpenChange}
              onOpenBlocker={onOpenBlocker}
              sessionDropChangeId={sessionDropChangeId}
              changeStageLabel={changeStageLabel}
              onInitialPage={onInitialBoardPage}
              onAdoptionDrag={setAdoptionDrag}
              t={t}
            />}
            </div></div></>)}
            <ProjectChangeList projectId={project.id} visible={activeSessionSpace === "changes" && !workspaceContent && !settingsContent && !behaviorPanel} onOpenChange={onOpenChange} stageLabel={changeStageLabel} t={t} />
          </main>
          <WorkspaceRail side="right" label={t.discussion} closeLabel={t.close}>{chatRail}</WorkspaceRail>
        </div>
      </div>
      {overlays}
    </section>
  );
}
