import { createContext, useContext, useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDownIcon, DockPaneIcon, PanelLeftIcon } from "../../components/ui/icons";
import { useLocale } from "../../i18n";
import { useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import "./workspaceRail.scss";

type Side = "left" | "right";
const Panels = createContext<{ focused: boolean; open: Side | null; show: (side: Side | null) => void } | null>(null);

export function WorkspacePanels({ projectId, focused = false, children }: { projectId: string; focused?: boolean; children: ReactNode }) {
  const [open, show] = useState<Side | null>(null);
  const route = useWorkspaceValue(projectId, state => state.route);
  useLayoutEffect(() => show(null), [route, focused]);
  return <Panels.Provider value={{ open, show, focused }}><div className="board-shell__body">{children}</div></Panels.Provider>;
}

export function WorkspaceRail({ side, label, children, onVisibilityChange }: { side: Side; label: string; children: ReactNode; onVisibilityChange?: ((visible: boolean) => void) | undefined }) {
  const { t } = useLocale();
  const panels = useContext(Panels);
  const query = `(max-width: ${side === "right" ? 960 : 760}px)`;
  const [compact, setCompact] = useState(() => window.matchMedia(query).matches);
  // A focused work surface borrows the rails, not the user's Board layout.
  const boardLayout = useState(false);
  const spaceLayout = useState(side === "right");
  const [covered, setCovered] = panels?.focused ? spaceLayout : boardLayout;
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const id = useId();
  const opened = panels?.open === side;
  const visible = compact ? opened : !covered;
  const show = panels?.show;
  useEffect(() => {
    onVisibilityChange?.(visible);
  }, [onVisibilityChange, visible]);
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => {
      if (media.matches && panel.current?.contains(document.activeElement)) trigger.current?.focus();
      setCompact(media.matches);
      if (!media.matches) show?.(null);
    };
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query, show]);
  useLayoutEffect(() => {
    if (!opened) return;
    panel.current?.querySelector<HTMLElement>("button:not(:disabled), a, input, summary")?.focus({ preventScroll: true });
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || document.querySelector("dialog:modal")) return;
      event.preventDefault();
      show?.(null);
    };
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("keydown", escape);
      if (document.activeElement === document.body || panel.current?.contains(document.activeElement)) {
        trigger.current?.focus({ preventScroll: true });
      }
    };
  }, [opened, show]);
  if (!panels) return children;
  return <div className={`workspace-rail workspace-rail--${side}`} data-compact={compact} data-open={visible}>
    <button ref={trigger} type="button" className="workspace-rail__trigger" aria-label={label} title={label}
      aria-expanded={visible} aria-controls={id}
      onClick={() => compact ? panels.show(opened ? null : side) : setCovered(value => !value)}>
      {panels.focused && !compact
        ? side === "left" ? <PanelLeftIcon aria-hidden="true" /> : <DockPaneIcon aria-hidden="true" />
        : <ChevronDownIcon size={16} aria-hidden="true" />}
    </button>
    {opened && <button type="button" className="workspace-rail__backdrop" aria-label={t.close} onClick={() => panels.show(null)} />}
    <div ref={panel} id={id} className="workspace-rail__panel" aria-hidden={!visible} inert={!visible}>{children}</div>
  </div>;
}
