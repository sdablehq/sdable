import { createContext, useCallback, useContext, useState, type ReactNode } from "react";
import type { ProjectPlanEntryFact } from "../../types/session";
import type { SessionViewId } from "../../types/projection";
import { ActionButton } from "../../components/ui/ActionButton";
import { WarningIcon } from "../../components/ui/icons";

export const ChatReadingAreaContext = createContext<HTMLElement | null>(null);

export const SESSION_VIEW_ORDER: readonly SessionViewId[] = ["definition-plan", "subsessions"];

type ProjectPlanEntry = ProjectPlanEntryFact & { retry: () => void };
const SessionViewContext = createContext<{ projectPlanEntry?: ProjectPlanEntry | undefined; host: HTMLDivElement | null; slots: Partial<Record<SessionViewId, HTMLDivElement>>; views: readonly SessionViewId[]; active: boolean }>({ host: null, slots: {}, views: [], active: true });
export const useSessionViewHost = (id: SessionViewId) => {
  const { host, slots, views } = useContext(SessionViewContext);
  return host && views.includes(id) ? slots[id] ?? null : null;
};
export const useProjectPlanEntryFact = () => useContext(SessionViewContext).projectPlanEntry;
export const useSessionViewIds = () => useContext(SessionViewContext).views;
export const useSessionViewActive = () => useContext(SessionViewContext).active;

function SessionViewSlot({ id, onChange }: { id: SessionViewId; onChange: (id: SessionViewId, node: HTMLDivElement | null) => void }) {
  const ref = useCallback((node: HTMLDivElement | null) => onChange(id, node), [id, onChange]);
  return <div ref={ref} data-session-view={id} style={{ display: "contents" }} />;
}

type ChatWorkspaceProps = {
  embedded?: boolean | undefined;
  active?: boolean;
  scope: "change" | "global";
  changeContext: string | null;
  changeContextTitle?: string | undefined;
  title: string;
  chatLabel: string;
  backNavigation: ReactNode;
  viewTabs: ReactNode;
  lifecycle: "empty" | "draft" | "established";
  archiveDisabled: boolean;
  archiveLabel: string;
  onArchive?: (() => void) | undefined;
  projectPlanEntry?: ProjectPlanEntry | undefined;
  sessionViews: readonly SessionViewId[];
  reviewAction?: ReactNode;
  workRoundProgress?: ReactNode;
  workRoundDiagnostic?: ReactNode;
  sessionWarning?: string | undefined;
  children: ReactNode;
};

export function ChatWorkspace({ embedded, active = true, scope, changeContext, changeContextTitle, title, chatLabel, backNavigation, viewTabs, lifecycle, archiveDisabled, archiveLabel, onArchive, projectPlanEntry, sessionViews, reviewAction, workRoundProgress, workRoundDiagnostic, sessionWarning, children }: ChatWorkspaceProps) {
  const views = SESSION_VIEW_ORDER.filter(id => sessionViews.includes(id));
  const [readingArea, setReadingArea] = useState<HTMLDivElement | null>(null);
  const [actionsHost, setActionsHost] = useState<HTMLDivElement | null>(null);
  const [slots, setSlots] = useState<Partial<Record<SessionViewId, HTMLDivElement>>>({});
  const setSlot = useCallback((id: SessionViewId, node: HTMLDivElement | null) => setSlots(current => {
    if ((current[id] ?? null) === node) return current;
    if (node) return { ...current, [id]: node };
    const next = { ...current }; delete next[id]; return next;
  }), []);
  const focusDraftComposer = useCallback((element: HTMLElement | null) => {
    if (lifecycle === "draft" && !element?.closest("[hidden]")) element?.querySelector<HTMLTextAreaElement>(".assistant-composer textarea:not(:disabled)")?.focus();
  }, [lifecycle]);
  return <section ref={focusDraftComposer} className={`chat-workspace chat-workspace--${scope}${embedded ? " chat-workspace--embedded" : ""}`} aria-label={chatLabel}>
    {!embedded && <header className="chat-workspace__header workspace-page-header">
      {backNavigation}
      <div className="chat-workspace__heading"><h2 className="workspace-entity-title" title={title}>{title}</h2>{changeContext && <p className={`workspace-page-context${changeContextTitle ? " workspace-page-context--session" : ""}`} title={changeContextTitle}>{changeContext}</p>}</div>
      {viewTabs}
    </header>}
    {(sessionWarning || workRoundDiagnostic) && <div style={{ gridRow: "warning", minWidth: 0 }}>
      {sessionWarning && <div className="chat-workspace__warning" role="status"><WarningIcon aria-hidden="true" /><span>{sessionWarning}</span></div>}
      {workRoundDiagnostic}
    </div>}
    <div className={`chat-workspace__conversation${workRoundProgress ? " chat-workspace__conversation--with-work-round" : ""}${reviewAction ? " chat-workspace__conversation--with-session-actions" : ""}`}>
      {lifecycle === "established" && <div className={`chat-workspace__session-actions${reviewAction ? " chat-workspace__session-actions--with-review" : ""}`}>{onArchive && <ActionButton type="button" purpose="assist" onClick={onArchive} disabled={archiveDisabled}>{archiveLabel}</ActionButton>}{reviewAction}<div ref={setActionsHost} className="chat-workspace__domain-actions">{SESSION_VIEW_ORDER.filter(id => views.includes(id)).map(id => <SessionViewSlot key={id} id={id} onChange={setSlot} />)}</div></div>}
      <ChatReadingAreaContext.Provider value={readingArea}>{workRoundProgress}</ChatReadingAreaContext.Provider>
      <div ref={setReadingArea} className="chat-workspace__content"><SessionViewContext.Provider value={{ host: active ? actionsHost : null, slots, views, projectPlanEntry, active }}>{children}</SessionViewContext.Provider></div>
    </div>
  </section>;
}
