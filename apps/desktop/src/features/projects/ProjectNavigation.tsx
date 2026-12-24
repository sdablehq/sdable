import type { ReactNode } from "react";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { BrandLockup } from "../../components/ui/BrandLockup";
import { DeskHandle } from "./DeskHandle";
import { ProjectAccessLabel } from "./ProjectAccessMenu";
import { useBrandControls } from "./useBrandControls";
import { useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { Locale, Translation } from "../../i18n/locales";
import type { SessionSpace } from "../../types/session";
import {
  BoardIcon,
  CircleIcon,
  CheckCircleIcon,
  LightbulbIcon,
  CancelledIcon,
  PrincipleIcon,
  SpecIcon,
  SettingsIcon,
  ConversationIcon,
  FolderIcon,
  PersonIcon,
  ArchiveIcon,
  FlashIcon,
  TextIcon,
  GuideIcon,
  InfoIcon,
} from "../../components/ui/icons";
import { emptyCatalog, type Shelf, type Work } from "../exploration/work";
import { ProjectVision } from "./ProjectVision";
import { sections, useDeskLocation, type Section, type WorkspacePlace } from "./useDeskLocation";
import { useDirectory, type useDeskSidebar } from "./useDeskSidebar";
import { workSectionIcons, workSectionLabels, workSections } from "./workSections";
import "./projectNavigation.scss";

type Props = {
  project: string;
  projectName: string;
  locale: Locale;
  t: Translation;
  work: Work | undefined;
  area: SessionSpace;
  exploring: boolean;
  cancelled: boolean;
  projectAccess: ReactNode;
  create: ReactNode;
  managed: ReactNode;
  board: (view: "current" | "cancelled") => void;
  all: () => void;
  listOpen: boolean;
  book: (item: "principles" | "specs") => void;
  settings: () => void;
  pendingApprovals?: number;
  settingsDirectory?: ReactNode;
  sidebar: ReturnType<typeof useDeskSidebar>;
  resume: ((place: WorkspacePlace) => boolean) | undefined;
  menuOpen: boolean;
  sessions: () => void;
  opened: boolean;
};
export function ProjectNavigation({
  project,
  projectName,
  locale,
  t,
  work,
  area,
  exploring,
  cancelled,
  projectAccess,
  create,
  managed,
  board,
  book,
  settings,
  pendingApprovals = 0,
  settingsDirectory,
  sidebar,
  resume,
  menuOpen,
  sessions,
  opened,
  all,
  listOpen,
}: Props) {
  const zh = locale === "zh-CN";
  const current = work?.current ?? { shelf: "sky" };
  const catalog = work?.catalog ?? emptyCatalog;
  const recent = work?.recent ?? [];
  const go: Work["go"] = (page) => work?.go(page);
  const open: Work["open"] = (kind, id) => work?.open(kind, id);
  const text = (cn: string, en: string) => (zh ? cn : en);
  const route = useWorkspaceValue(project, (state) => state.route);
  const shelf = current.shelf;
  const { folded, compact } = sidebar;
  const identity = useBrandControls();
  const { active, enter, chatId, changeId } = useDeskLocation({
    project,
    work,
    area,
    exploring,
    listOpen,
    cancelled,
    board,
    all,
    book,
    resume,
  });
  const location = JSON.stringify([
    project,
    active,
    route.space,
    route.view,
    chatId,
    changeId,
    shelf,
    current.space,
    current.experiment,
    current.version,
    listOpen,
    cancelled,
  ]);
  const nav = useDirectory(sidebar, active, enter, location, opened || menuOpen);
  const { root } = nav;
  const updateAvailable = useApplicationStore(({ update: { status } }) =>
    status.check.phase === "available" || status.phase === "ready");
  const settingsLabel = updateAvailable ? t.settingsTitle + text(" · 有新版本，请查看「关于」", " · Update available in About") : t.settingsTitle;
  const discussionLabel = pendingApprovals ? t.discussion + " · " + t.pendingApprovals(pendingApprovals) : t.discussion;
  const labels = {
    home: text("首页", "Home"),
    ...workSectionLabels(t),
    book: text("手册", "Handbook"),
    settings: t.settingsTitle,
  };
  const rootItem = (key: Section, icon: ReactNode) => (
    <button
      type="button"
      key={key}
      data-section={key}
      data-guide-anchor={key === "ship" ? "board" : undefined}
      disabled={!work && ["home", "try", "space"].includes(key)}
      onClick={() => nav.activate(key)}
      onPointerEnter={(event) => nav.hover(event, key)}
      onPointerLeave={nav.leave}
      onPointerCancel={nav.leave}
      onKeyDown={(event) => {
        if (event.key === "ArrowRight") {
          event.preventDefault();
          nav.inspect(key);
        }
      }}
      aria-controls={nav.id}
      aria-current={active === key ? "page" : undefined}
      data-inspecting={(nav.visible && root === key && active !== key) || undefined}
      aria-label={labels[key]}
      title={zh ? undefined : labels[key]}
    >
      {icon}
      <span>{labels[key]}</span>
    </button>
  );
  const row = (label: string, icon: ReactNode, action: () => void, active = false, key = label) => (
    <button
      type="button"
      className="desk-entry"
      aria-controls={action === all ? "project-change-list-panel" : undefined}
      key={key}
      title={label}
      onClick={() => {
        if (folded) nav.returnFocus();
        nav.dismiss();
        action();
      }}
      aria-current={active ? "page" : undefined}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
  const link = (key: Shelf, label: string, icon: ReactNode) =>
    row(label, icon, () => go({ shelf: key }), exploring && shelf === key && !current.space && !current.experiment);
  const conversations = new Map(
    root !== "home" ? [] : catalog.conversations.filter((c) => !c.dispatchOrigin).map((c) => [c.id, c]),
  );
  const chats = recent
    .flatMap((r) => (r.kind === "conversation" && conversations.has(r.id) ? [conversations.get(r.id)!] : []))
    .slice(0, 6);
  const spaces =
    root !== "space"
      ? []
      : recent
          .flatMap((r) =>
            r.kind === "space" ? (work?.index.spaces ?? []).filter((s) => s.id === r.id && !s.archived) : [],
          )
          .slice(0, 6);
  const trials =
    root !== "try"
      ? []
      : catalog.experiments
          .filter((e) => e.finished === null)
          .sort((a, b) => (b.workspace?.created ?? b.created) - (a.workspace?.created ?? a.created));

  const following =
    root !== "ship"
      ? []
      : catalog.changes
          .filter((c) => c.stage === "Running" || c.stage === "Ready")
          .sort(
            (a, b) =>
              Number(b.pending) - Number(a.pending) || (b.entered ?? b.created ?? 0) - (a.entered ?? a.created ?? 0),
          )
          .slice(0, 6);
  const selectedFollow = following.some((c) => c.id === changeId);
  const collapse = text(!nav.visible ? "展开侧栏" : "收起侧栏", !nav.visible ? "Expand sidebar" : "Collapse sidebar");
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
      <nav
        ref={nav.rail}
        className="desk-rail"
        aria-label={text("主导航", "Navigation")}
        onPointerEnter={nav.stop}
        onPointerLeave={nav.leave}
      >
        <DeskHandle
          buttonRef={nav.toggle}
          controls={nav.id}
          expanded={nav.visible}
          label={collapse}
          onToggle={folded && nav.visible ? nav.dismiss : nav.togglePanel}
        />
        {active !== "settings" && (
          <i
            aria-hidden="true"
            className="desk-marker"
            style={{ transform: "translateY(calc(" + sections.indexOf(active) + " * var(--desk-step))" }}
          />
        )}
        {rootItem(
          "home",
          <svg
            width="18"
            height="18"
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            aria-hidden="true"
          >
            <path d="M2.5 9 10 2.5 17.5 9v8H12v-5H8v5H2.5Z" strokeLinejoin="round" />
          </svg>,
        )}
        {workSections.map(key => {
          const Icon = workSectionIcons[key];
          return rootItem(key, <Icon />);
        })}
        {rootItem("book", <PrincipleIcon />)}
        <div className="desk-release" />
        {folded && projectAccess}
        <button
          type="button"
          className="desk-utility"
          data-conversations-trigger
          data-pending={pendingApprovals > 0 || undefined}
          title={discussionLabel}
          aria-label={discussionLabel}
          aria-expanded={opened}
          onClick={sessions}
        >
          <ConversationIcon />
        </button>
        <button
          type="button"
          className="desk-utility"
          data-update={updateAvailable || undefined}
          title={settingsLabel}
          aria-label={settingsLabel}
          aria-current={active === "settings" ? "page" : undefined}
          onPointerEnter={(event) => { if (active === "settings") nav.hover(event, "settings"); }}
          onPointerLeave={nav.leave}
          onClick={active === "settings" && route.view === "board" ? nav.togglePanel : settings}
        >
          <SettingsIcon />
        </button>
      </nav>
      <nav
        className="desk-level"
        id={nav.id}
        ref={nav.directory}
        aria-label={labels[root]}
        inert={!nav.visible}
        data-floating={(folded && nav.visible) || undefined}
        onPointerEnter={nav.stop}
        onPointerLeave={nav.leave}
        onPointerDownCapture={nav.hold}
        onClick={root === "settings" && folded ? nav.dismiss : undefined}
        onFocusCapture={nav.hold}
      >
        <div className="desk-directory" key={root}>
          {root === "home" && (
            <>
              {link("recent", text("最近", "Recent"), <FolderIcon />)}
              {link("pending", text("待我处理", "Needs me"), <InfoIcon />)}
              {link("running", t.railCurrentWork, <FlashIcon />)}
              {row(text("全部会话", "All conversations"), <ConversationIcon />, sessions, opened)}
              {!!chats.length && <h3>{text("最近会话", "Recent chats")}</h3>}
              {chats.map((c) =>
                row(
                  c.title || t.untitledSession,
                  <ConversationIcon />,
                  () => open("conversation", c.id),
                  active === "home" && chatId === c.id,
                  c.id,
                ),
              )}
            </>
          )}
          {root === "try" && (
            <>
              {link("trials", text("全部实验", "All experiments"), <LightbulbIcon />)}
              {link("artifacts", text("成果", "Artifacts"), <TextIcon />)}
              {!!trials.length && <h3>{text("继续实验", "Continue")}</h3>}
              {trials.map((e) =>
                row(
                  e.title,
                  <LightbulbIcon />,
                  () => open("experiment", e.id),
                  active === "try" && current.experiment === e.id && !current.version,
                  e.id,
                ),
              )}
            </>
          )}
          {root === "ship" && (
            <>
              {row(
                t.board,
                <BoardIcon />,
                () => board("current"),
                active === "ship" && !selectedFollow && !cancelled && !listOpen,
              )}
              {row(text("全部变更", "All changes"), <SpecIcon />, all, active === "ship" && listOpen)}
              {row(
                text("已取消", "Cancelled"),
                <CancelledIcon />,
                () => board("cancelled"),
                active === "ship" && !selectedFollow && cancelled,
              )}
              {!!following.length && <h3>{text("正在跟进", "Following")}</h3>}
              {following.map((c) =>
                row(
                  c.title,
                  c.stage === "Ready" ? <CheckCircleIcon /> : <CircleIcon />,
                  () => open("change", c.id),
                  active === "ship" && c.id === changeId,
                  c.id,
                ),
              )}
              <div className="desk-managed">{managed}</div>
            </>
          )}
          {root === "space" && (
            <>
              {link("sky", text("空间总览", "Overview"), <FolderIcon />)}
              {link("all", text("全部空间", "All spaces"), <SpecIcon />)}
              {link("profiles", text("合作者", "Collaborators"), <PersonIcon />)}
              {link("archived", text("已归档", "Archived"), <ArchiveIcon />)}
              {!!spaces.length && <h3>{text("最近空间", "Recent spaces")}</h3>}
              {spaces.map((s) =>
                row(
                  s.title,
                  <FolderIcon />,
                  () => open("space", s.id),
                  active === "space" && current.space === s.id,
                  s.id,
                ),
              )}
            </>
          )}
          {root === "book" && (
            <>
              <ProjectVision key={project} projectId={project} locale={locale} t={t} />
              {row(t.principles, <PrincipleIcon />, () => book("principles"), area === "principles")}
              {row(t.specs, <SpecIcon />, () => book("specs"), area === "specs")}
              {link("guide", t.scenarioGuide, <GuideIcon />)}
            </>
          )}
          {root === "settings" && settingsDirectory}
        </div>
        {folded && nav.visible && (
          <div className="desk-peek-tools">
            {!compact && (
              <button
                type="button"
                onClick={() => {
                  nav.togglePanel();
                  nav.toggle.current?.focus();
                }}
              >
                {text("固定", "Pin")}
              </button>
            )}
            <button
              type="button"
              onClick={() => {
                nav.returnFocus();
                nav.dismiss();
              }}
            >
              {t.close}
            </button>
          </div>
        )}
      </nav>
    </aside>
  );
}
