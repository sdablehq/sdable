import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { IdeaRail } from "./IdeaRail";
import { IdeaTree } from "./IdeaTree";
import {
  AddIcon,
  ChevronRightIcon,
  ConnectedIcon,
  LayerDiagonalIcon,
  LightbulbIcon,
  SearchIcon,
  TopicIcon,
} from "../../components/ui/icons";
import { invoke } from "../../lib/desktopInvoke";
import { useLibrary, type Controller, type Point, type Scope, type Topic } from "./data";
import { IdeaEditor, type Editor } from "./IdeaEditor";
import "./ideas.scss";

type SideProps = Scope & { session: string; active: boolean; children: ReactNode };

export function IdeaSidebar({ children, active, ...scope }: SideProps) {
  const { zh, session } = scope;
  const store = useLibrary(scope, active);
  const [selectedTab, setSelectedTab] = useState(0);
  const ideas = selectedTab === 0;
  const base = useId();
  const tab = useRef<HTMLDivElement>(null);
  const baseline = useRef<string | null>(null);
  const [changed, setChanged] = useState(false);
  const data = store.data;
  const paused = data?.independent && !data.available;
  const count = data?.points.filter((p) => p.session === session).length;
  const signature =
    data && JSON.stringify(data.points.filter((p) => p.session === session).map((p) => [p.id, p.topics, p.revision]));
  useEffect(() => {
    if (!signature) return;
    if (ideas) setChanged(false);
    else if (baseline.current !== null && signature !== baseline.current) setChanged(true);
    baseline.current = signature;
  }, [ideas, signature]);
  const tabs = [
    { Icon: LightbulbIcon, label: zh ? "想法" : "Ideas" },
    { Icon: LayerDiagonalIcon, label: zh ? "会话与关联" : "Session and work" },
  ];
  return (
    <IdeaRail active={active && ideas} zh={zh}>
      <div className="idea-tabs" ref={tab} role="tablist" aria-label={zh ? "会话视图" : "Session views"}>
        {tabs.map(({ Icon, label }, i) => {
          const selected = i === selectedTab;
          return (
            <button
              key={i}
              type="button"
              role="tab"
              aria-label={label}
              title={label}
              id={base + i}
              tabIndex={selected ? 0 : -1}
              aria-controls={base + "panel" + i}
              aria-selected={selected}
              onClick={() => setSelectedTab(i)}
              onKeyDown={(e) => {
                if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
                e.preventDefault();
                const next = e.key === "Home" ? 0 : e.key === "End" ? 1 : 1 - i;
                setSelectedTab(next);
                tab.current?.querySelectorAll("button")[next]?.focus();
              }}
            >
              <Icon size={17} aria-hidden="true" />
              {i === 0 && (!!count || paused) && (
                <small data-updated={changed || paused} aria-hidden="true">
                  {paused ? "!" : count}
                </small>
              )}
            </button>
          );
        })}
      </div>
      {paused && (
        <p role="status" className="idea-state">
          {zh
            ? "独立观察已暂停。请检查 Agent 连接和 Observe 的运行时配置。"
            : "Observation paused. Check the agent connection and Observe runtime settings."}
        </p>
      )}
      <div role="tabpanel" id={base + "panel0"} aria-labelledby={base + "0"} hidden={!ideas}>
        {active && <Browser {...scope} store={store} />}
      </div>
      <div role="tabpanel" id={base + "panel1"} aria-labelledby={base + "1"} hidden={ideas}>
        {children}
        {!!data?.work.length && (
          <section className="idea-work">
            <h4>{zh ? "关联工作" : "Related work"}</h4>
            {data.work.map((row) => (
              <div key={row.kind + row.id} title={row.id}>
                <small>{zh ? { change: "变更", space: "空间", experiment: "实验" }[row.kind] : row.kind}</small>
                <span>{row.title}</span>
              </div>
            ))}
          </section>
        )}
      </div>
    </IdeaRail>
  );
}

export function ProjectIdeas(scope: Scope) {
  const store = useLibrary(scope);
  return <Browser {...scope} store={store} />;
}

