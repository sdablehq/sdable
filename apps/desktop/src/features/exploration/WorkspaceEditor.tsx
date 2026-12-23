import { useRef, useState } from "react";
import { Loading, useArtifact, versionName, type Content } from "./ArtifactPreview";
import { materialSize } from "./artifactMaterials";
import type { Experiment, Material, WorkspaceUpdate, Version, WorkingCopy } from "./data";

type EditorProps = {
  zh: boolean;
  project: string;
  experiment: Experiment;
  version?: WorkingCopy;
  versions: Version[];
  busy: boolean;
  stale: boolean;
  save: (action: WorkspaceUpdate) => void;
  cancel: () => void;
};

function Continuation(props: EditorProps & { version: WorkingCopy }) {
  const state = useArtifact({ ...props, space: props.experiment.space, editing: true });
  return state.content ? <Editor {...props} initial={state.content} /> : <Loading zh={props.zh} {...state} />;
}

export function WorkspaceEditor(props: EditorProps) {
  return props.version ? (
    <Continuation {...props} version={props.version} />
  ) : (
    <Editor {...props} initial={{ files: [], workspace: [], text: "" }} />
  );
}

function Editor({
  zh,
  experiment,
  version,
  versions,
  busy,
  stale,
  save,
  cancel,
  initial,
}: EditorProps & { initial: Content }) {
  const [format, setFormat] = useState<Version["kind"]>(version?.kind ?? "web");
  const [title, setTitle] = useState(version?.title ?? "");
  const [text, setText] = useState(initial.text);
  const [images, setImages] = useState<Material[]>([]);
  const [reading, setReading] = useState(false);
  const [failure, setFailure] = useState<"entry" | "image">();
  const [imported, setImported] = useState<string>();
  const field = useRef<HTMLTextAreaElement>(null);
  const entry = version?.entry ?? (format === "web" ? "index.html" : "report.md");
  const files = initial.files.filter((file) => file.path !== entry);
  const disabled = busy || reading;
  const workspace = initial.workspace.map((file) =>
    file.path === entry && file.encoding !== "base64" && file.content === initial.text
      ? { path: entry, content: text }
      : file,
  );
  const main = { path: entry, content: text };
  const materials = [main, ...files, ...images];
  const size = [...materials, ...workspace].reduce((sum, file) => sum + materialSize(file), 0);
  const canSave = !disabled && !stale && !!title.trim() && !!text.trim();

  // A user-selected single file follows the same save and validation path as typed content.
  const importEntry = async (file: File) => {
    const ext = file.name.split(".").pop()?.toLowerCase();
    if (!ext || !["html", "htm", "md"].includes(ext)) {
      setFailure("entry");
      return;
    }
    setFailure(undefined);
    setReading(true);
    try {
      const content = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(await file.arrayBuffer());
      if (!content.trim() || content.includes("\0")) {
        setFailure("entry");
        return;
      }
      setFormat(ext === "md" ? "document" : "web");
      setTitle((value) => (value.trim() ? value : file.name.replace(/\.[^.]+$/, "").slice(0, 120)));
      setText(content);
      setImported(file.name);
    } catch {
      setFailure("entry");
    } finally {
      setReading(false);
    }
  };
  const insert = (snippet: string) => {
    const input = field.current;
    if (!input) return;
    const { selectionStart, selectionEnd } = input;
    setText((value) => value.slice(0, selectionStart) + snippet + value.slice(selectionEnd));
    requestAnimationFrame(() => {
      input.focus();
      input.setSelectionRange(selectionStart + snippet.length, selectionStart + snippet.length);
    });
  };
  const attach = (file: File) => {
    setFailure(undefined);
    const extension = file.name.split(".").pop()?.toLowerCase();
    if (!extension || !["jpg", "jpeg", "png", "webp", "gif", "avif"].includes(extension) || materials.length >= 512) {
      setFailure("image");
      return;
    }
    setReading(true);
    const reader = new FileReader();
    reader.onload = () => {
      let index = images.length + 1;
      const folder = entry.slice(0, entry.lastIndexOf("/") + 1);
      while (
        materials.some((item) => item.path.toLowerCase() === folder.toLowerCase() + "image-" + index + "." + extension)
      )
        index++;
      const name = "image-" + index + "." + extension;
      setImages((items) => [
        ...items,
        { path: folder + name, content: String(reader.result).split(",")[1]!, encoding: "base64" },
      ]);
      insert(format === "web" ? '<img src="' + name + '" alt="">' : "![](" + name + ")");
    };
    reader.onerror = () => setFailure("image");
    reader.onloadend = () => setReading(false);
    reader.readAsDataURL(file);
  };
  return (
    <form
      className="experiment-editor"
      onSubmit={(event) => {
        event.preventDefault();
        if (!canSave) return;
        save({
          kind: "updateExperiment",
          space: experiment.space,
          experiment: experiment.id,
          revision: experiment.revision,
          title: title.trim(),
          format,
          entry,
          files: materials,
          ...(workspace.length ? { workspace } : {}),
        });
      }}
    >
      <div className="experiment-tools">
        <h2>
          {version ? (zh ? "编辑 " : "Edit ") + version.title : zh ? "创建工作区内容" : "Create workspace content"}
        </h2>
        <button type="button" disabled={disabled} onClick={cancel}>
          {zh ? "取消" : "Cancel"}
        </button>
        <button type="submit" className="explore-main" disabled={!canSave}>
          {zh ? "保存到工作区" : "Save to workspace"}
        </button>
      </div>
      <div className="experiment-tools">
        <input
          autoFocus
          required
          disabled={disabled}
          value={title}
          maxLength={120}
          onChange={(e) => setTitle(e.target.value)}
          aria-label={zh ? "标题" : "Title"}
          placeholder={zh ? "标题" : "Title"}
        />
        <select
          disabled={disabled || !!version || !!imported}
          value={format}
          aria-label={zh ? "格式" : "Format"}
          onChange={(e) => setFormat(e.target.value === "document" ? "document" : "web")}
        >
          <option value="web">{zh ? "网页" : "Web"} · HTML</option>
          <option value="document">{zh ? "报告" : "Report"} · Markdown</option>
        </select>
      </div>
      <div className="experiment-tools">
        <small>{entry}</small>
        {!version && !text && !images.length && (
          <label>
            {zh ? "导入文件" : "Import file"}
            <input
              type="file"
              accept=".html,.htm,.md"
              disabled={disabled}
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) void importEntry(file);
                event.target.value = "";
              }}
            />
          </label>
        )}
        {!imported && (
          <label>
            {zh ? "插入配图" : "Insert image"}
            <input
              type="file"
              disabled={disabled}
              accept="image/png,image/jpeg,image/gif,image/webp,image/avif"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (file) attach(file);
                e.target.value = "";
              }}
            />
          </label>
        )}
        {!imported && format === "document" && (
          <select
            value=""
            disabled={disabled}
            aria-label={zh ? "插入材料链接" : "Link to material"}
            onChange={(e) => {
              const link = versions.find((item) => item.id === e.target.value);
              if (link)
                insert("[" + versionName(link, zh).replace(/[\\[\]]/g, "\\$&") + "](sdable-artifact:" + link.id + ")");
            }}
          >
            <option value="" disabled>
              {zh ? "插入材料链接" : "Link to material"}
            </option>
            {versions
              .filter((item) => item.available)
              .map((item) => (
                <option key={item.id} value={item.id}>
                  {versionName(item, zh)}
                </option>
              ))}
          </select>
        )}
      </div>
      {imported ? (
        <div className="experiment-import">
          <strong>{imported}</strong>
          <button
            type="button"
            disabled={disabled}
            onClick={() => {
              setText("");
              setImported(undefined);
              if (title === imported.replace(/\.[^.]+$/, "").slice(0, 120)) setTitle("");
            }}
          >
            {zh ? "移除文件" : "Remove file"}
          </button>
        </div>
      ) : (
        <textarea
          ref={field}
          required
          readOnly={disabled}
          spellCheck={false}
          value={text}
          onChange={(e) => setText(e.target.value)}
          aria-label={zh ? "入口内容" : "Entry content"}
          placeholder={
            format === "web"
              ? zh
                ? "输入自包含的 HTML，可使用内联样式和脚本。"
                : "Enter self-contained HTML with inline styles and scripts."
              : zh
                ? "用 Markdown 写报告。"
                : "Write a Markdown report."
          }
        />
      )}
      {failure && (
        <p role="alert">
          {failure === "entry"
            ? zh
              ? "请选择非空的 UTF-8 网页或 Markdown 文件。"
              : "Choose a nonempty UTF-8 HTML or Markdown file."
            : zh
              ? "无法添加配图。请检查图片格式和 512 个文件的上限。"
              : "Check the image format and the limit of 512 files."}
        </p>
      )}
      <div className="experiment-tools">
        <small>
          {zh ? "只加载包内资源" : "Local resources only"} · {materials.length} {zh ? "个文件" : "files"}
          {workspace.length > 0 && (zh ? " · 同时保留源工程" : " · Source workspace included")}
        </small>
        <small>{(size / 1048576).toFixed(2)} MiB</small>
      </div>
    </form>
  );
}
