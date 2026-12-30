import { locales } from "../../i18n/locales";
import { Concept, conceptLabel } from "../../components/ui/Concept";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { IdeaRail } from "./IdeaRail";
import { useIdeaDrop } from "./useIdeaDrop";
import { IdeaTree } from "./IdeaTree";
import {
  ChevronRightIcon,
  ConnectedIcon,
  LayerDiagonalIcon,
  SearchIcon,
  RefreshIcon,
  EyeIcon,
} from "../../components/ui/icons";
import { invoke } from "../../lib/desktopInvoke";
import { origin, useLibrary, type Controller, type Point, type Scope, type Topic } from "./data";
import { IdeaEditor, type Editor } from "./IdeaEditor";
import "./ideas.scss";

type SideProps = Scope & { session: string; active: boolean; children: ReactNode };

function ObservationEye() {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setVisible(true), 1000);
    return () => window.clearTimeout(timer);
  }, []);
  return visible ? <EyeIcon size={11} className="idea-eye" aria-hidden="true" /> : null;
}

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
  const [retry, setRetry] = useState(false);
  const paused = data?.independent && !data.available;
  const failedBatch = data?.status.some((s) => s.state === "failed");
  const [details, setDetails] = useState(false);
  const recovery = useRef<HTMLDivElement>(null);
  const issue = store.failed
    ? zh
      ? "重新读取想法"
      : "Reload ideas"
    : paused
      ? zh
        ? "想法记录已暂停"
        : "Idea capture is paused"
      : failedBatch
        ? zh
          ? "重新提取想法"
          : "Retry idea extraction"
        : undefined;
  const points = useMemo(() => data?.points.filter((p) => p.session === session), [data?.points, session]);
  const hasPoints = !!points?.length;
  const updated = !ideas && hasPoints && changed && !issue;
  const observing = data?.independent && data.available && data.observing && !issue && !updated;
  let hint = issue;
  if (updated) hint = zh ? "想法有更新" : "Ideas updated";
  if (observing) hint = zh ? "正在整理想法" : "Organizing ideas";
  useEffect(() => {
    if (!details) return;
    if (!issue || !active || !ideas) {
      setDetails(false);
      return;
    }
    const closeOutside = (event: Event) => {
      const target = event.target;
      if (target instanceof Node && !tab.current?.contains(target) && !recovery.current?.contains(target))
        setDetails(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing) return;
      event.preventDefault();
      event.stopPropagation();
      if (recovery.current?.contains(document.activeElement)) tab.current?.querySelector("button")?.focus();
      setDetails(false);
    };
    document.addEventListener("pointerdown", closeOutside, true);
    document.addEventListener("focusin", closeOutside, true);
    document.addEventListener("keydown", escape, true);
    return () => {
      document.removeEventListener("pointerdown", closeOutside, true);
      document.removeEventListener("focusin", closeOutside, true);
      document.removeEventListener("keydown", escape, true);
    };
  }, [details, issue, active, ideas]);
  const resume = async () => {
    setRetry(true);
    try {
      await invoke("retry_observe", { projectId: scope.project, sessionId: session });
      setDetails(false);
    } catch {
      await store.reload();
    } finally {
      setRetry(false);
    }
  };
  const signature = useMemo(() => {
    if (!points || !data?.topics) return;
    const topics = new Map(data.topics.map((topic) => [topic.id, topic.revision]));
    return JSON.stringify(points.map((p) => [p.id, p.revision, p.topics.map((id) => [id, topics.get(id)])]));
  }, [points, data?.topics]);
  useEffect(() => {
    if (!signature) return;
    if (ideas) setChanged(false);
    else if (baseline.current !== null && signature !== baseline.current) setChanged(true);
    baseline.current = signature;
  }, [ideas, signature]);
  const tabs = [
    { Icon: null, label: conceptLabel("point", locales[zh ? "zh-CN" : "en-US"], true) },
    { Icon: LayerDiagonalIcon, label: zh ? "会话与关联" : "Session and work" },
  ];
  return (
    <IdeaRail active={active && ideas && hasPoints} zh={zh}>
      <div
        className="idea-tabs"
        data-empty={ideas && !hasPoints}
        ref={tab}
        role="tablist"
        aria-label={zh ? "会话视图" : "Session views"}
      >
        {tabs.map(({ Icon, label }, i) => {
          const selected = i === selectedTab;
          return (
            <button
              key={i}
              type="button"
              role="tab"
              aria-label={label}
              title={i === 0 && hint ? label + " · " + hint : label}
              aria-description={i === 0 ? hint : undefined}
              data-alert={i === 0 && !!issue}
              data-updated={i === 0 && updated}
              id={base + i}
              tabIndex={selected ? 0 : -1}
              aria-controls={base + "panel" + i}
              aria-selected={selected}
              onClick={() => {
                setSelectedTab(i);
                setDetails(i === 0 && !!issue && !details);
              }}
              onKeyDown={(e) => {
                if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
                e.preventDefault();
                const next = e.key === "Home" ? 0 : e.key === "End" ? 1 : 1 - i;
                setSelectedTab(next);
                tab.current?.querySelectorAll("button")[next]?.focus();
              }}
            >
              {Icon ? <Icon size={17} aria-hidden="true" /> : <Concept kind="point" display="icon" size={17} />}
              {i === 0 && observing && <ObservationEye key={session} />}
            </button>
          );
        })}
      </div>
      {ideas && issue && details && (
        <div className="idea-recovery" ref={recovery}>
          {paused ? (
            <p>{zh ? "请检查 Agent 连接和 Observe 配置。" : "Check the agent connection and Observe settings."}</p>
          ) : (
            <button type="button" disabled={retry} onClick={() => void (store.failed ? store.reload() : resume())}>
              <RefreshIcon size={14} aria-hidden="true" />
              {issue}
            </button>
          )}
        </div>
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
                <small><Concept kind={row.kind} size={13} /></small>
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

function Browser({ project, session, zh, store, openSession }: Scope & { store: Controller }) {
  const [flat, setFlat] = useState(false);
  const [search, setSearch] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [edit, setEdit] = useState<Editor>();
  const { data, failed } = store;
  const points = useMemo(
    () => data?.points.filter((p) => !session || p.session === session) ?? [],
    [data?.points, session],
  );
  const drop = useIdeaDrop(points, store, zh);
  const text = search.trim().toLowerCase();
  if (session && !data) return null;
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

  const searchLabel = zh ? "搜索想法与方向" : "Find ideas and topics";
  return (
    <section
      className="idea-browser"
      data-project={!session}
      aria-label={zh ? "浏览想法" : "Browse ideas"}
      {...drop.handlers}
    >
      {drop.status && (
        <span className="idea-drop-status" role="status">
          {drop.status}
        </span>
      )}
      {!session && (
        <header>
          <strong>
            {zh ? "全部想法" : "All ideas"} <small>{points.length}</small>
          </strong>
        </header>
      )}
      {!session && (
        <label className="idea-search">
          <SearchIcon size={15} aria-hidden="true" />
          <input
            type="search"
            value={search}
            placeholder={searchLabel}
            aria-label={searchLabel}
            onChange={(e) => setSearch(e.target.value)}
          />
        </label>
      )}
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
          {chosen.length === 2 && !points.find((p) => p.id === chosen[0])?.related.includes(chosen[1]!) && (
            <button
              onClick={() =>
                void store.submit({ kind: "link", point: chosen[0], other: chosen[1], linked: true }).then((ok) => {
                  if (ok) setPicked([]);
                })
              }
            >
              {zh ? "关联所选" : "Link selected"}
            </button>
          )}
          <button onClick={() => setPicked([])}>{zh ? "取消" : "Cancel"}</button>
        </div>
      )}
      {session ? (
        <IdeaTree
          store={store}
          zh={zh}
          points={points}
          topics={data.topics}
          key={session}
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
      {edit && (
        <IdeaEditor
          key={JSON.stringify(edit)}
          edit={edit}
          openSession={openSession}
          inspect={(point) => setEdit({ kind: "point", point })}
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
    (p) => p.body.toLowerCase().includes(text) || topics.some((t) => p.topics.includes(t.id) && topicMatches(t)),
  );
  const ungrouped = visible.filter((p) => !p.topics.length);
  const groups = topics.filter((t) => topicMatches(t) || visible.some((p) => p.topics.includes(t.id)));
  const list = (items: Point[]) =>
    items.map((p) => (
      <article className="idea-point" data-point={p.id} key={p.id}>
        <input
          type="checkbox"
          checked={chosen.includes(p.id)}
          aria-label={(zh ? "选择 " : "Select ") + p.body}
          onChange={() => toggle(p.id)}
        />
        <button type="button" onClick={() => edit({ kind: "point", point: p })}>
          <span>{p.body}</span>
          <small>
            {origin(p) === "user" ? (zh ? "我" : "Me") : origin(p) === "both" ? (zh ? "共同" : "Both") : "Agent"}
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
              ? "讨论中记下的想法会留在这里。"
              : "Ideas from your conversations appear here."}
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
                <summary data-topic={t.id}>
                  <Concept kind="topic" display="icon" size={16} />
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
