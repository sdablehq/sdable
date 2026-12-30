import { conceptLabel } from "../../components/ui/Concept";
import { locales } from "../../i18n/locales";
import { ObjectReference, type WorkItem } from "./WorkObject";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { SendIcon } from "../../components/ui/icons";
import type { ExplorationProps } from "./ExplorationPage";
import {
  identity,
  readSource,
  time,
  type Detail,
  type Excerpt,
  type Insight,
  type RelatedChange,
  type Space,
} from "./data";

type Props = ExplorationProps & { space: Space };

export function stageLabel(stage: RelatedChange["stage"], zh: boolean) {
  return zh
    ? { Draft: "草稿", Running: "进行中", Ready: "待验收", Done: "已完成", Cancelled: "已取消" }[stage]
    : stage === "Running"
      ? "Active"
      : stage;
}

type Item = { key: string; stamp: number } & ({ note: Insight } | { verb: string; target: WorkItem });
function collect(detail: Detail, zh: boolean) {
  const items: Item[] = [];
  const add = (key: string, stamp: number | null | undefined, verb: string, title: string, kind: WorkItem["kind"], id: string, unavailable = false) => {
    if (stamp != null && Number.isFinite(stamp)) items.push({ key, stamp, verb, target:{kind,id,title,unavailable} });
  };
  // Notes arrive newest first, even for two writes within the same millisecond.
  for (const note of [...detail.notes].reverse()) {
    if (!note.supersededBy) items.push({ key: "n" + note.id, stamp: note.created, note });
  }
  for (const thread of detail.sessions) {
    if (thread.dispatchOrigin) continue;
    add(
      "s" + thread.id,
      thread.attached,
      thread.source ? (zh ? "分叉会话" : "Branched") : zh ? "关联会话" : "Linked conversation",
      thread.title || (zh ? "未命名会话" : "Untitled conversation"), "conversation", thread.id, thread.archived,
    );
  }
  const titles = new Map<string, string>();
  for (const exp of detail.experiments ?? []) {
    add("start" + exp.id, exp.created, zh ? "新建实验" : "Started experiment", exp.title, "experiment", exp.id);
    for (const version of exp.versions) {
      const title = version.snapshot ? version.title : version.title + " · V" + version.number;
      titles.set(version.id, title);
      add(
        "v" + version.id,
        version.created,
        version.snapshot ? (zh ? "提取成果" : "Extracted artifact") : zh ? "发布成果" : "Published",
        title, "artifact", version.id, !version.available,
      );
    }
    add("end" + exp.id, exp.finished, zh ? "结束实验" : "Finished experiment", exp.title, "experiment", exp.id);
  }
  for (const [n, decision] of (detail.decisions ?? []).entries()) {
    const name = titles.get(decision.version);
    if (name)
      add(
        "decision" + n,
        decision.created,
        decision.action === "finalize" ? (zh ? "定稿" : "Finalized") : zh ? "留存" : "Retained",
        name, "artifact", decision.version,
      );
  }
  const changeLabel = conceptLabel("change", locales[zh ? "zh-CN" : "en-US"]);
  for (const change of detail.changes ?? []) {
    add("created" + change.id, change.created, zh ? "创建变更" : "Created change", change.title, "change", change.id);
    const times = change.times ?? {};
    for (const stage of ["Draft", "Running", "Ready", "Done", "Cancelled"] as const) {
      const stamp = times[stage] ?? (change.stage === stage ? change.entered : null);
      if (stage === "Draft" && change.created != null && stamp === change.created) continue;
      add(stage + change.id, stamp, `${changeLabel} · ${stageLabel(stage, zh)}`, change.title, "change", change.id);
    }
  }
  return items.sort((a, b) => a.stamp - b.stamp);
}

