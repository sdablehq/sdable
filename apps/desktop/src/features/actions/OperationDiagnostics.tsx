import { useEffect, useId, useMemo, useState } from "react";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { invoke } from "../../lib/desktopInvoke";
import { copyText } from "../../lib/clipboard";
import { pageLoss } from "../../lib/operationTrace";
import styles from "./OperationDiagnostics.module.scss";

type Fault = { code: number; id: string | null; causes: number; handling: Fault[]; omitted: number };
type Row = {
  run: string; trace: string; span: string; operation: string; stage: string; source: string;
  outcome: string; at: number; durationUs: number; fault?: Fault; dropped?: number;
  unattributedUs?: number; expectedWait: boolean;
  link?: string; page?: string; count?: number; request?: number; channel?: string;
};
type Stat = { name: string; count: number; failures: number; meanUs: number; maxUs: number; p50Us: number; p90Us: number };
type Report = {
  rows: Row[]; enabled: boolean; run: string; build: string; bytes: number; limit: number;
  invalid: number; unreadable: string[]; files: number; missing: boolean; readAt: number;
  dropped: number; degraded: boolean;
  summary: { first: number | null; last: number | null; observations: number; failures: number;
    slow: number; unconfirmed: number; errorIds: number; warnings: number; interrupted: number; top: Stat[] };
};
type Scope = { history: boolean; minutes: number };
type Snapshot = { scope: Scope; report: Report };

const date = (value: number) => new Date(value).toLocaleString();
const ms = (us: number) => (us / 1000).toFixed(us < 10000 ? 2 : 1) + " ms";
const failure = (r: Row) => !!r.fault || r.outcome === "failed";
const warning = (r: Row) => !!r.dropped || ["delayed", "unknown", "refused", "unconfirmed"].includes(r.outcome);
const labels: Record<string, string> = {
  request: "请求进入", dispatch: "等待调度", execute: "命令执行", "worker.wait": "等待工作线程",
  "worker.execute": "工作线程执行", reply: "Host 回复 · 累计", received: "页面收到 · 累计",
  observed: "已观察", returned: "已返回", failed: "失败", interrupted: "中断", unknown: "未知",
  unconfirmed: "未确认", refused: "未执行", rejected: "收到拒绝", delayed: "延迟", delay: "页面调度",
  response: "协议响应", sending: "准备发送", queue: "写入等待", lease: "持有写锁", ready: "页面加载",
};

function index(rows: Row[]) {
  const groups = new Map<string, Row[]>();
  const errors = new Map<string, { count: number; latest: Row }>();
  const observations = new Map<string, number>();
  for (const r of rows) {
    const key = r.run + "/" + r.trace;
    const group = groups.get(key);
    if (group) group.push(r);
    else groups.set(key, [r]);
    if (r.fault?.id) observations.set(r.fault.id, (observations.get(r.fault.id) ?? 0) + 1);
    if (failure(r)) {
      const cause = [r.operation, r.stage, r.fault?.code ?? r.outcome].join(" · ");
      errors.set(cause, { count: (errors.get(cause)?.count ?? 0) + 1, latest: r });
    }
  }
  return {
    groups: Array.from(groups.values()).sort((a, b) => (b.at(-1)?.at ?? 0) - (a.at(-1)?.at ?? 0)),
    errors: Array.from(errors).sort((a, b) => b[1].count - a[1].count).slice(0, 10),
    observations,
  };
}

function copyBundle({ report, scope }: Snapshot, zh: boolean) {
  const encoder = new TextEncoder();
  const header = JSON.stringify({
    id: crypto.randomUUID(), collectedAt: new Date(report.readAt).toISOString(), scope,
    readerBuild: report.build, platform: navigator.platform, source: "operations.ndjson + .1 / recent",
    invalid: report.invalid, dropped: report.dropped, unreadable: report.unreadable,
    missing: report.missing, degraded: report.degraded, available: report.rows.length,
    guide: zh ? "按运行与追踪号核对请求、执行、回复。缺失阶段保持未知。" :
      "Match request, execution and reply by run and trace. Missing stages are unknown.",
  });
  let bytes = encoder.encode(header).length;
  const lines: string[] = [];
  for (let i = report.rows.length - 1; i >= 0; i--) {
    const line = JSON.stringify(report.rows[i]);
    const size = encoder.encode(line).length + 1;
    if (bytes + size > 256 * 1024) break;
    lines.push(line);
    bytes += size;
  }
  return { bytes, count: lines.length, text: [header, ...lines.reverse()].join("\n") };
}

