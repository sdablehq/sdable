import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { isolatedPage, materialText, packageResources } from "./artifactMaterials";
import {
  isWorkingCopy,
  readArtifact,
  readWorkingCopy,
  time,
  type Bundle,
  type Material,
  type PreviewContent,
  type Version,
} from "./data";

export type Reading = {
  project: string;
  space: string;
  zh: boolean;
  version: PreviewContent;
  load?: (id: string, revision?: number) => Promise<Bundle>;
};
export type Content = Bundle & { text: string };

export function useArtifact({ project, space, version, load, editing = false }: Reading & { editing?: boolean }) {
  const [content, setContent] = useState<Content>();
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const { id, entry } = version;
  const revision = isWorkingCopy(version) ? version.revision : undefined;
  useEffect(() => {
    let active = true;
    void (
      load
        ? load(id, revision)
        : revision === undefined
          ? readArtifact(project, space, id)
          : readWorkingCopy(project, space, id, revision, editing)
    )
      .then(({ files, workspace }) => {
        if (!active) return;
        const main = files.find((file) => file.path === entry);
        if (!main) throw new Error("Missing artifact entry");
        setContent({ files, workspace: editing ? workspace : [], text: materialText(main) });
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [project, space, id, entry, revision, attempt, editing, load]);
  return {
    content,
    failed,
    retry: () => {
      setFailed(false);
      setAttempt((value) => value + 1);
    },
  };
}

export function Loading({ zh, failed, retry }: { zh: boolean; failed: boolean; retry: () => void }) {
  return (
    <div className="explore-empty">
      {failed ? (
        <>
          <p role="alert">{zh ? "无法读取文件。" : "Could not read files."}</p>
          <button type="button" onClick={retry}>
            {zh ? "重试" : "Retry"}
          </button>
        </>
      ) : (
        <p role="status">{zh ? "正在读取…" : "Loading…"}</p>
      )}
    </div>
  );
}

type Screen = { viewport?: { width: number; height: number } | undefined };

function Web({
  entry,
  text,
  files,
  title,
  zh,
  viewport,
}: Screen & {
  entry: string;
  text: string;
  files: Material[];
  title: string;
  zh: boolean;
}) {
  const screen = useRef<HTMLDivElement>(null);
  const { width, height } = viewport ?? {};
  useLayoutEffect(() => {
    const node = screen.current;
    if (!width || !height || !node) return;
    node.style.setProperty("--preview-width", width + "px");
    node.style.setProperty("--preview-height", height + "px");
    const fit = () =>
      node.style.setProperty("--fit", String(Math.min(node.clientWidth / width, node.clientHeight / height, 1)));
    const observer = new ResizeObserver(fit);
    observer.observe(node);
    fit();
    return () => observer.disconnect();
  }, [width, height]);
  const srcDoc = useMemo(() => {
    try {
      return isolatedPage(entry, text, files);
    } catch {
      return null;
    }
  }, [entry, text, files]);
  return srcDoc ? (
    <div ref={screen} className="artifact-page" data-fixed={!!viewport}>
      <iframe sandbox="allow-scripts" referrerPolicy="no-referrer" title={title} srcDoc={srcDoc} />
    </div>
  ) : (
    <p role="alert">{zh ? "无法打开网页，请检查版本文件。" : "Could not open this page. Check the files."}</p>
  );
}

type Links = { versions: Version[]; visit: (version: Version) => void };

function Report({ version, files, text, versions, zh, visit }: Reading & Content & Links) {
  const { resource } = useMemo(() => packageResources(files), [files]);
  return (
    <article className="markdown-content experiment-report">
      <Markdown
        skipHtml
        remarkPlugins={[remarkGfm]}
        urlTransform={(url, key) => {
          if (key === "src") return resource(version.entry, url, true);
          return url.startsWith("sdable-artifact:") ? url : "";
        }}
        components={{
          img: ({ src, alt }) =>
            typeof src === "string" && src ? (
              <img src={src} alt={alt ?? ""} />
            ) : (
              <small>
                {alt} ({zh ? "缺少配图" : "Image unavailable"})
              </small>
            ),
          a: ({ href, children }) => {
            if (!href) return <span>{children}</span>;
            const target = versions.find((item) => href === "sdable-artifact:" + item.id);
            if (!target?.available)
              return (
                <span>
                  {children}{" "}
                  <small>({target ? (zh ? "已移除" : "Removed") : zh ? "找不到此版本" : "Version not found"})</small>
                </span>
              );
            return (
              <button type="button" title={versionName(target, zh)} onClick={() => visit(target)}>
                {children}
              </button>
            );
          },
        }}
      >
        {text}
      </Markdown>
    </article>
  );
}

export function versionName(version: PreviewContent, zh: boolean) {
  if (isWorkingCopy(version)) return version.title;
  if (version.snapshot) return version.title + " · " + time(version.created, zh);
  return version.title + " · V" + version.number;
}

export function ArtifactPreview(props: Reading & Links & Screen) {
  const state = useArtifact(props);
  if (!state.content) return <Loading zh={props.zh} {...state} />;
  return props.version.kind === "web" ? (
    <Web
      {...state.content}
      viewport={props.viewport}
      entry={props.version.entry}
      title={versionName(props.version, props.zh)}
      zh={props.zh}
    />
  ) : (
    <Report {...props} {...state.content} />
  );
}
