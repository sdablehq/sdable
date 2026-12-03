import { createContext, useContext, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { useLocale } from "../../i18n";
import { isDesktopShellAvailable } from "../../lib/desktop";
import { projectWindowDriver } from "./projectWindowDriver";
import { ProjectWindowLayout, type BoardMeasurement, type WindowLayoutState, type WindowPage } from "./projectWindowLayout";
import "./project-window.scss";

const BoardWindowContext = createContext<((measure: () => BoardMeasurement | null) => () => void) | null>(null);

export function ProjectWindowLayoutProvider({ projectKey, children }: { projectKey: string | null; children: ReactNode }) {
  const { t, locale } = useLocale();
  const [state, setState] = useState<WindowLayoutState>({ page: null, busy: false, error: null });
  const [layout] = useState(() => isDesktopShellAvailable() ? new ProjectWindowLayout(projectWindowDriver(), setState) : null);
  const page = useMemo<WindowPage>(() => ({ kind: projectKey === null ? "projects" : "board", measure: null, completed: false }), [projectKey]);
  const attach = useMemo(() => layout && page.kind === "board" ? (measure: () => BoardMeasurement | null) => layout.attach(page, measure) : null, [layout, page]);
  useLayoutEffect(() => {
    layout?.select(page);
    return () => layout?.select(null);
  }, [layout, page]);
  const error = state.page === page ? state.error : null;
  return <BoardWindowContext.Provider value={attach}>
    {children}
    {error && <aside className="project-window-error" aria-label={locale === "zh-CN" ? "窗口调整" : "Window layout"}>
      <ErrorProjection error={error} locale={locale} title={locale === "zh-CN" ? "窗口调整未完成" : "Window layout incomplete"} fallback={locale === "zh-CN" ? "无法完成窗口调整，请重试。" : "Could not finish adjusting the window. Try again."} compact />
      <ActionButton purpose="assist" disabled={state.busy} onClick={() => layout?.retry()}>{t.retry}</ActionButton>
    </aside>}
  </BoardWindowContext.Provider>;
}

export function measureBoardWindow(element: HTMLElement): BoardMeasurement | null {
  const canvas = element.closest<HTMLElement>(".board-main__canvas");
  const first = element.firstElementChild?.getBoundingClientRect();
  const last = element.lastElementChild?.getBoundingClientRect();
  if (!element.isConnected || !canvas || !first || !last || first.width <= 0 || first.height <= 0 || canvas.clientWidth <= 0 || canvas.clientHeight <= 0) return null;
  const style = getComputedStyle(canvas);
  const tracks = last.right - first.left;
  return { viewportWidth: window.innerWidth, requiredWidth: window.innerWidth - canvas.clientWidth + tracks + parseFloat(style.paddingLeft) + parseFloat(style.paddingRight) };
}

export function useBoardWindowMeasurement(visible: boolean) {
  const attach = useContext(BoardWindowContext);
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!visible || !attach) return;
    return attach(() => ref.current ? measureBoardWindow(ref.current) : null);
  }, [attach, visible]);
  return ref;
}
