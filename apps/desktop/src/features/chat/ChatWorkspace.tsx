import { Concept } from "../../components/ui/Concept";
import { createContext, useCallback, useContext, useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { IdeaSidebar } from "../ideas/IdeaLibrary";
import type { ProjectPlanEntryFact } from "../../types/session";
import type { SessionViewId } from "../../types/projection";
import { ActionButton } from "../../components/ui/ActionButton";
import { ArchiveIcon, CloseIcon, WarningIcon } from "../../components/ui/icons";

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
  compactSides?: boolean | undefined;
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
  ideaScope?: { project: string; session: string; zh: boolean } | undefined;
  reviewAction?: ReactNode;
  workRoundProgress?: ReactNode;
  workRoundDiagnostic?: ReactNode;
  sessionWarning?: string | undefined;
  workRoundLabel?: string | undefined;
  actionsLabel?: string | undefined;
  closeLabel?: string | undefined;
  children: ReactNode;
};

type Side = "left" | "right";

export function ChatWorkspace({ compactSides, embedded, active = true, scope, changeContext, changeContextTitle, title, chatLabel, backNavigation, viewTabs, lifecycle, archiveDisabled, archiveLabel, onArchive, projectPlanEntry, sessionViews, ideaScope, reviewAction, workRoundProgress, workRoundDiagnostic, sessionWarning, workRoundLabel = "Work rounds", actionsLabel = "Session actions", closeLabel = "Close", children }: ChatWorkspaceProps) {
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
  const root = useRef<HTMLElement>(null);
  const attachRoot = useCallback((node: HTMLElement | null) => {
    root.current = node;
    focusDraftComposer(node);
  }, [focusDraftComposer]);
  const attachReadingArea = useCallback((node: HTMLDivElement | null) => setReadingArea(node), []);
  const leftToggle = useRef<HTMLButtonElement>(null);
  const rightToggle = useRef<HTMLButtonElement>(null);
  const leftPanel = useRef<HTMLElement>(null);
  const rightPanel = useRef<HTMLElement>(null);
  const pendingFocus = useRef<Side | null>(null);
  const [compact, setCompact] = useState(!!compactSides);
  const [collapsed, setCollapsed] = useState<Record<Side, boolean>>({ left: !!compactSides, right: !!compactSides });
  const leftPanelId = useId();
  const rightPanelId = useId();
  const hasLeft = Boolean(workRoundProgress);
  const hasActions = lifecycle === "established" && Boolean(onArchive || reviewAction || sessionViews.length > 0);
  const sides = hasLeft || hasActions;
  const leftHidden = compact && collapsed.left;
  const rightHidden = compact && collapsed.right;
  useLayoutEffect(() => {
    const node = root.current;
    if (!node) return;
    const update = () => setCompact(node.getBoundingClientRect().width <= 760);
    update();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(update);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  useEffect(() => { if (!compact && !compactSides) setCollapsed(current => current.left || current.right ? { left: false, right: false } : current); }, [compact, compactSides]);
  useEffect(() => { if (!active) setCollapsed({ left: !!compactSides, right: !!compactSides }); }, [active, compactSides]);
  const toggleSide = (side: Side) => {
    const next = !collapsed[side];
    setCollapsed(current => ({ ...current, [side]: next }));
    if (next) (side === "left" ? leftToggle : rightToggle).current?.focus({ preventScroll: true });
    else pendingFocus.current = side;
  };
  const closeSide = (side: Side) => {
    setCollapsed(current => ({ ...current, [side]: true }));
    (side === "left" ? leftToggle : rightToggle).current?.focus({ preventScroll: true });
  };
  useEffect(() => {
    if (!compact) return;
    const pending = pendingFocus.current;
    if (pending) {
      pendingFocus.current = null;
      const panel = pending === "left" ? leftPanel.current : rightPanel.current;
      panel?.querySelector<HTMLElement>("button:not(:disabled), a, input, summary")?.focus({ preventScroll: true });
    }
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || document.querySelector("dialog:modal")) return;
      const target = event.target instanceof Element ? event.target : null;
      const side: Side | null = target && leftPanel.current?.contains(target) && !collapsed.left ? "left"
        : target && rightPanel.current?.contains(target) && !collapsed.right ? "right" : null;
      if (!side) return;
      event.preventDefault();
      closeSide(side);
    };
    document.addEventListener("keydown", escape);
    return () => document.removeEventListener("keydown", escape);
  }, [compact, collapsed.left, collapsed.right]);
  const actions = hasActions ? <div className="chat-workspace__session-actions">
    {onArchive && <ActionButton type="button" purpose="assist" onClick={onArchive} disabled={archiveDisabled}>
      <ArchiveIcon size={16} aria-hidden="true" /><span>{archiveLabel}</span>
    </ActionButton>}
    {reviewAction}
    <div ref={setActionsHost} className="chat-workspace__domain-actions">
      {views.map(id => <SessionViewSlot key={id} id={id} onChange={setSlot} />)}
    </div>
  </div> : null;
  const sideHeader = (label: string, side: Side) => <header className="chat-workspace__side-header">
    <strong>{label}</strong>
    <button type="button" className="chat-workspace__side-close" aria-label={closeLabel} title={closeLabel} onClick={() => closeSide(side)}><CloseIcon size={16} aria-hidden="true" /></button>
  </header>;
  return <section ref={attachRoot} className={`chat-workspace chat-workspace--${scope}${embedded ? " chat-workspace--embedded" : ""}`} aria-label={chatLabel}>
    {!embedded && <header className="chat-workspace__header workspace-page-header" data-tauri-drag-region>
      {backNavigation}
      <div className="chat-workspace__heading"><h2 className="workspace-entity-title" title={title}>{scope === "change" && changeContextTitle && <Concept kind="change" display="icon" size={17} />}{title}</h2>{changeContext && <p className={`workspace-page-context${changeContextTitle ? " workspace-page-context--session" : ""}`} title={changeContextTitle}>{changeContext}</p>}</div>
      {viewTabs}
    </header>}
    {(sessionWarning || workRoundDiagnostic) && <div style={{ gridRow: "warning", minWidth: 0 }}>
      {sessionWarning && <div className="chat-workspace__warning" role="status"><WarningIcon aria-hidden="true" /><span>{sessionWarning}</span></div>}
      {workRoundDiagnostic}
    </div>}
    <div className={`chat-workspace__conversation${sides ? " chat-workspace__conversation--with-sides" : ""}`} data-sides={sides ? "true" : undefined} data-compact={compact ? "true" : undefined} data-left-collapsed={leftHidden ? "true" : undefined} data-right-collapsed={rightHidden ? "true" : undefined}>
      {compact && sides && <div className="chat-workspace__side-triggers">
        {hasLeft && <button ref={leftToggle} type="button" className="chat-workspace__side-trigger" aria-expanded={!collapsed.left} aria-controls={leftPanelId} onClick={() => toggleSide("left")}>{workRoundLabel}</button>}
        {hasActions && <button ref={rightToggle} type="button" className="chat-workspace__side-trigger" aria-expanded={!collapsed.right} aria-controls={rightPanelId} onClick={() => toggleSide("right")}>{actionsLabel}</button>}
      </div>}
      {hasLeft && <aside ref={leftPanel} id={leftPanelId} className="chat-workspace__side chat-workspace__side--left" aria-label={workRoundLabel} hidden={leftHidden} inert={leftHidden}>
        {compact && sideHeader(workRoundLabel, "left")}
        <ChatReadingAreaContext.Provider value={readingArea}>{workRoundProgress}</ChatReadingAreaContext.Provider>
      </aside>}
      {hasActions && <aside ref={rightPanel} id={rightPanelId} className="chat-workspace__side chat-workspace__side--right" aria-label={actionsLabel} hidden={rightHidden} inert={rightHidden}>
        {compact && sideHeader(actionsLabel, "right")}
        {ideaScope && sessionViews.includes("ideas")
          ? <IdeaSidebar key={JSON.stringify([ideaScope.project, ideaScope.session])} {...ideaScope} active={active}>{actions}</IdeaSidebar>
          : actions}
      </aside>}
      <div ref={attachReadingArea} className="chat-workspace__content"><SessionViewContext.Provider value={{ host: active ? actionsHost : null, slots, views, projectPlanEntry, active }}>{children}</SessionViewContext.Provider></div>
    </div>
  </section>;
}
