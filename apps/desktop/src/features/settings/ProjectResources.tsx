import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Locale } from "../../i18n/locales";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import "./ProjectResources.scss";

import {
  useProjectResources,
  uniqueFiles,
  resources,
  status,
  size,
  type Props,
  type Target,
  type Inventory,
  type FileEntry,
  type Operation,
} from "./useProjectResources";
export function ProjectResources(props: Props) {
  const identity = JSON.stringify([props.projectId, props.changeId, props.revision, props.commit]);
  return <ResourceView key={identity} {...props} />;
}

function ResourceView(props: Props) {
  const { locale, changeId, preparing } = props;
  const {
    zh,
    version,
    setVersion,
    view,
    remote,
    setRemoteName,
    uploadRemote,
    error,
    plan,
    setPlan,
    progress,
    notice,
    setRefresh,
    selectedVersions,
    setSelectedVersions,
    transfer,
    receipts,
    labels,
    execute,
    missing,
    files,
    busy,
    cancel,
  } = useProjectResources(props);
  const button = (operation: Operation, file: FileEntry) => (
    <ActionButton
      key={operation}
      purpose="assist"
      disabled={busy || Boolean(plan)}
      onClick={() => {
        const item = { operation, files: [file] };
        if (["download", "upload", "restore", "fill"].includes(operation)) setPlan(item);
        else void execute(item);
      }}
    >
      {labels[operation]}
    </ActionButton>
  );
  if (preparing && !error && !files.length && !busy) return null;
  return (
    <section className="project-resources" aria-busy={busy}>
      {!preparing && (
        <p className="muted">
          {zh
            ? "版本记录和文件内容分开保存。下载会保存在本机，填充才会更新工作区。"
            : "Content is stored separately from version history. Downloads stay local until you fill the workspace."}
        </p>
      )}
      {view?.remotes && view.remotes.length > 1 && (
        <label>
          {zh ? "文件远端" : "File remote"}
          <select disabled={busy || Boolean(plan)} value={remote?.name} onChange={(event) => setRemoteName(event.target.value)}>
            {view.remotes.map((item) => <option key={item.name} value={item.name}>{item.name}</option>)}
          </select>
        </label>
      )}
      {error != null && (
        <>
          <ErrorProjection error={error} locale={locale} />
          <ActionButton purpose="assist" disabled={busy} onClick={() => setRefresh((value) => value + 1)}>
            {zh ? "重新检查" : "Check again"}
          </ActionButton>
        </>
      )}
      {!view && !error && <p role="status">{zh ? "正在检查文件…" : "Checking files…"}</p>}
      {view && !preparing && (
        <div className="project-resources__actions">
          <select
            disabled={busy || Boolean(plan)}
            aria-label={zh ? "文件版本" : "Version"}
            value={version ?? ""}
            onChange={(event) => setVersion(event.target.value || undefined)}
          >
            <option value="">{zh ? "当前版本" : "Current version"}</option>
            {view.history
              .filter((id) => id !== view.history[0])
              .map((id) => (
                <option key={id} value={id}>
                  {id.slice(0, 12)}
                </option>
              ))}
          </select>
          <ActionButton purpose="assist" disabled={busy || Boolean(plan)} onClick={() => setRefresh((value) => value + 1)}>
            {zh ? "重新检查" : "Refresh"}
          </ActionButton>
        </div>
      )}
      {uploadRemote && selectedVersions.length > 0 && (
        <div className="project-resources__actions">
          <ActionButton
            purpose="advance"
            disabled={busy || Boolean(plan)}
            onClick={() => setPlan({ operation: "upload", files: selectedVersions })}
          >
            {zh ? "上传所选版本" : "Upload selected versions"} ({selectedVersions.length})
          </ActionButton>
          <ActionButton purpose="assist" disabled={busy || Boolean(plan)} onClick={() => setSelectedVersions([])}>
            {zh ? "清空选择" : "Clear selection"}
          </ActionButton>
        </div>
      )}
      {!preparing && !changeId && !version && view?.retainedUnavailable && (
        <p role="alert">{zh ? "无法读取清理时保留的副本。请检查项目存储后刷新，其他文件仍可使用。" : "Saved copies could not be read. Check local storage and refresh. Other files remain available."}</p>
      )}
      {!preparing && !changeId && !version && !!view?.retained?.length && (
        <details>
          <summary>{zh ? "清理工作区时保留的副本" : "Copies saved during workspace cleanup"} ({view.retained.length})</summary>
          <p>{zh ? "这些副本仅保存在本机，未加入版本历史。可导出到新文件。" : "Local copies outside version history. Export to a new file."}</p>
          {view.retained.map((file) => (
            <div key={file.oid + file.path} className="project-resources__actions">
              <code>{file.path}</code> {size(file.size)} · {file.oid.slice(0, 12)}
              {button("export", file)}
            </div>
          ))}
        </details>
      )}
      {view && files.length === 0 && !preparing && (
        <p>{zh ? "此版本没有独立管理的文件。" : "No separately managed files in this version."}</p>
      )}
      {missing.length > 0 && (
        <div className="project-resources__actions">
          <strong>
            {zh ? `还需要准备 ${missing.length} 个文件` : `${missing.length} files to prepare`} ·{" "}
            {size(uniqueFiles(missing).reduce((n, f) => n + f.size, 0))}
          </strong>
          {view?.remote && (
            <ActionButton
              purpose="assist"
              disabled={busy || Boolean(plan)}
              onClick={() => setPlan({ operation: "download", files: missing })}
            >
              {zh ? "下载缺少的文件" : "Download missing files"}
            </ActionButton>
          )}
          {!view?.remote && (
            <span>{zh ? "没有可用的远端，请选择匹配的本地副本。" : "No supported remote. Choose a matching local copy."}</span>
          )}
        </div>
      )}
      {plan && (
        <div className="project-resources__confirm" role="group">
          <strong>
            {labels[plan.operation]} · {size(uniqueFiles(plan.files).reduce((n, f) => n + f.size, 0))}
          </strong>
          {["download", "upload"].includes(plan.operation) && <code>{plan.operation === "upload" ? uploadRemote : view?.remote}</code>}
          <ul>
            {plan.files.map((file) => (
              <li key={(file.version ?? "") + file.path}>
                {file.path} {file.version?.slice(0, 12)}
              </li>
            ))}
          </ul>
          {plan.operation === "fill" && (
            <p>
              {zh
                ? "仅用已核验的内容替换此版本的占位文件。已编辑的文件会保留。"
                : "Replace this version’s placeholder with verified content. Local edits are preserved."}
            </p>
          )}
          {plan.operation === "upload" && (
            <p>{zh ? "只上传选中的文件内容，不推送提交。" : "Only selected content will be uploaded. No commits will be pushed."}</p>
          )}
          {plan.operation === "restore" && (
            <p>
              {zh
                ? "将创建恢复草稿。当前文件保持原样，验收后才替换或新增。"
                : "Create a draft. Files stay unchanged until acceptance."}
            </p>
          )}
          <div className="project-resources__actions">
            <ActionButton purpose="advance" onClick={() => void execute(plan)}>
              {preparing && !changeId && plan.operation === "download"
                ? zh
                  ? "下载并继续"
                  : "Download and continue"
                : zh
                  ? "确认"
                  : "Confirm"}
            </ActionButton>
            <ActionButton purpose="assist" onClick={() => setPlan(null)}>
              {zh ? "取消" : "Cancel"}
            </ActionButton>
          </div>
        </div>
      )}
      {progress && (
        <div role="status">
          {progress}{" "}
          {transfer && (
            <ActionButton purpose="assist" onClick={cancel}>
              {zh ? "停止传输" : "Stop transfer"}
            </ActionButton>
          )}
        </div>
      )}
      {preparing && files.length > 0 && (
        <ActionButton purpose="assist" disabled={busy || Boolean(plan)} onClick={() => setRefresh((value) => value + 1)}>
          {zh ? "重新检查文件" : "Refresh files"}
        </ActionButton>
      )}
      {notice && <p role="status">{notice}</p>}
      {files.map((file) => (
        <div className="project-resources__row" key={file.path}>
          <code>{file.path}</code>
          <span>
            {size(file.size)} · {status(file.state, zh)}
            {!file.available && file.state !== "missing" && " · " + status("missing", zh)}
          </span>
          <div className="project-resources__actions">
            {!file.available && file.state === "ready" && button("retain", file)}
            {changeId && file.state === "conflict" && (
              <span>{zh ? "请先在原工作区解决冲突或恢复文件路径，然后重新检查。" : "Resolve the conflict or repair the original path, then refresh."}</span>
            )}
            {!file.available && !(changeId && file.state === "conflict") && button("import", file)}
            {(!preparing || changeId) && file.available && file.state === "pointer" && button("fill", file)}
            {!preparing && file.available && button("export", file)}
            {!preparing && file.available && view && uploadRemote && !changeId && (
              <>
                <label>
                  <input
                    type="checkbox"
                    disabled={busy || Boolean(plan)}
                    checked={selectedVersions.some((item) => item.version === view.commit && item.path === file.path)}
                    onChange={(event) =>
                      setSelectedVersions(
                        event.target.checked
                          ? [...selectedVersions, { ...file, version: view.commit }]
                          : selectedVersions.filter((item) => item.version !== view.commit || item.path !== file.path),
                      )
                    }
                  />
                  {zh ? "选入上传清单" : "Select for upload"}
                </label>
                {button("upload", file)}
                <span>
                  {receipts[uploadRemote + "/" + file.oid] ??
                    (view.uploads?.[file.oid] === "confirmed"
                      ? zh
                        ? "上次上传已确认，未推送提交"
                        : "Last upload confirmed. No Git push."
                      : view.uploads?.[file.oid] === "unknown"
                        ? zh
                          ? "上次上传未确认，可重新上传核实"
                          : "Last upload unconfirmed. Retry to verify."
                        : null)}
                </span>
              </>
            )}
            {!preparing && file.available && version && !changeId && button("restore", file)}
          </div>
          {!preparing && (
            <details>
              <summary>{zh ? "技术详情" : "Technical details"}</summary>
              <code>Git LFS · SHA-256 · {file.oid}</code>
            </details>
          )}
        </div>
      ))}
    </section>
  );
}

