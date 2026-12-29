import { useEffect, useId, useState } from "react";
import { ThreadHistory } from "./ThreadEditor";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import {
  messages,
  origin,
  sourceOrder,
  type Point,
  type Topic,
  type Scope,
  type Controller,
  type Library,
  type Message,
  type Page,
} from "./data";

export type Editor =
  | { kind: "capture" }
  | { kind: "point"; point: Point }
  | { kind: "group"; ids: string[] }
  | { kind: "topic"; topic: Topic };
type Props = Scope & { edit: Editor; data: Library; store: Controller; close: (saved: boolean) => void };

function Capture({
  project,
  session,
  zh,
  save,
}: {
  project: string;
  session: string;
  zh: boolean;
  save: (op: object) => void;
}) {
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState(false);
  const [before, setBefore] = useState<number[]>([]);
  const [selected, setSelected] = useState<Message>();
  const [quote, setQuote] = useState("");
  const [body, setBody] = useState("");
  useEffect(() => {
    let live = true;
    setPage(undefined);
    setError(false);
    void messages(project, session, before.at(-1)).then(
      (value) => {
        if (live) setPage(value);
      },
      () => {
        if (live) setError(true);
      },
    );
    return () => {
      live = false;
    };
  }, [before, session, project]);
  if (selected)
    return (
      <>
        <button type="button" onClick={() => setSelected(undefined)}>
          {zh ? "重新选择原文" : "Choose another message"}
        </button>
        <blockquote>{selected.text}</blockquote>
        <label>
          {zh ? "原文摘录" : "Exact excerpt"}
          <textarea value={quote} maxLength={2000} onChange={(e) => setQuote(e.target.value)} />
        </label>
        <label>
          {zh ? "想法" : "Idea"}
          <textarea value={body} maxLength={2000} onChange={(e) => setBody(e.target.value)} />
        </label>
        <button
          type="button"
          className="idea-primary"
          disabled={!body.trim() || !quote.trim() || !selected.text.includes(quote)}
          onClick={() =>
            save({
              kind: "capture",
              points: [{ body, sources: [{ event: selected.event, revision: selected.revision, quote }] }],
            })
          }
        >
          {zh ? "记下" : "Save idea"}
        </button>
      </>
    );
  return (
    <>
      {error ? (
        <button onClick={() => setBefore([...before])}>{zh ? "重试" : "Retry"}</button>
      ) : !page ? (
        <p>…</p>
      ) : (
        !page.messages.length && <p>{zh ? "这一页没有可记录的对话" : "No eligible messages on this page"}</p>
      )}
      {page?.messages.map((m) => (
        <button
          key={m.event}
          type="button"
          className="idea-source"
          onClick={() => {
            setSelected(m);
            const text = Array.from(m.text).slice(0, 2000).join("");
            setBody(text);
            setQuote(text);
          }}
        >
          <small>{m.speaker === "user" ? (zh ? "我" : "Me") : "Agent"}</small>
          <span>{m.text}</span>
        </button>
      ))}
      <div className="idea-controls">
        {!!before.length && (
          <button type="button" onClick={() => setBefore(before.slice(0, -1))}>
            {zh ? "较新" : "Newer"}
          </button>
        )}
        {page?.next != null && (
          <button
            type="button"
            onClick={() => {
              if (page.next != null) setBefore([...before, page.next]);
            }}
          >
            {zh ? "更早" : "Older"}
          </button>
        )}
      </div>
    </>
  );
}

function Original({ point, project, zh }: { point: Point; project: string; zh: boolean }) {
  const [view, setView] = useState<{ id: string; text: string }>();
  const [error, setError] = useState(false);
  return (
    <>
      {point.sources.map((s, i) => (
        <div key={i}>
          <blockquote>{s.quote}</blockquote>
          <button
            type="button"
            onClick={async () => {
              if (view?.id === s.event) {
                setView(undefined);
                return;
              }
              setError(false);
              try {
                const page = await messages(project, point.session, undefined, s.event);
                const exact = page.messages.find(
                  (m) => m.event === s.event && m.revision === s.revision && m.text.includes(s.quote),
                );
                if (exact) setView({ id: s.event, text: exact.text });
                else setError(true);
              } catch {
                setError(true);
              }
            }}
          >
            {view?.id === s.event ? (zh ? "收起" : "Collapse") : zh ? "查看原文" : "Read original"}
          </button>
          {view?.id === s.event && <p className="idea-original">{view.text}</p>}
        </div>
      ))}
      {error && <p role="alert">{zh ? "原文已变化或不可读" : "The original changed or is unavailable"}</p>}
    </>
  );
}

