import { Fragment, useEffect, useMemo, useState } from "react";
import {
  BotIcon,
  PersonIcon,
  PeopleIcon,
  ChevronRightIcon,
  EditIcon,
  LightbulbIcon,
  StarIcon,
  TopicIcon,
} from "../../components/ui/icons";
import { CaptureButton, IdeaToolbar, type Mode } from "./IdeaToolbar";
import { ThreadEditor } from "./ThreadEditor";
import { origin, sourceOrder, type Controller, type Point, type Topic } from "./data";
import type { Editor } from "./IdeaEditor";
import { useIdeaMotion } from "./useIdeaMotion";

type Props = {
  store: Controller;
  zh: boolean;
  topics: Topic[];
  points: Point[];
  selected: string[];
  toggle: (id: string) => void;
  edit: (editor: Editor) => void;
};

function threads(points: Point[]) {
  const roots: Point[][] = [];
  const membership = new Map<string, Point[]>();
  for (const point of points) {
    const chain = point.parent && membership.get(point.parent);
    if (chain) {
      chain.push(point);
      membership.set(point.id, chain);
    } else {
      const group = [point];
      roots.push(group);
      membership.set(point.id, group);
    }
  }
  return roots;
}

export function IdeaTree({ store, zh, topics, points, selected, toggle, edit }: Props) {
  const [adjusting, setAdjusting] = useState(false);
  const [mode, setMode] = useState<Mode>("linked");
  const [text, setText] = useState("");
  useEffect(() => {
    if (!points.length) {
      setText("");
      setMode("linked");
    }
  }, [points.length]);
  const query = text.trim().toLowerCase();
  const [folds, setFolds] = useState<Record<string, boolean>>({});
  const [results, setResults] = useState<Record<string, boolean>>({});
  const state = query ? results : folds;
  const isOpen = (id: string) => state[id] ?? (!!query || !id.startsWith("chain:"));
  const flip = (id: string) => {
    const update = query ? setResults : setFolds;
    update({ ...state, [id]: !isOpen(id) });
  };
  const ordered = useMemo(() => [...points].sort(sourceOrder), [points]);
  const tree = useIdeaMotion(ordered, topics, query, state, mode);
  const matches = (text: string) => text.toLowerCase().includes(query);
  const matching = (p: Point) => matches(p.body) || p.sources.some((s) => matches(s.quote));
  const byTopic = new Map<string, Point[][]>();
  const loose: Point[][] = [];
  const keys: string[] = [];
  const chains = useMemo(() => threads(ordered), [ordered]);
  const capture = () => edit({ kind: "capture" });
  if (!points.length) return <CaptureButton zh={zh} capture={capture} />;
  if (mode === "linked")
    for (const chain of chains) {
      const ids = new Set(chain.flatMap((p) => p.topics));
      if (!ids.size && chain.some(matching)) loose.push(chain);
      if (chain.length > 1) keys.push("chain:" + chain[0]!.id);
      for (const id of ids) {
        const members = byTopic.get(id);
        if (members) members.push(chain);
        else byTopic.set(id, [chain]);
      }
    }

  const row = (p: Point, group?: string, chain?: Point[], child = false) => {
    const label = (zh ? "选择 " : "Select ") + p.body;
    const linked = chain && chain.length > 1;
    const key = "chain:" + p.id;
    const open = linked && isOpen(key);
    const source = origin(p);
    const Icon = !child ? LightbulbIcon : source === "user" ? PersonIcon : source === "both" ? PeopleIcon : BotIcon;
    const inspect = () => edit({ kind: "point", point: p });
    const inspectLabel = (zh ? "想法与出处 · " : "Idea and sources · ") + p.body;
    const checkbox = !linked || !!selected.length;
    return (
      <li
        key={p.id}
        className="idea-leaf"
        data-point={p.id}
        data-group={group}
        data-child={child}
        data-members={linked ? chain.map((member) => member.id).join(" ") : undefined}
      >
        {checkbox && (
          <label title={label}>
            <input type="checkbox" aria-label={label} checked={selected.includes(p.id)} onChange={() => toggle(p.id)} />
            <Icon size={15} aria-hidden="true" />
          </label>
        )}
        <button
          type="button"
          aria-expanded={linked ? open : undefined}
          onClick={() => (linked ? flip(key) : inspect())}
        >
          {!checkbox && <LightbulbIcon size={15} aria-hidden="true" />}
          <span>{p.body}</span>
          {linked && <small aria-hidden="true">{chain.length}</small>}
        </button>
        {linked && (
          <button
            type="button"
            hidden={!open}
            className="idea-inspect"
            title={inspectLabel}
            aria-label={inspectLabel}
            onClick={inspect}
          >
            <EditIcon size={14} />
          </button>
        )}
      </li>
    );
  };
  const thread = (members: Point[], group?: string) => {
    const p = members[0]!;
    const open = isOpen("chain:" + p.id);
    return (
      <Fragment key={p.id}>
        {row(p, group, members)}
        {open && members.slice(1).map((child) => row(child, group, undefined, true))}
      </Fragment>
    );
  };
  const branches = [...topics].reverse().flatMap((topic) => {
    const items = byTopic.get(topic.id);
    if (!items) return [];
    const members =
      matches(topic.title) || matches(topic.summary) ? items : items.filter((chain) => chain.some(matching));
    if (!members.length) return [];
    const opened = isOpen(topic.id);
    keys.push(topic.id);
    const label = (zh ? "编辑与历史 · " : "Edit and history · ") + topic.title;
    return [
      <li key={topic.id}>
        <div className="idea-branch" data-topic={topic.id}>
          <button
            type="button"
            aria-expanded={opened}
            title={[topic.title, topic.summary].filter(Boolean).join("\n")}
            onClick={() => flip(topic.id)}
          >
            <span className="idea-topic-icon" aria-hidden="true">
              <StarIcon size={16} />
              <TopicIcon size={16} />
            </span>
            <span>{topic.title}</span>
            <ChevronRightIcon size={13} aria-hidden="true" />
          </button>
          <button
            className="idea-rename"
            type="button"
            aria-label={label}
            title={label}
            onClick={() => edit({ kind: "topic", topic })}
          >
            <EditIcon size={14} aria-hidden="true" />
          </button>
        </div>
        {opened && <ul>{members.map((chain) => thread(chain, topic.id))}</ul>}
      </li>,
    ];
  });
  const visible =
    mode === "linked"
      ? []
      : ordered.filter(
          (p) => matching(p) || topics.some((t) => p.topics.includes(t.id) && (matches(t.title) || matches(t.summary))),
        );
  const sections = (["user", "agent", "both"] as const).flatMap((s) => {
    if (mode !== "source") return [];
    const members = visible.filter((p) => origin(p) === s);
    if (!members.length) return [];
    const key = "source:" + s;
    keys.push(key);
    const open = isOpen(key);
    const title = s === "agent" ? "Agent" : s === "user" ? (zh ? "用户" : "User") : zh ? "共同" : "Both";
    return [
      <li key={key}>
        <button type="button" className="idea-origin" aria-expanded={open} onClick={() => flip(key)}>
          {title}
          <small>{members.length}</small>
        </button>
        {open && <ul className="idea-origin-list">{members.map((p) => row(p, key))}</ul>}
      </li>,
    ];
  });
  const expanded = keys.every(isOpen);
  const toggleAll = () => setFolds({ ...folds, ...Object.fromEntries(keys.map((key) => [key, !expanded])) });
  return (
    <>
      <IdeaToolbar
        zh={zh}
        mode={mode}
        switchTo={setMode}
        text={text}
        search={(value) => {
          setText(value);
          setResults({});
        }}
        capture={capture}
        expanded={expanded}
        toggleAll={keys.length ? toggleAll : undefined}
        adjust={ordered.length > 1 ? () => setAdjusting(true) : undefined}
      />
      {adjusting && (
        <ThreadEditor
          points={ordered}
          zh={zh}
          store={store}
          close={(saved) => {
            setAdjusting(false);
            if (saved) {
              setFolds({});
              setMode("linked");
            }
          }}
        />
      )}
      {query && !loose.length && !branches.length && !visible.length && (
        <p className="idea-empty">{zh ? "没有匹配的想法" : "No matching ideas"}</p>
      )}
      <ul ref={tree} className="idea-tree" data-selecting={!!selected.length}>
        {loose.map((chain) => thread(chain))}
        {branches}
        {mode === "flat" && visible.map((p) => row(p))}
        {sections}
      </ul>
    </>
  );
}