function Browser({ project, session, zh, store }: Scope & { store: Controller }) {
  const [flat, setFlat] = useState(false);
  const [search, setSearch] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [edit, setEdit] = useState<Editor>();
  const [retry, setRetry] = useState(false);
  const { data, failed } = store;
  const points = useMemo(() => data?.points.filter((p) => !session || p.session === session) ?? [], [data, session]);
  const text = search.trim().toLowerCase();
  if (!data)
    return (
      <div className="idea-browser" role="status">
        {failed ? (
          <button onClick={() => void store.reload()}>{zh ? "重新读取想法" : "Retry loading ideas"}</button>
        ) : zh ? (
          "读取中…"
        ) : (
          "Loading…"
        )}
      </div>
    );
  const chosen = picked.filter((id) => points.some((p) => p.id === id));
  const toggle = (id: string) =>
    setPicked((ids) => (ids.includes(id) ? ids.filter((key) => key !== id) : [...ids, id]));
  const capture = zh ? "从原文记下" : "Capture";
  const searchLabel = zh ? "搜索想法与方向" : "Find ideas and topics";
  const failedBatch = data.status.some((s) => s.state === "failed");
  const pending = data.status.some((s) => s.state === "pending");
  return (
    <section className="idea-browser" data-project={!session} aria-label={zh ? "浏览想法" : "Browse ideas"}>
      {!session && (
        <header>
          <strong>
            {zh ? "全部想法" : "All ideas"} <small>{points.length}</small>
          </strong>
        </header>
      )}
      <div className="idea-toolbar">
        {session && !points.length && !text ? (
          <span className="idea-empty">{zh ? "暂无想法" : "No ideas yet"}</span>
        ) : (
          <label className="idea-search">
            <SearchIcon size={15} aria-hidden="true" />
            <input
              type="search"
              value={search}
              placeholder={session ? (zh ? "搜索" : "Search") : searchLabel}
              aria-label={searchLabel}
              onChange={(e) => setSearch(e.target.value)}
            />
          </label>
        )}
        {session && (
          <button type="button" title={capture} aria-label={capture} onClick={() => setEdit({ kind: "capture" })}>
            <AddIcon size={17} aria-hidden="true" />
          </button>
        )}
      </div>
      {!session && (
        <div className="idea-controls">
          <button aria-pressed={!flat} onClick={() => setFlat(false)}>
            {zh ? "方向" : "Topics"} · {data.topics.length}
          </button>
          <button aria-pressed={flat} onClick={() => setFlat(true)}>
            {zh ? "时间" : "Recent"}
          </button>
        </div>
      )}
      {chosen.length > 0 && (
        <div className="idea-selection">
          <button onClick={() => setEdit({ kind: "group", ids: chosen })}>
            {zh ? "整理所选" : "Organize"} · {chosen.length}
          </button>
          <button onClick={() => setPicked([])}>{zh ? "取消" : "Cancel"}</button>
        </div>
      )}
      {session ? (
        <IdeaTree
          zh={zh}
          points={points}
          topics={data.topics}
          query={text}
          edit={setEdit}
          selected={chosen}
          toggle={toggle}
        />
      ) : (
        <ProjectList
          zh={zh}
          points={points}
          topics={data.topics}
          text={text}
          flat={flat}
          edit={setEdit}
          chosen={chosen}
          toggle={toggle}
        />
      )}
      {session && (failedBatch || pending) && (
        <div className="idea-state">
          <button
            disabled={retry || !data.available}
            onClick={async () => {
              setRetry(true);
              try {
                await invoke("retry_observe", { projectId: project, sessionId: session });
              } catch {
                await store.reload();
              } finally {
                setRetry(false);
              }
            }}
          >
            {failedBatch ? (zh ? "观察失败 · 重试" : "Failed · Retry") : zh ? "待处理 · 继续" : "Pending · Resume"}
          </button>
        </div>
      )}
      {edit && (
        <IdeaEditor
          key={JSON.stringify(edit)}
          edit={edit}
          store={store}
          data={data}
          project={project}
          session={session}
          zh={zh}
          close={(saved) => {
            setEdit(undefined);
            if (saved) setPicked([]);
          }}
        />
      )}
    </section>
  );
}

function ProjectList({
  zh,
  points,
  topics,
  text,
  flat,
  edit,
  chosen,
  toggle,
}: {
  zh: boolean;
  points: Point[];
  topics: Topic[];
  text: string;
  flat: boolean;
  edit: (editor: Editor) => void;
  chosen: string[];
  toggle: (id: string) => void;
}) {
  const topicMatches = (t: Topic) => [t.title, t.summary].some((v) => v.toLowerCase().includes(text));
  const visible = points.filter(
    (p) =>
      p.body.toLowerCase().includes(text) ||
      p.sources.some((s) => s.quote.toLowerCase().includes(text)) ||
      topics.some((t) => p.topics.includes(t.id) && topicMatches(t)),
  );
  const ungrouped = visible.filter((p) => !p.topics.length);
  const groups = topics.filter((t) => topicMatches(t) || visible.some((p) => p.topics.includes(t.id)));
  const list = (items: Point[]) =>
    items.map((p) => (
      <article className="idea-point" key={p.id}>
        <input
          type="checkbox"
          checked={chosen.includes(p.id)}
          aria-label={(zh ? "选择 " : "Select ") + p.body}
          onChange={() => toggle(p.id)}
        />
        <button type="button" onClick={() => edit({ kind: "point", point: p })}>
          <span>{p.body}</span>
          <small>
            {p.sources[0]?.speaker === "user" ? (zh ? "我" : "Me") : "Agent"}
            {p.sessionTitle && <> · {p.sessionTitle}</>}
            {!!p.related.length && (
              <>
                {" "}
                · <ConnectedIcon size={12} />
                {p.related.length}
              </>
            )}
          </small>
        </button>
      </article>
    ));
  return (
    <>
      {!visible.length && (!groups.length || flat) && (
        <p className="idea-empty">
          {text
            ? zh
              ? "没有匹配的想法"
              : "No matching ideas"
            : zh
              ? "讨论中的想法会留在这里。你也可以从原文记下一条。"
              : "Ideas from this conversation appear here. You can also save one from a message."}
        </p>
      )}
      {flat ? (
        <div className="idea-stream">{list(visible)}</div>
      ) : (
        <div className="idea-groups">
          {groups.map((t) => {
            const members = visible.filter((p) => p.topics.includes(t.id));
            return (
              <details key={t.id} className="idea-topic">
                <summary>
                  <TopicIcon size={16} aria-hidden="true" />
                  <strong>{t.title}</strong>
                  <small>{members.length}</small>
                  <ChevronRightIcon size={13} aria-hidden="true" />
                </summary>
                {t.summary && <p>{t.summary}</p>}
                <button className="idea-version" onClick={() => edit({ kind: "topic", topic: t })}>
                  {zh ? "编辑与历史" : "Edit and history"} · v{t.revision}
                </button>
                {list(members)}
              </details>
            );
          })}
          {!!ungrouped.length && (
            <section className="idea-loose">
              <h4>
                {zh ? "尚未归组" : "Ungrouped"} · {ungrouped.length}
              </h4>
              {list(ungrouped)}
            </section>
          )}
        </div>
      )}
    </>
  );
}
