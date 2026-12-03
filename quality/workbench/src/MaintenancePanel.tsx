import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "./api.ts";
import { maintenanceRemaining, maintenanceStatusLabel } from "./maintenance-view.ts";
import type { MaintenanceDiagnostic, MaintenanceProjection } from "../../maintenance/contracts.ts";
import type { MaintenanceJob, MaintenanceListResponse, MaintenancePreview } from "./types.ts";
import type { WorkbenchScenarioRow } from "./scenario-view.ts";

const phaseNames: Partial<Record<MaintenanceProjection["phase"], string>> = { preparing: "准备材料", agent: "Agent 维护", validating: "校验结果", applying: "应用结果", cancelling: "正在取消" };
type DisplayDiagnostic = MaintenanceDiagnostic | string;

function DiagnosticList({ diagnostics, rows }: { diagnostics: DisplayDiagnostic[]; rows: WorkbenchScenarioRow[] }) {
  if (!diagnostics?.length) return null;
  return <ul className="diagnostics">{diagnostics.map((item, index) => {
    const scenarioId = typeof item === "string" ? undefined : item.scenarioId;
    const row = rows.find(row => row.id === scenarioId);
    const name = row ? `${row.capability} › ${row.requirement} › ${row.scenario}` : scenarioId ? "历史场景" : "";
    return <li key={index}>{typeof item === "string" ? item : <>{name && <small>{name}<br /></small>}{item.message}</>}</li>;
  })}</ul>;
}

interface DifferenceChange { kind?: string; path?: string; summary?: string }
type DifferenceResult = MaintenanceProjection["result"] & {
  changes?: (string | DifferenceChange)[];
  preview?: { diff?: string; changes?: (string | DifferenceChange)[] };
};
function TaskDifference({ result }: { result: DifferenceResult | null }) {
  if (!result) return null;
  const diff = result.diff ?? result.preview?.diff;
  const changes = result.changes ?? result.preview?.changes;
  if (!diff && !changes?.length) return null;
  return <details className="maintenance-diff"><summary>测试变更</summary>{typeof diff === "string" ? <pre>{diff}</pre> : Array.isArray(changes) ? <ul>{changes.map((item, index) => <li key={index}>{typeof item === "string" ? item : [item.kind, item.path, item.summary].filter(Boolean).join(" · ")}</li>)}</ul> : null}</details>;
}

