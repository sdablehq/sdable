import { Channel } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { Locale } from "../../i18n/locales";
import { invoke } from "../../lib/desktopInvoke";
import { createChange } from "../../lib/desktop";
export type FileEntry = { version?: string; path: string; oid: string; size: number; available: boolean; state: string };
export type Inventory = {
  uploads?: Record<string, string>;
  retained?: FileEntry[];
  retainedUnavailable?: boolean;
  commit: string;
  files: FileEntry[];
  history: string[];
  remote: string | null;
  remotes?: { name: string; download: string | null; upload: string | null; uploads: Record<string,string> }[];
  changed: number;
};
export type Target = { projectId: string; changeId?: string; revision?: number };
export type Props = Target & {
  locale: Locale;
  commit?: string;
  preparing?: boolean;
  onBlocked?: (value: boolean) => void;
  onReady?: () => void;
};
export type Operation = "upload" | "download" | "fill" | "import" | "retain" | "export" | "restore";
type Plan = { operation: Operation; files: FileEntry[] };
export const size = (bytes: number) =>
  bytes < 1024 ? bytes + " B" : bytes < 1048576 ? Math.ceil(bytes / 1024) + " KB" : (bytes / 1048576).toFixed(1) + " MB";
export function resources(target: Target, args: Record<string, unknown>, update?: (bytes: number) => void) {
  return invoke<Inventory | null>(
    "project_resources",
    {
      projectId: target.projectId,
      progress: new Channel<number>(update ?? (() => {})),
      request: {
        changeId: target.changeId,
        revision: target.revision,
        ...args,
      },
    },
    { reportFailure: false },
  );
}
export function uniqueFiles(files: FileEntry[]) {
  return [...new Map(files.map((file) => [file.oid, file])).values()];
}
export function status(state: string, zh: boolean) {
  return (
    (
      {
        ready: zh ? "已在工作区" : "In workspace",
        missing: zh ? "本机缺少内容" : "Not stored locally",
        pointer: zh ? "尚未填充" : "Placeholder",
        stored: zh ? "本机可用" : "Available locally",
        edited: zh ? "已编辑，保留修改" : "Local edits preserved",
        deleted: zh ? "已删除" : "Deleted",
        conflict: zh ? "需要检查" : "Needs review",
        added: zh ? "新增" : "Added",
        modified: zh ? "已修改" : "Modified",
        converted: zh ? "存储方式变更" : "Storage changed",
      } as Record<string, string>
    )[state] ?? state
  );
}

