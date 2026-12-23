import { useLayoutEffect, useMemo, useState, type ReactNode } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { useLocale } from "../../i18n";
import { isDesktopShellAvailable } from "../../lib/desktop";
import { projectWindowDriver } from "./projectWindowDriver";
import { ProjectWindowLayout, type WindowLayoutState, type WindowPage } from "./projectWindowLayout";
import "./project-window.scss";

export function ProjectWindowLayoutProvider({ projectKey, children }: { projectKey: string | null; children: ReactNode }) {
  const { t, locale } = useLocale();
  const [state, setState] = useState<WindowLayoutState>({ page: null, busy: false, error: null });
  const [layout] = useState(() => isDesktopShellAvailable() ? new ProjectWindowLayout(projectWindowDriver(), setState) : null);
  const page = useMemo<WindowPage>(() => ({ kind: projectKey === null ? "projects" : "workspace", completed: false }), [projectKey]);
  useLayoutEffect(() => {
    layout?.select(page);
    return () => layout?.select(null);
  }, [layout, page]);
  const error = state.page === page ? state.error : null;
  return <>
    {children}
    {error && <aside className="project-window-error" aria-label={locale === "zh-CN" ? "窗口调整" : "Window layout"}>
      <ErrorProjection error={error} locale={locale} title={locale === "zh-CN" ? "窗口调整未完成" : "Window layout incomplete"} fallback={locale === "zh-CN" ? "无法完成窗口调整，请重试。" : "Could not finish adjusting the window. Try again."} compact />
      <ActionButton purpose="assist" disabled={state.busy} onClick={() => layout?.retry()}>{t.retry}</ActionButton>
    </aside>}
  </>;
}
