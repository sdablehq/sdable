import { useId, useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { CloseIcon, SearchIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import type { WorkspaceProjectState } from "../../state/workspace/workspaceStore";
import type { ProjectSessionListEntry } from "./sessionNavigationPage";
import type { useSessionNavigationPage } from "./useSessionNavigationPage";

import "./globalDiscussionRail.scss";

type Props = {
  t: Translation;
  separated: boolean;
  collapsed: boolean;
  onToggle: () => void;
  scroll: RefObject<HTMLDivElement | null>;
  search: WorkspaceProjectState["railSearch"];
  setSearch: (search: WorkspaceProjectState["railSearch"]) => void;
  sessions: ProjectSessionListEntry[];
  page: ReturnType<typeof useSessionNavigationPage>;
  surfaceEdit: (id: string) => boolean;
  editIndicator: (edits: ProjectSessionListEntry[]) => ReactNode;
  renderSession: (session: ProjectSessionListEntry) => ReactNode;
};

export function GlobalDiscussionRail({ t, separated, collapsed, onToggle, scroll, search, setSearch, sessions, page, renderSession, surfaceEdit, editIndicator }: Props) {
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const previous = useRef(search);
  const scope = useId();
  const query = search?.text.trim().toLowerCase();
  // A dispatch has a real Session, but usually isn't a destination in its own
  // right. Keep search, open work and anything needing intervention in view.
  const matches: ProjectSessionListEntry[] = [];
  const edits: ProjectSessionListEntry[] = [];
  for (const row of sessions) {
    if (query) {
      if (row.title?.toLowerCase().includes(query)) matches.push(row);
    } else if (row.dispatchOrigin && !row.lastError && !surfaceEdit(row.id)) {
      edits.push(row);
    } else {
      matches.push(row);
    }
  }

  useLayoutEffect(() => {
    const before = previous.current;
    previous.current = search;
    if (!before && search) input.current!.focus();
    if (before && !search && !collapsed) trigger.current?.focus({ preventScroll: true });
    if (before && (!search || (before.text.trim() && !query))) {
      scroll.current!.scrollTop = before.initialTop;
    }
  }, [search, query, collapsed, scroll]);

  if (!sessions.length && !search && !page.loading && !page.error && !page.value?.nextCursor) return null;

  return <section className={`chat-change-group chat-change-group--project${separated ? " chat-change-group--separated" : ""}`}>
    <div className="chat-change-group__header chat-change-group__header--static">
      {(separated || collapsed) && <button type="button" className="chat-change-group__project-toggle" aria-expanded={!collapsed}
        onClick={() => { setSearch(null); onToggle(); }}>
        <span className="chat-change-group__title">{t.projectSession}</span>
      </button>}
      {!search && sessions.length > 0 && <button type="button" ref={trigger} className="rail-search-toggle" title={t.railSearch} aria-label={t.railSearch}
        onClick={() => {
          setSearch({ text: "", initialTop: scroll.current!.scrollTop });
          if (collapsed) onToggle();
        }}><SearchIcon size={16} aria-hidden="true" /></button>}
    </div>
    {!collapsed && <>
      {search && <div className="rail-search">
        <input type="search" ref={input} value={search.text} onChange={event => setSearch({ ...search, text: event.target.value })}
          placeholder={t.railSearch} aria-label={t.railSearch} aria-describedby={scope}
          onKeyDown={event => {
            if (event.key !== "Escape" || event.nativeEvent.isComposing) return;
            event.stopPropagation();
            event.preventDefault();
            setSearch(null);
          }} />
        <button type="button" className="rail-search-toggle" aria-label={t.railSearchClose} title={t.railSearchClose}
          onClick={() => setSearch(null)}><CloseIcon size={16} aria-hidden="true" /></button>
        <small id={scope}>{t.railSearchScope}</small>
      </div>}
      <div aria-busy={page.loading} className="chat-session-rail__items">
        {page.loading && !page.value && <small role="status">{t.loading}</small>}
        {matches.map(renderSession)}
        {!!edits.length && <details className="rail-annotation-edits">
          <DisclosureSummary><span>{t.railAnnotationEdits}</span>{editIndicator(edits)}</DisclosureSummary>
          {edits.map(renderSession)}
        </details>}
        {query && !matches.length && !page.loading && !page.error && <span role="status">{t.railSearchEmpty}</span>}
      </div>
      {!query && page.value?.nextCursor && <ActionButton purpose="assist" type="button" className="chat-change-group__next-page"
        busy={page.loading} disabled={Boolean(page.error)} onClick={() => { void page.next(); }}>{t.showMoreSessions}</ActionButton>}
      {page.error != null && <div role="alert">
        <ErrorProjection compact error={page.error} fallback={t.unknownError} />
        <ActionButton purpose="assist" disabled={page.loading} onClick={() => { void page.retry(); }}>{t.changePageRetry}</ActionButton>
      </div>}
    </>}
  </section>;
}
