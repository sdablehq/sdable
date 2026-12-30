import { locales } from "../../i18n/locales";
import { Concept } from "../../components/ui/Concept";
import { useState } from "react";
import { SessionTimeline } from "./SessionTimeline";
import { GuidePage } from "../projects/GuideWorkspace";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { ExperimentView } from "./Experiments";
import { Experiments, SpaceChoice } from "./ExperimentList";
import { useEditRequests } from "./useExperimentEdit";
import { time } from "./data";
import type { ExplorationProps } from "./ExplorationPage";
import type { Work } from "./work";

export function StartFromSession({
  work,
  session,
  linked,
}: {
  work: Work;
  session: string;
  linked: string | undefined;
}) {
  const { zh, index } = work;
  const popup = usePopupContainer();
  const [opened, show] = useState(false);
  const [title, edit] = useState("");
  const [space, choose] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, fail] = useState(false);
  const label = zh ? "新建实验" : "Start experiment";
  return (
    <Popover.Root
      open={opened}
      onOpenChange={(next) => {
        if (busy) return;
        show(next);
        if (next) choose(index.spaces.find((s) => s.id === linked && !s.archived)?.id ?? "");
      }}
    >
      <Popover.Trigger aria-label={label}>
        <Concept display="icon" kind="experiment" size={16} />
        {label}
      </Popover.Trigger>
      <Popover.Portal {...popup}>
        <Popover.Positioner className="work-links-anchor" sideOffset={6} collisionPadding={8}>
          <Popover.Popup className="work-link-list" aria-label={label}>
            <form
              className="work-start"
              onSubmit={async (event) => {
                event.preventDefault();
                if (!title.trim() || busy) return;
                setBusy(true);
                fail(false);
                try {
                  const id = await work.save({ kind: "startExperiment", space, title: title.trim() }, session);
                  edit("");
                  show(false);
                  work.open("experiment", id);
                } catch {
                  fail(true);
                } finally {
                  setBusy(false);
                }
              }}
            >
              <strong>{zh ? "从当前会话新建实验" : "New experiment from this conversation"}</strong>
              <small>{zh ? "在独立工作区制作预览，主项目保持不变。" : "Build a preview in a separate workspace. The main project stays unchanged."}</small>
              <input
                autoFocus
                required
                maxLength={120}
                aria-label={zh ? "实验名称" : "Experiment title"}
                placeholder={zh ? "实验名称，例如「对比两版文案」" : "Experiment title, e.g. Compare two labels"}
                value={title}
                onChange={(e) => edit(e.target.value)}
              />
              <SpaceChoice {...{ zh, index, value: space, onChange: choose }} />
              {error && <span role="alert">{zh ? "未能创建，请重试" : "Could not create. Try again."}</span>}
              <button type="submit" className="explore-main" disabled={!title.trim() || busy}>
                {label}
              </button>
            </form>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

type Props = Pick<ExplorationProps, "sendEdit" | "chat" | "adopt"> & { work: Work };
export function WorkPage({ work, ...props }: Props) {
  const { zh, current, catalog, index, save, retry, project, open, go } = work;
  const { shelf, version } = current;
  const edits = useEditRequests(project);
  const [query, search] = useState("");
  if (shelf === "guide") return <GuidePage project={project} />;
  const t = locales[zh ? "zh-CN" : "en-US"];
  const trials = zh ? "全部实验" : "Experiments";
  const heading = shelf === "recent" ? <Concept kind="home" display="text" t={t} />
    : shelf === "artifacts" ? <Concept kind="artifact" display="text" plural t={t} /> : trials;
  const match = (text: string) => text.toLowerCase().includes(query.trim().toLowerCase());
  const experiments = catalog.experiments;
  const chosen = experiments.find((e) => e.id === current.experiment);
  const target = index.spaces.find((s) => s.id === current.space);
  const leave = () => go(target ? { shelf: "sky", space: target.id } : { shelf: version ? "artifacts" : "trials" });
  if (chosen) {
    return (
      <ExperimentView
        {...props}
        key={chosen.id + (version ?? "")}
        {...{ project, zh, retry, save, edits, experiments }}
        conversations={[]}
        experiment={chosen}
        initial={version}
        reading={!!version}
        failed={work.error}
        space={{ id: "", title: target?.title ?? trials, archived: false }}
        ownerName="Agent"
        open={(next) =>
          next
            ? go({
                shelf: next.version ? "artifacts" : "trials",
                experiment: next.id,
                ...(next.version ? { version: next.version } : {}),
              })
            : leave()
        }
      />
    );
  }
  if (current.experiment && !work.error)
    return (
      <div aria-busy="true" className="explore-empty">
        {work.loading ? (
          zh ? (
            "正在读取…"
          ) : (
            "Loading…"
          )
        ) : (
          <button type="button" onClick={leave}>
            {zh ? "返回实验列表" : "Back to experiments"}
          </button>
        )}
      </div>
    );
  const home = shelf === "recent";
  const rows = shelf === "artifacts" ? experiments.flatMap(experiment =>
    experiment.versions.filter(v => v.available && match(v.title + " " + experiment.title))
      .map(v => ({ id: v.id, title: v.title, label: experiment.title, at: v.created }))
  ).sort((a, b) => b.at - a.at) : [];
  return (
    <section className="exploration project-work" aria-busy={work.loading}>
      <header className="explore-header workspace-page-header" data-tauri-drag-region>
        <h1 className="workspace-page-title">{heading}</h1>
        {!home && <button type="button" onClick={() => go({ shelf: shelf === "trials" ? "artifacts" : "trials" })}>
          {shelf === "trials" ? <Concept kind="artifact" plural t={t} /> : <><Concept kind="experiment" display="icon" />{trials}</>}
        </button>}
        {!home && <input
          type="search"
          value={query}
          onChange={(e) => search(e.target.value)}
          aria-label={zh ? "搜索工作" : "Search work"}
          placeholder={zh ? "搜索" : "Search"}
        />}
      </header>
      <div key={shelf} className="work-index">
        {work.error ? (
          <div className="explore-empty" role="alert">
            <button type="button" onClick={retry}>
              {zh ? "重新读取工作" : "Reload work"}
            </button>
          </div>
        ) : work.loading ? (
          <p className="space-muted">{zh ? "正在读取…" : "Loading…"}</p>
        ) : shelf === "recent" ? <SessionTimeline work={work} /> : shelf === "trials" ? (
          <Experiments
            {...{ zh, save, retry }}
            space={{ id: "", archived: false }}
            editing={edits.editing}
            experiments={experiments
              .filter((e) => match(e.title))
              .sort((a, b) => (b.workspace?.created ?? b.created) - (a.workspace?.created ?? a.created))}
            unavailable={work.error}
            open={(next) => {
              if (next) open("experiment", next.id);
            }}
          />
        ) : rows.length ? (
          rows.map((row) => {
            return (
              <button
                type="button"
                key={row.id}
                className="work-index-row"
                onClick={() => open("artifact", row.id)}
              >
                <Concept display="icon" kind="artifact" />
                <span>{row.title}</span>
                <small>{row.label}</small>
                {row.at && <time>{time(row.at, zh)}</time>}
              </button>
            );
          })
        ) : (
          <p className="space-muted">
            {query
              ? zh
                ? "没有匹配的结果"
                : "No matches"
              : zh ? "还没有提取成果" : "No extracted artifacts"}
          </p>
        )}
      </div>
    </section>
  );
}