function Entry({ entry, props, revise }: { entry: Insight; props: Props; revise: () => void }) {
  const { zh, index, project, space } = props;
  const [moving, setMoving] = useState(false);
  const [to, setTo] = useState("");
  const [moveError, setMoveError] = useState(false);
  const destinations = index.spaces.filter((s) => !s.archived && s.id !== space.id);
  const relocate = async () => {
    if (!to || loading) return;
    setLoading(true);
    setMoveError(false);
    try {
      await props.save({ kind: "relocate", from: space.id, note: entry.id, space: to });
      setMoving(false);
    } catch {
      setMoveError(true);
    } finally {
      setLoading(false);
    }
  };
  const [quote, setQuote] = useState<Excerpt | null>(null);
  const [loading, setLoading] = useState(false);
  const [problem, setProblem] = useState(false);
  const reveal = async () => {
    if (quote) {
      setQuote(null);
      return;
    }
    setLoading(true);
    setProblem(false);
    try {
      setQuote(await readSource(project, entry.id));
    } catch {
      setProblem(true);
    } finally {
      setLoading(false);
    }
  };
  return (
    <article data-activity={"n" + entry.id} className="explore-note" data-own={entry.proposer === "human"}>
      <div>
        <p>{entry.text}</p>
        <footer>
          <span>
            {identity(index, entry.proposer, zh)}
            {entry.proposer !== entry.recorder &&
              (zh ? " 提出 · " : " · ") + identity(index, entry.recorder, zh) + (zh ? " 记录" : " recorded")}
          </span>
          <time>{time(entry.created, zh)}</time>
          {entry.cited && (
            <button type="button" disabled={loading} aria-expanded={Boolean(quote)} onClick={() => void reveal()}>
              {quote ? (zh ? "收起原话" : "Hide source") : zh ? "原话" : "Source"}
            </button>
          )}
          {!space.archived && !entry.supersededBy && (
            <button type="button" onClick={revise}>
              {zh ? "修订" : "Revise"}
            </button>
          )}
          {!space.archived && !entry.supersededBy && destinations.length > 0 && (
            <button type="button" aria-expanded={moving} disabled={loading} onClick={() => setMoving(!moving)}>
              {zh ? "调整归属" : "Move"}
            </button>
          )}
        </footer>
        {moving && (
          <form
            className="explore-move"
            onSubmit={(e) => {
              e.preventDefault();
              void relocate();
            }}
          >
            <select
              disabled={loading}
              aria-label={zh ? "移入空间" : "Move to"}
              value={to}
              onChange={(e) => setTo(e.target.value)}
              required
            >
              <option value="">{zh ? "选择空间" : "Select a space"}</option>
              {destinations.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.title} · {identity(index, s.owner, zh)}
                </option>
              ))}
            </select>
            <button type="submit" disabled={loading || !to}>
              {zh ? "连同修订记录移入" : "Move with revisions"}
            </button>
            {moveError && (
              <small role="alert">
                {zh ? "无法移动，请检查当前版本。" : "Could not move. Check the current version."}
              </small>
            )}
          </form>
        )}
        {quote && (
          <blockquote>
            {quote.text}
            {quote.images > 0 && (
              <small>
                {zh ? "附图" : "Images"} × {quote.images}
              </small>
            )}
          </blockquote>
        )}
        {problem && <small role="alert">{zh ? "未能读取原话" : "Could not read source"}</small>}
      </div>
    </article>
  );
}