export function IdeaEditor({ edit, data, store, close, project, session, zh }: Props) {
  const id = useId();
  const point = edit.kind === "point" ? edit.point : undefined;
  const topic = edit.kind === "topic" ? edit.topic : undefined;
  const [name, setName] = useState(topic?.title ?? "");
  const [summary, setSummary] = useState(topic?.summary ?? "");
  const [body, setBody] = useState(point?.body ?? "");
  const [remove, setRemove] = useState(false);
  const [existing, setExisting] = useState("");
  const [failed, setFailed] = useState(false);
  const [parent, setParent] = useState(point?.parent ?? "");
  const bodyChanged = !!point && body !== point.body;
  const parentChanged = !!point && parent !== (point.parent ?? "");
  const dirty = bodyChanged || parentChanged;
  const speaker = point && origin(point);
  const earlier = point
    ? data.points.filter((p) => p.session === point.session && sourceOrder(p, point) < 0).sort(sourceOrder)
    : [];
  const [related, setRelated] = useState("");
  const ids = edit.kind === "group" ? edit.ids : point ? [point.id] : [];
  const title = zh
    ? { capture: "从对话记下想法", group: "整理想法", point: "想法与出处", topic: "讨论方向" }[edit.kind]
    : {
        capture: "Save from conversation",
        group: "Organize ideas",
        point: "Idea and sources",
        topic: "Discussion topic",
      }[edit.kind];
  const save = async (op: object) => {
    if (await store.submit(op)) close(true);
    else setFailed(true);
  };
  const savePoint = () => {
    if (!point || !dirty) return;
    const target = { point: point.id, revision: point.revision };
    const correction = { kind: "correct", ...target, body };
    const move = { kind: "reparent", ...target, parent: parent || null };
    void save(bodyChanged && parentChanged ? { actions: [correction, move] } : bodyChanged ? correction : move);
  };
  const stale =
    (point && data.points.find((p) => p.id === point.id)?.revision !== point.revision) ||
    (topic && data.topics.find((t) => t.id === topic.id)?.revision !== topic.revision) ||
    ids.some((key) => !data.points.some((p) => p.id === key));
  return (
    <Dialog
      onClose={() => {
        if (!store.writing) close(false);
      }}
      labelledBy={id}
      busy={store.writing}
    >
      <div className="confirmation-card idea-editor">
        <DialogCloseButton label={zh ? "关闭" : "Close"} disabled={store.writing} onClick={() => close(false)} />
        <h2 id={id}>{title}</h2>
        {stale ? (
          <p role="status">{zh ? "记录已经变化，请重新打开。" : "This entry changed. Reopen to continue."}</p>
        ) : (
          <fieldset disabled={store.writing}>
            {edit.kind === "capture" && session && <Capture {...{ project, session, zh, save }} />}
            {point && (
              <>
                <small>
                  {point.sessionTitle} ·{" "}
                  {speaker === "both" ? (zh ? "共同" : "Both") : speaker === "user" ? (zh ? "我" : "Me") : "Agent"} ·{" "}
                  {zh ? "由以下来源记录" : "Recorded by"}{" "}
                  {zh
                    ? ({ Human: "用户", Observer: "独立观察", Agent: "主 Agent" }[point.recorder] ?? point.recorder)
                    : point.recorder}{" "}
                  · {new Date(point.created).toLocaleString()}
                </small>
                <textarea
                  value={body}
                  maxLength={2000}
                  aria-label={zh ? "想法正文" : "Idea text"}
                  onChange={(e) => setBody(e.target.value)}
                />
                {bodyChanged && (
                  <button className="idea-primary" disabled={!body.trim()} onClick={savePoint}>
                    {parentChanged
                      ? zh
                        ? "保存正文与接续"
                        : "Save text and connection"
                      : zh
                        ? "保存修正"
                        : "Save correction"}
                  </button>
                )}
                {!!point.prior.length && (
                  <details>
                    <summary>{zh ? "此前版本" : "Earlier versions"}</summary>
                    {point.prior.map((v, i) => (
                      <p key={i}>{v}</p>
                    ))}
                  </details>
                )}
                <Original {...{ point, project, zh }} />
                {point.parent && <ThreadHistory earlier={earlier} point={point} zh={zh} />}
                {!!earlier.length && (
                  <div className="idea-row">
                    <select
                      aria-label={zh ? "接续的想法" : "Continues idea"}
                      value={parent}
                      onChange={(e) => setParent(e.target.value)}
                    >
                      <option value="">{zh ? "独立想法" : "Independent idea"}</option>
                      {earlier.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.body.slice(0, 85)}
                        </option>
                      ))}
                    </select>
                    {!bodyChanged && (
                      <button disabled={!parentChanged} onClick={savePoint}>
                        {parent ? (zh ? "接续" : "Continue") : zh ? "解除接续" : "Detach idea"}
                      </button>
                    )}
                  </div>
                )}
                {data.topics
                  .filter((t) => point.topics.includes(t.id))
                  .map((t) => (
                    <div className="idea-row" key={t.id}>
                      <span>{t.title}</span>
                      <button
                        disabled={dirty}
                        onClick={() => void save({ kind: "membership", topic: t.id, members: ids, linked: false })}
                      >
                        {zh ? "移出方向" : "Detach"}
                      </button>
                    </div>
                  ))}
                {data.points
                  .filter((p) => point.related.includes(p.id))
                  .map((p) => (
                    <div className="idea-row" key={p.id}>
                      <span>{p.body}</span>
                      <button
                        disabled={dirty}
                        onClick={() => void save({ kind: "link", point: point.id, other: p.id, linked: false })}
                      >
                        {zh ? "解除关联" : "Unlink"}
                      </button>
                    </div>
                  ))}
                <div className="idea-row">
                  <select
                    aria-label={zh ? "关联其他想法" : "Related idea"}
                    value={related}
                    onChange={(e) => setRelated(e.target.value)}
                  >
                    <option value="">{zh ? "选择另一条想法" : "Choose another idea"}</option>
                    {data.points
                      .filter((p) => p.id !== point.id && !point.related.includes(p.id))
                      .map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.body.slice(0, 85)}
                        </option>
                      ))}
                  </select>
                  <button
                    disabled={dirty || !related}
                    onClick={() => void save({ kind: "link", point: point.id, other: related, linked: true })}
                  >
                    {zh ? "关联" : "Link"}
                  </button>
                </div>
              </>
            )}
            {ids.length > 0 && (
              <div className="idea-row">
                <select
                  aria-label={zh ? "加入讨论方向" : "Join topic"}
                  value={existing}
                  onChange={(e) => setExisting(e.target.value)}
                >
                  <option value="">{zh ? "选择已有方向" : "Choose a topic"}</option>
                  {data.topics
                    .filter((t) => !ids.every((k) => t.members.includes(k)))
                    .map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.title}
                      </option>
                    ))}
                </select>
                <button
                  disabled={dirty || !existing}
                  onClick={() => void save({ kind: "membership", topic: existing, members: ids, linked: true })}
                >
                  {zh ? "加入" : "Join"}
                </button>
              </div>
            )}
            {point && (
              <button
                className="idea-danger"
                disabled={dirty}
                onClick={() =>
                  remove ? void save({ kind: "delete", point: point.id, revision: point.revision }) : setRemove(true)
                }
              >
                {remove
                  ? zh
                    ? "确认删除这条想法及关联？"
                    : "Confirm deleting the idea and links?"
                  : zh
                    ? "删除想法"
                    : "Delete idea"}
              </button>
            )}
            {(topic || edit.kind === "group") && (
              <>
                <label>
                  {zh ? "方向名称" : "Topic title"}
                  <input maxLength={140} value={name} onChange={(e) => setName(e.target.value)} />
                </label>
                <label>
                  {zh ? "摘要" : "Summary"}
                  <textarea maxLength={3000} value={summary} onChange={(e) => setSummary(e.target.value)} />
                </label>
                <button
                  className="idea-primary"
                  disabled={!name.trim() || (!!topic && name === topic.title && summary === topic.summary)}
                  onClick={() =>
                    void save(
                      topic
                        ? { kind: "revise", topic: topic.id, revision: topic.revision, title: name, summary }
                        : { kind: "topic", title: name, summary, members: ids },
                    )
                  }
                >
                  {topic ? (zh ? "保存修订" : "Save revision") : zh ? "新建方向" : "Create topic"}
                </button>
                {topic?.prior.map((v, i) => (
                  <div key={i}>
                    <strong>
                      v{i + 1} · {v.title}
                    </strong>
                    <p>{v.summary}</p>
                  </div>
                ))}
              </>
            )}
          </fieldset>
        )}
        {failed && (
          <p role="alert">
            {zh ? "未能保存，请核对最新内容后重试。" : "Could not save. Check the latest version and try again."}
          </p>
        )}
      </div>
    </Dialog>
  );
}
