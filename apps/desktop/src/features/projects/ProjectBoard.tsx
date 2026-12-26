import { useState, type ComponentProps, type ReactNode, type RefObject } from "react";
import { BoardOverview } from "./BoardOverview";
import { BoardTimeFilter, useBoardTimeFilter } from "./BoardTimeFilter";
import { ChangeBoard } from "./ChangeBoard";
import { useBoardScrollPosition, type BoardOrigin } from "./useBoardScrollPosition";
import "./board-query.scss";

type ProjectBoardProps = Omit<ComponentProps<typeof ChangeBoard>, "range" | "refreshRevision" | "cancelledHeader"> & {
  loading: boolean;
  feedback: ReactNode;
  origin: RefObject<BoardOrigin | null>;
};

export function ProjectBoard({ loading, feedback, origin, ...props }: ProjectBoardProps) {
  const { projectId, view, t, onOpenChange, onOpenBlocker } = props;
  const time = useBoardTimeFilter(projectId);
  const identity = JSON.stringify([view, time.selection.start, time.selection.end]);
  const { canvasRef, rememberCard } = useBoardScrollPosition(projectId, identity, origin);
  const [cancelledHeader, setCancelledHeader] = useState<HTMLDivElement | null>(null);
  const [refresh, setRefresh] = useState(0);
  const filter = <BoardTimeFilter selection={time.selection} onChange={selection => {
    time.setSelection(selection);
    setRefresh(entry => entry + 1);
  }} t={t} projectId={projectId} />;

  return <>
    <header className="board-main__header workspace-page-header" data-tauri-drag-region>
      {view === "cancelled"
        ? <div ref={setCancelledHeader}><h1 className="workspace-page-title">{t.cancelledChanges}</h1></div>
        : <>
          <div><h1 className="workspace-page-title">{t.board}</h1></div>
          <div className="board-main__header-actions"><BoardOverview />{filter}</div>
        </>}
    </header>
    {feedback}
    <div className="board-main__content">
      {view === "cancelled" && filter}
      <div ref={canvasRef} className="board-main__canvas board-main__canvas--changes">
        {loading ? <div className="board-loading" aria-live="polite">{t.loading}</div> : <ChangeBoard
          {...props}
          refreshRevision={refresh}
          cancelledHeader={cancelledHeader}
          range={time.selection}
          onOpenChange={change => { rememberCard(change.id); onOpenChange(change); }}
          onOpenBlocker={onOpenBlocker && ((id, blocker) => { rememberCard(id, true); onOpenBlocker(id, blocker); })}
        />}
      </div>
    </div>
  </>;
}
