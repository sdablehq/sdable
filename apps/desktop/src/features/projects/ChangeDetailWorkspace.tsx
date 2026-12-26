import { Activity, useEffect, useState, type ReactNode } from "react";
import { getChangeGitGraph } from "../../lib/desktop";
import { IconButton } from "../../components/ui/IconButton";
import { CheckCircleIcon, CliIcon, RefreshIcon, SpecIcon, TextIcon } from "../../components/ui/icons";
import { LoadingState } from "../../components/ui/LoadingState";
import { GitMaterialChangeNotice } from "../../components/ui/GitMaterialChangeNotice";
import { isGitMaterialChange, type GitMaterialChange } from "../../lib/lifecycleResult";
import { changeGitGraphCache } from "./changeGitGraphCache";
import { groupChangeDetailSections, type ChangeDetailSectionId, type ChangeDetailTabId } from "./changeDetailPresentation";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { CommitIdentity } from "../../components/ui/CommitIdentity";
import { CopyCommitButton } from "../../components/ui/CopyCommitButton";
import { shortCommit } from "../../lib/commitIdentity";
import { useLocale } from "../../i18n";
import type { ChangeGitGraph, ChangeStage } from "../../types/change";
import "./changeGitGraph.css";

const GIT_HEAD_LABEL = "HEAD";
const GIT_OBSERVATION_LABEL = "OBSERVED";
const GIT_DIRTY_LABEL = "DIRTY";
type GitGraphState =
  | { status: "loading" }
  | { status: "ready" }
  | { status: "changed"; projectId: string; changeId: string; change: GitMaterialChange }
  | { status: "unknown" };

const tabIcons = { definition: TextIcon, requirements: CheckCircleIcon, runtime: CliIcon, history: SpecIcon };

type DetailSection = {
  id: ChangeDetailSectionId;
  label: string;
  content: ReactNode;
};

type ChangeDetailViewState = {
  activeTab: ChangeDetailTabId;
  scrollTop: number;
};

type ChangeDetailWorkspaceProps = {
  changeId: string;
  stage: ChangeStage;
  sections: DetailSection[];
  actions?: ReactNode;
  summary?: ReactNode;
  tabLabels: Record<ChangeDetailTabId, string>;
  labels: {
    stageBook: string;
    sections: string;
  };
  viewState: ChangeDetailViewState;
  onViewStateChange: (state: ChangeDetailViewState) => void;
};

type DraftGitSummaryProps = {
  projectId: string;
  changeId: string;
  revision: number;
};

export function DraftGitSummary({ projectId, changeId, revision }: DraftGitSummaryProps) {
  const [gitGraphState, setGitGraphState] = useState<GitGraphState>({ status: "loading" });
  const [lastObservation, setLastObservation] = useState<{ projectId: string; changeId: string; graph: ChangeGitGraph }>();
  const [gitHistoryOpen, setGitHistoryOpen] = useState(false);
  const [refreshRevision, setRefreshRevision] = useState(0);
  const { locale, t: gitCopy } = useLocale();

  useEffect(() => {
    let active = true;
    setGitGraphState({ status: "loading" });
    void changeGitGraphCache.read(changeId, revision, () => getChangeGitGraph(projectId, changeId), refreshRevision > 0).then(
      (graph) => { if (active) {
        setLastObservation({ projectId, changeId, graph });
        setGitGraphState({ status: "ready" });
      } },
      (reason: unknown) => { if (active) setGitGraphState(isGitMaterialChange(reason) ? { status: "changed", projectId, changeId, change: reason } : { status: "unknown" }); },
    );
    return () => { active = false; };
  }, [projectId, changeId, revision, refreshRevision]);

  const observed = lastObservation?.projectId === projectId && lastObservation.changeId === changeId ? lastObservation.graph : null;
  const changed = gitGraphState.status === "changed" && gitGraphState.projectId === projectId && gitGraphState.changeId === changeId ? gitGraphState.change : null;
  const gitGraph = gitGraphState.status === "ready" || changed ? observed : null;

  return <>
    <div className="change-git-inline">
      <div className={`change-git-summary${!gitGraph ? " is-unknown" : gitGraph.currentCommit === gitGraph.observationCommit ? " is-current" : " is-drifted"}`} aria-live="polite" aria-busy={gitGraphState.status === "loading"}>
        <i aria-hidden="true" />
        {gitGraph ? <button type="button" aria-label={gitCopy.changeGitHistoryTitle} title={gitCopy.changeGitLastRead} onClick={() => setGitHistoryOpen(true)}>
          {gitGraph.currentCommit === gitGraph.observationCommit ? gitCopy.changeGitCurrent : gitGraph.commitsAhead === null ? gitCopy.changeGitDifferent : gitCopy.changeGitAdvanced(gitGraph.commitsAhead)}
        </button> : <span>{gitGraphState.status === "loading" ? <LoadingState inline label={gitCopy.loading} /> : gitCopy.changeGitUnknown}</span>}
      </div>
      <IconButton purpose="assist" label={gitCopy.checkGit} disabled={gitGraphState.status === "loading"} onClick={() => setRefreshRevision((revision) => revision + 1)}><RefreshIcon size={14} aria-hidden="true" /></IconButton>
    </div>
    {changed && <GitMaterialChangeNotice change={changed}>
      {observed && <>{gitCopy.changeGitLastRead} <CommitIdentity commit={observed.currentCommit} locale={locale} /></>}
    </GitMaterialChangeNotice>}
    {gitHistoryOpen && gitGraph && <Dialog className="change-git-dialog"><section className="confirmation-card change-git-dialog__card" role="dialog" aria-modal="true" aria-labelledby="change-git-history-title">
      <DialogCloseButton label={gitCopy.close} onClick={() => setGitHistoryOpen(false)} />
      <header><div><h2 id="change-git-history-title">{gitCopy.changeGitHistoryTitle}</h2><p className="muted">branch: {gitGraph.refName}</p></div><span>{gitGraph.dirty ? GIT_DIRTY_LABEL : GIT_OBSERVATION_LABEL}</span></header>
      <ol className={`change-git-graph${gitGraph.currentCommit === gitGraph.observationCommit ? " is-current" : " is-drifted"}`}>
        {gitGraph.commits.map((commit) => <li className={`${commit.current ? "is-head" : ""} ${commit.observed ? "is-observed" : ""}`} key={commit.commit}>
          <span className="change-git-graph__rail" aria-hidden="true"><i /></span>
          <span className="change-git-graph__message">{commit.summary}<small>{shortCommit(commit.commit)}</small></span>
          <span className="change-git-graph__markers">{commit.current && <b className="change-git-graph__marker--head">{GIT_HEAD_LABEL}</b>}{commit.observed && <b className="change-git-graph__marker--observed">{GIT_OBSERVATION_LABEL}</b>}<CopyCommitButton commit={commit.commit} locale={locale} /></span>
        </li>)}
      </ol>
    </section></Dialog>}
  </>;
}

