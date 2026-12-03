import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { currentNodeIds, scenarioCounts, scenarioIsDeferred, scenarioTree, visibleScenarios } from "./scenario-view.ts";
import type { Catalog } from "../../catalog/types.ts";
import type { ScenarioRequirementNode, ScenarioSpecNode, WorkbenchScenarioRow } from "./scenario-view.ts";
import type { MaintenancePreview, SourceResponse } from "./types.ts";

const evidenceNames = { passed: "通过", failed: "失败", stale: "旧版本结果", unverified: "待验证", incomplete: "不完整", cancelled: "已取消", "environment-unavailable": "环境不可用", skipped: "跳过", unimplemented: "未实现", "timed-out": "超时" };
const evidenceLabel = (evidence: WorkbenchScenarioRow["evidence"]) => evidenceNames[evidence?.status as keyof typeof evidenceNames] ?? evidence?.status ?? "待验证";

function TreeHealth({ rows, allRows = rows }: { rows: WorkbenchScenarioRow[]; allRows?: WorkbenchScenarioRow[] }) {
  const visibleCount = rows.length;
  const { total, needsMaintenance, executionProblems } = scenarioCounts(allRows);
  const deferred = allRows.filter(scenarioIsDeferred).length;
  return <span className="tree-health"><span className="tree-counts">{visibleCount === total ? total : `${visibleCount}/${total}`} 场景</span>{deferred < total && <span className={`state-tag tree-readiness ${needsMaintenance ? "incomplete" : "ready"}`}>{needsMaintenance ? `待维护 ${needsMaintenance}` : "已完备"}</span>}{deferred > 0 && <span className="state-tag">首版暂缓 {deferred}</span>}{executionProblems > 0 && <span className="state-tag failed tree-anomaly">执行异常 {executionProblems}</span>}</span>;
}

function ScenarioReadiness({ row }: { row: WorkbenchScenarioRow }) {
  if (scenarioIsDeferred(row)) return <span className="state-tag">首版暂缓</span>;
  return <span className={`state-tag tree-readiness ${row.needsMaintenance ? "incomplete" : "ready"}`}>{row.needsMaintenance ? "待维护" : "已完备"}</span>;
}

function Difference({ row }: { row: WorkbenchScenarioRow }) {
  if (row.changeStatus === "unchanged") return null;
  return <section className="scenario-difference" aria-label="行为差异">
    <h3>行为差异</h3>
    <div className="difference-columns">
      <div><strong>维护基线</strong><pre>{row.before ? `${row.before.requirementText ?? ""}\n\n${row.before.scenarioText ?? ""}`.trim() : "无旧基线"}</pre></div>
      <div><strong>当前 OpenSpec</strong><pre>{row.current ? `${row.current.requirementText ?? ""}\n\n${row.current.scenarioText ?? ""}`.trim() : "当前已移除"}</pre></div>
    </div>
  </section>;
}

interface QuickRunProps { ids: string[]; busy: boolean; onQuickRun(ids: string[]): void; label: string }
function QuickRun({ ids, busy, onQuickRun, label }: QuickRunProps) {
  return <button className="quick-run" type="button" disabled={busy || !ids.length} title={ids.length ? undefined : "该范围没有当前 Scenario"} onClick={event => { event.preventDefault(); event.stopPropagation(); onQuickRun(ids); }}>{label}</button>;
}

interface ScenarioRowProps {
  row: WorkbenchScenarioRow; focused: boolean; onFocus(id: string): void;
  quickRunBusy: boolean; onQuickRun(ids: string[]): void;
}
function ScenarioRow({ row, focused, onFocus, quickRunBusy, onQuickRun }: ScenarioRowProps) {
  const executionProblem = scenarioCounts([row]).executionProblems > 0;
  return <div className={`scenario-item ${focused ? "selected" : ""}`}>
    <button type="button" className="scenario-select" onClick={() => onFocus(row.id)}><span>{row.scenario}</span><small>{row.capability} › {row.requirement} › {row.scenario}</small></button>
    <ScenarioReadiness row={row} />
    {executionProblem && <span className="state-tag failed tree-anomaly">{evidenceLabel(row.evidence)}</span>}
    <QuickRun ids={row.current && !scenarioIsDeferred(row) ? [row.id] : []} busy={quickRunBusy} onQuickRun={onQuickRun} label="执行" />
  </div>;
}