interface MaintenancePanelProps {
  open: boolean; onClose(): void; preview: MaintenancePreview | null;
  onApplied(): void | Promise<void>; rows?: WorkbenchScenarioRow[];
}
export function MaintenancePanel({ open, onClose, preview, onApplied, rows = [] }: MaintenancePanelProps) {
  const [jobs, setJobs] = useState<MaintenanceJob[]>([]);
  const [jobId, setJobId] = useState<string | null>(null);
  const [job, setJob] = useState<MaintenanceProjection | null>(null);
  const [localPreview, setLocalPreview] = useState<MaintenancePreview | null>(preview);
  const [timeoutMs, setTimeoutMs] = useState(600000);
  const [model, setModel] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [cancelRequested, setCancelRequested] = useState(false);
  const observedProgress = useRef(new Map<string, string>());

  useEffect(() => { if (!open) setLocalPreview(preview); }, [open, preview]);
  const refreshPreview = useCallback(async () => {
    const value = await api<MaintenancePreview>("/api/maintenance/preview");
    setLocalPreview(value);
    return value;
  }, []);

  useEffect(() => {
    if (!open) return;
    let active = true;
    Promise.all([api<MaintenanceListResponse | MaintenanceProjection[]>("/api/maintenance"), api<MaintenancePreview>("/api/maintenance/preview")]).then(([list, current]) => {
      if (!active) return;
      setJobs(Array.isArray(list) ? list : list.tasks);
      setLocalPreview(current);
    }).catch(problem => { if (active) setError(errorMessage(problem)); });
    return () => { active = false; };
  }, [open]);

  useEffect(() => {
    if (!open || !jobId) return;
    let active = true;
    let timer: ReturnType<typeof setInterval> | undefined;
    const tick = async () => {
      try {
        const value = await api<MaintenanceProjection | { job: MaintenanceProjection }>(`/api/maintenance/${encodeURIComponent(jobId)}`);
        const next = "job" in value ? value.job : value;
        if (!active) return;
        setJob(next);
        setJobs(current => current.map(item => item.id === next.id ? next : item));
        const progress = `${next.updatedScenarioIds?.length ?? 0}:${next.result?.revision ?? ""}`;
        if (observedProgress.current.get(next.id) !== progress) {
          observedProgress.current.set(next.id, progress);
          if (next.updatedScenarioIds?.length) onApplied();
          refreshPreview().catch(problem => { if (active) setError(errorMessage(problem)); });
        }
        if (next.status !== "running" && timer) clearInterval(timer);
      } catch (problem) { if (active) setError(errorMessage(problem)); }
    };
    tick();
    timer = setInterval(tick, 2000);
    return () => { active = false; clearInterval(timer); };
  }, [open, jobId, onApplied, refreshPreview]);

  async function start() {
    if (busy) return;
    setBusy(true); setError(""); setCancelRequested(false);
    try {
      const current = await refreshPreview();
      if (!current.maintainableScenarioIds?.length) throw new Error("当前没有可自动维护的场景；请查看未解决原因");
      if (!current.revision) throw new Error("维护基线版本不可用，请刷新后重试");
      const value = await api<{ id?: string; jobId?: string }>("/api/maintenance", "POST", { expectedRevision: current.revision, timeoutMs, ...(model.trim() ? { model: model.trim() } : {}) });
      const id = value.id ?? value.jobId;
      if (!id) throw new Error("服务未返回维护任务 ID");
      setJobId(id); setJob(null);
      setJobs(currentJobs => [{ id, status: "running" }, ...currentJobs.filter(item => item.id !== id)]);
    } catch (problem) { setError(errorMessage(problem)); }
    finally { setBusy(false); }
  }

  async function cancel() {
    if (!jobId) return;
    setBusy(true); setError("");
    try {
      await api<{ id: string; requested: boolean }>(`/api/maintenance/${encodeURIComponent(jobId)}/cancel`, "POST", {});
      setCancelRequested(true);
    } catch (problem) { setError(errorMessage(problem)); }
    finally { setBusy(false); }
  }

  if (!open) return null;
  const current = localPreview ?? preview;
  const pendingCount = current?.pendingScenarioIds?.length ?? 0;
  const maintainableCount = current?.maintainableScenarioIds?.length ?? 0;
  const blocked = current?.blocked ?? [];
  return <div className="drawer-backdrop" onMouseDown={event => { if (event.target === event.currentTarget) onClose(); }}><aside className="maintenance-panel" aria-label="场景维护" aria-modal="true" role="dialog"><div className="drawer-heading"><div><p className="eyebrow">后台任务</p><h2>维护全部待维护场景</h2></div><button type="button" onClick={onClose} aria-label="关闭维护面板">×</button></div>
    <p>{pendingCount} 个待维护 · {maintainableCount} 个可自动处理。搜索与视图切换不改变范围。</p>
    {blocked.length > 0 && <section className="maintenance-blocked"><h3>未解决原因（{blocked.length}）</h3><DiagnosticList diagnostics={blocked} rows={rows} /></section>}
    <div className="maintenance-form"><label>超时（分钟）<input type="number" min="1" max="15" value={Math.round(timeoutMs / 60000)} onChange={event => setTimeoutMs(Math.min(900000, Math.max(60000, Number(event.target.value) * 60000)))} /></label><label>模型（留空使用服务默认）<input value={model} onChange={event => setModel(event.target.value)} placeholder="服务默认" /></label><button className="primary" type="button" disabled={busy || !maintainableCount} onClick={start}>开始维护</button></div>
    {error && <p className="inline-error" role="alert">{error}</p>}
    <div className="maintenance-history"><h3>维护任务</h3>{jobs.length ? jobs.map(item => <button key={item.id} type="button" className={jobId === item.id ? "selected" : ""} onClick={() => { setJobId(item.id); setCancelRequested(false); }}><strong>{item.id}</strong><span>{maintenanceStatusLabel(item)}</span></button>) : <p className="muted">尚无维护任务。</p>}</div>
    {job && <section className="maintenance-status" aria-live="polite"><div><strong>{maintenanceStatusLabel(job)}</strong>{job.status === "running" && job.phase && <span>{phaseNames[job.phase] ?? job.phase}</span>}</div>{job.status !== "completed" && job.summary && <p>{job.summary}</p>}{job.scenarioIds?.length > 0 && <p>本次冻结范围：{job.scenarioIds.length} 个场景；已更新 {job.updatedScenarioIds?.length ?? 0} 个；仍待维护 {maintenanceRemaining(job)} 个。已更新项仍需运行验证。</p>}{cancelRequested && job.status === "running" && <p>取消请求已发送，等待任务终态。</p>}{job.diagnostics?.length > 0 && <details><summary>本次未解决原因（{job.diagnostics.length}）</summary><DiagnosticList diagnostics={job.diagnostics} rows={rows} /></details>}<TaskDifference result={job.result} /><div className="section-actions">{job.status === "running" && <button type="button" disabled={busy || cancelRequested} onClick={cancel}>取消维护</button>}{(["failed", "cancelled", "timed-out", "interrupted"].includes(job.status) || (job.status === "completed" && maintenanceRemaining(job) > 0)) && <button type="button" disabled={busy || !maintainableCount} onClick={start}>使用当前基线重试剩余差集</button>}</div></section>}
  </aside></div>;
}
