import { useEffect, useState } from "react";
import { ChevronRightIcon, EditIcon, LightbulbIcon, StarIcon, TopicIcon } from "../../components/ui/icons";
import type { Point, Topic } from "./data";
import type { Editor } from "./IdeaEditor";
import { useIdeaMotion } from "./useIdeaMotion";

type Props = {
  zh: boolean;
  topics: Topic[];
  points: Point[];
  query: string;
  selected: string[];
  toggle: (id: string) => void;
  edit: (editor: Editor) => void;
};

export function IdeaTree({ zh, topics, points, query, selected, toggle, edit }: Props) {
  const [collapsed, setCollapsed] = useState<string[]>([]);
  const [foldedResults, setFoldedResults] = useState<string[]>([]);
  const tree = useIdeaMotion(points, topics, query, collapsed);
  useEffect(() => {
    setFoldedResults((ids) => (ids.length ? [] : ids));
  }, [query]);
  const byTopic = new Map<string, Point[]>();
  const loose: Point[] = [];
  const matches = (text: string) => text.toLowerCase().includes(query);
  const matching = (p: Point) => matches(p.body) || p.sources.some((s) => matches(s.quote));
  for (const point of points) {
    if (!point.topics.length && matching(point)) loose.push(point);
    for (const id of point.topics) {
      const members = byTopic.get(id);
      if (members) members.push(point);
      else byTopic.set(id, [point]);
    }
  }

  const row = (p: Point, group?: string) => {
    const label = (zh ? "选择 " : "Select ") + p.body;
    return (
      <li key={p.id} className="idea-leaf" data-point={p.id} data-group={group}>
        <label title={label}>
          <input type="checkbox" aria-label={label} checked={selected.includes(p.id)} onChange={() => toggle(p.id)} />
          <LightbulbIcon size={15} aria-hidden="true" />
        </label>
        <button type="button" onClick={() => edit({ kind: "point", point: p })}>
          <span>{p.body}</span>
        </button>
      </li>
    );
  };
  const branches = topics.flatMap((topic) => {
    const items = byTopic.get(topic.id);
    if (!items) return [];
    const members = matches(topic.title) || matches(topic.summary) ? items : items.filter(matching);
    if (!members.length) return [];
    const opened = !(query ? foldedResults : collapsed).includes(topic.id);
    const update = query ? setFoldedResults : setCollapsed;
    const label = (zh ? "编辑与历史 · " : "Edit and history · ") + topic.title;
    return [
      <li key={topic.id}>
        <div className="idea-branch" data-topic={topic.id}>
          <button
            type="button"
            aria-expanded={opened}
            title={[topic.title, topic.summary].filter(Boolean).join("\n")}
            onClick={() => update((ids) => (opened ? [...ids, topic.id] : ids.filter((id) => id !== topic.id)))}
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
        {opened && <ul>{members.map((p) => row(p, topic.id))}</ul>}
      </li>,
    ];
  });
  if (!loose.length && !branches.length)
    return query ? <p className="idea-empty">{zh ? "没有匹配的想法" : "No matching ideas"}</p> : null;
  return (
    <ul ref={tree} className="idea-tree" data-selecting={!!selected.length}>
      {loose.map((p) => row(p))}
      {branches}
    </ul>
  );
}
