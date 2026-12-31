import { useEffect, useState } from "react";
import { Menu } from "@base-ui/react/menu";
import { MoreHorizontalIcon } from "../../components/ui/icons";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import type { Locale } from "../../i18n/locales";
import { invoke, isDesktopShellAvailable } from "../../lib/desktop";
import { copyText } from "../../lib/clipboard";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import styles from "./CrashReports.module.scss";

type Scene = {
  id: string;
  origin: { run: string; startedMs: number; build: string; platform: string; hostPid: number };
  observedMs: number | null;
  source: string;
  status: string;
  pending: boolean;
  facts: { activityIncomplete?: boolean; durationMs?: number; operation?: string; signal?: number; code?: number | string; exception?: number };
  recent: unknown[];
};
type Snapshot = { run: string; reports: Scene[]; gaps: string[] };
const labels: Record<string, [string, string]> = {
  host: ["桌面应用", "Desktop"], webview: ["页面", "Web view"], action: ["操作", "Action"],
  foreground: ["主线程", "Main thread"], background: ["后台任务", "Background task"],
  agent: ["Agent", "Agent"], service: ["服务", "Service"], tilt: ["预览编排", "Preview supervisor"],
  protocol: ["协议进程", "Protocol process"], command: ["命令", "Command"], cleanup: ["清理进程", "Cleanup"],
  observer: ["响应监控", "Responsiveness monitor"], nonzero: ["非零退出码", "Nonzero exit code"],
  pairing: ["上次启动记录损坏，无法关联现场", "Previous launch record unreadable. Capture could not be matched."],
  native: ["原生异常", "Native fault"], abnormal: ["异常退出", "Abnormal exit"],
  unknown: ["退出原因未知", "Exit cause unknown"], unconfirmed: ["未观察到正常关闭", "No normal shutdown observed"],
  hang: ["无响应，未见恢复", "Unresponsive, no recovery observed"],
  stall: ["卡顿，未见恢复", "Stalled, no recovery observed"],
  recovered: ["卡顿后恢复", "Recovered from stall"], gap: ["观察中断", "Observation interrupted"],
  interrupted: ["卡顿期间进程结束", "Process ended during stall"],
  write: ["报告未能写入磁盘", "Reports could not be saved"],
  capture: ["原生捕获不可用", "Native capture unavailable"], history: ["历史无法读取", "History unreadable"],
  retention: ["旧文件清理失败", "Old file cleanup failed"], mainLoop: ["主线程观察中断", "Main thread observation interrupted"],
};

function read(dismiss?: string) {
  return invoke<Snapshot>("incident_reports", { dismiss });
}

export function IncidentObserver({ locale }: { locale: Locale }) {
  const [pending, setPending] = useState<Scene | null>(null);
  useEffect(() => {
    let active = true;
    const id = crypto.randomUUID();
    const beat = () => {
      void invoke("incident_heartbeat", { document: id, visible: active && !document.hidden }, { reportFailure: false })
        .catch(() => undefined);
    };
    beat();
    const timer = window.setInterval(() => { if (!document.hidden) beat(); }, 2000);
    document.addEventListener("visibilitychange", beat);
    void read().then(snapshot => {
      const report = snapshot.reports.find(item => item.pending);
      if (active && report) setPending(report);
    }).catch(() => undefined);
    return () => {
      active = false;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", beat);
      beat();
    };
  }, []);
  return pending && <Reports locale={locale} initial={pending} onClose={() => setPending(null)} />;
}

export function CrashReports({ locale, placement = "settings" }: { locale: Locale; placement?: "settings" | "library" }) {
  const [open, setOpen] = useState(false);
  const popup = usePopupContainer();
  if (!isDesktopShellAvailable()) return null;
  const label = locale === "zh-CN" ? "异常报告" : "Incident reports";
  const more = locale === "zh-CN" ? "更多选项" : "More options";
  return <>
    {placement === "library" ? (
      <Menu.Root modal={false}>
        <Menu.Trigger className={styles.more} aria-label={more} title={more}>
          <MoreHorizontalIcon size={18} aria-hidden="true" />
        </Menu.Trigger>
        <Menu.Portal {...popup}>
          <Menu.Positioner className={styles.positioner} align="end" sideOffset={4}>
            <Menu.Popup className={styles.menu}>
              <Menu.Item onClick={() => setOpen(true)}>{label}</Menu.Item>
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    ) : <ActionButton purpose="assist" aria-label={locale === "zh-CN" ? "查看异常报告" : "View incident reports"}
      onClick={() => setOpen(true)}>{locale === "zh-CN" ? "查看" : "View"}</ActionButton>}
    {open && <Reports locale={locale} onClose={() => setOpen(false)} />}
  </>;
}

