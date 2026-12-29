import { useId, useState } from "react";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { BotIcon, PersonIcon, PeopleIcon, MoreHorizontalIcon } from "../../components/ui/icons";
import { origin, type Point, type Topic, type Scope, type Controller, type Library, type Source } from "./data";
import { returnToSource } from "./sourceNavigation";

export type Editor =
  | { kind: "capture" }
  | { kind: "point"; point: Point }
  | { kind: "group"; ids: string[] }
  | { kind: "topic"; topic: Topic };

type Props = Scope & {
  edit: Editor;
  data: Library;
  store: Controller;
  close: (saved: boolean) => void;
  inspect: (point: Point) => void;
};

export function IdeaEditor({ edit, data, store, close, project, zh, openSession, inspect }: Props) {
  const id = useId();
  const point = edit.kind === "point" ? edit.point : undefined;
  const topic = edit.kind === "topic" ? edit.topic : undefined;
  const [name, setName] = useState(topic?.title ?? "");
  const [summary, setSummary] = useState(topic?.summary ?? "");
  const [existing, setExisting] = useState("");
  const [failed, setFailed] = useState(false);
  const [remove, setRemove] = useState(false);
  const [editing, setEditing] = useState(false);
  const [more, setMore] = useState(false);
  const [body, setBody] = useState(point?.body ?? "");
  const [locating, setLocating] = useState(false);
  const [missing, setMissing] = useState(false);
  const ids = edit.kind === "group" ? edit.ids : point ? [point.id] : [];
  const title = zh
    ? { capture: "记下想法", point: "想法", group: "整理想法", topic: "讨论方向" }[edit.kind]
    : { capture: "New idea", point: "Idea", group: "Organize ideas", topic: "Discussion topic" }[edit.kind];
  const save = async (op: object) => {
    if (await store.submit(op)) close(true);
    else setFailed(true);
  };
  const reveal = async (source: Source) => {
    if (!point || locating) return;
    setLocating(true);
    setMissing(false);
    try {
      if (await returnToSource(project, point.session, source, openSession)) close(false);
      else setMissing(true);
    } catch {
      setMissing(true);
    } finally {
      setLocating(false);
    }
  };
  const speaker = point && origin(point);
  const Icon = speaker === "agent" ? BotIcon : speaker === "both" ? PeopleIcon : PersonIcon;
  const who = speaker === "agent" ? "Agent" : speaker === "both" ? (zh ? "共同" : "Both") : zh ? "我" : "Me";
  const stale =
    (point && data.points.find((p) => p.id === point.id)?.revision !== point.revision) ||
    (topic && data.topics.find((t) => t.id === topic.id)?.revision !== topic.revision) ||
    ids.some((key) => !data.points.some((p) => p.id === key));
  const targets = data.topics.filter((t) => !ids.length || !ids.every((k) => t.members.includes(k)));
  const references = point ? Array.from(new Map(point.sources.map((s) => [s.event, s])).values()) : [];
  const linked = point ? data.points.filter((p) => point.related.includes(p.id)) : [];
  const previous: Point[] = [];
  if (point?.parent) {
    const byId = new Map(data.points.map((p) => [p.id, p]));
    let current = byId.get(point.parent);
    while (current && byId.delete(current.id)) {
      previous.push(current);
      current = current.parent ? byId.get(current.parent) : undefined;
    }
  }
  return (
    <Dialog
      onClose={() => {
        if (!store.writing) close(false);
      }}
      labelledBy={id}
      busy={store.writing}
    >
      <div className="confirmation-card idea-editor" data-simple={!!point || edit.kind === "capture"}>
        <DialogCloseButton label={zh ? "关闭" : "Close"} disabled={store.writing} onClick={() => close(false)} />
        {point ? (
          <div className="idea-byline">
            <h2 id={id} aria-label={title}>
              <Icon size={15} />
              {who}
            </h2>
            <time title={new Date(point.created).toLocaleString()}>
              {new Date(point.created).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
            </time>
            {!editing && !stale && (
              <button
                type="button"
                aria-label={zh ? "更多操作" : "More actions"}
                aria-expanded={more}
                disabled={store.writing}
                onClick={() => {
                  setMore(!more);
                  setRemove(false);
                }}
              >
                <MoreHorizontalIcon size={17} />
              </button>
            )}
          </div>
        ) : (
          <h2 id={id}>{title}</h2>
        )}
        {stale ? (
          <p role="status">{zh ? "记录已经变化，请重新打开。" : "This entry changed. Reopen to continue."}</p>
        ) : (
          <fieldset disabled={store.writing || locating}>
            {edit.kind === "capture" && (
              <>
                <textarea
                  autoFocus
                  maxLength={2000}
                  aria-label={zh ? "想法" : "Idea"}
                  placeholder={zh ? "写下你的想法…" : "Write your idea…"}
                  value={body}
                  onChange={(e) => setBody(e.target.value)}
                />
                <div className="idea-row idea-note">
                  {!!targets.length && (
                    <select
                      aria-label={zh ? "关联方向" : "Topic"}
                      value={existing}
                      onChange={(e) => setExisting(e.target.value)}
                    >
                      <option value="">{zh ? "不选方向" : "No topic"}</option>
                      {targets.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.title}
                        </option>
                      ))}
                    </select>
                  )}
                  <button
                    className="idea-primary"
                    disabled={!body.trim()}
                    onClick={() =>
                      void save({
                        kind: "capture",
                        points: [{ body: body.trim(), sources: [], topics: existing ? [existing] : [] }],
                      })
                    }
                  >
                    {zh ? "记下" : "Save"}
                  </button>
                </div>
              </>
            )}
            {point &&
              (editing ? (
                <>
                  <textarea
                    autoFocus
                    aria-label={zh ? "想法正文" : "Idea text"}
                    value={body}
                    onChange={(e) => setBody(e.target.value)}
                    maxLength={2000}
                  />
                  <div className="idea-row">
                    <button
                      onClick={() => {
                        setBody(point.body);
                        setEditing(false);
                      }}
                    >
                      {zh ? "取消" : "Cancel"}
                    </button>
                    <button
                      className="idea-primary"
                      disabled={!body.trim() || body.trim() === point.body}
                      onClick={() => void save({ kind: "correct", point: point.id, revision: point.revision, body })}
                    >
                      {zh ? "保存修正" : "Save correction"}
                    </button>
                  </div>
                </>
              ) : (
                <>
                  <p className="idea-body">{point.body}</p>
                  {!!references.length && (
                    <div className="idea-jump">
                      {references.map((s, i) => (
                        <button key={s.event} onClick={() => void reveal(s)}>
                          {zh ? "回到原文" : "Go to source"}
                          {references.length > 1 ? " " + (i + 1) : ""}
                        </button>
                      ))}
                    </div>
                  )}
                  {missing && (
                    <p role="alert">{zh ? "原文已变化或暂时无法定位。" : "The source changed or is unavailable."}</p>
                  )}
                  {!!previous.length && (
                    <details>
                      <summary>
                        {zh ? "前文" : "Earlier ideas"} · {previous.length}
                      </summary>
                      {previous.reverse().map((p) => (
                        <button key={p.id} onClick={() => inspect(p)}>
                          {p.body}
                        </button>
                      ))}
                    </details>
                  )}
                  {!!linked.length && (
                    <details>
                      <summary>
                        {zh ? "关联想法" : "Related ideas"} · {linked.length}
                      </summary>
                      {linked.map((p) => (
                        <button key={p.id} onClick={() => inspect(p)}>
                          {p.body}
                        </button>
                      ))}
                    </details>
                  )}
                  {more && (
                    <div className="idea-more">
                      <button
                        onClick={() => {
                          setEditing(true);
                          setMore(false);
                        }}
                      >
                        {zh ? "编辑想法" : "Edit idea"}
                      </button>
                      {!!point.prior.length && (
                        <details>
                          <summary>{zh ? "此前版本" : "Earlier versions"}</summary>
                          {point.prior.map((v, i) => (
                            <p key={i}>{v}</p>
                          ))}
                        </details>
                      )}
                      {point.parent && (
                        <button
                          onClick={() =>
                            void save({ kind: "reparent", point: point.id, revision: point.revision, parent: null })
                          }
                        >
                          {zh ? "解除接续" : "Detach idea"}
                        </button>
                      )}
                      {data.topics
                        .filter((t) => point.topics.includes(t.id))
                        .map((t) => (
                          <button
                            key={t.id}
                            onClick={() => void save({ kind: "membership", topic: t.id, members: ids, linked: false })}
                          >
                            {zh ? "移出方向" : "Remove from topic"} · {t.title}
                          </button>
                        ))}
                      {linked.map((p) => (
                        <button
                          key={p.id}
                          onClick={() => void save({ kind: "link", point: point.id, other: p.id, linked: false })}
                        >
                          {zh ? "解除关联" : "Unlink"} · {p.body}
                        </button>
                      ))}
                      <button
                        className="idea-danger"
                        onClick={() =>
                          remove
                            ? void save({ kind: "delete", point: point.id, revision: point.revision })
                            : setRemove(true)
                        }
                      >
                        {remove
                          ? zh
                            ? "确认删除这条想法及关联？"
                            : "Confirm deletion?"
                          : zh
                            ? "删除想法"
                            : "Delete idea"}
                      </button>
                    </div>
                  )}
                </>
              ))}
            {edit.kind === "group" && !!targets.length && (
              <div className="idea-row">
                <select
                  aria-label={zh ? "加入讨论方向" : "Join topic"}
                  value={existing}
                  onChange={(e) => setExisting(e.target.value)}
                >
                  <option value="">{zh ? "选择已有方向" : "Choose a topic"}</option>
                  {targets.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.title}
                    </option>
                  ))}
                </select>
                <button
                  disabled={!existing}
                  onClick={() => void save({ kind: "membership", topic: existing, members: ids, linked: true })}
                >
                  {zh ? "加入" : "Join"}
                </button>
              </div>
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
