import { useState } from "react";
import { GuidePage } from "../projects/GuideWorkspace";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { BoardIcon, ConversationIcon, FolderIcon, LightbulbIcon, TextIcon, GlobeIcon } from "../../components/ui/icons";
import { ExperimentView } from "./Experiments";
import { Experiments, SpaceChoice } from "./ExperimentList";
import { useEditRequests } from "./useExperimentEdit";
import { time } from "./data";
import { stageLabel } from "./SharedRecord";
import type { ExplorationProps } from "./ExplorationPage";
import type { Destination } from "./recent";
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
        <LightbulbIcon size={16} />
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

const icons = {
  conversation: ConversationIcon,
  experiment: LightbulbIcon,
  space: FolderIcon,
  change: BoardIcon,
  artifact: TextIcon,
};
export function destinations(work: Work) {
  const {
    catalog,
    index,
    zh,
    current: { shelf },
  } = work;
  type Row = {
    id: string;
    kind: Destination;
    label: string;
    title: string;
    at?: number;
    pending?: boolean;
    running?: boolean;
    web?: boolean;
  };
  const records = new Map<string, Row>();
  function add(r: Row) {
    records.set(r.kind + ":" + r.id, r);
  }
  for (const s of index.spaces)
    if (!s.archived) add({ id: s.id, kind: "space", label: zh ? "空间" : "Space", title: s.title });
  for (const t of catalog.conversations)
    if (!t.dispatchOrigin || shelf === "pending" || shelf === "running")
      add({
        id: t.id,
        kind: "conversation",
        label: t.dispatchOrigin ? (zh ? "批注修改" : "Annotation edit") : zh ? "会话" : "Chat",
        title: t.title || (zh ? "新建会话" : "Conversation"),
        pending: t.pending,
        running: t.running,
      });
  for (const c of catalog.changes)
    if (c.stage !== "Cancelled")
      add({
        id: c.id,
        kind: "change",
        title: c.title,
        label: stageLabel(c.stage, zh),
        pending: c.pending,
        running: c.running,
      });
  for (const e of catalog.experiments) {
    if (!e.finished) add({ id: e.id, kind: "experiment", title: e.title, label: zh ? "实验" : "Experiment" });
    for (const v of e.versions)
      if (v.available)
        add({ id: v.id, kind: "artifact", title: v.title, label: e.title, at: v.created, web: v.kind === "web" });
  }
  if (shelf === "artifacts")
    return [...records.values()].filter((r) => r.kind === "artifact").sort((a, b) => (b.at ?? 0) - (a.at ?? 0));
  if (shelf === "running" || shelf === "pending") return [...records.values()].filter((r) => r[shelf]);
  return work.recent.flatMap((v) => {
    const row = records.get(v.kind + ":" + v.id);
    return row ? [{ ...row, at: v.at }] : [];
  });
}

type Props = Pick<ExplorationProps, "turn" | "sendEdit" | "chat" | "adopt"> & { work: Work };
export function WorkPage({ work, ...props }: Props) {
  const { zh, current, catalog, index, save, retry, project, open, go } = work;
  const { shelf, version } = current;
  const edits = useEditRequests(props.turn);
  const [query, search] = useState("");
  if (shelf === "guide") return <GuidePage project={project} />;
  const names = zh
    ? { recent: "最近", running: "当前工作", pending: "待我处理", artifacts: "成果", trials: "全部实验" }
    : { recent: "Recent", running: "In progress", pending: "Needs me", artifacts: "Artifacts", trials: "Experiments" };
  const heading = names[shelf as keyof typeof names] ?? names.trials;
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
        space={{ id: "", title: target?.title ?? names.trials, archived: false }}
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
  const rows = shelf === "trials" ? [] : destinations(work).filter((r) => match(r.title + " " + r.label));
  return (
    <section className="exploration project-work" aria-busy={work.loading}>
      <header className="explore-header workspace-page-header" data-tauri-drag-region>
        <h1 className="workspace-page-title">{heading}</h1>
        <input
          type="search"
          value={query}
          onChange={(e) => search(e.target.value)}
          aria-label={zh ? "搜索工作" : "Search work"}
          placeholder={zh ? "搜索" : "Search"}
        />
      </header>
      <div className="work-index">
        {work.error ? (
          <div className="explore-empty" role="alert">
            <button type="button" onClick={retry}>
              {zh ? "重新读取工作" : "Reload work"}
            </button>
          </div>
        ) : work.loading ? (
          <p className="space-muted">{zh ? "正在读取…" : "Loading…"}</p>
        ) : shelf === "trials" ? (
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
            const Icon = row.web ? GlobeIcon : icons[row.kind];
            return (
              <button
                type="button"
                key={row.kind + row.id}
                className="work-index-row"
                onClick={() => open(row.kind, row.id)}
              >
                <Icon />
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
              : shelf === "recent"
                ? zh
                  ? "打开过的工作会留在这里"
                  : "Work you open will appear here."
                : shelf === "pending"
                  ? zh
                    ? "暂无待处理事项"
                    : "Nothing needs your attention"
                  : shelf === "running"
                    ? zh
                      ? "当前没有运行中的工作"
                      : "No active work"
                    : zh
                      ? "还没有提取成果"
                      : "No extracted artifacts"}
          </p>
        )}
      </div>
    </section>
  );
}
