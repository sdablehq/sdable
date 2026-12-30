import { Concept } from "../../components/ui/Concept";
import { useState } from "react";
import { AddIcon, CloseIcon } from "../../components/ui/icons";
import type { Original } from "../../types/change";
import type { Version } from "../exploration/data";
import { versionName } from "../exploration/ArtifactPreview";
import { useWork } from "../exploration/work";
import { OriginalView } from "./DefinitionReferences";
import { attachOriginal, detachOriginal } from "./draftMaterials";

type Props = {
  project: string;
  space?: string | undefined;
  openPicker?: boolean;
  zh: boolean;
  versions: Version[];
  value: Original[] | undefined;
  update: (next: Original[] | undefined) => void;
};

export function CreationMaterials({ project, zh, versions, value, update, space, openPicker = false }: Props) {
  const work = useWork();
  const [picking, show] = useState(openPicker);
  const [search, filter] = useState("");
  const names = new Map(work?.index.spaces.map(s => [s.id,s.title]));
  const homes = new Map(work?.catalog.experimentSpaces.map(row => [row.experiment,row.space]));
  const origins = new Map(work?.catalog.experiments.flatMap(e => e.versions.map(v => [v.id,homes.get(e.id)] as const)));
  const origin = (v: Version) => names.get(origins.get(v.id) ?? "") ?? (zh ? "未归入空间" : "No space");
  const available = versions.filter(
    (v) => v.final && v.available && v.manifest && !value?.some((m) => m.version === v.id),
  );
  const matches = available
    .filter((v) => (v.title + " " + origin(v)).toLowerCase().includes(search.trim().toLowerCase()))
    .sort((a, b) => (space ? Number(origins.get(b.id) === space) - Number(origins.get(a.id) === space) : 0) || b.created - a.created);
  const close = () => {
    show(false);
    filter("");
  };
  const label = zh ? "添加参考材料" : "Add reference material";
  return (
    <section className="change-materials">
      <div className="creation-heading">
        <h3>{zh ? "参考材料" : "Reference materials"}</h3>
        <button
          type="button"
          aria-label={label}
          aria-expanded={picking}
          onClick={() => (picking ? close() : show(true))}
        >
          {picking ? <CloseIcon /> : <AddIcon />}
          {picking ? (zh ? "收起" : "Close") : zh ? "添加" : "Add"}
        </button>
      </div>
      {picking && (
        <div
          className="material-picker"
          onKeyDown={(e) => {
            if (!e.nativeEvent.isComposing && e.key === "Escape") {
              e.stopPropagation();
              close();
            }
            if (e.key === "Enter" && e.target instanceof HTMLInputElement) e.preventDefault();
          }}
        >
          <input
            type="search"
            autoFocus
            aria-label={zh ? "搜索定稿" : "Search originals"}
            placeholder={zh ? "搜索定稿" : "Search originals"}
            value={search}
            onChange={(e) => filter(e.target.value)}
          />
          {work?.error ? (
            <button type="button" onClick={work.retry}>
              {zh ? "读取失败，重试" : "Unable to load. Retry"}
            </button>
          ) : work?.loading ? (
            <p role="status">{zh ? "读取中…" : "Loading…"}</p>
          ) : matches.length ? (
            matches.map((v) => (
              <button
                type="button"
                key={v.id}
                onClick={() => {
                  update(attachOriginal(value, { version: v.id, manifest: v.manifest! }));
                  close();
                }}
              >
                <Concept display="icon" kind="artifact" />
                {versionName(v, zh)}
                {!!names.size && <small> · {origin(v)}</small>}
              </button>
            ))
          ) : (
            <p role="status">{zh ? "没有可添加的定稿" : "No matching originals"}</p>
          )}
        </div>
      )}
      {!picking && !value?.length && (
        <button type="button" className="material-empty" onClick={() => show(true)}>
          <Concept display="icon" kind="artifact" />
          {zh ? "从探索中选择定稿" : "Choose an original from exploration"}
        </button>
      )}
      {value?.map((m, index) => {
        const name = versions.find((v) => v.id === m.version)?.title ?? String(index + 1);
        const remove = (zh ? "移除参考材料 " : "Remove reference ") + name;
        return (
          <div className="material-entry" key={m.version}>
            <div className="material-card">
              <OriginalView project={project} item={m} index={index} zh={zh} thumbnail />
              <button
                type="button"
                className="material-remove"
                title={remove}
                aria-label={remove}
                onClick={() => update(detachOriginal(value, m.version))}
              >
                <CloseIcon />
              </button>
            </div>
          </div>
        );
      })}
    </section>
  );
}