function Copy({ text, zh }: { text: string; zh: boolean }) {
  const [state, setState] = useState<"copied" | "failed" | null>(null);
  return <>
    <ActionButton purpose="assist" onClick={() => void copyText(text).then(() => setState("copied"), () => setState("failed"))}>
      {state === "copied" ? (zh ? "已复制" : "Copied") : state === "failed" ? (zh ? "重试复制" : "Retry copy") : (zh ? "复制" : "Copy")}
    </ActionButton>
    {state === "failed" && <><span role="status">{zh ? "复制失败，可手动选择" : "Copy failed. Select the text manually."}</span><textarea readOnly value={text} /></>}
  </>;
}

function Trace({ rows, zh, counts }: { rows: Row[]; zh: boolean; counts: Map<string, number> }) {
  const root = rows.find(r => r.stage === "request");
  const end = rows.find(r => r.stage === "reply");
  const first = root ?? rows[0];
  if (!first) return null;
  const peak = rows.reduce((max, r) => Math.max(r.durationUs, max), 0);
  const outcome = end?.outcome ?? (root || first.stage === "sending" && !rows.some(r => r.stage === "response") ? "unknown" : rows.at(-1)?.outcome ?? "unknown");
  const label = (key: string) => zh ? labels[key] ?? key : key;
  return <details>
    <summary className={styles.trace}>
      <code>› {first.operation}</code><strong>{ms(end?.durationUs ?? peak)}</strong>
      <small>{date(first.at)} · {first.trace.slice(0, 8)}</small>
      <span className={rows.some(failure) ? styles.warning : undefined}>{label(outcome)}</span>
    </summary>
    <p><code>{first.trace}</code> <Copy text={first.trace} zh={zh} /></p>
    <small>{zh ? "运行" : "Run"} · {first.run}</small>
    {end && <p>{zh ? "调度和工作线程未覆盖的时间" : "Time outside dispatch and workers"} · {end.unattributedUs == null ? label("unknown") : ms(end.unattributedUs)}</p>}
    {root?.link && !rows.some(r => r.source === "page") && <p>{zh ? "页面是否收到仍未知" : "Page receipt unknown"}</p>}
    <ol className={styles.stages}>
      {rows.map(r => <li key={r.span}>
        <div className={styles.toolbar}>
          <strong>{label(r.stage)}</strong>
          <span>{ms(r.durationUs)}</span>
          <span>{label(r.outcome)}</span>
          {r.expectedWait && <small>{zh ? "含预期长等待" : "Includes expected wait"}</small>}
          <small>{r.source} · {date(r.at)}{r.operation !== first.operation && " · " + r.operation}</small>
        </div>
        {r.durationUs > 0 && <progress aria-label={r.stage} max={peak} value={r.durationUs} />}
        {r.fault && <p className={styles.warning}>
          {zh ? "主错" : "Primary"} {r.fault.code} · {r.fault.id ?? label("unknown")}
          {r.fault.id && " × " + counts.get(r.fault.id)} · {zh ? "原因" : "Causes"} {r.fault.causes} · {zh ? "处理失败" : "Handling failures"} {r.fault.handling.length}
          {r.fault.handling.map((f, i) => <span key={i}> · {f.code} {f.id ?? label("unknown")}</span>)}
        </p>}
        <details><summary>{zh ? "记录" : "Record"} · {r.span.slice(0, 8)}</summary><pre>{JSON.stringify(r, null, 2)}</pre></details>
      </li>)}
    </ol>
  </details>;
}

