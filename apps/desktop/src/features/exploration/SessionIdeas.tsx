import { Concept } from "../../components/ui/Concept";
import { useEffect, useId, useMemo, useState } from "react";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ChevronRightIcon } from "../../components/ui/icons";
import { invoke } from "../../lib/desktopInvoke";
import { listen } from "../../lib/events";
import { groupThreads, sourceOrder, threads, useLibrary, type Point, type Topic } from "../ideas/data";

type IdeaCounts = Record<string, { points: number; topics: number }>;

export function useIdeaCounts(project: string) {
  const [counts, setCounts] = useState<IdeaCounts>();
  const [failed, setFailed] = useState(false);
  const [attempt, retry] = useState(0);
  useEffect(() => {
    let active = true;
    let sequence = 0;
    let timer: ReturnType<typeof setTimeout>;
    const refresh = async () => {
      if (!active) return;
      const id = ++sequence;
      try {
        const result = await invoke<IdeaCounts>("read_project_ideas", { projectId: project, kind: "ideaCounts" });
        if (!active || id !== sequence) return;
        setCounts(result);
        setFailed(false);
      } catch {
        if (active && id === sequence) setFailed(true);
      }
    };
    const stop = listen<{ projectId: string }>("sdable-ideas-updated", ({ payload }) => {
      if (!active || payload.projectId !== project) return;
      clearTimeout(timer);
      timer = setTimeout(refresh, 120);
    });
    void stop.then(refresh, refresh);
    return () => {
      active = false;
      clearTimeout(timer);
      void stop.then(unlisten => unlisten(), () => {});
    };
  }, [project, attempt]);
  return { counts, failed, reload: () => retry(n => n + 1) };
}

function IdeaList({ chains }: { chains: Point[][] }) {
  return <ul className="session-idea-list">
    {chains.map(chain => <li key={chain[0]!.id}>
      <Concept kind="point" display="icon" />
      <div>{chain.map(point => <p key={point.id}>{point.body}</p>)}</div>
    </li>)}
  </ul>;
}

function Group({ topic, title, chains, total, expanded }: {
  topic?: Topic; title: string; chains: Point[][]; total: Point[][]; expanded: boolean;
}) {
  const [open, toggle] = useState(expanded);
  return <section>
    <button type="button" aria-expanded={open} onClick={() => toggle(!open)}>
      <Concept kind={topic ? "topic" : "point"} display="icon" size={16} />
      <strong>{title}</strong>
      <small><Concept kind="point" display="icon" size={13} />{total.reduce((n, chain) => n + chain.length, 0)}</small>
      <ChevronRightIcon size={14} aria-hidden="true" />
    </button>
    {open && <>
      {topic?.summary && <p className="session-topic-summary">{topic.summary}</p>}
      <IdeaList chains={chains} />
    </>}
  </section>;
}

type Props = { grouped: boolean; project: string; session: string; title: string; zh: boolean; close: () => void };

export function SessionIdeas({ grouped, project, session, title, zh, close }: Props) {
  const id = useId();
  const { data, failed, reload } = useLibrary({ project, session, zh });
  const [search, setSearch] = useState("");
  const term = search.trim().toLowerCase();
  const all = useMemo(() => threads([...(data?.points ?? [])].sort(sourceOrder)), [data]);
  const { byTopic, loose } = useMemo(() => groupThreads(all), [all]);
  const matches = (text: string) => text.toLowerCase().includes(term);
  const filter = (chains: Point[][]) => term ? chains.filter(chain => chain.some(p => matches(p.body))) : chains;
  const groups = !grouped ? [] : [...(data?.topics ?? [])].reverse().flatMap(topic => {
    const members = byTopic.get(topic.id);
    if (!members) return [];
    const chains = matches(topic.title) || matches(topic.summary) ? members : filter(members);
    return chains.length ? [{ topic, chains, members }] : [];
  });
  const other = filter(grouped ? loose : all);
  const hint = !grouped ? (zh ? "搜索全部想法" : "Search all ideas") : zh ? "搜索想法与方向" : "Find ideas and topics";
  return <Dialog onClose={close} labelledBy={id}>
    <div className="confirmation-card session-ideas">
      <DialogCloseButton label={zh ? "关闭" : "Close"} onClick={close} />
      <h2 id={id}>{title}</h2>
      <input type="search" value={search} placeholder={hint} aria-label={hint} onChange={e => setSearch(e.target.value)} />
      <div className="session-ideas-body" key={term}>
        {failed ? <button type="button" onClick={() => void reload()}>{zh ? "重新读取想法" : "Reload ideas"}</button>
          : !data ? <p>{zh ? "正在读取…" : "Loading…"}</p>
          : !groups.length && !other.length ? <p>{zh ? "没有匹配的想法" : "No matching ideas"}</p>
          : <>
            {groups.map(({ topic, chains, members }) => <Group key={topic.id} topic={topic} title={topic.title}
              chains={chains} total={members} expanded={!!term || groups.length === 1} />)}
            {other.length > 0 && (grouped && byTopic.size
              ? <Group title={zh ? "未归类" : "Ungrouped"} chains={other} total={loose} expanded={!!term} />
              : <IdeaList chains={other} />)}
          </>}
      </div>
    </div>
  </Dialog>;
}
