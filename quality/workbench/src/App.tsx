import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "./api.ts";
import { ScenarioBrowser } from "./ScenarioBrowser.tsx";
import { MaintenancePanel } from "./MaintenancePanel.tsx";
import { TestSetsPanel } from "./TestSetsPanel.tsx";
import { ResultsPanel } from "./ResultsPanel.tsx";
import { scenarioCounts } from "./scenario-view.ts";
import type { ReportRun } from "../../reporters/types.ts";
import type { CatalogResponse, MaintenancePreview, MetaResponse, RunOptionsResponse, RunPreview, ScenarioResponse, SourceResponse } from "./types.ts";

export function App() {
  const [tab, setTab] = useState("scenarios");
  const [scenarios, setScenarios] = useState<ScenarioResponse | null>(null);
  const [catalog, setCatalog] = useState<CatalogResponse | null>(null);
  const [runOptions, setRunOptions] = useState<RunOptionsResponse | null>(null);
  const [maintenancePreview, setMaintenancePreview] = useState<MaintenancePreview | null>(null);
  const [maintenanceError, setMaintenanceError] = useState("");
  const [meta, setMeta] = useState<MetaResponse | null>(null);
  const [focusedScenarioId, setFocusedScenarioId] = useState<string | null>(null);
  const [maintenanceOpen, setMaintenanceOpen] = useState(false);
  const [runId, setRunId] = useState<string | null>(null);
  const [source, setSource] = useState<SourceResponse | null>(null);
  const [error, setError] = useState("");
  const [quickRunError, setQuickRunError] = useState("");
  const [quickRunBusy, setQuickRunBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const catalogRevision = useRef<string | null>(null);
  const requestSerial = useRef(0);
  const runningQuick = useRef(false);

  const reload = useCallback(async () => {
    const serial = ++requestSerial.current;
    setLoading(true); setError("");
    try {
      const [scenarioValue, catalogValue, optionValue, metaValue, previewValue] = await Promise.all([
        api<ScenarioResponse>("/api/scenarios"), api<CatalogResponse>("/api/catalog"), api<RunOptionsResponse>("/api/run-options"), api<MetaResponse>("/api/meta"),
        api<MaintenancePreview>("/api/maintenance/preview").catch(problem => ({ previewError: errorMessage(problem) })),
      ]);
      if (serial !== requestSerial.current) return;
      catalogRevision.current = catalogValue.revision;
      setScenarios(scenarioValue); setCatalog(catalogValue); setRunOptions(optionValue);
      setMeta(metaValue);
      setMaintenancePreview("previewError" in previewValue ? null : previewValue);
      setMaintenanceError("previewError" in previewValue ? previewValue.previewError : "");
    } catch (problem) { if (serial === requestSerial.current) setError(errorMessage(problem)); }
    finally { if (serial === requestSerial.current) setLoading(false); }
  }, []);
  useEffect(() => { reload(); }, [reload]);

  useEffect(() => {
    if (!["scenarios", "pending"].includes(tab) || loading) return;
    let active = true;
    let inFlight = false;
    const poll = async () => {
      if (!active || inFlight || document.visibilityState !== "visible") return;
      inFlight = true;
      const serial = requestSerial.current;
      try {
        const latest = await api<ScenarioResponse>("/api/scenarios");
        if (!active || serial !== requestSerial.current) return;
        if (latest.catalogRevision !== catalogRevision.current) {
          const updated = await api<CatalogResponse>("/api/catalog");
          if (!active || serial !== requestSerial.current) return;
          catalogRevision.current = updated.revision;
          setCatalog(updated);
        }
        try {
          const preview = await api<MaintenancePreview>("/api/maintenance/preview");
          if (!active || serial !== requestSerial.current) return;
          setMaintenancePreview(preview);
          setMaintenanceError("");
        } catch (problem) {
          if (!active || serial !== requestSerial.current) return;
          setMaintenancePreview(null);
          setMaintenanceError(errorMessage(problem));
        }
        setScenarios(latest);
        setError("");
      } catch (problem) { if (active && serial === requestSerial.current) setError(errorMessage(problem)); }
      finally { inFlight = false; }
    };
    const onFocus = () => { poll(); };
    const onVisibility = () => { if (document.visibilityState === "visible") poll(); };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
    const timer = setInterval(poll, 10000);
    poll();
    return () => { active = false; clearInterval(timer); window.removeEventListener("focus", onFocus); document.removeEventListener("visibilitychange", onVisibility); };
  }, [tab, loading]);

  async function viewSource(path: string) {
    try { setSource(await api<SourceResponse>(`/api/source?path=${encodeURIComponent(path)}`)); }
    catch (problem) { setError(errorMessage(problem)); }
  }
  function openRun(id: string) { setRunId(id); setTab("results"); }
  function openScenario(id: string) { setFocusedScenarioId(id); setTab("scenarios"); }

  async function quickRun(scenarioIds: string[]) {
    if (runningQuick.current) return;
    runningQuick.current = true;
    setQuickRunBusy(true); setQuickRunError("");
    try {
      if (!scenarioIds.length) throw new Error("所选节点没有当前 Scenario，不能执行");
      if (!runOptions?.defaults) throw new Error("默认执行选项尚未读取，请刷新后重试");
      const body = { selection: "full", scope: { scenarioIds }, options: runOptions.defaults };
      const preview = await api<RunPreview>("/api/runs/preview", "POST", body);
      if (!preview.canStart) throw new Error((preview.diagnostics ?? []).map(item => item.message).filter(Boolean).join("；") || "该范围当前无法执行");
      const result = await api<{ runId: string }>("/api/runs", "POST", body);
      if (!result.runId) throw new Error("服务未返回 Run ID");
      openRun(result.runId);
    } catch (problem) { setQuickRunError(errorMessage(problem)); }
    finally { runningQuick.current = false; setQuickRunBusy(false); }
  }

  async function rerun(summary: ReportRun) {
    setError("");
    try {
      const sets = catalog?.catalog?.testSets ?? [];
      if (!sets.some(item => item.id === summary.planId)) throw new Error("原测试集已移除，请在测试集页重新选择范围");
      const body = summary.scope?.selector ? { selection: summary.planId, scope: summary.scope.selector, options: summary.executionOptions } : { selection: summary.planId, definitionIds: (summary.definitions ?? []).map(item => item.id) };
      const preview = await api<RunPreview>("/api/runs/preview", "POST", body);
      if (!preview.canStart) throw new Error((preview.diagnostics ?? []).map(item => item.message).filter(Boolean).join("；") || "当前材料无法重跑");
      const result = await api<{ runId: string }>("/api/runs", "POST", body);
      openRun(result.runId);
    } catch (problem) { setError(`重跑失败：${errorMessage(problem)}`); }
  }

  const rows = scenarios?.rows ?? [];
  const pendingCount = scenarioCounts(rows).needsMaintenance;
  const tabs: [string, string][] = [["scenarios", "全部场景"], ["pending", `待维护${pendingCount ? ` ${pendingCount}` : ""}`], ["testsets", "测试集与执行"], ["results", "运行结果"]];
  return <div className="workbench"><a className="skip-link" href="#workbench-main">跳到工作台内容</a><header className="topbar"><div className="brand"><strong>Sdable 测试工作台</strong><span>仓库测试 · 本地执行</span></div><nav aria-label="工作台区域">{tabs.map(([id, title]) => <button key={id} type="button" aria-current={tab === id ? "page" : undefined} className={tab === id ? "active" : ""} onClick={() => setTab(id)}>{title}</button>)}</nav></header>
    <main id="workbench-main">
      {meta?.fixture && <p className="fixture-banner" role="status">独立临时 Git 测试副本：{meta.root}</p>}
      {error && !["scenarios", "pending"].includes(tab) && <p className="global-error" role="alert">{error}</p>}
      {["scenarios", "pending"].includes(tab) && <ScenarioBrowser rows={rows} catalog={catalog?.catalog} focusId={focusedScenarioId} pendingOnly={tab === "pending"} onMaintain={() => setMaintenanceOpen(true)} maintenancePreview={maintenancePreview} maintenanceError={maintenanceError} onQuickRun={quickRun} quickRunBusy={quickRunBusy} quickRunError={quickRunError} onOpenRun={openRun} onViewSource={viewSource} source={source} onCloseSource={() => setSource(null)} onRefresh={reload} loading={loading} error={error} />}
      {tab === "testsets" && <TestSetsPanel catalog={catalog?.catalog} revision={catalog?.revision} rows={rows} runOptions={runOptions} onCatalogSaved={value => { setCatalog(value); reload(); }} onRefresh={reload} onRunStarted={openRun} />}
      {tab === "results" && <ResultsPanel selectedRunId={runId} onSelectRun={setRunId} onRerun={rerun} onOpenScenario={openScenario} rows={rows} />}
    </main>
    <MaintenancePanel open={maintenanceOpen} onClose={() => setMaintenanceOpen(false)} preview={maintenancePreview} rows={rows} onApplied={reload} />
  </div>;
}
