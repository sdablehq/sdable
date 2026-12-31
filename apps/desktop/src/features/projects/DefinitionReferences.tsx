import { Concept } from "../../components/ui/Concept";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { DefinitionReference, Original } from "../../types/change";
import { ArtifactPreview, versionName } from "../exploration/ArtifactPreview";
import { readVersion, time, type Version } from "../exploration/data";
import { ArrowLeftIcon } from "../../components/ui/icons";
import "../exploration/experiments.scss";
import "../../components/ui/workViewport.scss";
import "./definitionReferences.scss";

type Origin = { project: string; item: Original; zh: boolean; thumbnail?: boolean; index: number };
export function OriginalView(props: Origin) {
  if (!props.project)
    return (
      <span>
        {props.zh ? "原稿" : "Original"} · {props.item.version}
      </span>
    );
  return <ResolvedOriginal key={JSON.stringify([props.project, props.item])} {...props} />;
}

function ResolvedOriginal({ project, item, zh, index, thumbnail }: Origin) {
  const [version, setVersion] = useState<Version | null>();
  const [open, setOpen] = useState(false);
  const reader = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!open) return;
    const node = reader.current;
    node?.showModal();
    return () => node?.close();
  }, [open]);
  const [attempt, retry] = useState(0);
  useEffect(() => {
    let alive = true;
    void readVersion(project, "", item.version)
      .then((match) => {
        if (alive)
          setVersion(match?.id === item.version && match.manifest === item.manifest && match.available ? match : null);
      })
      .catch(() => {
        if (alive) setVersion(null);
      });
    return () => {
      alive = false;
    };
  }, [project, item.version, item.manifest, attempt]);
  return (
    <div className="definition-reference-original">
      {thumbnail && version && (
        <div className="change-thumbnail" inert aria-hidden="true">
          <ArtifactPreview
            project={project}
            space=""
            version={version}
            zh={zh}
            viewport={{ width: 1200, height: 675 }}
            versions={[]}
            visit={() => {}}
          />
        </div>
      )}
      <button
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={version === undefined}
        title={item.version}
        onClick={() => (version ? setOpen(!open) : retry((n) => n + 1))}
      >
        <Concept display="icon" kind="artifact" />
        {thumbnail && version ? (
          <>
            <strong>{version.title}</strong>
            <span>{zh ? "定稿" : "Final"}</span>
            <small>{time(version.created, zh)}</small>
          </>
        ) : (
          <>
            {zh ? "原稿 " : "Original "}
            {index + 1} ·{" "}
            {version
              ? versionName(version, zh)
              : version === null
                ? zh
                  ? "无法读取，重试"
                  : "Unavailable, retry"
                : zh
                  ? "读取中"
                  : "Loading"}
          </>
        )}
      </button>
      {version && open && (
        <dialog
          ref={reader}
          className="work-viewport experiment-stage definition-reference-reader"
          aria-label={versionName(version, zh)}
          onCancel={(event) => {
            event.preventDefault();
            setOpen(false);
          }}
        >
          <header className="experiment-tools" data-tauri-drag-region>
            <button type="button" onClick={() => setOpen(false)}>
              <ArrowLeftIcon />
              {zh ? "返回" : "Back"}
            </button>
            <strong>{versionName(version, zh)}</strong>
          </header>
          <div className="experiment-preview">
            <ArtifactPreview project={project} space="" version={version} zh={zh} versions={[]} visit={() => {}} />
          </div>
        </dialog>
      )}
    </div>
  );
}

export function ReferenceMaterials({ project, items, zh, action }: {
  project: string;
  items: readonly { original: Original; requirements?: string[] }[];
  zh: boolean;
  action?: ReactNode;
}) {
  const label = zh ? "参考材料" : "Reference materials";
  return <section className="change-materials" aria-label={label}>
    <div className="creation-heading">
      <h3>{label}</h3>
      {action}
    </div>
    {!items.length && <small className="muted">{zh ? "暂无" : "None"}</small>}
    {items.map(({ original, requirements }, index) => (
      <div className="material-entry" key={original.version}>
        <OriginalView project={project} item={original} index={index} zh={zh} thumbnail />
        {!!requirements?.length && <details className="material-requirements">
          <summary>{zh ? "关联验收项" : "Linked requirements"} ({requirements.length})</summary>
          <ul>{requirements.map(content => <li key={content}>{content}</li>)}</ul>
        </details>}
      </div>
    ))}
  </section>;
}

export function DefinitionReferences({ project, items, zh, label }: {
  project: string;
  items?: DefinitionReference[] | undefined;
  zh: boolean;
  label?: string;
}) {
  if (!items?.length) return null;
  return <section className="definition-reference-scope">
    <strong>{label ?? (zh ? "定稿与验收范围" : "Originals and requirements")}</strong>
    {items.map(({ original, requirements }, index) => (
      <div key={original.version} className="definition-reference-item">
        <OriginalView project={project} item={original} index={index} zh={zh} />
        <ul>{requirements.map((content) => <li key={content}>{content}</li>)}</ul>
      </div>
    ))}
  </section>;
}
