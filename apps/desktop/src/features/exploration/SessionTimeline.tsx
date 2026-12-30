import { Concept, conceptLabel } from "../../components/ui/Concept";
import { Fragment, useMemo, useState } from "react";
import { SessionIdeas, useIdeaCounts } from "./SessionIdeas";
import { stageLabel } from "./SharedRecord";
import { locales } from "../../i18n/locales";
import type { Work } from "./work";
import type { Destination } from "./recent";
import "./sessionTimeline.scss";

type Child = { kind: Destination; id: string; title: string; label: string; stage?: string };
type Branch = { children: Child[] };

function branches({ catalog, index, zh }: Work) {
  const t = locales[zh ? "zh-CN" : "en-US"];
  const entries = new Map<string, Branch>();
  for (const session of catalog.conversations)
    if (!session.dispatchOrigin) entries.set(session.id, { children: [] });
  const changes = new Map(catalog.changes.map(change => [change.id, change]));
  for (const link of catalog.changeSources ?? []) {
    const change = changes.get(link.change);
    if (change) entries.get(link.session)?.children.push({
      kind: "change", id: change.id, title: change.title, label: stageLabel(change.stage, zh), stage: change.stage,
    });
  }
  const spaces = new Map(index.spaces.map(space => [space.id, space]));
  for (const link of catalog.spaceSources ?? []) {
    const space = spaces.get(link.space);
    if (space) entries.get(link.session)?.children.push({
      kind: "space", id: space.id, title: space.title, label: space.archived ? (zh ? "已归档" : "Archived") : conceptLabel("space", t),
    });
  }
  for (const experiment of catalog.experiments) {
    const branch = experiment.source && entries.get(experiment.source);
    if (!branch) continue;
    if (!experiment.finished)
      branch.children.push({ kind: "experiment", id: experiment.id, title: experiment.title, label: conceptLabel("experiment", t) });
    else for (const version of experiment.versions) {
      if (version.available) branch.children.push({ kind: "artifact", id: version.id, title: version.title, label: conceptLabel("artifact", t) });
    }
  }
  return catalog.conversations.flatMap(session => {
    const branch = entries.get(session.id);
    if (!branch) return [];
    const title = session.title || (zh ? "新建会话" : "New conversation");
    return [{ ...branch, session, title, at: session.lastTurn ?? 0 }];
  }).sort((a, b) => b.at - a.at);
}

function dayLabel(date: Date | null, zh: boolean) {
  if (!date) return zh ? "其他会话" : "Other conversations";
  const day = new Date();
  const sameYear = date.getFullYear() === day.getFullYear();
  if (date.toDateString() === day.toDateString()) return zh ? "今天" : "Today";
  day.setDate(day.getDate() - 1);
  if (date.toDateString() === day.toDateString()) return zh ? "昨天" : "Yesterday";
  day.setDate(day.getDate() - 1);
  if (date.toDateString() === day.toDateString()) return zh ? "前天" : "Two days ago";
  return date.toLocaleDateString(zh ? "zh-CN" : "en-US", {
    ...(sameYear ? {} : { year: "numeric" }), month: "short", day: "numeric",
  });
}

export function SessionTimeline({ work }: { work: Work }) {
  const { project, zh, catalog, index, open } = work;
  const ideas = useIdeaCounts(project);
  const [reading, setReading] = useState<{ id: string; grouped: boolean }>();
  const rows = useMemo(() => branches(work), [catalog, index, zh]);
  const selected = reading && rows.find(row => row.session.id === reading.id);
  const [limit, setLimit] = useState(40);
  const clock = new Intl.DateTimeFormat(zh ? "zh-CN" : "en-US", { hour: "2-digit", minute: "2-digit", hour12: false });
  let previousDay = "";
  return <div className="session-timeline">
    {ideas.failed && <button type="button" onClick={() => void ideas.reload()}>{zh ? "重新读取想法" : "Reload ideas"}</button>}
    {work.spaceRead === "failed" && <button type="button" onClick={work.retry}>{zh ? "重新读取空间" : "Reload spaces"}</button>}
    {!rows.length && <p className="space-muted">{zh ? "从新建会话开始，讨论和相关工作会出现在这里。" : "Start a conversation to see it and its work here."}</p>}
    {rows.slice(0, limit).map(({ session, title, at, children }) => {
      const { points = 0, topics = 0 } = ideas.counts?.[session.id] ?? {};
      const pointLabel = zh ? "查看全部 " + points + " 个想法" : "View all " + points + (points === 1 ? " idea" : " ideas");
      const topicLabel = zh ? "查看 " + topics + " 个讨论方向" : "View " + topics + (topics === 1 ? " topic" : " topics");
      const date = at ? new Date(at) : null;
      const day = dayLabel(date, zh);
      const showDate = previousDay !== day;
      previousDay = day;
      return <Fragment key={session.id}>
        {showDate && <h2 className="timeline-day">{day}</h2>}
        <article>
          <div className="timeline-heading">
            <button className="timeline-session" type="button" onClick={() => open("conversation", session.id)}>
              <Concept display="icon" kind="conversation" /><strong title={title}>{title}</strong>
            </button>
            {topics > 0 && (
              <button type="button" className="timeline-ideas" aria-haspopup="dialog" aria-label={topicLabel + " · " + title}
                title={topicLabel} onClick={() => setReading({ id: session.id, grouped: true })}>
                <Concept kind="topic" display="icon" size={16} />{topics}
              </button>
            )}
            {points > 0 && (
              <button type="button" className="timeline-ideas" aria-haspopup="dialog" aria-label={pointLabel + " · " + title}
                title={pointLabel} onClick={() => setReading({ id: session.id, grouped: false })}>
                <Concept kind="point" display="icon" />{points}
              </button>
            )}
            {date && <time dateTime={date.toISOString()} title={date.toLocaleString(zh ? "zh-CN" : "en-US")}>
              {clock.format(date)}
            </time>}
          </div>
          {children.length > 0 && <ul>
            {children.map(item => <li key={item.kind + item.id}>
              <button type="button" className="timeline-child" onClick={() => open(item.kind, item.id)}>
                <Concept display="icon" kind={item.kind} /><span title={item.title}>{item.title}</span>
                <small data-stage={item.stage}>{item.label}</small>
              </button>
            </li>)}
          </ul>}
        </article>
      </Fragment>;
    })}
    {selected && reading && <SessionIdeas grouped={reading.grouped} key={selected.session.id} project={project} zh={zh}
      session={selected.session.id} title={selected.title} close={() => setReading(undefined)} />}
    {limit < rows.length && <button type="button" onClick={() => setLimit(limit + 40)}>{zh ? "显示更多" : "Show more"}</button>}
  </div>;
}
