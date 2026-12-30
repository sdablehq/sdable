import { Concept } from "../../components/ui/Concept";
import { ProjectIdeas } from "../ideas/IdeaLibrary";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ArrowLeftIcon, ChevronDownIcon, LightbulbIcon, SearchIcon, PersonIcon } from "../../components/ui/icons";
import { arrange, partition } from "./attention";
import { findText, identity, time, type DirectionIndex, type Matches, type Space, type Write } from "./data";
import { useWork } from "./work";
import { SpaceOverview } from "./SpaceOverview";

export type EditRoute = { kind: "conversation" } | { kind: "fresh"; space: string; title: string; request: string };
type EditReceipt =
  | { kind: "accepted" | "execution-failed"; sessionId: string; turnId?: string | undefined }
  | { kind: "unconfirmed" }
  | { kind: "admission-failed"; reason?: string };
export type ExplorationProps = {
  sendEdit?: ((session: string, content: string | import("../../types/structuredInput").AnnotationBlock, route: EditRoute) => Promise<EditReceipt>) | undefined;
  change?: ((target: import("./data").RelatedChange) => void) | undefined;
  fromChange?: boolean;
  adopt?: ((material: import("../../types/change").Original) => void) | undefined;
  project: string;
  zh: boolean;
  index: DirectionIndex;
  open: string | null;
  show: (id: string | null) => void;
  save: Write;
  chat: (session: string) => Promise<void>;
  pending: boolean;
  error: boolean;
  retry: () => void;
  revision: number;
};
function shortState(space: Space, zh: boolean) {
  if (space.archived) return zh ? "已归档" : "Archived";
  if (space.needsInput || space.waiting) return zh ? "待决定" : "Needs you";
  if (space.running) return zh ? "进行中" : "Working";
  if (space.pinned) return zh ? "已关注" : "Following";
  return "";
}

function Sky({
  entries,
  index,
  zh,
  show,
}: Pick<ExplorationProps, "index" | "zh" | "show"> & { entries: ReturnType<typeof partition>["onBoard"] }) {
  const container = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const node = container.current;
    if (!node) return;
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      const { width, height } = entry.contentRect;
      if (width > 0) setSize({ width: Math.floor(width), height: Math.max(300, Math.floor(height)) });
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const layout = useMemo(() => arrange(entries, size.width, size.height), [entries, size]);
  return (
    <div className="explore-sky" ref={container}>
      <div style={{ height: layout.height }}>
        {size.width > 0 &&
          layout.circles.map(({ space, weight, x, y, radius }) => {
            const state = shortState(space, zh);
            const name = identity(index, space.owner, zh);
            return (
              <button
                key={space.id}
                type="button"
                className="explore-orb"
                title={space.title + " · " + name}
                style={{ left: x - radius, top: y - radius, width: radius * 2, height: radius * 2 }}
                data-major={radius > 84}
                data-quiet={weight < 36}
                data-wait={space.waiting || space.needsInput}
                data-running={space.running}
                onClick={() => show(space.id)}
              >
                <span className="explore-drop">
                  {state && <small>{state}</small>}
                  <strong><Concept display="icon" kind="space" /> {space.title}</strong>
                  <span>{name}</span>
                </span>
              </button>
            );
          })}
      </div>
    </div>
  );
}

function List({ rows, zh, index, show }: Pick<ExplorationProps, "zh" | "index" | "show"> & { rows: Space[] }) {
  return (
    <div className="explore-list">
      {rows.map((s) => (
        <button key={s.id} type="button" onClick={() => show(s.id)}>
          <b>{s.title}</b>
          <span>{shortState(s, zh)}</span>
          <span>{identity(index, s.owner, zh)}</span>
          <time>{time(Math.max(s.lastHuman, s.lastNote ?? 0), zh)}</time>
        </button>
      ))}
    </div>
  );
}

