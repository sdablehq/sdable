import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { api, errorMessage } from "./api.ts";
import { executionGroupStatus, projectRunTree } from "./execution-view.ts";
import { selectedRunSummary } from "./result-projection.ts";
import type { ExecutionNode as ExecutionProjection, RunRequirementNode, RunScenarioNode, RunSpecNode } from "./execution-view.ts";
import type { ReportRun } from "../../reporters/types.ts";
import type { WorkbenchScenarioRow } from "./scenario-view.ts";
import type { RunDetail, RunListEntry, RunListResponse } from "./types.ts";
import "./results-tree.css";

const names: Record<string, string> = { passed: "通过", failed: "失败", skipped: "跳过", unimplemented: "未实现", incomplete: "不完整",
  "environment-unavailable": "环境不可用", cancelled: "已取消", "timed-out": "超时", running: "运行中",
  pending: "等待结果", unverified: "活动未核实", queued: "排队", preparing: "准备中", finished: "已结束", stale: "旧版本结果" };
const label = (value: string | null | undefined) => value ? names[value] ?? value : "未知";
const capabilityNames: Record<string, string> = { mechanical: "自动检查", native: "原生界面", agent: "Agent", upgrade: "升级恢复" };
const activeStates = ["queued", "preparing", "running"];

function StateTag({ status }: { status: string }) {
  return <span className={"state-tag " + status}>{label(status)}</span>;
}

interface BranchProps { title: string; status: string; count?: string | number; children: ReactNode; className?: string }
function Branch({ title, status, count, children, className = "" }: BranchProps) {
  const [open, setOpen] = useState(false);
  return <details className={"results-tree-branch " + className} open={open} onToggle={event => setOpen(event.currentTarget.open)}>
    <summary><strong>{title}</strong>{count && <small>{count}</small>}<StateTag status={status} /></summary>
    {open && <div className="results-tree-children">{children}</div>}
  </details>;
}

function ExecutionNode({ item }: { item: ExecutionProjection }) {
  const count = item.cases.length ? item.cases.length + " 条真实用例" : "无原子用例";
  return <Branch title={item.title} status={item.status} count={count} className="results-tree-execution">
    <p className="results-tree-identity">{item.id}{item.shared ? " · 共享执行，整次 Run 只计一次" : ""}</p>
    {item.result.reason && <p className="results-tree-reason">{item.result.reason}</p>}
    {item.result.message && <p className="results-tree-reason">{item.result.message}</p>}
    {item.cases.length ? item.cases.map((leaf, index) => <div className="results-tree-case" key={leaf.caseId + ":" + index}>
      <strong>{leaf.title ?? leaf.caseId}</strong><StateTag status={leaf.status} />
      <small>{leaf.framework ?? leaf.granularity ?? "原子回执"} · 尝试 {leaf.attempt ?? 1}</small>
      {leaf.message && <p>{leaf.message}</p>}
    </div>) : <p className="muted">此定义没有原子用例回执；定义层结果不证明每个场景已独立通过。</p>}
  </Branch>;
}

function ScenarioNode({ item, onOpenScenario }: { item: RunScenarioNode; onOpenScenario: ((id: string) => void) | undefined }) {
  return <Branch title={item.scenario} status={item.status}
    count={item.definitionCount + " 个关联定义 · " + item.caseCount + " 条唯一用例"} className="results-tree-scenario">
    <p className="results-tree-identity">冻结场景 {item.id}{item.digest ? " · 摘要 " + item.digest : ""}</p>
    {item.issues.length > 0 && <p className="warning-note">{item.issues.join("；")}</p>}
    <p className="muted">下列是关联定义的执行结果，不等于逐场景独立验收。</p>
    {onOpenScenario && <button type="button" className="results-tree-current-link" onClick={() => onOpenScenario(item.id)}>打开当前场景目录（内容可能已变化）</button>}
    {item.executions.length ? item.executions.map(execution => <ExecutionNode key={execution.id} item={execution} />) :
      <p className="results-tree-reason">此冻结场景没有测试定义。</p>}
  </Branch>;
}

function RequirementNode({ item, onOpenScenario }: { item: RunRequirementNode; onOpenScenario: ((id: string) => void) | undefined }) {
  return <Branch title={item.title} status={item.status}
    count={item.scenarios.length + " 个场景 · " + item.definitionCount + " 个唯一定义 · " + item.caseCount + " 条唯一用例"}
    className="results-tree-requirement">
    {item.scenarios.map(scenario => <ScenarioNode key={scenario.id} item={scenario} onOpenScenario={onOpenScenario} />)}
  </Branch>;
}

