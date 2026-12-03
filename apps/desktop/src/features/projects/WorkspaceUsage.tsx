import { useState } from "react";
import { inspectAttemptWorkspaceUsage } from "../../lib/desktop";
import type { AttemptWorkspaceUsage } from "../../types/runtime";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import "./WorkspaceUsage.scss";

const copy = {
  "zh-CN": {
    title: "工作区占用", inspect: "查看占用", inspectLabel: "查看工作区占用", refresh: "刷新工作区占用",
    retry: "重新统计工作区占用", busy: "统计中…", failed: "统计失败", unavailable: "当前阶段不可统计",
    detail: "工作区内普通文件的逻辑大小；不含符号链接目标，不等于实际可释放空间。", files: "个文件",
  },
  "en-US": {
    title: "Workspace usage", inspect: "Inspect usage", inspectLabel: "Inspect workspace usage", refresh: "Refresh workspace usage",
    retry: "Retry workspace usage", busy: "Measuring…", failed: "Could not measure", unavailable: "Unavailable at this stage",
    detail: "Logical size of regular files in this workspace; excludes symlink targets and does not indicate reclaimable disk space.", files: "files",
  },
};

type Reading = { kind: "idle" | "loading" | "failed" | "unavailable" } | { kind: "ready"; usage: AttemptWorkspaceUsage };
type Props = { projectId: string; attemptId: string; workspacePath: string; locale: Locale };

function formatSize(bytes: number): string {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  const unit = bytes < 1024 ? 0 : Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${unit === 0 ? bytes : (bytes / 1024 ** unit).toFixed(2)} ${units[unit]}`;
}

export function WorkspaceUsage(props: Props) {
  return <WorkspaceUsageReading key={`${props.projectId}:${props.attemptId}:${props.workspacePath}`} {...props} />;
}

function WorkspaceUsageReading({ projectId, attemptId, locale }: Props) {
  const t = copy[locale];
  const [reading, setReading] = useState<Reading>({ kind: "idle" });
  const busy = reading.kind === "loading";
  async function inspect() {
    setReading({ kind: "loading" });
    try {
      const usage = await inspectAttemptWorkspaceUsage(projectId, attemptId);
      setReading(usage === null ? { kind: "unavailable" } : { kind: "ready", usage });
    } catch {
      setReading({ kind: "failed" });
    }
  }
  const detail = reading.kind === "ready" ? `${t.title} · ${reading.usage.files.toLocaleString(locale)} ${t.files}\n${t.detail}` : t.detail;
  return <span className="workspace-usage" role="group" aria-label={t.title} aria-busy={busy}>
    <span className="workspace-usage__separator" aria-hidden="true">·</span>
    {reading.kind === "idle"
      ? <ActionButton purpose="assist" className="workspace-usage__inspect" aria-label={t.inspectLabel} title={detail} onClick={() => void inspect()}>{t.inspect}</ActionButton>
      : <>
        <span className="workspace-usage__value" role="status" title={detail}>{busy ? t.busy : reading.kind === "ready" ? formatSize(reading.usage.bytes) : reading.kind === "unavailable" ? t.unavailable : t.failed}</span>
        <IconButton purpose="assist" label={reading.kind === "failed" ? t.retry : t.refresh} disabled={busy} onClick={() => void inspect()}><RefreshIcon size={14} aria-hidden="true" /></IconButton>
      </>}
  </span>;
}