interface RequirementNodeProps {
  specName: string; requirement: ScenarioRequirementNode; allRows: WorkbenchScenarioRow[];
  expand: boolean; focusedId: string | undefined; onFocus(id: string): void;
  quickRunBusy: boolean; onQuickRun(ids: string[]): void;
}
function RequirementNode({ specName, requirement, allRows, expand, focusedId, onFocus, quickRunBusy, onQuickRun }: RequirementNodeProps) {
  const [expanded, setExpanded] = useState(expand);
  useEffect(() => { if (expand) setExpanded(true); }, [expand]);
  const visible = expanded;
  const allRequirementRows = useMemo(() => allRows.filter(row => row.capability === specName && row.requirement === requirement.title), [allRows, specName, requirement.title]);
  return <details open={visible} onToggle={event => setExpanded(event.currentTarget.open)}>
    <summary><span className="tree-title">{requirement.title}</span><TreeHealth rows={requirement.scenarios} allRows={allRequirementRows} /></summary>
    {visible && <><div className="tree-node-actions"><QuickRun ids={currentNodeIds(allRows, specName, requirement.title)} busy={quickRunBusy} onQuickRun={onQuickRun} label="执行此 Requirement" /></div>
      <div className="scenario-list">{requirement.scenarios.map(row => <ScenarioRow key={row.id} row={row} focused={focusedId === row.id} onFocus={onFocus} quickRunBusy={quickRunBusy} onQuickRun={onQuickRun} />)}</div></>}
  </details>;
}

interface SpecNodeProps {
  spec: ScenarioSpecNode; allRows: WorkbenchScenarioRow[]; expand: boolean;
  focusedId: string | undefined; onFocus(id: string): void;
  quickRunBusy: boolean; onQuickRun(ids: string[]): void;
}
function SpecNode({ spec, allRows, expand, focusedId, onFocus, quickRunBusy, onQuickRun }: SpecNodeProps) {
  const [expanded, setExpanded] = useState(expand);
  useEffect(() => { if (expand) setExpanded(true); }, [expand]);
  const visible = expanded;
  const visibleRows = spec.requirements.flatMap(requirement => requirement.scenarios);
  const allSpecRows = useMemo(() => allRows.filter(row => row.capability === spec.name), [allRows, spec.name]);
  return <details open={visible} onToggle={event => setExpanded(event.currentTarget.open)}>
    <summary><span className="tree-title">{spec.name}</span><TreeHealth rows={visibleRows} allRows={allSpecRows} /></summary>
    {visible && <><div className="tree-node-actions"><QuickRun ids={currentNodeIds(allRows, spec.name)} busy={quickRunBusy} onQuickRun={onQuickRun} label="执行此 Spec" /></div>
      <div className="requirement-list">{spec.requirements.map(requirement => <RequirementNode key={requirement.title} specName={spec.name} requirement={requirement} allRows={allRows} expand={expand} focusedId={focusedId} onFocus={onFocus} quickRunBusy={quickRunBusy} onQuickRun={onQuickRun} />)}</div></>}
  </details>;
}

