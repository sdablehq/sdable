import { useState } from "react";
import { AddIcon, AttachIcon, CloseIcon, TextIcon, GlobeIcon } from "../../components/ui/icons";
import type { DeliveryDefinition } from "../../types/change";
import type { Version } from "../exploration/data";
import { versionName } from "../exploration/ArtifactPreview";
import { useWork } from "../exploration/work";
import { OriginalView } from "./DeliveryRead";
import { attachOriginal, detachOriginal } from "./originalCommitments";

type Props = {
  project: string;
  zh: boolean;
  versions: Version[];
  value: DeliveryDefinition | undefined;
  update: (next: DeliveryDefinition | undefined) => void;
};

export function CreationMaterials({ project, zh, versions, value, update }: Props) {
  const work = useWork();
  const [picking, show] = useState(false);
  const [search, filter] = useState("");
  const available = versions.filter(
    (v) => v.final && v.available && v.manifest && !value?.materials.some((m) => m.version === v.id),
  );
  const matches = available
    .filter((v) => v.title.toLowerCase().includes(search.trim().toLowerCase()))
    .sort((a, b) => b.created - a.created);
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
                  update(attachOriginal(value, { version: v.id, manifest: v.manifest! }, zh));
                  close();
                }}
              >
                {v.kind === "web" ? <GlobeIcon /> : <TextIcon />}
                {versionName(v, zh)}
              </button>
            ))
          ) : (
            <p role="status">{zh ? "没有可添加的定稿" : "No matching originals"}</p>
          )}
        </div>
      )}
      {!picking && !value?.materials.length && (
        <button type="button" className="material-empty" onClick={() => show(true)}>
          <AttachIcon />
          {zh ? "从探索中选择定稿" : "Choose an original from exploration"}
        </button>
      )}
      {value?.materials.map((m, index) => {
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
            <div className="material-links">
              {value.requirements.map(
                (r, i) =>
                  r.versions.includes(m.version) && (
                    <button
                      key={r.key}
                      type="button"
                      onClick={() => document.getElementById("outcome-" + r.key)?.focus()}
                    >
                      <AttachIcon />
                      {zh ? "已关联验收项 " : "Linked requirement "}
                      {i + 1}
                    </button>
                  ),
              )}
            </div>
          </div>
        );
      })}
    </section>
  );
}
