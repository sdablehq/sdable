import { Activity, useEffect, useState, type ReactNode } from "react";
import { WorkRoundControlProvider } from "./WorkRoundControlContext";
import "./changeWorkspace.scss";

type ChangeWorkspaceView = "detail" | "chat" | "preview";
const WORKSPACE_ORDER: readonly ChangeWorkspaceView[] = ["detail", "chat", "preview"];

export function ChangeWorkspaceSurface({ view, header, stages, detail, discussion, preview, workRound }: {
  view: ChangeWorkspaceView;
  header: ReactNode;
  stages: ReactNode;
  detail: ReactNode;
  discussion: ReactNode;
  preview: ReactNode;
  workRound?: { projectId: string; changeId: string; revision: number; stage: string };
}) {
  const [entered, setEntered] = useState<ReadonlySet<ChangeWorkspaceView>>(() => new Set([view]));
  useEffect(() => {
    setEntered(current => current.has(view) ? current : new Set(current).add(view));
  }, [view]);
  const content: Record<ChangeWorkspaceView, ReactNode> = { detail, chat: discussion, preview };
  const workspace = <div className="change-workspaces" data-view={view}>
    {header}{view === "detail" && stages}
    {WORKSPACE_ORDER.map(id => (id === view || entered.has(id)) && (id === "preview"
      ? <div key={id} hidden={view !== id} className="change-workspaces__view">{content[id]}</div>
      : <Activity key={id} mode={view === id ? "visible" : "hidden"}>
        <div hidden={view !== id} className="change-workspaces__view">{content[id]}</div>
      </Activity>))}
  </div>;
  return workRound ? <WorkRoundControlProvider {...workRound} chatVisible={view === "chat"}>{workspace}</WorkRoundControlProvider> : workspace;
}
