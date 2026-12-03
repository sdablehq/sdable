import { IconButton } from "../../components/ui/IconButton";
import { useEffect, useRef, useState } from "react";
import { Pagination } from "../../components/ui/Pagination";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { RefreshIcon, SearchIcon } from "../../components/ui/icons";
import { LoadingState } from "../../components/ui/LoadingState";
import type { Translation } from "../../i18n/locales";
import type { BoardChange, ChangeStage } from "../../types/change";
import { formatChangeTime } from "./changeTemporalFacts";
import { changeListPageSizes, useProjectChangeList } from "./useProjectChangeList";
import "./project-change-list.scss";

export function ProjectChangeList({ projectId, visible, onOpenChange, stageLabel, t }: {
  projectId: string; visible: boolean; onOpenChange: (change: BoardChange) => void;
  stageLabel: (stage: ChangeStage) => string; t: Translation;
}) {
  const [open, setOpen] = useState(false);
  const list = useProjectChangeList(projectId, open && visible);
  const input = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const selectedRow = useRef<HTMLButtonElement | null>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const chinese = t.today === "今天";
  const title = chinese ? "项目变更列表" : "Project changes";
  useEffect(() => {
    if (open && visible) (selectedRow.current?.isConnected ? selectedRow.current : input.current)?.focus({ preventScroll: true });
  }, [open, visible]);
  function close() { setOpen(false); trigger.current?.focus({ preventScroll: true }); }
  function resetScroll() { if (scroll.current) scroll.current.scrollTop = 0; selectedRow.current = null; }
  return <div className="project-change-list" hidden={!visible}>
    <div className="project-change-list__drawer" data-open={open} onKeyDown={event => {
      if (event.key === "Escape" && !event.defaultPrevented) { event.preventDefault(); event.stopPropagation(); close(); }
    }}>
      <div className="project-change-list__handle-track">
        <button ref={trigger} type="button" className="project-change-list__trigger" aria-label={open ? (chinese ? "收起列表" : "Collapse list") : (chinese ? "展开列表" : "Expand list")} aria-expanded={open} aria-controls="project-change-list-panel" onClick={() => open ? close() : setOpen(true)}><span aria-hidden="true" /></button>
      </div>
      <section id="project-change-list-panel" className="project-change-list__panel" aria-hidden={!open} inert={!open} aria-label={title}>
        <header className="project-change-list__header">
          <form className="project-change-list__search" role="search" onSubmit={event => { event.preventDefault(); list.refresh(); }}>
            <input ref={input} type="search" maxLength={256} aria-label={t.boardSearch} placeholder={chinese ? "搜索标题或描述" : "Search title or description"} value={list.search} onChange={event => { resetScroll(); list.setSearch(event.target.value); }} />
            <IconButton purpose="assist" type="submit" label={chinese ? "搜索" : "Search"} busy={list.loading}>{list.loading && list.page ? <RefreshIcon className="project-change-list__spinner" size={16} aria-hidden="true" /> : <SearchIcon size={16} aria-hidden="true" />}</IconButton>
          </form>
        </header>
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
      </section>
    </div>
  </div>;
}
