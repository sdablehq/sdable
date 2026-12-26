import { applicationStore, type UpdateConfirmation, type UpdateStatus } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";
import { StatusList, StatusListItem } from "../../components/ui/StatusList";
import { locales } from "../../i18n/locales";
import { SettingsRow } from "./SettingsGroup";
import { ErrorProjectionList } from "../../components/ui/ErrorProjectionList";
import { invoke } from "../../lib/desktop";
import { listen } from "../../lib/events";
import { toAppResponseError } from "../../lib/errors";
import { useEffect, useState } from "react";
import { automaticChecks, setAutomaticChecks, localizedNotes } from "./updatePreferences";
import { ask } from "@tauri-apps/plugin-dialog";
import { reportedOperation } from "../../lib/errorReporting";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Locale } from "../../i18n/locales";
import { startUpdateIntent, finishUpdateIntent, failUpdateIntent } from "./updateReturnIntent";

function installUpdate(confirmation: UpdateConfirmation | null): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("install_app_update", { confirmation });
}

let updateErrorLabel = "";
let consumers = 0;
let releaseUpdate: (() => void) | undefined;
function publishUpdate(patch: Partial<ReturnType<typeof applicationStore.getState>["update"]>) {
  applicationStore.setState(current => ({ update: { ...current.update, ...patch } }));
}
const reader = createProjectionRead(() => invoke<UpdateStatus>("get_app_update"),
  status => publishUpdate({ status, loaded: true, error: null }),
  reason => publishUpdate({ error: toAppResponseError(reason, updateErrorLabel) }));
function acquireUpdate() {
  consumers += 1;
  if (consumers === 1) {
    let active = true;
    let stop: (() => void) | undefined;
    const read = () => { if (active) void reader.refresh(); };
    const onVisible = () => { if (document.visibilityState === "visible") read(); };
    document.addEventListener("visibilitychange", onVisible);
    void listen("sdable-app-update", read).then(dispose => {
      if (!active) { dispose(); return; }
      stop = dispose;
      read();
    }, read);
    releaseUpdate = () => {
      active = false;
      stop?.();
      document.removeEventListener("visibilitychange", onVisible);
    };
  }
  return () => { consumers -= 1; if (!consumers) { releaseUpdate?.(); releaseUpdate = undefined; } };
}