function Reports({ locale, initial, onClose }: { locale: Locale; initial?: Scene; onClose: () => void }) {
  const zh = locale === "zh-CN";
  const label = (key: string) => labels[key]?.[zh ? 0 : 1] ?? key;
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [id, setId] = useState(initial?.id);
  const [error, setError] = useState<unknown>();
  const [loading, setLoading] = useState(true);
  const [notes, setNotes] = useState("");
  const [copied, setCopied] = useState(false);
  const [copying, setCopying] = useState(false);
  const report = snapshot ? snapshot.reports.find(item => item.id === id) : initial;
  const title = zh ? "本地异常报告" : "Local incident reports";
  const copyLabel = zh ? "复制报告" : "Copy report";
  const time = (entry: Scene) => entry.observedMs == null
    ? (zh ? "时间未知" : "Time unknown")
    : new Date(entry.observedMs).toLocaleString(locale);
  useEffect(() => {
    let active = true;
    void read(initial?.id).then(value => {
      if (!active) return;
      setSnapshot(value);
      setId(initial?.id ?? value.reports[0]?.id);
    }).catch(reason => { if (active) setError(reason); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [initial]);
  async function copy() {
    setCopying(true);
    setCopied(false);
    try {
      const text = await invoke<string>("incident_reports", { copy: id ?? "", notes });
      await copyText(text, { locale, title: copyLabel });
      setCopied(true);
    } catch (reason) { setError(reason); }
    finally { setCopying(false); }
  }
  return <Dialog onClose={onClose} labelledBy="incident-title">
    <div className={`confirmation-card diagnostics-card ${styles.card}`}>
      <DialogCloseButton label={zh ? "关闭" : "Close"} onClick={onClose} />
      <h2 id="incident-title">{title}</h2>
      <DialogBody>
        <div className={styles.body}>
          {loading && <p role="status">{zh ? "正在读取…" : "Loading…"}</p>}
          {error != null && <ErrorProjection error={error} locale={locale} compact />}
          {snapshot?.gaps.map(gap => <p role="status" key={gap}>{label(gap)}</p>)}
          {snapshot && snapshot.reports.length > 1 && <label>{zh ? "选择记录" : "Incident"}
            <select aria-label={zh ? "选择现场" : "Select incident"} value={id} disabled={copying}
            onChange={event => { setId(event.target.value); setNotes(""); setCopied(false); }}>
            {snapshot.reports.map(entry => <option key={entry.id} value={entry.id}>{time(entry)} · {label(entry.source)} · {label(entry.status)}</option>)}
            </select>
          </label>}
          {report ? <>
            {(!snapshot || snapshot.reports.length === 1) && <strong>{label(report.source)} · {label(report.status)} · {time(report)}</strong>}
            <div className={styles.metadata}>
              {snapshot && <span>{report.origin.run === snapshot.run ? (zh ? "本次启动" : "Current launch") : (zh ? "历史记录" : "Earlier launch")}</span>}
              {report.facts.activityIncomplete && <span>{zh ? "近期活动记录不完整" : "Recent activity is incomplete"}</span>}
              {report.facts.operation && <code>{report.facts.operation}</code>}
              {report.facts.durationMs != null && <span>{report.facts.durationMs} ms</span>}
              {report.facts.exception != null && <span>Mach {report.facts.exception}</span>}
              {report.facts.signal != null && <span>{zh ? "信号" : "Signal"} {report.facts.signal}</span>}
              {report.facts.code != null && <span>{zh ? "代码" : "Code"} {report.facts.code}</span>}
            </div>
            <details><summary>{zh ? "现场和近期活动" : "Details and recent activity"}</summary>
              <p>{zh ? "资源变化和附近的退出记录仅供排查，无法单独确定原因。" : "Resource changes and nearby exits alone do not establish the cause."}</p>
              <pre>{JSON.stringify(report, null, 2)}</pre>
            </details>
          </> : snapshot && <p>{zh ? "没有捕获到对应现场。仍可复制你的说明。" : "No matching incident was captured. You can still copy your notes."}</p>}
          <label>{zh ? "补充说明（可选）" : "Notes (optional)"}
            <textarea rows={3} maxLength={500} disabled={copying} value={notes} onChange={event => { setNotes(event.target.value); setCopied(false); }} />
          </label>
          <p>{zh ? "报告仅保存在本机。含路径或疑似凭据的说明会整段隐藏。分享前请检查敏感信息。" : "Reports stay on this device. Notes with paths or possible credentials are hidden in full. Check for sensitive details before sharing."}</p>
        </div>
      </DialogBody>
      <footer className={styles.footer}><ActionButton purpose="assist" busy={copying} disabled={loading} onClick={() => void copy()}>{copied ? (zh ? "已复制" : "Copied") : copyLabel}</ActionButton></footer>
    </div>
  </Dialog>;
}
