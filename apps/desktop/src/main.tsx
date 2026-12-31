import { installPageTrace, loadWorkspace } from "./lib/operationTrace";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { installScenarioStubIfRequested } from "./lib/scenarioPreview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ErrorNotifications } from "./components/ui/ErrorNotifications";
import { installApplicationErrorReporting } from "./lib/applicationErrorReporting";
import { WorkspaceErrorBoundary } from "./components/ui/WorkspaceErrorBoundary";
import { errorLocale } from "./lib/errorReporting";
import { locales } from "./i18n/locales";

if ("__TAURI_INTERNALS__" in window && window.__TAURI_INTERNALS__ && getCurrentWindow().label === "work-surface") {
  const { default: SurfaceApp } = await import("./SurfaceApp");
  const t = locales[errorLocale()];
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <WorkspaceErrorBoundary
        title={t.workspaceErrorTitle}
        description={t.workspaceErrorDescription}
        retryLabel={t.retry}
      >
        <SurfaceApp />
      </WorkspaceErrorBoundary>
    </StrictMode>,
  );
} else {
  const stopTrace = installPageTrace();
  if (import.meta.hot && stopTrace) import.meta.hot.dispose(stopTrace);
  const { default: App } = await loadWorkspace(() => import("./App"), errorLocale() === "zh-CN");
  if (import.meta.env.DEV || import.meta.env.VITE_SDABLE_TEST_AUTOMATION === "1") {
    await import("@wdio/tauri-plugin");
    installScenarioStubIfRequested();
  }

  const stopErrorReporting = installApplicationErrorReporting();
  if (import.meta.hot) import.meta.hot.dispose(stopErrorReporting);
  const t = locales[errorLocale()];

  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <ErrorNotifications>
        <WorkspaceErrorBoundary
          title={t.workspaceErrorTitle}
          description={t.workspaceErrorDescription}
          retryLabel={t.retry}
        >
          <App />
        </WorkspaceErrorBoundary>
      </ErrorNotifications>
    </StrictMode>,
  );
}