// Only collapse successful routine samples in the default list. Retain the
// complete trace for searches, statistics, exports and non-default filters.
const sampling = new Set(["incident_heartbeat", "read_machine_load", "read_resource_overview"]);
function routineSample(rows: Row[]) {
  const request = rows.find(r => r.stage === "request");
  return request && sampling.has(request.operation)
    && rows.some(r => r.stage === "reply" && r.outcome === "returned")
    && rows.every(r => !failure(r) && !warning(r) && r.outcome !== "interrupted" && r.durationUs < 1_000_000);
}

function Results({ snapshot, zh, initial }: { snapshot: Snapshot; zh: boolean; initial: string }) {
  const { report: r, scope } = snapshot;
  const [query, setQuery] = useState(initial);
  const [includeSamples, setIncludeSamples] = useState(false);
  const [filter, setFilter] = useState("recent");
  const [limit, setLimit] = useState(30);
  const [bundle, setBundle] = useState<ReturnType<typeof copyBundle> | null>(null);
  useEffect(() => {
    if (!bundle) return;
    const timer = setTimeout(() => setBundle(null), 15 * 60 * 1000);
    return () => clearTimeout(timer);
  }, [bundle]);
  const { groups, errors, observations } = useMemo(() => index(r.rows), [r.rows]);
  const samples = useMemo(() => new Set(groups.filter(routineSample)), [groups]);
  const recent = filter === "recent" && !query.trim();
  const visible = useMemo(() => {
    const term = query.trim().toLowerCase();
    const selected = groups.filter(rows =>
      (!recent || includeSamples || !samples.has(rows)) &&
      (!term || rows.some(row => JSON.stringify(row).toLowerCase().includes(term))) &&
      (filter === "failed" ? rows.some(failure) : filter === "warnings" ? rows.some(warning) : true));
    if (filter === "slow") {
      const max = (rows: Row[]) => rows.reduce((n, row) => row.expectedWait || row.outcome === "interrupted" ? n : Math.max(n, row.durationUs), 0);
      return selected.filter(rows => max(rows) > 0).sort((a, b) => max(b) - max(a));
    }
    return selected;
  }, [groups, query, filter, recent, includeSamples, samples]);
  const s = r.summary;
  const lag = [...r.rows].reverse().find(row => row.stage === "delay" && r.readAt - row.at < 300000);
  return <>
    <p><small>{scope.history ? (zh ? "历史运行" : "Past runs") : (zh ? "本次运行" : "Current run")} · {date(r.readAt)} · {r.files} {zh ? "个文件" : "files"} · {r.bytes} B</small></p>
    {!r.enabled && <p role="status">{zh ? "本机追踪已停用" : "Local tracing disabled"}</p>}
    {(r.degraded || r.dropped > 0 || r.missing || r.invalid > 0 || r.unreadable.length > 0 || pageLoss() > 0) &&
      <p className={styles.warning} role="status">
        {r.missing && (zh ? "未找到当前文件。" : "Active file missing. ")}
        {r.degraded && (zh ? "写入受阻。" : "Writer unavailable. ")}
        {zh ? "坏行" : "Invalid lines"} {r.invalid} · {zh ? "本轮写入缺口" : "Run write gaps"} {r.dropped} · {zh ? "页面未确认" : "Unconfirmed page records"} {pageLoss()} {r.unreadable.join(", ")}
      </p>}
    {lag && <p role="status">{zh ? "最近页面调度延迟" : "Recent page delay"} · {ms(lag.durationUs)}</p>}
    <div className={styles.summary}>
      {[[zh ? "观察" : "Records", s.observations], [zh ? "失败" : "Failures", s.failures],
        [zh ? "错误编号" : "Primary IDs", s.errorIds], [zh ? "警告" : "Warnings", s.warnings],
        [zh ? "未确认" : "Unconfirmed", s.unconfirmed], [zh ? "中断" : "Interrupted", s.interrupted], [zh ? "≥ 1 秒" : "≥ 1 s", s.slow]].map(([name, count]) =>
          <div key={name}><small>{name}</small><strong>{count}</strong></div>)}
    </div>
    <details><summary>{zh ? "阶段统计与常见失败" : "Stage statistics and common failures"}</summary>
      <small>{s.first != null && date(s.first)} — {s.last != null && date(s.last)}</small>
      <div className={styles.table}><table><thead><tr><th>{zh ? "阶段" : "Stage"}</th><th>{zh ? "次数" : "Count"}</th><th>{zh ? "失败" : "Failed"}</th><th>{zh ? "平均" : "Mean"}</th><th>P50</th><th>P90</th><th>Max</th></tr></thead>
        <tbody>{s.top.map(v => <tr key={v.name}><td>{v.name}</td><td>{v.count}</td><td>{v.failures}</td><td>{ms(v.meanUs)}</td><td>{ms(v.p50Us)}</td><td>{ms(v.p90Us)}</td><td>{ms(v.maxUs)}</td></tr>)}</tbody>
      </table></div>
      {errors.map(([name, value]) => <p key={name}>{name} × {value.count} · {date(value.latest.at)} <code>{value.latest.trace}</code></p>)}
    </details>
    <details><summary>{zh ? "本地材料与离线读取" : "Local material and offline reading"}</summary>
      <p>{zh ? "按所选运行范围与时间取最新记录，最多 256 KiB。仅本机预览，15 分钟后释放。" : "Newest records in this scope and time window, up to 256 KiB. The local preview expires after 15 minutes."}</p>
      <div className={styles.toolbar}>
        <ActionButton purpose="assist" onClick={() => setBundle(bundle ? null : copyBundle(snapshot, zh))}>
          {bundle ? (zh ? "丢弃预览" : "Discard preview") : (zh ? "生成预览" : "Create preview")}
        </ActionButton>
        {bundle && <><span>{bundle.count} {zh ? "条" : "records"} · {bundle.bytes} B</span><Copy text={bundle.text} zh={zh} /></>}
      </div>
      {bundle && <textarea rows={7} readOnly value={bundle.text} aria-label={zh ? "诊断预览" : "Diagnostics preview"} />}
      <p><small>{r.build} · {r.limit} B × 2</small></p>
      <p>{zh ? "从日志目录读取副本，末两项为分钟数和条目上限。" : "Read a copy from the log folder. Last arguments are minutes and result limit."}</p>
      <code>sdable-desktop --diagnostics-summary operations.ndjson 30 25</code>
    </details>
    <p><small>{zh ? "阶段可能重叠。回复只说明调用已返回，业务结果以原操作为准。" : "Stages may overlap. A reply describes the call. Check the original operation for its business result."}</small></p>
    <div className={styles.toolbar}>
      <input type="search" aria-label={zh ? "查找记录" : "Find records"} placeholder={zh ? "搜索操作、追踪号或错误编号" : "Operation, trace or error ID"} value={query} onChange={e => setQuery(e.target.value)} />
      <select aria-label={zh ? "排序与筛选" : "Sort and filter"} value={filter} onChange={e => setFilter(e.target.value)}>
        <option value="recent">{zh ? "最近" : "Recent"}</option><option value="slow">{zh ? "最慢" : "Slowest"}</option>
        <option value="failed">{zh ? "失败" : "Failures"}</option><option value="warnings">{zh ? "警告" : "Warnings"}</option>
      </select>
    </div>
    {recent && samples.size > 0 && <label className={styles.samples}>
      <input type="checkbox" checked={includeSamples} onChange={e => setIncludeSamples(e.target.checked)} />
      {zh ? `显示常规采样与心跳（${samples.size}）` : `Include routine samples and heartbeats (${samples.size})`}
    </label>}
    {!visible.length && <p>{zh ? "所选范围内没有匹配的记录" : "No matching records in this scope"}</p>}
    {visible.slice(0, limit).map(rows => <Trace key={rows[0]?.span} rows={rows} zh={zh} counts={observations} />)}
    {visible.length > limit && <ActionButton purpose="assist" onClick={() => setLimit(limit + 30)}>{zh ? "显示更多" : "Show more"}</ActionButton>}
  </>;
}