export function AppUpdatePanel({ locale }: { locale: Locale }) {
  const zh = locale === "zh-CN";
  const [automatic, setAutomatic] = useState(automaticChecks);
  const [saveFailed, setSaveFailed] = useState(false);
  const t = locales[locale];
  const { status, error, pending, loaded, checkPending } = useApplicationStore(data => data.update);
  updateErrorLabel = zh ? "更新操作失败。" : "Update action failed.";
  const setPending = (pending: boolean) => publishUpdate({ pending });
  const setCheckPending = (checkPending: boolean) => publishUpdate({ checkPending });
  useEffect(acquireUpdate, []);
  const busy = pending || ["downloading", "stopping", "installing"].includes(status.phase);
  const checking = checkPending || status.check.phase === "checking";
  const ready = status.phase === "ready" || status.phase === "awaitingConfirmation";
  const uncertain = status.phase === "installationUncertain";
  const disabled = status.phase === "disabled";
  const downloadable = status.check.phase === "available" && status.check.version !== null
    && !uncertain && (!ready || status.check.version !== status.version);
  const check = async () => {
    if (!loaded || disabled || applicationStore.getState().update.checkPending) return;
    reader.supersede();
    setCheckPending(true);
    try {
      await invoke("check_app_update");
    } catch {  }
    finally { setCheckPending(false); void reader.refresh(); }
  };
  const run = async (operation: () => Promise<unknown>) => {
    if (!loaded || disabled || applicationStore.getState().update.pending) return;
    reader.supersede();
    setPending(true);
    try {
      await operation();
    } catch {  }
    finally { setPending(false); void reader.refresh(); }
  };
  const update = async () => {
    const intent = startUpdateIntent();
    let cancelled = false;
    try {
      if (uncertain) {
        await invoke("restart_after_uncertain_install");
      } else {
        let next = await installUpdate(null);
        for (let attempt = 0; attempt < 3 && next.phase === "awaitingConfirmation" && next.confirmation; attempt++) {
          const token = next.confirmation;
          const scope = zh
            ? `${token.projectCount} 个项目、${token.agentTurnCount} 个 Agent 回合、${token.processCount} 个进程、${token.previewCount} 个预览`
            : `${token.projectCount} projects, ${token.agentTurnCount} Agent turns, ${token.processCount} processes, ${token.previewCount} previews`;
          const confirmed = await reportedOperation(() => ask(zh ? `更新将停止当前活动范围（${scope}），保存后安装并重启。是否继续？` : `The update will stop the current work (${scope}), save state, then install and restart. Continue?`, { title: zh ? "更新 Sdable" : "Update Sdable", kind: "warning" }));
          if (!confirmed) {
            cancelled = true;
            await invoke("cancel_app_update_confirmation", { confirmation: token });
            break;
          }
          next = await installUpdate(token);
        }
      }
      finishUpdateIntent(intent);
    } catch (error) {
      if (cancelled) finishUpdateIntent(intent);
      else failUpdateIntent(intent, error);
      throw error;
    }
  };
  const labels: Record<string, string> = zh
    ? { downloading: "下载中", stopping: "停止并保存会话…", installing: "安装并重启…" }
    : { downloading: "Downloading", stopping: "Stopping and saving sessions…", installing: "Installing and restarting…" };
  const description = disabled ? (zh ? "当前构建配置已禁用 App 更新。" : "App updates are disabled by this build's configuration.") : [
    status.check.phase === "current" ? (zh ? "已是最新版本" : "Up to date")
      : status.check.version ? `${zh ? "发现新版本" : "Update available"} ${status.check.version}` : null,
    ready && status.version ? `${zh ? "已下载" : "Downloaded"} ${status.version}` : null,
  ].filter(Boolean).join(" · ") || undefined;
  const fraction = status.total ? Math.min(1, status.downloaded / status.total) : 0;
  return <div aria-live="polite">
    <SettingsRow label={zh ? "软件更新" : "Software updates"}>
      {loaded && !disabled && <>
      <ActionButton purpose="assist" disabled={checking} onClick={() => void check()}>
        {checking ? (zh ? "检查更新…" : "Checking for updates…") : (zh ? "检查更新" : "Check for updates")}
      </ActionButton>
      {(downloadable || status.phase === "downloading") && <ActionButton purpose="assist" disabled={busy || checking} onClick={() => void run(() => invoke("download_app_update"))}>
        {status.phase === "downloading" && <svg width="20" height="20" viewBox="0 0 20 20" role="progressbar" aria-label={zh ? "下载进度" : "Download progress"} aria-valuemin={0} aria-valuemax={100} aria-valuenow={status.total ? Math.round(fraction * 100) : undefined}>
          <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" opacity="0.2" strokeWidth="2" />
          <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="2" pathLength="1" strokeDasharray={`${fraction || 0.2} 1`} transform="rotate(-90 10 10)" />
        </svg>}
        {status.phase === "downloading" ? labels.downloading : (zh ? "下载更新" : "Download update")}
      </ActionButton>}
      {(ready || uncertain || ["stopping", "installing"].includes(status.phase)) && <ActionButton purpose="assist" disabled={busy} onClick={() => void run(update)}>
        {busy ? labels[status.phase] || (zh ? "处理中…" : "Working…")
          : uncertain ? (zh ? "重启并重新检测" : "Restart and check again")
            : (zh ? "更新并重启" : "Update and restart")}
      </ActionButton>}
      </>}
    </SettingsRow>
    {(disabled || status.check.phase !== "") && <StatusList variant="check" density="compact" label={zh ? "软件更新" : "Software updates"}>
      <StatusListItem title={zh ? "检查更新" : "Check for updates"}
        status={disabled ? "not-applicable" : status.check.phase === "checking" ? "running" : status.check.error ? "failed" : ["current", "available"].includes(status.check.phase) ? "success" : "pending"}
        statusLabel={disabled ? t.statusCheckNotApplicable : status.check.phase === "checking" ? t.statusCheckRunning : status.check.error ? t.statusCheckFailed : ["current", "available"].includes(status.check.phase) ? t.statusCheckPassed : t.statusCheckPending}
        detail={description ?? (status.check.phase === "checking" ? t.statusCheckRunning : status.check.error ? t.statusCheckFailed : t.statusCheckPending)} />
    </StatusList>}
    {loaded && !disabled && <>
      {status.check.phase === "available" && status.check.notes && <details className="settings-supporting">
        <summary>{zh ? "更新内容" : "Release notes"}</summary>
        <p style={{whiteSpace:"pre-wrap", overflowWrap:"anywhere"}}>{localizedNotes(status.check.notes, locale)}</p>
      </details>}
      <SettingsRow label={<label htmlFor="automatic-app-checks">{zh ? "自动检查更新" : "Automatically check for updates"}</label>}
        description={saveFailed ? (zh ? "无法保存偏好设置。" : "Could not save preference.") :
          (zh ? "启动后及每隔 24 小时检查一次。下载和安装由你决定。" : "Check at startup and every 24 hours. You choose when to download and install.")}>
        <input id="automatic-app-checks" type="checkbox" checked={automatic} onChange={event => {
          const value = event.currentTarget.checked;
          const saved = setAutomaticChecks(value);
          setSaveFailed(!saved);
          if (saved) setAutomatic(value);
        }} />
      </SettingsRow>
      {(uncertain || status.error || status.check.error) && <p className="settings-supporting" style={{overflowWrap:"anywhere", userSelect:"text"}}>
        {zh ? "也可以从发布页手动安装。" : "You can also install manually from the releases page."} https://github.com/sdablehq/sdable/releases
      </p>}
    </>}
    <ErrorProjectionList errors={[error, status.error, status.check.error].filter(value => value !== null)} compact locale={locale} />
  </div>;
}