export function useProjectResources(props: Props) {
  const { projectId, changeId, revision, locale, preparing, onReady, onBlocked } = props;
  const zh = locale === "zh-CN";
  const [version, setVersion] = useState(props.commit);
  const [inventory, setView] = useState<Inventory | null>(null);
  const [remoteName, setRemoteName] = useState("");
  const remote = inventory?.remotes?.find((item) => item.name === remoteName) ?? inventory?.remotes?.[0];
  const view = inventory && remote ? { ...inventory, remote: remote.download, uploads: remote.uploads } : inventory;
  const uploadRemote = remote ? remote.upload : view?.remote;
  const [error, setError] = useState<unknown>();
  const [plan, setPlan] = useState<Plan | null>(null);
  const [progress, setProgress] = useState("");
  const [notice, setNotice] = useState("");
  const [refresh, setRefresh] = useState(0);
  const [selectedVersions, setSelectedVersions] = useState<FileEntry[]>([]);
  const [transfer, setTransfer] = useState(false);
  const [receipts, setReceipts] = useState<Record<string, string>>({});
  const cancelled = useRef(false);
  const active = useRef<string | null>(null);
  const generation = useRef(0);
  // A resumed workspace already owns its working bytes. Do not demand
  // historical content for an edit or deletion that should be preserved.
  const mustPrepare = (file: FileEntry) => (changeId ? file.state === "pointer" || file.state === "conflict" : !file.available);
  const target = { projectId, ...(changeId && revision !== undefined ? { changeId, revision } : {}) };
  useEffect(() => {
    const current = ++generation.current;
    setView(null);
    setError(null);
    setPlan(null);
    setReceipts({});
    if (!cancelled.current) setNotice("");
    if (!("__TAURI_INTERNALS__" in window)) {
      setView({ commit: "", files: [], history: [], changed: 0, remote: null });
      onBlocked?.(false);
      return;
    }
    onBlocked?.(true);
    void resources(
      { projectId, ...(changeId && revision !== undefined ? { changeId, revision } : {}) },
      { action: "list", commit: version },
    )
      .then((data) => {
        if (generation.current !== current) return;
        setView(data);
        onBlocked?.(Boolean(data?.files.some(mustPrepare)));
      })
      .catch((reason) => {
        if (generation.current === current) {
          setError(reason);
          onBlocked?.(true);
        }
      });
    return () => {
      generation.current++;
      if (active.current) void resources({ projectId }, { action: "cancel", requestId: active.current }).catch(() => undefined);
    };
  }, [projectId, changeId, revision, version, refresh, onBlocked]);
  const labels: Record<Operation, string> = zh
    ? {
        upload: "上传文件内容",
        download: "下载",
        import: "选择本地副本",
        fill: "填充到工作区",
        export: "导出副本",
        retain: "从工作区保存",
        restore: "以新变更恢复",
      }
    : {
        upload: "Upload content",
        download: "Download",
        import: "Choose local copy",
        fill: "Fill workspace",
        export: "Export copy",
        retain: "Save from workspace",
        restore: "Restore in a new change",
      };
  async function execute(selected: Plan) {
    if (!view || active.current) return;
    const current = generation.current;
    const { operation, files } = selected;
    const queue = uniqueFiles(files);
    cancelled.current = false;
    setTransfer(["upload", "download"].includes(operation));
    setPlan(null);
    setNotice("");
    setError(null);
    try {
      let updated = view;
      for (const [index, file] of queue.entries()) {
        if (generation.current !== current || cancelled.current) return;
        const requestId = crypto.randomUUID();
        active.current = requestId;
        const step = `${labels[operation]} · ${index + 1}/${queue.length} · ${file.path}`;
        setProgress(step);
        if (operation === "restore") {
          const from = view.commit;
          const title = (zh ? "恢复文件 " : "Restore file ") + file.path;
          const description = zh
            ? `从提交 ${from} 恢复 ${file.path}，文件内容 SHA-256 为 ${file.oid}。仅在本变更工作区恢复并核对内容，保留其他修改，验收后更新项目。`
            : `Restore ${file.path} from commit ${from} with SHA-256 ${file.oid}. Verify the file in this change workspace and preserve unrelated edits. Integrate only after acceptance.`;
          const targetHead = view.history[0];
          if (!targetHead) throw new Error(zh ? "请重新检查当前版本" : "Refresh the current version");
          const draft = await createChange(projectId, title, locale, description, [], [], null, [], requestId, undefined, undefined, {
            path: file.path,
            oid: file.oid,
            commit: from,
            target: targetHead,
          });
          if (generation.current === current)
            setNotice((zh ? "已创建草稿，请在变更中审阅 " : "Review the new draft in Changes ") + draft.title);
          return;
        }
        const endpoint = operation === "upload" ? uploadRemote : view.remote;
        const key = endpoint + "/" + file.oid;
        if (operation === "upload") setReceipts((prev) => ({ ...prev, [key]: zh ? "等待远端确认" : "Awaiting remote confirmation" }));
        const next = await resources(target, {
          action: operation === "export" && file.state === "retained" ? "exportRetained" : operation,
          requestId,
          path: file.path,
          oid: file.oid,
          commit: file.version ?? view.commit,
          remote: endpoint,
          remoteName: remote?.name,
        }, (bytes) => {
          if (generation.current !== current || active.current !== requestId || cancelled.current) return;
          setProgress(`${step} · ${size(Math.min(bytes, file.size))} / ${size(file.size)}`);
        });
        if (!next || generation.current !== current) return;
        if (operation === "upload") {
          setReceipts((prev) => ({ ...prev, [key]: zh ? "已上传文件内容" : "Uploaded content" }));
          setSelectedVersions((prev) => prev.filter((item) => item.oid !== file.oid));
        }
        if (next.commit === view.commit) {
          updated = next;
          setView(next);
        }
        if (cancelled.current) return;
      }
      setNotice(
        operation === "upload"
          ? zh
            ? "文件内容已上传，Git 提交尚未由此操作推送。"
            : "Content uploaded. This did not push Git commits."
          : zh
            ? "已完成并核验。"
            : "Completed and verified.",
      );
      onBlocked?.(updated.files.some(mustPrepare));
      if (preparing && !changeId && operation === "download" && !updated.files.some(mustPrepare)) onReady?.();
    } catch (reason) {
      if (generation.current === current) {
        if (operation === "upload")
          setReceipts((prev) =>
            Object.fromEntries(
              Object.entries(prev).map(([key, state]) => [
                key,
                state === (zh ? "等待远端确认" : "Awaiting remote confirmation")
                  ? zh
                    ? "未确认，请重新检查"
                    : "Unconfirmed, check again"
                  : state,
              ]),
            ),
          );
        if (!cancelled.current) {
          setError(reason);
          const hints = zh
            ? {
                fill: "请重新检查工作区。已编辑或删除的文件不会被替换。",
                import: "请选择与该版本完全一致的文件，并确认本机有足够的可用空间。",
                retain: "请检查工作区文件是否仍是此版本，或改用其他本地副本。",
                download: "请检查网络、远端权限和可用空间。也可以选择本地副本，已核验的内容会保留。",
                upload: "请核对远端及访问权限，再重试未确认的文件。此操作不会推送提交。",
                export: "请选择一个未被占用的新文件名，并检查目标磁盘的可用空间。",
                restore: "请重新检查当前版本和文件规则，再选择要恢复的版本。",
              }
            : {
                fill: "Refresh the workspace. Edited or deleted files will not be replaced.",
                import: "Choose an exact copy of this version and check available disk space.",
                retain: "Check that the workspace file matches this version or choose another copy.",
                download: "Check access, connection and disk space, or choose a local copy. Verified files are kept.",
                upload: "Check remote access and retry unconfirmed files. Git commits are not pushed.",
                export: "Choose a new file name and check available disk space.",
                restore: "Refresh the target and file rules, then choose the version again.",
              };
          setNotice(hints[operation]);
        }
      }
    } finally {
      active.current = null;
      if (generation.current === current) {
        setProgress("");
        setTransfer(false);
        if (cancelled.current) {
          setNotice(zh ? "已停止。已核验的内容会保留。" : "Stopped. Verified files remain available.");
          setRefresh((value) => value + 1);
        }
      }
    }
  }
  const files = preparing ? (view?.files.filter(mustPrepare) ?? []) : (view?.files ?? []);
  const missing = files.filter((file) => !file.available && !(changeId && file.state === "conflict"));
  const busy = Boolean(progress);

  function cancel() {
    cancelled.current = true;
    void resources(target, { action: "cancel", requestId: active.current }).catch(setError);
  }
  return {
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
  };
}