function Recall({
  zh,
  project,
  query,
  profile,
  index,
  show,
}: Pick<ExplorationProps, "zh" | "project" | "index" | "show"> & { query: string; profile: string | null }) {
  const [results, setResults] = useState<Matches | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  async function search() {
    setBusy(true);
    setFailed(false);
    try {
      const value = await findText(project, query, profile, results?.next ?? 0);
      setResults({ results: [...(results?.results ?? []), ...value.results], next: value.next });
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="explore-recall">
      {results?.results.map((r, i) => (
        <button type="button" key={r.event + i} onClick={() => show(r.space)}>
          <small>
            {index.spaces.find((s) => s.id === r.space)?.title} ·{" "}
            {r.kind === "userMessage" ? (zh ? "我" : "Me") : "Agent"}
          </small>
          <p>{r.text}</p>
        </button>
      ))}
      {results?.next !== null && (
        <button disabled={busy} type="button" onClick={() => void search()}>
          <SearchIcon />
          {results
            ? zh
              ? "继续查找更早记录"
              : "Search earlier messages"
            : zh
              ? "在对话原文中查找"
              : "Search conversation text"}
        </button>
      )}
      {failed && <span role="alert">{zh ? "检索失败" : "Search failed"}</span>}
      {results?.next === null && !results.results.length && (
        <small>{zh ? "未找到相关原话" : "No matching messages"}</small>
      )}
    </section>
  );
}

export function ExplorationPage(props: ExplorationProps) {
  const { index, zh, show, open, pending, error, retry, project, save } = props;
  const [term, setTerm] = useState("");
  const [person, setPerson] = useState("");
  const [ideas, setIdeas] = useState(false);
  const [range, setRange] = useState(24);
  const work = useWork();
  const [tab, setMode] = useState<"sky" | "profiles" | "archived">("sky");
  const mode = work?.current.shelf ?? tab;
  useEffect(() => {
    setTerm("");
    setPerson("");
    setIdeas(false);
    setProblem(false);
  }, [mode, project]);
  const [expanded, setExpanded] = useState(false);
  const [problem, setProblem] = useState(false);
  const focus = useRef<HTMLInputElement>(null);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(timer);
  }, []);
  const space = index.spaces.find((row) => row.id === open);
  const query = term.trim().toLowerCase();
  const matching = index.spaces.filter(
    (s) =>
      (!person || s.owner === person) && (s.title + " " + identity(index, s.owner, zh)).toLowerCase().includes(query),
  );
  const board = useMemo(() => partition(index.spaces, range, now), [index.spaces, range, now]);
  const profile = index.profiles.find((p) => p.id === person);
  const active = index.spaces.filter((s) => !s.archived);
  const filtered = mode === "archived" ? matching.filter((s) => s.archived) : matching;
  const browsing = Boolean(query || person || mode !== "sky");
  const setTab = (tab: "sky" | "profiles" | "archived") => {
    setMode(tab);
    setTerm("");
    setPerson("");
    setProblem(false);
  };
  if (error)
    return (
      <div className="explore-empty" role="alert">
        {zh ? "无法读取探索记录" : "Unable to load exploration"}
        <button type="button" onClick={retry}>
          {zh ? "重试" : "Retry"}
        </button>
      </div>
    );
  if (ideas && !open) return <section className="exploration">
    <header className="explore-header workspace-page-header" data-tauri-drag-region>
      <button type="button" onClick={() => setIdeas(false)}><ArrowLeftIcon />{zh ? "返回空间总览" : "Back to spaces"}</button>
      <h1>{zh ? "项目想法" : "Project ideas"}</h1>
    </header>
    <div className="explore-scroll"><ProjectIdeas key={project} project={project} zh={zh} openSession={props.chat} /></div>
  </section>;
  if (open && space) return <SpaceOverview key={space.id} {...props} space={space} />;
  if (open && !pending)
    return (
      <div className="explore-empty">
        <button type="button" onClick={() => show(null)}>
          <ArrowLeftIcon />
          {zh ? "返回空间总览" : "Back to spaces"}
        </button>
      </div>
    );
  return (
    <section className="exploration" aria-busy={pending}>
      <header className="explore-header workspace-page-header" data-tauri-drag-region>
        <h1>
          {!work
            ? zh
              ? "探索"
              : "Explore"
            : mode === "profiles"
              ? zh
                ? "合作者"
                : "Collaborators"
              : mode === "archived"
                ? zh
                  ? "已归档"
                  : "Archived"
                : mode === "all"
                  ? zh
                    ? "全部空间"
                    : "All spaces"
                  : zh
                    ? "空间总览"
                    : "Spaces"}
        </h1>
        {!work && (
          <>
            <button type="button" aria-pressed={mode === "sky"} onClick={() => setTab("sky")}>
              {zh ? "关注" : "In focus"}
            </button>
            <button type="button" aria-pressed={mode === "profiles"} onClick={() => setTab("profiles")}>
              {zh ? "合作者" : "People"}
            </button>
            <button type="button" aria-pressed={mode === "archived"} onClick={() => setTab("archived")}>
              {zh ? "已归档" : "Archived"}
            </button>
          </>
        )}
        <button type="button" onClick={() => setIdeas(true)}><Concept kind="point" plural /></button>
        <label className="explore-search">
          <SearchIcon />
          <input
            type="search"
            value={term}
            maxLength={128}
            placeholder={zh ? "查找空间或合作者" : "Find spaces or people"}
            aria-label={zh ? "查找空间" : "Find spaces"}
            onChange={(e) => setTerm(e.target.value)}
          />
        </label>
      </header>
      {browsing ? (
        <div className="explore-scroll">
          {mode === "profiles" && (
            <section className="explore-people">
              {index.profiles
                .filter(
                  (p) =>
                    !p.retired &&
                    (!query || p.name.toLowerCase().includes(query) || matching.some((s) => s.owner === p.id)),
                )
                .map((p) => (
                  <button
                    type="button"
                    key={p.id}
                    aria-pressed={person === p.id}
                    onClick={() => setPerson(person === p.id ? "" : p.id)}
                  >
                    <PersonIcon />
                    {p.name}
                    <small>{index.spaces.filter((s) => s.owner === p.id).length}</small>
                  </button>
                ))}
              {profile && (
                <form
                  key={profile.id}
                  onSubmit={(e) => {
                    e.preventDefault();
                    setProblem(false);
                    const name = focus.current?.value.trim();
                    if (name) void save({ kind: "rename", profile: profile.id, name }).catch(() => setProblem(true));
                  }}
                >
                  <input
                    ref={focus}
                    maxLength={48}
                    defaultValue={profile.name}
                    aria-label={zh ? "合作者姓名" : "Name"}
                    required
                  />
                  <button type="submit">{zh ? "重命名" : "Rename"}</button>
                  {!active.some((s) => s.owner === person) && (
                    <button
                      type="button"
                      onClick={() =>
                        void save({ kind: "retire", profile: person })
                          .then(() => setPerson(""))
                          .catch(() => setProblem(true))
                      }
                    >
                      {zh ? "退役" : "Retire"}
                    </button>
                  )}
                  {problem && <small role="alert">{zh ? "未能更新，请重试" : "Unable to update"}</small>}
                </form>
              )}
            </section>
          )}
          <List rows={filtered} {...{ index, zh, show }} />
          {!filtered.length && !pending && (
            <div className="explore-empty">{zh ? "没有匹配的空间" : "No matching spaces"}</div>
          )}
          {query && <Recall key={query + person} {...{ zh, project, query, index, show }} profile={person || null} />}
        </div>
      ) : (
        <>
          {!active.length ? (
            <div className="explore-empty">
              <LightbulbIcon />
              <strong>
                {pending ? (zh ? "正在读取…" : "Loading…") : zh ? "从一段讨论开始" : "Start with a conversation"}
              </strong>
              {!pending && (
                <p>
                  {zh
                    ? "在会话中点「保存到空间」，或让 Agent 创建空间并记录想法。"
                    : "Select Save to space in a conversation or ask your agent to create a space and record an idea."}
                </p>
              )}
            </div>
          ) : board.onBoard.length ? (
            <Sky entries={board.onBoard} {...{ index, zh, show }} />
          ) : (
            <div className="explore-empty">{zh ? "当前关注范围内没有空间" : "Nothing in this focus range"}</div>
          )}
          {active.length > 0 && (
            <footer className="explore-footer">
              <div>
                <button
                  type="button"
                  aria-expanded={expanded}
                  onClick={() => setExpanded(!expanded)}
                  disabled={!board.others.length}
                >
                  <ChevronDownIcon />
                  {zh ? "其他空间" : "Other spaces"} · {board.others.length}
                </button>
                <label>
                  {zh ? "专注" : "Narrow"}
                  <input
                    type="range"
                    min={0}
                    max={80}
                    step={4}
                    value={80 - range}
                    aria-label={zh ? "关注范围" : "Focus range"}
                    onChange={(e) => setRange(80 - e.target.valueAsNumber)}
                  />
                  {zh ? "宽泛" : "Broad"}
                </label>
              </div>
              {expanded && <List rows={board.others} {...{ index, zh, show }} />}
            </footer>
          )}
        </>
      )}
    </section>
  );
}
