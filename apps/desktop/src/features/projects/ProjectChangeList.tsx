import { Concept } from "../../components/ui/Concept";
import { stageLabel as localizedStage } from "../exploration/SharedRecord";
import { IconButton } from "../../components/ui/IconButton";
import { useLayoutEffect, useRef } from "react";
import { Pagination } from "../../components/ui/Pagination";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { RefreshIcon, SearchIcon } from "../../components/ui/icons";
import { LoadingState } from "../../components/ui/LoadingState";
import type { Translation } from "../../i18n/locales";
import type { BoardChange, ChangeStage } from "../../types/change";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { formatChangeTime } from "./changeTemporalFacts";
import { changeListPageSizes, useProjectChangeList } from "./useProjectChangeList";
import "./project-change-list.scss";

export function ProjectChangeList({ projectId, onOpenChange, stageLabel, t }: {
  projectId: string;
  onOpenChange: (change: BoardChange) => void;
  stageLabel: (stage: ChangeStage) => string;
  t: Translation;
}) {
  const list = useProjectChangeList(projectId);
  const workspace = useWorkspaceOwner();
  const input = useRef<HTMLInputElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const selected = useRef<string | null>(null);
  const chinese = t.today === "今天";
  const label = (stage: ChangeStage) => chinese ? localizedStage(stage, true) : stageLabel(stage);
  const restoring = useRef(true);

  useLayoutEffect(() => {
    if (!restoring.current) return;
    const saved = workspace.read(projectId).changeListPosition;
    const match = saved?.key === list.key ? saved : null;
    if ((match?.changeId || match?.top) && !list.page && !list.error) return;
    restoring.current = false;
    const rows = scroll.current!;
    rows.scrollTop = match?.top ?? 0;
    const row = match?.changeId && rows.querySelector<HTMLButtonElement>(`[data-change-id="${CSS.escape(match.changeId)}"]`);
    (row || input.current)?.focus({ preventScroll: true });
  }, [workspace, projectId, list.key, list.page, list.error]);

  useLayoutEffect(() => {
    const rows = scroll.current!;
    return () => {
      workspace.rememberChangeListPosition(projectId, { key: list.key, top: rows.scrollTop, changeId: selected.current });
      rows.scrollTop = 0;
      selected.current = null;
    };
  }, [workspace, projectId, list.key]);

  return <section className="project-change-list__panel" aria-label={t.allChanges}>
    <header className="project-change-list__header workspace-page-header" data-tauri-drag-region>
      <h1 className="workspace-page-title">{t.allChanges}</h1>
      <select className="project-stage-filter" aria-label={chinese ? "变更状态" : "Change status"}
        value={list.stage ?? ""} onChange={event => list.setStage((event.target.value || undefined) as ChangeStage | undefined)}>
        <option value="">{chinese ? "全部状态" : "All statuses"}</option>
        {(["Draft", "Running", "Ready", "Done", "Cancelled"] as const).map(stage =>
          <option value={stage} key={stage}>{label(stage)}</option>)}
      </select>
      <form className="project-change-list__search" role="search" onSubmit={event => { event.preventDefault(); list.refresh(); }}>
        <input ref={input} type="search" maxLength={256} aria-label={t.changeListSearch} placeholder={t.changeListSearch} value={list.search} onChange={event => list.setSearch(event.target.value)} />
        <IconButton purpose="assist" type="submit" label={chinese ? "搜索" : "Search"} busy={list.loading}>{list.loading && list.page ? <RefreshIcon className="project-change-list__spinner" size={16} aria-hidden="true" /> : <SearchIcon size={16} aria-hidden="true" />}</IconButton>
      </form>
    </header>
    {list.error && <div className="project-change-list__error"><ErrorProjection compact error={list.error} fallback={t.unknownError} />{list.page && <small>{t.changePageStale}</small>}<ActionButton purpose="assist" onClick={list.refresh}>{t.retry}</ActionButton></div>}
    <div ref={scroll} className="project-change-list__rows" aria-busy={list.loading}>
      <table className="project-change-list__table" aria-label={t.allChanges}>
        <colgroup><col /><col className="project-change-list__date-column" /><col className="project-change-list__stage-column" /></colgroup>
        <thead><tr><th scope="col">{chinese ? "标题" : "Title"}</th><th scope="col" aria-sort="descending">{chinese ? "创建时间" : "Created"}<span aria-hidden="true"> ↓</span></th><th scope="col">{chinese ? "当前状态" : "Status"}</th></tr></thead>
        <tbody>
          {list.loading && !list.page && !list.error && <tr><td colSpan={3} className="project-change-list__empty">
            <span className="project-change-list__loading"><RefreshIcon className="project-change-list__spinner" size={16} aria-hidden="true" /><LoadingState inline label={t.loading} /></span>
          </td></tr>}
          {list.page?.items.length === 0 && <tr><td colSpan={3} className="project-change-list__empty">{chinese ? "没有匹配的变更" : "No matching Changes"}</td></tr>}
          {list.page?.items.map(({ change }) => {
            const created = formatChangeTime(change.createdAtMs, "detail");
            return <tr key={change.id} className="project-change-list__row" onClick={() => { selected.current = change.id; onOpenChange(change); }}>
              <td><button type="button" data-change-id={change.id} className="project-change-list__title" title={change.title}><Concept display="icon" kind="change" /> {change.title}</button></td>
              <td><time dateTime={created.dateTime}>{created.text || (chinese ? "创建时间未知" : "Unknown creation time")}</time></td>
              <td><span className="project-change-list__stage" data-stage={change.stage}>{label(change.stage)}</span></td>
            </tr>;
          })}
        </tbody>
      </table>
    </div>
    <footer><Pagination current={list.page?.page ?? 1} pageSize={list.pageSize} total={list.page?.matchedCount ?? 0} pageSizeOptions={changeListPageSizes} chinese={chinese} disabled={list.loading || !list.page} onChange={list.paginate} /></footer>
  </section>;
}