interface ScenarioBrowserProps {
  rows: WorkbenchScenarioRow[]; catalog: Catalog | undefined; focusId: string | null;
  pendingOnly: boolean; onMaintain(): void; maintenancePreview: MaintenancePreview | null;
  maintenanceError: string; onQuickRun(ids: string[]): void; quickRunBusy: boolean;
  quickRunError: string; onOpenRun(id: string): void; onViewSource(path: string): void;
  source: SourceResponse | null; onCloseSource(): void; onRefresh(): void;
  loading: boolean; error: string;
}
export function ScenarioBrowser({ rows, catalog, focusId, pendingOnly, onMaintain, maintenancePreview, maintenanceError, onQuickRun, quickRunBusy, quickRunError, onOpenRun, onViewSource, source, onCloseSource, onRefresh, loading, error }: ScenarioBrowserProps) {
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [focusedId, setFocusedId] = useState<string | null>(null);
  useEffect(() => { if (focusId) { setFocusedId(focusId); setQuery(""); } }, [focusId]);
  const filtered = useMemo(() => visibleScenarios(rows, { query: deferredQuery, pendingOnly }), [rows, deferredQuery, pendingOnly]);
  const tree = useMemo(() => scenarioTree(filtered), [filtered]);
  const focused = filtered.find(row => row.id === focusedId) ?? filtered[0];
  const definitions = catalog?.definitions ?? [];
  const focusDefinitions = focused ? definitions.filter(definition => focused.definitionIds?.includes(definition.id)) : [];
  const focusedRunId = focused?.evidence?.runId;
  const maintainableCount = maintenancePreview?.maintainableScenarioIds?.length ?? 0;
  const blockedCount = maintenancePreview?.blocked?.length ?? 0;

  return <section className="workspace-section" aria-labelledby="scenarios-heading">
    <div className="section-heading scenario-heading"><div><p className="eyebrow">Current OpenSpec</p><h1 id="scenarios-heading">{pendingOnly ? "待维护" : "全部场景"}</h1></div></div>
    {error && <p className="inline-error" role="alert">场景目录读取失败：{error}</p>}
    {maintenanceError && <p className="inline-error" role="alert">维护预检失败：{maintenanceError}</p>}
    <div className="scenario-toolbar"><label className="search-field"><span className="sr-only">搜索场景</span><input type="search" value={query} onChange={event => setQuery(event.target.value)} placeholder="搜索 Spec、Requirement、Scenario、定义" /></label><button className="small-action" type="button" disabled={loading} onClick={onRefresh}>刷新</button><button type="button" disabled={!maintainableCount} onClick={onMaintain}>维护全部待维护{maintainableCount > 0 ? `（可处理 ${maintainableCount}）` : ""}</button>{!maintainableCount && blockedCount > 0 && <button className="small-action" type="button" onClick={onMaintain}>未解决原因 {blockedCount}</button>}</div>
    {quickRunError && <p className="inline-error" role="alert">快捷执行：{quickRunError}</p>}
    {loading && !rows.length ? <p className="empty-state" role="status">正在读取场景目录…</p> : <div className="catalog-layout"><div className="scenario-tree" aria-label="Spec Requirement Scenario 目录">{tree.length ? tree.map(spec => <SpecNode key={spec.name} spec={spec} allRows={rows} expand={Boolean(deferredQuery || pendingOnly)} focusedId={focused?.id} onFocus={setFocusedId} quickRunBusy={quickRunBusy} onQuickRun={onQuickRun} />) : <p className="empty-state">{pendingOnly && !deferredQuery ? "当前没有待维护场景。" : "没有符合搜索条件的场景。"}</p>}</div>
      <article className="scenario-detail" aria-label="场景详情">{focused ? <><div className="detail-heading"><p className="eyebrow">{focused.capability} › {focused.requirement} › {focused.scenario}</p><h2>{focused.scenario}</h2><ScenarioReadiness row={focused} /></div>
        <p className="evidence-summary">{scenarioIsDeferred(focused) ? "暂缓前的证据：" : "当前版本证据："}<strong>{evidenceLabel(focused.evidence)}{focused.evidence?.status === "passed" && focused.evidence.granularity === "definition" ? "（定义层）" : ""}</strong></p>
        {focusedRunId && <p className="evidence-link">结果粒度：{focused.evidence?.granularity === "definition" ? "定义" : focused.evidence?.granularity ?? "未知"} · <button type="button" onClick={() => onOpenRun(focusedRunId)}>查看 Run {focusedRunId}</button></p>}
        {focused.evidence?.reason && focused.evidence?.status !== "unverified" && <p className="muted">{focused.evidence.reason}</p>}
        <Difference row={focused} />
        {focused.changeStatus === "unchanged" && <section className="scenario-prose"><h3>当前行为</h3><pre>{focused.current ? `${focused.current.requirementText ?? ""}\n\n${focused.current.scenarioText ?? ""}`.trim() : "此场景已从 Current 移除，保留维护基线和历史关联。"}</pre></section>}
        <details className="binding-list"><summary>测试明细（{focusDefinitions.length}）</summary>{focusDefinitions.length ? focusDefinitions.map(definition => <article key={definition.id}><strong>{definition.title}</strong><small>{definition.id} · {definition.implementation === "implemented" ? "已实现" : "未实现"}</small>{definition.description && definition.description !== definition.title && <p>{definition.description}</p>}{definition.steps?.filter((step): step is typeof step & { source: string } => typeof step.source === "string").map((step, index) => <button key={`${step.source}-${index}`} type="button" onClick={() => onViewSource(step.source)}>{step.source} ↗</button>)}</article>) : <p className="muted">尚无关联测试定义。</p>}</details>
        {source && <div className="source-preview"><div><strong>{source.path}</strong><button type="button" onClick={onCloseSource}>关闭</button></div><pre>{source.text}</pre>{source.truncated && <small>仅显示前 64 KiB</small>}</div>}
        <div className="detail-actions"><QuickRun ids={currentNodeIds(rows, focused.capability, focused.requirement, focused.id)} busy={quickRunBusy} onQuickRun={onQuickRun} label="执行此 Scenario" /></div>
      </> : <p className="empty-state">选择一个场景查看行为和测试关联。</p>}</article></div>}
  </section>;
}