export function ResourceRecovery({ projectId, changeId, revision, locale }: Target & { locale: Locale }) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        {locale === "zh-CN"
          ? changeId
            ? "检查变更工作区文件"
            : "检查项目文件"
          : changeId
            ? "Check workspace files"
            : "Check project files"}
      </summary>
      {open && (
        <ProjectResources
          projectId={projectId}
          locale={locale}
          {...(changeId && revision !== undefined ? { changeId, revision } : {})}
        />
      )}
    </details>
  );
}

export function ResourceSummary({
  projectId,
  changeId,
  revision,
  locale,
  executing = false,
}: Target & { locale: Locale; executing?: boolean }) {
  const [view, setView] = useState<Inventory | null>(null);
  const [open, setOpen] = useState(false);
  const [pinned, setPinned] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const list = panel.current;
    const anchor = trigger.current;
    if (!open || !list || !anchor) return;
    const place = () => {
      const rect = anchor.getBoundingClientRect();
      const left = Math.max(8, Math.min(rect.right - list.offsetWidth, window.innerWidth - list.offsetWidth - 8));
      list.style.left = (left - rect.left) + "px";
      list.style.top = rect.top < list.offsetHeight + 8 ? "100%" : "auto";
      list.style.bottom = rect.top < list.offsetHeight + 8 ? "auto" : "100%";
    };
    place();
    const observer = new ResizeObserver(place);
    observer.observe(list);
    observer.observe(anchor);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [open]);
  useEffect(() => {
    if (executing) return;
    let live = true;
    setView(null);
    if ("__TAURI_INTERNALS__" in window && changeId && revision !== undefined) {
      void resources({ projectId, changeId, revision }, { action: "summary" })
        .then((result) => {
          if (live) setView(result);
        })
        .catch(() => {
          if (live) setView(null);
        });
    }
    return () => {
      live = false;
    };
  }, [projectId, changeId, revision, executing]);
  if (!view?.files.length) return null;
  const zh = locale === "zh-CN";
  return (
    <span
      className="project-resources__summary"
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => {
        if (!pinned) setOpen(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          trigger.current?.focus();
          setOpen(false);
          setPinned(false);
        }
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) {
          setOpen(false);
          setPinned(false);
        }
      }}
    >
      <button
        ref={trigger}
        type="button"
        aria-expanded={open}
        onFocus={() => setOpen(true)}
        onClick={() => {
          setOpen(!pinned);
          setPinned(!pinned);
        }}
      >
        {zh
          ? `修改了 ${view.changed} 个文件，其中有 ${view.files.length} 个文件独立管理`
          : `${view.files.length} of ${view.changed} changed files managed separately`}
      </button>
      {open && (
        <span ref={panel} role="region" tabIndex={0}>
          {view.files.map((file) => (
            <span key={file.path}>
              {file.path} · {status(file.state, zh)} · {size(file.size)}
            </span>
          ))}
        </span>
      )}
    </span>
  );
}
