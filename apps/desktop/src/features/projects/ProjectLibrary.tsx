import { useEffect, useRef, useState, type CSSProperties, type MouseEvent } from "react";
import { brandColors } from "@sdable/brand/lockup.ts";
import { DeleteIcon, FolderIcon } from "../../components/ui/icons";
import { CrashReports } from "../actions/CrashReports";
import { useLocale } from "../../i18n";
import type { Translation } from "../../i18n/locales";
import type { Project } from "../../types/project";
import type { PermissionAttention } from "../../types/agentInteraction";
import type { StartupDiagnostic } from "../../types/startup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { BrandLockup } from "../../components/ui/BrandLockup";

type ProjectLibraryProps = {
  projects: Project[];
  loading: boolean;
  addDisabled: boolean;
  t: Translation;
  onAddProject: () => void;
  onSelectProject: (project: Project) => void;
  onRemoveProject: (project: Project) => void;
  startupDiagnostics: StartupDiagnostic[];
  permissionAttention?: readonly PermissionAttention[];
  desktopMissing?: boolean;
  registryError?: unknown;
};

const PROJECT_CONTEXT_MENU_WIDTH = 184;
const PROJECT_CONTEXT_MENU_HEIGHT = 44;
const PROJECT_CONTEXT_MENU_GUTTER = 8;
const firstProjectColors = {
  "--action-rest-surface": brandColors.base,
  "--action-rest-text": brandColors.ink,
} as CSSProperties;

type ProjectContextMenu = {
  project: Project;
  trigger: HTMLButtonElement;
  x: number;
  y: number;
};

