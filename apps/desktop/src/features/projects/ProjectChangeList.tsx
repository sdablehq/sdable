import { IconButton } from "../../components/ui/IconButton";
import { useEffect, useRef } from "react";
import { Pagination } from "../../components/ui/Pagination";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { CloseIcon, RefreshIcon, SearchIcon } from "../../components/ui/icons";
import { LoadingState } from "../../components/ui/LoadingState";
import type { Translation } from "../../i18n/locales";
import type { BoardChange, ChangeStage } from "../../types/change";
import { formatChangeTime } from "./changeTemporalFacts";
import { changeListPageSizes, useProjectChangeList } from "./useProjectChangeList";
import "./project-change-list.scss";

export function ProjectChangeList({ onClose, projectId, visible, onOpenChange, stageLabel, t }: {
  onClose: () => void;
  projectId: string; visible: boolean; onOpenChange: (change: BoardChange) => void;
  stageLabel: (stage: ChangeStage) => string; t: Translation;
}) {
  const list = useProjectChangeList(projectId, visible);
  const input = useRef<HTMLInputElement>(null);
  const selectedRow = useRef<HTMLButtonElement | null>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const chinese = t.today === "今天";
  const title = chinese ? "全部变更" : "All changes";
  useEffect(() => {
    if (visible) (selectedRow.current?.isConnected ? selectedRow.current : input.current)?.focus({ preventScroll: true });
  }, [visible]);
  function resetScroll() { if (scroll.current) scroll.current.scrollTop = 0; selectedRow.current = null; }
  return <section id="project-change-list-panel" className="project-change-list__panel" hidden={!visible} aria-label={title}
    onKeyDown={event => {
      if (event.key === "Escape" && !event.defaultPrevented && !event.nativeEvent.isComposing) {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    }}>
    {visible && <header className="project-change-list__header workspace-page-header" data-tauri-drag-region>
      <h1 className="workspace-page-title">{title}</h1>
      <form className="project-change-list__search" role="search" onSubmit={event => { event.preventDefault(); list.refresh(); }}>
        <input ref={input} type="search" maxLength={256} aria-label={t.boardSearch} placeholder={chinese ? "搜索标题或描述" : "Search title or description"} value={list.search} onChange={event => { resetScroll(); list.setSearch(event.target.value); }} />
        <IconButton purpose="assist" type="submit" label={chinese ? "搜索" : "Search"} busy={list.loading}>{list.loading && list.page ? <RefreshIcon className="project-change-list__spinner" size={16} aria-hidden="true" /> : <SearchIcon size={16} aria-hidden="true" />}</IconButton>
      </form>
      <IconButton purpose="assist" label={t.backToBoard} onClick={onClose}><CloseIcon size={16} aria-hidden="true" /></IconButton>
    </header>}
    {list.error && <div className="project-change-list__error"><ErrorProjection compact error={list.error} fallback={t.unknownError} />{list.page && <small>{t.changePageStale}</small>}<ActionButton purpose="assist" onClick={list.refresh}>{t.retry}</ActionButton></div>}
    <div ref={scroll} className="project-change-list__rows" aria-busy={list.loading}>
      <table className="project-change-list__table" aria-label={title}>
        <colgroup><col /><col className="project-change-list__date-column" /><col className="project-change-list__stage-column" /></colgroup>
        <thead><tr><th scope="col">{chinese ? "标题" : "Title"}</th><th scope="col" aria-sort="descending">{chinese ? "创建时间" : "Created"}<span aria-hidden="true"> ↓</span></th><th scope="col">{chinese ? "当前状态" : "Status"}</th></tr></thead>
        <tbody>
          {list.loading && !list.page && !list.error && <tr><td colSpan={3} className="project-change-list__empty">
            <span className="project-change-list__loading"><RefreshIcon className="project-change-list__spinner" size={16} aria-hidden="true" /><LoadingState inline label={t.loading} /></span>
          </td></tr>}
          {list.page?.items.length === 0 && <tr><td colSpan={3} className="project-change-list__empty">{chinese ? "没有匹配的 Change" : "No matching Changes"}</td></tr>}
          {list.page?.items.map(({ change }) => {
            const created = formatChangeTime(change.createdAtMs, "detail");
            return <tr key={change.id} className="project-change-list__row" onClick={event => { selectedRow.current = event.currentTarget.querySelector("button"); onOpenChange(change); }}>
              <td><button type="button" className="project-change-list__title" title={change.title}>{change.title}</button></td>
              <td><time dateTime={created.dateTime}>{created.text || (chinese ? "创建时间未知" : "Unknown creation time")}</time></td>
              <td><span className="project-change-list__stage" data-stage={change.stage}>{stageLabel(change.stage)}</span></td>
            </tr>;
          })}
        </tbody>
      </table>
    </div>
    <footer><Pagination current={list.page?.page ?? 1} pageSize={list.pageSize} total={list.page?.matchedCount ?? 0} pageSizeOptions={changeListPageSizes} chinese={chinese} disabled={list.loading || !list.page} onChange={(page, size) => { resetScroll(); list.paginate(page, size); }} /></footer>
  </section>;
}
