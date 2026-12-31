import { useState, type ReactNode } from "react";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { BrandLockup } from "../../components/ui/BrandLockup";
import { ArchiveIcon, SettingsIcon, SearchIcon } from "../../components/ui/icons";
import type { Locale, Translation } from "../../i18n/locales";
import type { ChangeListPage } from "../../types/project";
import type { SessionSpace } from "../../types/session";
import type { Work } from "../exploration/work";
import { DeskHandle } from "./DeskHandle";
import { ProjectAccessLabel } from "./ProjectAccessMenu";
import { useBrandControls } from "./useBrandControls";
import { sections, useDeskLocation, type Section, type WorkspacePlace } from "./useDeskLocation";
import { useDirectory, type useDeskSidebar } from "./useDeskSidebar";
import { Concept, conceptLabel } from "../../components/ui/Concept";
import { sectionConcept } from "./workSections";
import "./projectNavigation.scss";

function Spaces({ work }: { work: Work }) {
  const [search, setSearch] = useState("");
  const { index, current, zh } = work;
  const archived = current.shelf === "archived" || index.spaces.some(s => s.id === current.space && s.archived);
  const rows = index.spaces.filter(s => s.archived === archived && s.title.toLowerCase().includes(search.trim().toLowerCase()));
  const hint = zh ? "搜索空间" : "Find a space";
  return <div className="space-directory">
    <label><SearchIcon size={15} aria-hidden="true" />
      <input type="search" aria-label={hint} placeholder={hint} value={search} onChange={e => setSearch(e.target.value)} />
    </label>
    <button type="button" className="desk-entry" aria-current={!current.space && !archived ? "page" : undefined}
      onClick={() => work.go({ shelf: "sky" })}>
      <Concept kind="space" display="icon" /><span>{zh ? "空间总览" : "Overview"}</span>
    </button>
    {rows.map(s => <button key={s.id} type="button" className="desk-entry" title={s.title}
      aria-current={current.space === s.id ? "page" : undefined} onClick={() => work.open("space", s.id)}>
      <i data-waiting={s.needsInput || undefined} /><span>{s.title}</span>
    </button>)}
    {search && !rows.length && <p className="space-muted">{zh ? "没有匹配的空间" : "No matching spaces"}</p>}
    <button type="button" className="desk-entry space-archive" aria-pressed={archived}
      onClick={() => { setSearch(""); work.go({ shelf: archived ? "sky" : "archived" }); }}>
      <ArchiveIcon /><span>{zh ? "已归档" : "Archived"}</span>
    </button>
  </div>;
}

type Props = {
  project: string;
  projectName: string;
  locale: Locale;
  t: Translation;
  work: Work | undefined;
  area: SessionSpace;
  exploring: boolean;
  resources?: ReactNode;
  projectAccess: ReactNode;
  create: ReactNode;
  openChangeList: (view: ChangeListPage) => void;
  settings: () => void;
  settingsDirectory?: ReactNode;
  sidebar: ReturnType<typeof useDeskSidebar>;
  resume: ((place: WorkspacePlace) => boolean) | undefined;
};
export function ProjectNavigation({
  project,
  projectName,
  locale,
  t,
  work,
  area,
  exploring,
  resources, projectAccess,
  create,
  openChangeList,
  settings,
  settingsDirectory,
  sidebar,
  resume,
}: Props) {
  const zh = locale === "zh-CN";

  const { folded, compact, enabled } = sidebar;
  const identity = useBrandControls();
  const owner = useWorkspaceOwner();
  const layer = useWorkspaceValue(project, state => state.conversation);
  const { active, enter } = useDeskLocation({ project, work, area, exploring, openChangeList, resume });
  const update = useApplicationStore(({ update: { status: update } }) => update.check?.phase === "available" || update.phase === "ready");
  const nav = useDirectory(sidebar, active, JSON.stringify([active, work?.current, !!layer]));
  const collapse = nav.visible ? (zh ? "收起侧栏" : "Collapse sidebar") : (zh ? "展开侧栏" : "Expand sidebar");
  const rootItem = (key: Section) => {
    const kind = sectionConcept[key];
    const label = conceptLabel(kind, t, true);
    return <button key={key} type="button" data-section={key} aria-label={label}
      data-guide-anchor={key === "ship" ? "board" : undefined}
      title={label} disabled={!work && key !== "ship"} aria-current={active === key ? "page" : undefined}
      onClick={() => {
        if (layer && key === active) owner.closeConversation(project);
        else if (active === "space" && key === "space") nav.togglePanel();
        else enter(key);
      }}><Concept kind={kind} size={18} plural t={t} /></button>;
  };
  return (
    <aside className="project-navigation" aria-label={t.projectWorkspace} data-folded={folded}>
      <div className="desk-brand" data-tauri-drag-region>
        <div className="desk-brand__row" data-tauri-drag-region>
          <div ref={identity} className="desk-identity" data-tauri-drag-region>
            <BrandLockup placement="workspace" label={t.brand} folded={folded} />
          </div>
          <div className="desk-brand__project" data-tauri-drag-region>
            {/* The live menu moves to the rail immediately. Only its label fades out. */}
            {folded ? (
              <span className="workspace-project desk-brand__label" aria-hidden="true">
                <ProjectAccessLabel name={projectName} />
              </span>
            ) : projectAccess}
          </div>
        </div>
      </div>
      <div className="desk-create" data-guide-anchor="new-session">
        {create}
      </div>

      <nav className="desk-rail" aria-label={zh ? "主导航" : "Navigation"}>
        {enabled && <DeskHandle buttonRef={nav.toggle} controls={nav.id} expanded={nav.visible} onToggle={nav.togglePanel} label={collapse} />}
        {active !== "settings" && active !== "book" && <i className="desk-marker" aria-hidden="true"
          style={{ transform: "translateY(calc(" + sections.indexOf(active) + " * var(--desk-step)))" }} />}
        {sections.map(rootItem)}

        <div className="desk-release" />
        {resources}
        {folded && projectAccess}
        <button type="button" className="desk-utility" title={t.settingsTitle} aria-label={t.settingsTitle}
          aria-current={active === "settings" ? "page" : undefined} data-update={update || undefined}
          onClick={active === "settings" ? nav.togglePanel : settings}><SettingsIcon /></button>
      </nav>
      {enabled && <nav id={nav.id} ref={nav.directory} className="desk-level" inert={!nav.visible}
        aria-label={active === "settings" ? t.settingsTitle : conceptLabel("space", t, true)} data-floating={folded && nav.visible || undefined}
        onClick={compact ? event => { if ((event.target as Element).closest("button")) nav.dismiss(); } : undefined}>
        {active === "settings" ? settingsDirectory : work && <Spaces work={work} />}
      </nav>}
    </aside>
  );
}
