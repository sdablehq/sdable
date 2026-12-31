import { Concept } from "../../components/ui/Concept";
import { useLayoutEffect, useRef, useState } from "react";
import { AddIcon, GlobeIcon, LightbulbIcon, TextIcon } from "../../components/ui/icons";
import { time, type Experiment, type Version, type Space } from "./data";
import type { ExplorationProps } from "./ExplorationPage";
import { WorkLinks } from "./WorkLinks";
import { useWork } from "./work";
import { versionName } from "./ArtifactPreview";

type Props = Pick<ExplorationProps, "zh" | "save" | "retry"> & {
  experiments: Experiment[];
  editing: (experiment: Experiment) => boolean;
  unavailable: boolean;
  space: Pick<Space, "id" | "archived">;
  open: (target: { id: string; version?: string } | null) => void;
};

function status(item: Version, zh: boolean) {
  if (!item.available) return zh ? "已移除" : "Removed";
  if (item.final) return zh ? "已定稿" : "Final";
  if (item.retained) return zh ? "已留存" : "Retained";
  return zh ? "临时" : "Temporary";
}

export function Experiments({ space, experiments, zh, open, save, retry, unavailable, editing }: Props) {
  const work = useWork();
  const [scope, choose] = useState("");
  const [closing, setClosing] = useState<Experiment>();
  const [finishFailed, setFinishFailed] = useState(false);
  const stale =
    !!closing &&
    (space.archived ||
      unavailable ||
      editing(closing) ||
      experiments.find((item) => item.id === closing.id)?.revision !== closing.revision);
  const finish = async (keep: string[]) => {
    if (!closing || busy || stale) return;
    setBusy(true);
    setFinishFailed(false);
    try {
      await save({
        kind: "finishExperiment",
        space: space.id,
        experiment: closing.id,
        revision: closing.revision,
        keep,
      });
      setClosing(undefined);
    } catch {
      setFinishFailed(true);
      retry();
    } finally {
      setBusy(false);
    }
  };
  const [creating, setCreating] = useState(false);
  const [title, setTitle] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const active = experiments.filter((item) => item.finished === null);
  const history = experiments.filter((item) => item.finished !== null);
  const start = async () => {
    if (!title.trim() || busy) return;
    setBusy(true);
    setFailed(false);
    try {
      const id = await save({ kind: "startExperiment", space: space.id || scope, title: title.trim() });
      setTitle("");
      setCreating(false);
      open({ id });
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  const names = new Map(work?.index.spaces.map((s) => [s.id, s.title]));
  const homes = new Map<string, string>();
  for (const link of work?.catalog.experimentSpaces ?? []) {
    const name = names.get(link.space);
    if (!name || link.space === space.id) continue;
    homes.set(link.experiment, name);
  }
  const folder = (item: Experiment) => {
    const current = item.workspace ?? [...item.versions].reverse().find((v) => v.available);
    const kind = current?.kind;
    return (
      <div className="experiment-folder" data-experiment-id={item.id} data-kind={kind} key={item.id}>
        <button className="experiment-open" type="button" disabled={busy} onClick={() => open({ id: item.id })}>
          <strong title={item.title}><Concept display="icon" kind="experiment" /> {item.title}</strong>
          {current && current.title !== item.title && <small title={current.title}>{current.title}</small>}
          {homes.has(item.id) && (
            <small className="work-associations"><Concept display="icon" kind="space" size={13} /> {zh ? "所属空间 · " : "Space · "}{homes.get(item.id)}</small>
          )}
          <span>
            {kind === "web" ? <GlobeIcon /> : kind === "document" ? <TextIcon /> : <LightbulbIcon />}
            {editing(item)
              ? zh
                ? "修改中"
                : "Editing"
              : kind === "web"
                ? zh
                  ? "网页"
                  : "Web"
                : kind === "document"
                  ? zh
                    ? "文稿"
                    : "Document"
                  : zh
                    ? "空白工作区"
                    : "Empty workspace"}
            <time>{time(item.workspace?.created ?? item.created, zh)}</time>
          </span>
        </button>
        <WorkLinks kind="experiment" id={item.id} />
        {!space.archived && item.finished === null && (
          <button
            type="button"
            className="experiment-close"
            disabled={busy || unavailable || editing(item)}
            onClick={() => {
              setClosing(item);
              setFinishFailed(false);
            }}
          >
            {zh ? "结束实验" : "Finish experiment"}
          </button>
        )}
      </div>
    );
  };
  return (
    <div className="experiment-list">
      <div className="experiment-tools start">
        {!space.archived && !creating && (
          <button
            type="button"
            aria-label={zh ? "新建实验" : "Start experiment"}
            title={zh ? "新建实验" : "Start experiment"}
            onClick={() => setCreating(true)}
          >
            <AddIcon /> <span>{zh ? "新建实验" : "Start experiment"}</span>
          </button>
        )}
      </div>
      {creating && !space.archived && (
        <form
          className="experiment-tools"
          onSubmit={(e) => {
            e.preventDefault();
            void start();
          }}
        >
          <input
            required
            autoFocus
            maxLength={120}
            value={title}
            disabled={busy}
            aria-label={zh ? "实验名称" : "Experiment title"}
            placeholder={zh ? "这次想验证什么？" : "What do you want to try?"}
            onChange={(e) => setTitle(e.target.value)}
          />
          {!space.id && work && <SpaceChoice index={work.index} zh={zh} value={scope} onChange={choose} />}
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setCreating(false);
              setFailed(false);
            }}
          >
            {zh ? "取消" : "Cancel"}
          </button>
          <button type="submit" className="explore-main" disabled={busy || !title.trim()}>
            {zh ? "开始" : "Start"}
          </button>
        </form>
      )}
      {failed && <p role="alert">{zh ? "未能新建实验，请重试。" : "Unable to start. Try again."}</p>}
      {!experiments.length && !creating && (
        <p className="experiment-empty">
          <Concept display="icon" kind="experiment" />
          {zh ? "还没有实验" : "No experiments yet"}
        </p>
      )}
      {closing && (
        <Finish
          experiment={closing}
          zh={zh}
          busy={busy}
          disabled={busy || stale}
          problem={
            stale
              ? zh
                ? "实验已有变动，请取消后重新核对。"
                : "Experiment changed. Cancel and check it again."
              : finishFailed
                ? zh
                  ? "未能结束实验，请重试。"
                  : "Could not finish. Try again."
                : ""
          }
          cancel={() => setClosing(undefined)}
          finish={finish}
        />
      )}
      {!!active.length && <div className="experiment-pages">{active.map(folder)}</div>}
      {!!history.length && (
        <div className="experiment-history">
          <h3>{zh ? "历史实验" : "Past experiments"}</h3>
          {history.map((item) => (
            <button
              className="space-row"
              type="button"
              key={item.id}
              disabled={busy}
              onClick={() => open({ id: item.id })}
            >
              <LightbulbIcon />
              <span>{item.title}</span>
              <small>{zh ? "已结束" : "Finished"}</small>
              <small className="space-origin">{[...item.versions].reverse().find((v) => v.available)?.title}</small>
              <time>{time(item.finished!, zh)}</time>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function Finish({
  experiment,
  zh,
  disabled,
  busy,
  finish,
  problem,
  cancel,
}: {
  experiment: Experiment;
  zh: boolean;
  disabled: boolean;
  busy: boolean;
  problem: string;
  finish: (keep: string[]) => void;
  cancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const node = dialog.current!;
    node.showModal();
    return () => node.close();
  }, []);
  const [keep, setKeep] = useState<string[]>([]);
  const available = experiment.versions.filter((v) => v.available && !v.snapshot);
  const mandatory = (v: Version) => v.retained || v.final;
  const selected = (v: Version) => mandatory(v) || keep.includes(v.id);
  const count = available.filter(selected).length;
  return (
    <dialog
      className="experiment-finish"
      ref={dialog}
      aria-labelledby="finish-experiment-heading"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) cancel();
      }}
    >
      <h2 id="finish-experiment-heading">
        {zh ? "结束实验" : "Finish experiment"} · {experiment.title}
      </h2>
      {problem && <p role="alert">{problem}</p>}
      <p>
        {zh
          ? "结束后将释放当前工作区和可编辑源文件，已提取的成果仍保留在材料中。"
          : "Finishing releases the workspace and its source files. Extracted snapshots stay in Materials."}
      </p>
      {experiment.workspace &&
        !experiment.versions.some((v) => !!v.manifest && v.manifest === experiment.workspace?.manifest && v.final) && (
          <p role="alert">{zh ? "当前内容还没有提取为成果。" : "The current content has not been extracted."}</p>
        )}
      {!!available.length && (
        <p>
          {zh
            ? "勾选要额外保留的历史版本。未勾选的临时版本将移除。"
            : "Select additional historical versions to retain. Unchecked temporary versions will be removed."}
        </p>
      )}
      {available.map((item) => (
        <label key={item.id}>
          <input
            type="checkbox"
            disabled={mandatory(item) || disabled}
            checked={selected(item)}
            onChange={(e) => setKeep(e.target.checked ? [...keep, item.id] : keep.filter((value) => value !== item.id))}
          />
          <b>{versionName(item, zh)}</b>
          <time>{time(item.created, zh)}</time>
          <span data-remove={!selected(item)}>
            {mandatory(item) ? status(item, zh) : selected(item) ? (zh ? "保留" : "Keep") : zh ? "将移除" : "Remove"}
          </span>
        </label>
      ))}
      <div className="experiment-tools">
        {!!available.length && (
          <strong>
            {zh ? "保留 " : "Keep "}
            {count} · {zh ? "移除 " : "Remove "}
            {available.length - count}
          </strong>
        )}
        <button type="button" disabled={busy} onClick={cancel}>
          {zh ? "取消" : "Cancel"}
        </button>
        <button type="button" disabled={disabled} className="explore-main" onClick={() => finish(keep)}>
          {zh ? "确认结束" : "Confirm finish"}
        </button>
      </div>
    </dialog>
  );
}

export function SpaceChoice({
  index,
  zh,
  value,
  onChange,
}: {
  index: import("./data").DirectionIndex;
  zh: boolean;
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <select aria-label={zh ? "所属空间" : "Space"} value={value} onChange={(e) => onChange(e.currentTarget.value)}>
      <option value="">{zh ? "未归入空间" : "No space"}</option>
      {index.spaces
        .filter((s) => !s.archived)
        .map((s) => (
          <option key={s.id} value={s.id}>
            {s.title}
          </option>
        ))}
    </select>
  );
}
