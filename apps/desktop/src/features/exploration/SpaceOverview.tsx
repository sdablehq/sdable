import { locales } from "../../i18n/locales";
import { Concept } from "../../components/ui/Concept";
import { useWork } from "./work";
import { useEffect, useState } from "react";
import {
  NewSessionIcon,
  FlowchartIcon,
  WarningIcon,
} from "../../components/ui/icons";
import { useEditRequests } from "./useExperimentEdit";
import { SpaceMast } from "./SpaceMast";
import { Experiments } from "./ExperimentList";
import { ExperimentView } from "./Experiments";
import type { ExplorationProps } from "./ExplorationPage";
import { SharedRecord, stageLabel } from "./SharedRecord";
import { identity, readSpace, time, type Detail, type Space, type Update } from "./data";
import "./space.scss";
import "./spaceShelf.scss";

type Props = ExplorationProps & { space: Space };
export function SpaceOverview(props: Props) {
  const { project, space, revision, zh, index, save, chat, show } = props;
  const [detail, setDetail] = useState<Detail | null>(null);
  const [focus, setFocus] = useState<{ id: string; version?: string } | null>(null);
  const edits = useEditRequests(project);
  const experiments = detail?.experiments ?? [];
  const work = useWork();
  const openWork = (item: typeof focus) => {
    if (!item || !work) return setFocus(item);
    work.go({
      shelf: item.version ? "artifacts" : "trials",
      space: space.id,
      experiment: item.id,
      ...(item.version ? { version: item.version } : {}),
    });
  };
  const selected = experiments.find((item) => item.id === focus?.id);
  const [failed, setFailed] = useState(false);
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);
  const [section, setSection] = useState<"materials" | "experiments" | "changes">(
    props.fromChange ? "changes" : "experiments",
  );
  const [source, setSource] = useState("");
  const [title, setTitle] = useState("");
  const [target, setTarget] = useState("");
  const [question, setQuestion] = useState("");
  const [assigning, assign] = useState(false);
  const [owner, setOwner] = useState("");
  useEffect(() => {
    let active = true;
    setFailed(false);
    void readSpace(project, space.id)
      .then((next) => {
        if (active) setDetail(next);
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [project, space.id, revision]);
  const run = async (task: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    setError(false);
    try {
      await task();
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  const mark = (changes: Pick<Extract<Update, { kind: "mark" }>, "waiting" | "pinned" | "archived">) =>
    void run(() => save({ kind: "mark", space: space.id, ...changes }));
  const name = (id: string) => identity(index, id, zh);
  const others = index.profiles.filter((p) => !p.retired && p.id !== space.owner);
  const assignable = space.assignable && !space.archived && others.length > 0;
  const discussions = detail?.sessions.filter((s) => !s.dispatchOrigin) ?? [];
  const dispatches = detail?.sessions.filter((s) => s.dispatchOrigin).reverse() ?? [];
  const conversations = discussions.filter((s) => !s.archived);
  const thread = (c: Detail["sessions"][number], i: number) => (
    <div className="explore-thread" key={c.id}>
      <button type="button" disabled={busy || c.archived} onClick={() => void run(() => chat(c.id))}>
        <Concept display="icon" kind="conversation" />
        <span title={c.title || space.title}>{c.title || space.title}</span>
        {c.dispatchOrigin && c.attached && <time>{time(c.attached, zh)}</time>}
        {c.archived && <small>{zh ? "已归档" : "Archived"}</small>}
        {c.source && (
          <span
            className="space-fork"
            title={zh ? "分叉 · 继承 " + c.inherited + " 条" : "Branch · " + c.inherited + " inherited"}
          >
            <FlowchartIcon />
          </span>
        )}
        {c.gap && (
          <span title={zh ? "历史不完整" : "Incomplete history"}>
            <WarningIcon />
          </span>
        )}
      </button>
      {!space.archived && !c.archived && (
        <button
          type="button"
          aria-expanded={source === c.id}
          aria-label={(zh ? "从这段会话分叉" : "Branch from conversation") + " " + (i + 1)}
          onClick={() => {
            setTitle("");
            setSource(source === c.id ? "" : c.id);
          }}
        >
          <NewSessionIcon />
        </button>
      )}
      {source === c.id && !space.archived && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void run(async () => {
              await save({ kind: "continue", space: space.id, title }, source);
              setSource("");
              setTitle("");
            });
          }}
        >
          <input
            aria-label={zh ? "新会话名称" : "New conversation title"}
            value={title}
            maxLength={120}
            placeholder={zh ? "新会话名称" : "New conversation title"}
            onChange={(e) => setTitle(e.target.value)}
          />
          <small>
            {zh ? "保留当前历史，首次发送会带上近期文字。" : "Keep history. The first request includes recent text."}
          </small>
          <button disabled={!title.trim() || busy} type="submit">
            {zh ? "建立分叉" : "Create branch"}
          </button>
        </form>
      )}
    </div>
  );
  const targets = index.links.filter(
    (l) => index.spaces.some((s) => s.id === l.space && !s.archived && s.owner !== space.owner) && !l.archived,
  );
  return (
    <>
      {selected && focus && (
        <ExperimentView
          key={selected.id}
          {...props}
          conversations={detail?.sessions ?? []}
          experiment={selected}
          edits={edits}
          experiments={experiments}
          initial={focus.version}
          reading={section === "materials"}
          ownerName={name(space.owner)}
          open={openWork}
          failed={failed}
        />
      )}
      <section className="exploration" hidden={!!selected} aria-busy={busy}>
        <SpaceMast
          {...{ space, zh, busy, mark, assigning }}
          owner={name(space.owner)}
          goBack={() => show(null)}
          toggleOwner={assignable ? () => assign(!assigning) : undefined}
        />
        {(failed || error) && (
          <div className="explore-feedback" role="alert">
            {zh ? "操作未完成，请刷新后重试。" : "Could not complete this action."}
            <button
              type="button"
              onClick={() => {
                setError(false);
                props.retry();
              }}
            >
              {zh ? "刷新" : "Reload"}
            </button>
          </div>
        )}
        <div className="space-home">
          {!detail ? (
            <div className="explore-empty">{!failed && (zh ? "正在读取…" : "Loading…")}</div>
          ) : (
            <>
              <aside className="space-threads">
                {assignable && assigning && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void run(async () => {
                        await save({ kind: "assign", space: space.id, profile: owner });
                        assign(false);
                      });
                    }}
                  >
                    <label htmlFor="space-assignment">{zh ? "交给已有合作者" : "Assign a collaborator"}</label>
                    <select
                      id="space-assignment"
                      required
                      value={owner}
                      aria-label={zh ? "负责人" : "Owner"}
                      onChange={(e) => setOwner(e.target.value)}
                    >
                      <option value="">{zh ? "选择合作者" : "Choose a person"}</option>
                      {others.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name}
                        </option>
                      ))}
                    </select>
                    <button disabled={!owner || busy} type="submit">
                      {zh ? "确认交托" : "Assign"}
                    </button>
                  </form>
                )}
                <h2>{zh ? "会话" : "Conversations"}</h2>
                {discussions.map(thread)}
                {dispatches.length > 0 && (
                  <section className="space-dispatches">
                    <h3>{zh ? "批注修改" : "Annotation edits"}</h3>
                    {dispatches.map((c, i) => thread(c, discussions.length + i))}
                  </section>
                )}
                {detail.consultations.length > 0 && (
                  <details>
                    <summary>{zh ? "征询" : "Consultations"}</summary>
                    {detail.consultations.map((q) => (
                      <article key={q.id} className="explore-question">
                        <small>
                          {name(q.from)} → {name(q.to)}
                        </small>
                        <p>{q.question}</p>
                        {q.answer ? (
                          <p>
                            <b>{name(q.to)}</b>　{q.answer}
                          </p>
                        ) : (
                          <small>{zh ? "待回复" : "Awaiting a reply"}</small>
                        )}
                      </article>
                    ))}
                  </details>
                )}
                {!space.archived && targets.length > 0 && conversations.length > 0 && (
                  <details>
                    <summary>{zh ? "向其他合作者提问" : "Ask a collaborator"}</summary>
                    <form
                      onSubmit={(e) => {
                        e.preventDefault();
                        void run(async () => {
                          await save({ kind: "ask", recipient: target, question }, conversations[0]?.id);
                          setQuestion("");
                          setTarget("");
                        });
                      }}
                    >
                      <select
                        required
                        aria-label={zh ? "接收会话" : "Recipient"}
                        value={target}
                        onChange={(e) => setTarget(e.target.value)}
                      >
                        <option value="">{zh ? "选择接收会话" : "Select a conversation"}</option>
                        {targets.map((l) => {
                          const s = index.spaces.find((row) => row.id === l.space);
                          return (
                            s && (
                              <option key={l.session} value={l.session}>
                                {name(s.owner)} · {s.title}
                                {l.title && l.title !== s.title ? " / " + l.title : ""}
                              </option>
                            )
                          );
                        })}
                      </select>
                      <textarea
                        required
                        value={question}
                        maxLength={2000}
                        rows={2}
                        aria-label={zh ? "问题" : "Question"}
                        onChange={(e) => setQuestion(e.target.value)}
                      />
                      <small>
                        {zh
                          ? "对方下次交互时收到，不会启动新任务。"
                          : "Delivered on their next interaction. No new task starts."}
                      </small>
                      <button disabled={!target || !question.trim() || busy} type="submit">
                        {zh ? "发送问题" : "Ask"}
                      </button>
                    </form>
                  </details>
                )}
              </aside>
              <SharedRecord props={props} detail={detail} busy={busy} run={run} />
              <section className="space-shelf">
                <div role="tablist" aria-label={space.title}>
                  {(["materials", "experiments", "changes"] as const).map((key, i) => (
                    <button
                      type="button"
                      key={key}
                      role="tab"
                      aria-selected={section === key}
                      onClick={() => setSection(key)}
                      onKeyDown={(event) => {
                        if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
                        event.preventDefault();
                        const next =
                          event.currentTarget.parentElement?.querySelectorAll("button")[
                            (i + (event.key === "ArrowRight" ? 1 : 2)) % 3
                          ];
                        next?.focus();
                        next?.click();
                      }}
                    >
                      {key === "changes" ? <Concept kind="change" plural t={locales[zh ? "zh-CN" : "en-US"]} /> : key === "experiments" ? (zh ? "探索" : "Experiments") : (zh ? "材料" : "Materials")}
                    </button>
                  ))}
                </div>
                <div className="space-items" role="tabpanel" hidden={section !== "experiments"}>
                  <Experiments
                    {...props}
                    editing={edits.editing}
                    unavailable={failed}
                    experiments={experiments}
                    open={openWork}
                  />
                </div>
                {section === "materials" && (
                  <div className="space-items" role="tabpanel">
                    {experiments
                      .flatMap((item) => item.versions.filter((v) => v.available).map((version) => ({ item, version })))
                      .sort((a, b) => b.version.created - a.version.created)
                      .map(({ item, version }) => (
                        <button
                          type="button"
                          key={version.id}
                          className="space-row"
                          onClick={() => openWork({ id: item.id, version: version.id })}
                        >
                          <Concept display="icon" kind="artifact" />
                          <span title={version.entry}>{version.title}</span>
                          <small>
                            {version.snapshot
                              ? zh
                                ? "快照"
                                : "Snapshot"
                              : "V" + version.number + (version.final ? (zh ? " · 定稿" : " · Final") : "")}
                          </small>
                          <small className="space-origin">{item.title}</small>
                          <time>{time(version.created, zh)}</time>
                        </button>
                      ))}
                    {!experiments.some((x) => x.versions.some((v) => v.available)) && (
                      <p className="space-muted">{zh ? "暂无可打开的成果" : "No published materials yet"}</p>
                    )}
                  </div>
                )}
                {section === "changes" && (
                  <div className="space-items" role="tabpanel">
                    {detail.changes?.map((change) => (
                      <button
                        type="button"
                        key={change.id}
                        className="space-row"
                        disabled={!props.change}
                        onClick={() => props.change?.(change)}
                      >
                        <Concept display="icon" kind="change" />
                        <span>{change.title}</span>
                        <small>{stageLabel(change.stage, zh)}</small>
                        <small className="space-origin">{change.initiative}</small>
                        <time>
                          {change.entered || change.created ? time((change.entered ?? change.created)!, zh) : ""}
                        </time>
                      </button>
                    ))}
                    {!detail.changes?.length && (
                      <p className="space-muted">{zh ? "空间内暂无变更" : "No changes in this space"}</p>
                    )}
                  </div>
                )}
              </section>
            </>
          )}
        </div>
      </section>
    </>
  );
}