function SpecNode({ item, onOpenScenario }: { item: RunSpecNode; onOpenScenario: ((id: string) => void) | undefined }) {
  return <Branch title={item.name} status={item.status}
    count={item.requirements.length + " 个 Requirement · " + item.definitionCount + " 个唯一定义 · " + item.caseCount + " 条唯一用例"}
    className="results-tree-spec">
    {item.requirements.map(requirement => <RequirementNode key={requirement.title} item={requirement} onOpenScenario={onOpenScenario} />)}
  </Branch>;
}

interface ResultsPanelProps {
  selectedRunId: string | null; onSelectRun(id: string | null): void;
  onRerun(summary: ReportRun): void | Promise<void>; onOpenScenario(id: string): void;
  rows: WorkbenchScenarioRow[];
}
export function ResultsPanel({ selectedRunId, onSelectRun, onRerun, onOpenScenario }: ResultsPanelProps) {
  const [runs, setRuns] = useState<RunListEntry[]>([]);
  const [run, setRun] = useState<RunDetail | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function refreshRuns() {
    try { const value = await api<RunListResponse>("/api/runs"); setRuns(value.runs); }
    catch (problem) { setError(errorMessage(problem)); }
  }
  useEffect(() => { refreshRuns(); }, []);
  useEffect(() => {
    if (!selectedRunId) return;
    let active = true;
    const tick = async () => {
      try {
        const value = await api<RunDetail>("/api/runs/" + encodeURIComponent(selectedRunId));
        if (active && value.summary?.runId === selectedRunId) { setRun(value); if (value.summary.endedAt) refreshRuns(); }
        else if (active) setError("服务返回的 Run 与当前选择不一致");
      } catch (problem) { if (active) setError(errorMessage(problem)); }
    };
    tick();
    const timer = setInterval(tick, 2000);
    return () => { active = false; clearInterval(timer); };
  }, [selectedRunId]);

  async function action(name: "cancel" | "report") {
    const activeRunId = selectedRunId;
    if (!activeRunId || !selectedRunSummary(run, activeRunId)) return;
    setBusy(true); setError("");
    try {
      const result = await api<{ url?: string }>("/api/runs/" + encodeURIComponent(activeRunId) + "/" + name, "POST", {});
      if (result.url) window.open(result.url, "_blank", "noopener");
      if (name === "cancel") setRun(current => current && selectedRunSummary(current, activeRunId) ? { ...current, cancelRequested: true } : current);
    } catch (problem) { setError(errorMessage(problem)); }
    finally { setBusy(false); }
  }

  const summary = selectedRunSummary(run, selectedRunId);
  const visibleRun = summary ? run : null;
  const tree = projectRunTree(visibleRun);
  const status = summary?.state ?? summary?.outcome;
  const unverifiedActivity = summary?.outcome === "running" && !visibleRun?.activeHere;

  return <section className="workspace-section" aria-labelledby="results-heading">
    <div className="section-heading"><div><p className="eyebrow">持久 Run</p><h1 id="results-heading">运行结果</h1></div>
      <button className="small-action" type="button" onClick={refreshRuns}>刷新</button></div>
    {error && <p className="inline-error" role="alert">{error}</p>}
    <div className="results-layout"><aside className="runs-list" aria-label="历史 Run">
      {runs.length ? runs.map(item => <button key={item.runId} type="button" className={selectedRunId === item.runId ? "selected" : ""}
        onClick={() => { onSelectRun(item.runId); setRun(null); }}>
        <strong>{item.runId}</strong><span>{item.planId ?? item.selection ?? "—"} · {item.readError ? "读取失败" : label(item.outcome ?? item.state)}</span>
      </button>) : <p className="empty-state">尚无 Run。</p>}
    </aside><article className="run-detail">{summary ? <>
      <div className="run-heading"><div><h2>{summary.runId}</h2>
        <p>{label(status)} · {summary.completed ?? 0}/{summary.total ?? "?"} 定义 · {summary.startedAt ?? "—"}</p></div>
        <div className="section-actions"><button type="button" disabled={busy || !visibleRun?.activeHere || !status || !activeStates.includes(status)} onClick={() => action("cancel")}>取消</button>
          <button type="button" disabled={busy || !summary.endedAt} onClick={() => onRerun(summary)}>用当前材料重跑</button>
          <button type="button" disabled={busy || !summary.endedAt} onClick={() => action("report")}>生成 Allure</button></div></div>
      {visibleRun?.cancelRequested && <p className="warning-note">取消请求已发送，等待持久 Run 记录终态。</p>}
      {unverifiedActivity && <p className="warning-note">记录未终结，活动状态未核实。此服务没有该 Run 的执行句柄。</p>}
      {summary.endedAt && <p>运行结论：<StateTag status={summary.outcome} /></p>}
      {tree?.status && tree.status !== summary.outcome && summary.endedAt && <p className="warning-note">子级回执与运行结论不同：关联结果包含{label(tree.status)}，请检查原始 Run 与诊断。</p>}
      {visibleRun?.reportStatus && <p className="report-status">报告：{label(visibleRun.reportStatus.status)} {visibleRun.reportStatus.url &&
        <a href={visibleRun.reportStatus.url} target="_blank" rel="noreferrer">打开只读报告 ↗</a>}{visibleRun.reportStatus.error}</p>}

      <section className="results-tree" aria-label="冻结 Run 结果层级"><div className="results-tree-heading">
        <h3>冻结范围与执行</h3><span>{tree?.definitionCount ?? 0} 个唯一定义 · {tree?.caseCount ?? 0} 条唯一用例</span>
        {tree && <StateTag status={tree.status} />}</div>
        {tree?.snapshotAvailable ? <>
          {tree.specs.map(spec => <SpecNode key={spec.name} item={spec} onOpenScenario={onOpenScenario} />)}
          {tree.engineering.length > 0 && <Branch title="工程检查" status={executionGroupStatus(tree.engineering)}
            count={tree.engineering.length + " 个定义"}>{tree.engineering.map(item => <ExecutionNode key={item.id} item={item} />)}</Branch>}
          {tree.unassociated.length > 0 && <Branch title="未归入冻结场景的定义" status={executionGroupStatus(tree.unassociated)} count={tree.unassociated.length + " 个定义"}>
            <p className="warning-note">保留真实定义结果，但冻结关联不足，不能归入某个场景。</p>
            {tree.unassociated.map(item => <ExecutionNode key={item.id} item={item} />)}</Branch>}
          {tree.unmappedScopeIds.length > 0 && <div className="warning-note">以下范围缺口没有冻结场景节点：
            {tree.unmappedScopeIds.join("、")}</div>}
          {!tree.specs.length && !tree.engineering.length && !tree.unassociated.length && <p className="muted">此 Run 没有冻结的范围成员。</p>}
        </> : <><p className="warning-note">此历史 Run 没有逐场景冻结快照，无法还原 Spec → Requirement → Scenario 关联。</p>
          <Branch title="历史测试定义" status={tree?.status ?? "incomplete"} count={(tree?.unassociated.length ?? 0) + " 个定义"}>
            {tree?.unassociated.map(item => <ExecutionNode key={item.id} item={item} />)}</Branch></>}
      </section>

      <details className="run-basis"><summary>执行依据与配置</summary><div><span>Git</span><code>{summary.revision ?? "未记录"}</code>
        <span>材料</span><code>{summary.artifactDigest ?? summary.material?.digest ?? "未记录"}</code>
        <span>测试集</span><code>{summary.planId ?? "未记录"}</code></div>
        {summary.executionOptions && <p>能力 {summary.executionOptions.capabilities?.map(value => capabilityNames[value] ?? value).join("、") ?? "—"}
          · 重复 {summary.executionOptions.repeat ?? 1} 次 · 失败后{summary.executionOptions.failurePolicy === "stop" ? "停止" : "继续"}
          · {summary.executionOptions.budget?.workers ?? "—"} 个同时执行的用例组 · CPU {summary.executionOptions.budget?.cpu ?? "—"}
          · 内存 {summary.executionOptions.budget?.memoryMb ?? "—"} MiB · Agent 调用 {summary.executionOptions.budget?.providerCalls ?? "—"} 次
          · 总时限 {Math.round((summary.executionOptions.budget?.timeoutMs ?? 0) / 1000)} 秒</p>}
        {summary.limitations?.length > 0 && <ul className="diagnostics">{summary.limitations.map((item, index) => <li key={index}>{item}</li>)}</ul>}
        {summary.timings && <div className="timings">{Object.entries(summary.timings).map(([key, value]) =>
          <span key={key}>{key}：{value ?? "—"} ms</span>)}</div>}
      </details>
      <details className="event-details"><summary>持久事件（最近 250 条）</summary><pre>{JSON.stringify(visibleRun?.events ?? [], null, 2)}</pre></details>
    </> : <p className="empty-state">选择一个 Run 查看持久化结果。</p>}</article></div>
  </section>;
}