export function ChangeDetailWorkspace({
  changeId,
  stage,
  sections,
  actions,
  summary,
  tabLabels,
  labels,
  viewState,
  onViewStateChange,
}: ChangeDetailWorkspaceProps) {
  const tabs = groupChangeDetailSections(stage, sections);
  const selectedTab = tabs.find((tab) => tab.id === viewState.activeTab) ?? tabs[0];
  if (!selectedTab) throw new Error(`Change Detail has no sections for ${stage}`);
  const [enteredTabs, setEnteredTabs] = useState<ReadonlySet<ChangeDetailTabId>>(() => new Set([selectedTab.id]));
  useEffect(() => {
    setEnteredTabs(current => current.has(selectedTab.id) ? current : new Set(current).add(selectedTab.id));
  }, [selectedTab.id]);

  useEffect(() => { onViewStateChange(viewState); }, [changeId]);

  function openTab(id: ChangeDetailTabId) {
    onViewStateChange({ activeTab: id, scrollTop: 0 });
  }

  return <div className="change-detail-panels">
    <main className="detail-workspace__body">
      <section className="stage-book" aria-label={labels.stageBook}>
        <div className="stage-book__workspace">
          {summary != null && <div className="stage-book__summary">{summary}</div>}
          <nav className="stage-book__tabs change-card-tabs" role="tablist" aria-label={labels.sections}>
            {tabs.map((tab) => {
              const Icon = tabIcons[tab.id];
              return <button type="button" role="tab" id={`${changeId}-tab-${tab.id}`} aria-controls={`${changeId}-panel-${tab.id}`} aria-selected={tab.id === selectedTab.id} className={tab.id === selectedTab.id ? "is-active" : ""} onClick={() => openTab(tab.id)} key={tab.id}>
                <Icon size={16} aria-hidden="true" />{tabLabels[tab.id]}
              </button>;
            })}
          </nav>
          <article className="stage-book__page change-card-surface">
            {tabs.map((tab) => (tab.id === selectedTab.id || enteredTabs.has(tab.id)) && <Activity key={tab.id} mode={tab.id === selectedTab.id ? "visible" : "hidden"}>
              <div className="stage-book__page-scroll" role="tabpanel" id={`${changeId}-panel-${tab.id}`} aria-labelledby={`${changeId}-tab-${tab.id}`} hidden={tab.id !== selectedTab.id}>
                <div className="stage-book__page-content">
                  {tab.sections.map((section) => <section className="stage-book__section change-card-section" id={`detail-section-${section.id}`} aria-label={section.label} key={section.id}>
                    <div className="stage-book__section-content">{section.content}</div>
                  </section>)}
                </div>
              </div>
            </Activity>)}
          </article>
          {actions != null && <footer className="detail-workspace__footer">{actions}</footer>}
        </div>
      </section>
    </main>
  </div>;
}

export type { ChangeDetailViewState, DetailSection };