const batch = 32;
export function SharedRecord({
  props,
  detail,
  busy,
  run,
}: {
  props: Props;
  detail: Detail;
  busy: boolean;
  run: (task: () => Promise<unknown>) => Promise<void>;
}) {
  const { space, zh, save } = props;
  const items = useMemo(() => collect(detail, zh), [detail, zh]);
  const [limit, setLimit] = useState(batch);
  const [history, setHistory] = useState(false);
  const previous = detail.notes.filter((n) => n.supersededBy).reverse();
  const input = useRef<HTMLTextAreaElement>(null);
  const stream = useRef<HTMLDivElement>(null);
  const [held, setHeld] = useState<string | null>(null);
  const keep = held ? items.findIndex((item) => item.key === held) : -1;
  const start = Math.max(0, Math.min(items.length - limit, keep < 0 ? items.length : keep));
  const anchor = useRef<{ row: HTMLElement; offset: number } | null>(null);
  const bottom = () => {
    anchor.current = null;
    setHeld(null);
    if (stream.current) stream.current.scrollTop = stream.current.scrollHeight;
  };
  function remember() {
    const node = stream.current;
    if (!node?.clientHeight) return;
    if (node.scrollHeight - node.clientHeight - node.scrollTop < 24) {
      anchor.current = null;
      setHeld(null);
      return;
    }
    const top = node.getBoundingClientRect().top;
    const row = Array.from(node.querySelectorAll<HTMLElement>("[data-activity]")).find(
      (item) => item.getBoundingClientRect().bottom > top,
    );
    if (row) anchor.current = { row, offset: row.getBoundingClientRect().top - top };
    if (!history) setHeld(items[start]?.key ?? null);
  }
  useLayoutEffect(() => {
    const node = stream.current;
    if (!node?.clientHeight) return;
    const pin = anchor.current;
    if (!pin) node.scrollTop = node.scrollHeight;
    else if (node.contains(pin.row)) {
      node.scrollTop += pin.row.getBoundingClientRect().top - node.getBoundingClientRect().top - pin.offset;
    } else remember();
  }, [items, history, start]);
  useLayoutEffect(() => {
    const node = stream.current;
    if (!node) return;
    const resize = new ResizeObserver(() => {
      if (node.clientHeight && !anchor.current) node.scrollTop = node.scrollHeight;
    });
    resize.observe(node);
    return () => resize.disconnect();
  }, []);
  const [draft, setDraft] = useState("");
  const [text, setText] = useState("");
  const [edit, setEdit] = useState<Insight | null>(null);
  const reset = () => {
    setEdit(null);
    setText("");
  };
  return (
    <section className="space-log" aria-label={zh ? "公共记录" : "Shared activity"}>
      <header>
        <h2>{zh ? "公共记录" : "Shared activity"}</h2>
        {previous.length > 0 && (
          <button
            type="button"
            aria-pressed={history}
            onClick={() => {
              setHistory(!history);
              bottom();
            }}
          >
            {history ? (zh ? "返回记录" : "Back to activity") : zh ? "修订前的记录" : "Previous versions"}
          </button>
        )}
      </header>
      <div className="space-stream" ref={stream} onScroll={remember}>
        <div className="space-entries">
          {history ? (
            previous.map((entry) => <Entry key={entry.id} entry={entry} props={props} revise={() => undefined} />)
          ) : (
            <>
              {start > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    remember();
                    setLimit(items.length - start + batch);
                  }}
                >
                  {zh ? "更早的记录" : "Earlier activity"}
                </button>
              )}
              {items.slice(start).map((item) =>
                "note" in item ? (
                  <Entry
                    key={item.key}
                    entry={item.note}
                    props={props}
                    revise={() => {
                      setEdit(item.note);
                      setText(item.note.text);
                      input.current?.focus();
                    }}
                  />
                ) : (
                  <div className="space-fact" data-activity={item.key} key={item.key}>
                    <time>{time(item.stamp, zh)}</time>
                    <span>{item.verb}</span>
                    <ObjectReference item={item.target} />
                  </div>
                ),
              )}
              {!items.length && <p className="space-muted">{zh ? "还没有公共记录" : "No activity yet"}</p>}
            </>
          )}
        </div>
      </div>
      {!space.archived && !history && (
        <form
          className="space-compose"
          onSubmit={(event) => {
            event.preventDefault();
            const body = (edit ? text : draft).trim();
            if (!body || busy) return;
            void run(async () => {
              await save({
                kind: "record",
                space: space.id,
                category: edit?.category ?? "idea",
                text: body,
                replaces: edit?.id ?? null,
              });
              if (edit) reset();
              else setDraft("");
              bottom();
            });
          }}
        >
          <textarea
            ref={input}
            disabled={busy}
            rows={1}
            maxLength={4000}
            required
            aria-label={zh ? "记录内容" : "Note"}
            placeholder={zh ? "记下一句话…" : "Write a note…"}
            value={edit ? text : draft}
            onChange={(e) => (edit ? setText : setDraft)(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing && e.nativeEvent.keyCode !== 229) {
                e.preventDefault();
                e.currentTarget.form?.requestSubmit();
              }
            }}
          />
          {edit && (
            <button type="button" disabled={busy} onClick={reset}>
              {zh ? "取消修订" : "Cancel revision"}
            </button>
          )}
          <button
            type="submit"
            disabled={busy || !(edit ? text : draft).trim()}
            aria-label={edit ? (zh ? "保留旧版并修订" : "Save revision") : zh ? "记下" : "Save"}
          >
            {edit ? zh ? "修订" : "Revise" : <SendIcon />}
          </button>
        </form>
      )}
    </section>
  );
}
