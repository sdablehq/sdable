import { useEffect, useRef, useState } from "react";
import type { DeliveryDefinition, Original } from "../../types/change";
import { ArtifactPreview, versionName } from "../exploration/ArtifactPreview";
import { readVersion, time, type Version } from "../exploration/data";
import { ArrowLeftIcon } from "../../components/ui/icons";
import "../exploration/experiments.scss";
import "../../components/ui/workViewport.scss";
import "./delivery.scss";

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
    <div className="delivery-original">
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
          className="work-viewport experiment-stage delivery-reader"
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

export function DeliveryRead({
  delivery,
  project,
  zh,
  hidePlan = false,
}: {
  hidePlan?: boolean;
  delivery: DeliveryDefinition;
  project: string;
  zh: boolean;
}) {
  const { materials, requirements, revision } = delivery;
  return (
    <section className="delivery-scope">
      {!hidePlan && (
        <>
          <strong>{zh ? "交付方案" : "Delivery plan"}</strong>
          <div className="delivery-prose">{delivery.plan}</div>
        </>
      )}
      {materials.map((m, i) => (
        <OriginalView key={m.version} project={project} item={m} index={i} zh={zh} />
      ))}
      {requirements.map((r, i) => (
        <div key={r.key} className="delivery-item">
          <span>
            {i + 1}. {r.content}
          </span>
          {materials.map(
            (m, j) =>
              r.versions.includes(m.version) && (
                <small key={m.version}>
                  {zh ? "原稿 " : "Original "}
                  {j + 1}
                </small>
              ),
          )}
          {r.scenarios.map((s, j) => (
            <p key={j}>{s}</p>
          ))}
        </div>
      ))}
      {revision && (
        <details>
          <summary>{zh ? "项目规范修订建议 · 尚未写入" : "Proposed specification · not applied"}</summary>
          {revision.kind === "markdown" && (
            <>
              <b>{revision.path}</b>
              <pre>{revision.original}</pre>
            </>
          )}
          <textarea
            readOnly
            rows={6}
            aria-label={zh ? "建议内容" : "Proposed text"}
            value={revision.text}
            onFocus={(e) => e.target.select()}
          />
        </details>
      )}
    </section>
  );
}