export function ProjectLibrary({ projects, loading, addDisabled, t, onAddProject, onSelectProject, onRemoveProject, startupDiagnostics, permissionAttention = [], desktopMissing = false, registryError }: ProjectLibraryProps) {
  const { locale } = useLocale();
  const [contextMenu, setContextMenu] = useState<ProjectContextMenu | null>(null);
  const contextMenuRef = useRef<HTMLDivElement>(null);
  const contextMenuPointerProjectIdRef = useRef<string | null>(null);

  useEffect(() => {
    if (!contextMenu) return;
    contextMenuRef.current?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
    const closeFromPointer = (event: globalThis.PointerEvent) => {
      if (!contextMenuRef.current?.contains(event.target as Node)) setContextMenu(null);
    };
    const closeFromViewportChange = () => setContextMenu(null);
    const closeFromKeyboard = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      contextMenu.trigger.focus();
      setContextMenu(null);
    };
    window.addEventListener("pointerdown", closeFromPointer);
    window.addEventListener("resize", closeFromViewportChange);
    window.addEventListener("blur", closeFromViewportChange);
    window.addEventListener("keydown", closeFromKeyboard);
    return () => {
      window.removeEventListener("pointerdown", closeFromPointer);
      window.removeEventListener("resize", closeFromViewportChange);
      window.removeEventListener("blur", closeFromViewportChange);
      window.removeEventListener("keydown", closeFromKeyboard);
    };
  }, [contextMenu]);

  function openContextMenu(event: MouseEvent<HTMLButtonElement>, project: Project) {
    event.preventDefault();
    contextMenuPointerProjectIdRef.current = project.id;
    const bounds = event.currentTarget.getBoundingClientRect();
    const requestedX = event.clientX || bounds.left + 16;
    const requestedY = event.clientY || bounds.top + bounds.height / 2;
    setContextMenu({
      project,
      trigger: event.currentTarget,
      x: Math.max(PROJECT_CONTEXT_MENU_GUTTER, Math.min(requestedX, window.innerWidth - PROJECT_CONTEXT_MENU_WIDTH - PROJECT_CONTEXT_MENU_GUTTER)),
      y: Math.max(PROJECT_CONTEXT_MENU_GUTTER, Math.min(requestedY, window.innerHeight - PROJECT_CONTEXT_MENU_HEIGHT - PROJECT_CONTEXT_MENU_GUTTER)),
    });
  }

  const empty = !loading && projects.length === 0;
  const firstProject = empty && startupDiagnostics.length === 0 && !desktopMissing && registryError == null;

  return <section className="project-library" aria-label={t.projectWorkspace}>
    <aside className="project-list">
      <header className="project-library__header" data-tauri-drag-region>
        <div className="project-library__brand" data-tauri-drag-region>
          <BrandLockup placement="projects" label={t.brand} />
        </div>
        <CrashReports locale={locale} placement="library" />
      </header>
      <div className={`project-library__body${firstProject ? " project-library__body--empty" : ""}`}>
        {desktopMissing && <div className="notice notice--info">{t.desktopShellMissing}</div>}
        <ErrorProjection error={registryError} fallback={t.unknownError} title={t.errorTitle} />
        {startupDiagnostics.length > 0 && <div className="project-library__startup-errors">
          {startupDiagnostics.map((diagnostic) => <ErrorProjection
            key={diagnostic.id}
            title={t.startupErrorTitle}
            fallback={diagnostic.summary}
            error={{ code: diagnostic.code, message: diagnostic.summary, data: diagnostic.data ?? { module: "system", scenario: diagnostic.scenario, component: diagnostic.component, incidentId: diagnostic.id, technicalDetail: diagnostic.technicalDetail } }}
          />)}
        </div>}
        {loading ? <p className="muted">{t.loading}</p> : empty ? (
          <div className="project-library__empty">
            <FolderIcon size={33} aria-hidden="true" />
            <strong>{t.localProjects}</strong>
            <p>{t.projectsDescription}</p>
          </div>
        ) : (
          <section className="project-library__group project-library__group--registered" aria-label={t.localProjects}>
            <h2 className="project-library__group-title">{t.localProjects}</h2>
            <div className="project-items">
              {projects.map((project) => {
                const pendingCount = permissionAttention.filter(item => item.projectId === project.id).length;
                const pendingLabel = pendingCount > 0 ? t.pendingApprovals(pendingCount) : null;
                return <div className="project-item-row" key={project.id}>
                  <button
                    type="button"
                    className="project-item"
                    aria-haspopup="menu"
                    aria-expanded={contextMenu?.project.id === project.id}
                    aria-label={[project.name, project.available ? null : t.unavailable, pendingLabel].filter(Boolean).join(". ")}
                    onPointerDown={(event) => {
                      contextMenuPointerProjectIdRef.current = event.button !== 0 || event.ctrlKey ? project.id : null;
                    }}
                    onContextMenu={(event) => openContextMenu(event, project)}
                    onClick={(event) => {
                      if (event.button !== 0 || event.ctrlKey || contextMenuPointerProjectIdRef.current === project.id) {
                        contextMenuPointerProjectIdRef.current = null;
                        return;
                      }
                      setContextMenu(null);
                      onSelectProject(project);
                    }}
                  >
                    <span className="project-item__copy"><strong>{project.name}</strong><small title={project.sourcePath}>{project.sourcePath}</small>{pendingLabel && <small className="project-item__approval">{pendingLabel}</small>}</span>
                    {!project.available && <span className="project-item__unavailable">{t.unavailable}</span>}
                  </button>
                </div>;
              })}
            </div>
          </section>
        )}
        <footer className="project-library__footer">
          <ActionButton purpose="entry" className="project-add-entry button-cmp--flat"
            style={firstProject ? firstProjectColors : undefined} onClick={onAddProject} disabled={addDisabled}>
            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
              <path d="M7 2h2v5h5v2H9v5H7V9H2V7h5Z" />
            </svg>
            {t.addProject}
          </ActionButton>
        </footer>
      </div>
    </aside>
    {contextMenu && <div
      ref={contextMenuRef}
      className="project-context-menu"
      role="menu"
      aria-label={contextMenu.project.name}
      style={{ left: contextMenu.x, top: contextMenu.y }}
    >
      <button type="button" role="menuitem" onClick={() => { setContextMenu(null); onRemoveProject(contextMenu.project); }}>
        <DeleteIcon size={15} aria-hidden="true" />
        <span>{t.removeManagement}</span>
      </button>
    </div>}
  </section>;
}