function Reader({ locale, initial, close }: { locale: Locale; initial: string; close: () => void }) {
  const zh = locale === "zh-CN";
  const id = useId();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [partial, setPartial] = useState<Snapshot | null>(null);
  const [scope, setScope] = useState<Scope>({ history: false, minutes: 30 });
  const [refresh, setRefresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    let active = true;
    setBusy(true);
    setPartial(null);
    void invoke<Report>("read_operation_trace", { ...scope }).then(report => {
      if (!active) return;
      setError(null);
      const next = { report, scope };
      if (report.unreadable.length || report.invalid || report.missing) {
        // Do not unmount the previous result (including its preview) on I/O loss.
        setSnapshot(previous => previous ?? next);
        setPartial(next);
      } else {
        setSnapshot(next);
      }
    }).catch(reason => { if (active) setError(reason); }).finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [scope, refresh]);
  return <Dialog onClose={close} labelledBy={id}>
    <section className={"confirmation-card " + styles.panel}>
      <DialogCloseButton label={zh ? "关闭" : "Close"} onClick={close} />
      <h2 id={id}>{zh ? "运行诊断" : "Run diagnostics"}</h2>
      <div className={styles.toolbar}>
        <select aria-label={zh ? "运行来源" : "Run scope"} value={scope.history ? "history" : "current"} onChange={e => setScope({ ...scope, history: e.target.value === "history" })}>
          <option value="current">{zh ? "本次运行" : "Current run"}</option>
          <option value="history">{zh ? "历史运行" : "Past runs"}</option>
        </select>
        <select aria-label={zh ? "时间范围" : "Time window"} value={scope.minutes} onChange={e => setScope({ ...scope, minutes: Number(e.target.value) })}>
          <option value="30">{zh ? "近 30 分钟" : "Last 30 min"}</option><option value="120">{zh ? "近 2 小时" : "Last 2 h"}</option><option value="0">{zh ? "全部留存" : "All retained"}</option>
        </select>
        <ActionButton purpose="assist" busy={busy} onClick={() => setRefresh(n => n + 1)}>{zh ? "刷新" : "Refresh"}</ActionButton>
        <ActionButton purpose="assist" onClick={() => void invoke("reveal_operation_trace").catch(setError)}>{zh ? "打开日志目录" : "Open log folder"}</ActionButton>
      </div>
      <div className={styles.scroll}>
        {error != null && <ErrorProjection locale={locale} error={error} compact />}
        {busy && <p role="status">{zh ? "正在读取…" : "Reading…"}</p>}
        {partial && snapshot && partial !== snapshot && <div className={styles.warning} role="status">
          <p>{zh ? "读取不完整，保留上次结果和原范围。" : "Incomplete read. Keeping the previous results and scope."}
            {" "}{partial.report.unreadable.join(", ")}
            {partial.report.missing && (zh ? " 当前文件缺失" : " Active file missing")}
            {partial.report.invalid > 0 && (zh ? " 坏行 " : " Invalid lines ") + partial.report.invalid}
          </p>
          {partial.report.rows.length > 0 &&
            <ActionButton purpose="assist" onClick={() => { setSnapshot(partial); setPartial(null); }}>
              {zh ? "改看本次可读记录" : "Show available records instead"}
            </ActionButton>}
        </div>}
        {snapshot && <Results key={snapshot.report.readAt} snapshot={snapshot} initial={initial} zh={zh} />}
      </div>
    </section>
  </Dialog>;
}

export function OperationDiagnostics({ locale, errorId }: { locale: Locale; errorId?: string | null }) {
  const [open, setOpen] = useState(false);
  return <>
    <ActionButton purpose="assist" aria-label={locale === "zh-CN" ? "查看运行诊断" : "View run diagnostics"} onClick={() => setOpen(true)}>
      {errorId === undefined ? (locale === "zh-CN" ? "查看" : "View") : (locale === "zh-CN" ? "运行诊断" : "Run diagnostics")}
    </ActionButton>
    {open && <Reader locale={locale} initial={errorId ?? ""} close={() => setOpen(false)} />}
  </>;
}
