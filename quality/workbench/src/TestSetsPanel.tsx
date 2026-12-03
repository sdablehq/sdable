import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage, isApiConflict } from "./api.ts";
import { branchIssues, branchSelection, compactTestSetScope, emptyTestSetScope, explicitTreeScope, isEngineeringDefinition, replaceTestSet, testSetTree, toggleBranch } from "./testset-tree.ts";
import type { Catalog, ExecutionCapability, TestSet } from "../../catalog/types.ts";
import type { ExecutionOptions, RunPreview } from "../../runner/types.ts";
import type { WorkbenchScenarioRow } from "./scenario-view.ts";
import type { CatalogResponse, RunOptionsResponse } from "./types.ts";
import "./testset-tree.css";

const clone = <T,>(value: T): T => structuredClone(value);
const defaultOpen = (value: boolean) => ({ defaultOpen: value });
type PreviewDiagnostic = RunPreview["diagnostics"][number];
const diagnosis = (value: PreviewDiagnostic | string) => typeof value === "string" ? value : [value.definitionId, value.scenarioId, value.message].filter(Boolean).join("：");
const capabilityNames: Record<ExecutionCapability, string> = { mechanical: "自动检查", native: "原生界面", agent: "Agent", upgrade: "升级恢复" };

interface BranchCheckboxProps { ids: string[]; selected: string[]; label: string; onChange(checked: boolean): void }
function BranchCheckbox({ ids, selected, label, onChange }: BranchCheckboxProps) {
  const ref = useRef<HTMLInputElement>(null);
  const state = branchSelection(ids, selected);
  useEffect(() => { if (ref.current) ref.current.indeterminate = state.mixed; }, [state.mixed]);
  return <input ref={ref} type="checkbox" aria-label={label} aria-checked={state.mixed ? "mixed" : state.checked}
    checked={state.checked} onClick={event => event.stopPropagation()} onChange={event => onChange(event.target.checked)} />;
}

function IssueLabel({ rows, unavailable = new Set<string>() }: { rows: WorkbenchScenarioRow[]; unavailable?: Set<string> }) {
  const issues = branchIssues(rows);
  if (rows.some(row => row.definitionIds?.some(id => unavailable.has(id)))) issues.push("执行条件缺失");
  return issues.length ? <span className="testset-tree-issues">{issues.slice(0, 3).join(" · ")}{issues.length > 3 ? " · 另 " + (issues.length - 3) + " 项" : ""}</span> : null;
}

interface NumberOptionProps { title: string; value: number | undefined; limit: { min: number; max: number } | undefined; onChange(value: number): void; unit?: string }
function NumberOption({ title, value, limit, onChange, unit }: NumberOptionProps) {
  return <label className="number-option"><span>{title}</span><span className="number-input">
    <input type="number" min={limit?.min} max={limit?.max} value={value ?? ""} onChange={event => onChange(Number(event.target.value))} />
    {unit && <small>{unit}</small>}</span></label>;
}

interface TestSetsPanelProps {
  catalog: Catalog | undefined; revision: string | undefined; rows: WorkbenchScenarioRow[];
  runOptions: RunOptionsResponse | null; onCatalogSaved(value: CatalogResponse): void;
  onRunStarted(runId: string): void; onRefresh?(): void;
}
interface LatestCatalog { current: CatalogResponse; baseRevision: string }
export function TestSetsPanel({ catalog, revision, rows, runOptions, onCatalogSaved, onRunStarted, onRefresh }: TestSetsPanelProps) {
  const preserveDraft = useRef(false);
  const [latestCatalog, setLatestCatalog] = useState<LatestCatalog | null>(null);
  const workingCatalog = latestCatalog && revision === latestCatalog.baseRevision ? latestCatalog.current.catalog : catalog;
  const workingRevision = latestCatalog && revision === latestCatalog.baseRevision ? latestCatalog.current.revision : revision;
  const testSets = workingCatalog?.testSets ?? [];
  const definitions = workingCatalog?.definitions ?? [];
  const [selectedId, setSelectedId] = useState("fast");
  const [draft, setDraft] = useState<TestSet | null>(null);
  const [options, setOptions] = useState<ExecutionOptions | null>(null);
  const [preview, setPreview] = useState<RunPreview | null>(null);
  const [previewsBySet, setPreviewsBySet] = useState<Record<string, RunPreview | null>>({});
  const [previewLoading, setPreviewLoading] = useState(false);
  const [selectedScenarioIds, setSelectedScenarioIds] = useState<string[]>([]);
  const [selectedEngineeringIds, setSelectedEngineeringIds] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [conflict, setConflict] = useState<CatalogResponse | null>(null);

  const tree = useMemo(() => testSetTree(rows), [rows]);
  const rowsById = useMemo(() => new Map(rows.map(row => [row.id, row])), [rows]);
  const definitionsById = useMemo(() => new Map(definitions.map(item => [item.id, item])), [definitions]);
  const engineering = useMemo(() => definitions.filter(isEngineeringDefinition).sort((a, b) => a.title.localeCompare(b.title)), [definitions]);
  const engineeringIds = useMemo(() => new Set(engineering.map(item => item.id)), [engineering]);
  const savedSet = testSets.find(item => item.id === draft?.id);
  const dirty = !!draft && (!savedSet || JSON.stringify({ ...draft, scope: compactTestSetScope(draft.scope) }) !==
    JSON.stringify({ ...savedSet, scope: compactTestSetScope(savedSet.scope) }));
  const availableCapabilities = runOptions?.capabilities ?? ["mechanical", "native", "agent", "upgrade"];
  const scopeKey = JSON.stringify(compactTestSetScope(draft?.scope));
  const optionsKey = JSON.stringify(options);

  useEffect(() => {
    if (preserveDraft.current) return;
    const selected = testSets.find(item => item.id === selectedId) ?? testSets[0];
    if (!selected) return;
    setSelectedId(selected.id); setDraft(clone(selected));
    setSelectedScenarioIds(selected.scope.scenarioIds ?? []);
    setSelectedEngineeringIds(selected.scope.engineeringDefinitionIds ?? []);
    setPreview(null);
  }, [catalog]);
  useEffect(() => { if (runOptions?.defaults) setOptions(clone(runOptions.defaults)); }, [runOptions]);

  useEffect(() => {
    const firstSet = testSets[0];
    if (!draft || !options || !firstSet) return;
    let active = true;
    setPreviewLoading(true);
    const timer = setTimeout(async () => {
      try {
        const value = await api<RunPreview>("/api/runs/preview", "POST", {
          selection: savedSet ? draft.id : firstSet.id, scope: compactTestSetScope(draft.scope), options,
        });
        if (!active) return;
        setPreview(value);
        setSelectedScenarioIds(value.scope?.scenarioIds ?? []);
        setSelectedEngineeringIds((value.scope?.definitionIds ?? []).filter(id => engineeringIds.has(id)));
        setError("");
      } catch (problem) { if (active) { setPreview(null); setError(errorMessage(problem)); } }
      finally { if (active) setPreviewLoading(false); }
    }, 180);
    return () => { active = false; clearTimeout(timer); };
  }, [draft?.id, scopeKey, optionsKey, workingRevision, rows, engineeringIds]);

  useEffect(() => {
    if (!workingCatalog || !runOptions?.defaults) return;
    let active = true;
    Promise.all(testSets.map(async item => {
      try { return { id: item.id, preview: await api<RunPreview>("/api/runs/preview", "POST", { selection: item.id, options: runOptions.defaults }) }; }
      catch { return { id: item.id, preview: null }; }
    })).then(entries => { if (active) setPreviewsBySet(Object.fromEntries(entries.map(entry => [entry.id, entry.preview]))); });
    return () => { active = false; };
  }, [workingCatalog, runOptions]);

  function setOption<K extends keyof Omit<ExecutionOptions, "budget">>(name: K, value: ExecutionOptions[K]) {
    setOptions(current => current ? { ...current, [name]: value } : current); setPreview(null);
  }
  function setBudget<K extends keyof ExecutionOptions["budget"]>(name: K, value: ExecutionOptions["budget"][K]) {
    setOptions(current => current ? { ...current, budget: { ...current.budget, [name]: value } } : current); setPreview(null);
  }
  function setTreeSelection(scenarios: string[], checks: string[]) {
    preserveDraft.current = true;
    setSelectedScenarioIds(scenarios); setSelectedEngineeringIds(checks);
    setDraft(current => current ? { ...current, scope: explicitTreeScope(scenarios, checks) } : current);
    setPreview(null); setError("");
  }
  function choose(id: string) {
    const selected = testSets.find(item => item.id === id);
    if (!selected) return;
    preserveDraft.current = false;
    setSelectedId(id); setDraft(clone(selected));
    setSelectedScenarioIds(selected.scope.scenarioIds ?? []);
    setSelectedEngineeringIds(selected.scope.engineeringDefinitionIds ?? []);
    setPreview(null); setConflict(null); setError("");
  }
  function createSet() {
    preserveDraft.current = true;
    const id = "set-" + Date.now().toString(36);
    setSelectedId(id); setDraft({ id, title: "新测试集", description: "", scope: { scenarioIds: [] } });
    setSelectedScenarioIds([]); setSelectedEngineeringIds([]);
    setPreview(null); setError("");
  }
  async function save(remove = false) {
    if (!draft || !workingRevision) return;
    setBusy(true); setError(""); setConflict(null);
    try {
      if (!remove && !draft.title.trim()) throw new Error("请填写测试集名称");
      if (!remove && emptyTestSetScope(draft.scope)) throw new Error("请选择场景或工程检查；清空选择不会保存为全范围");
      const next = remove ? testSets.filter(item => item.id !== draft.id) : replaceTestSet(testSets, { ...draft, title: draft.title.trim() });
      const saved = await api<CatalogResponse>("/api/testsets", "PUT", { testSets: next, revision: workingRevision });
      preserveDraft.current = false;
      setLatestCatalog(null);
      onCatalogSaved(saved);
      if (remove) setSelectedId(next[0]?.id ?? "fast");
    } catch (problem) {
      if (isApiConflict<CatalogResponse>(problem)) {
        preserveDraft.current = true;
        setLatestCatalog({ current: problem.current, baseRevision: workingRevision });
        setConflict(problem.current);
        onRefresh?.();
      } else setError(errorMessage(problem));
    }
    finally { setBusy(false); }
  }
  function requestBody(currentDraft: TestSet, currentOptions: ExecutionOptions) {
    return { selection: currentDraft.id, scope: compactTestSetScope(currentDraft.scope), options: currentOptions };
  }
  async function run() {
    if (!draft || !options) return;
    setBusy(true); setError("");
    try {
      if (!savedSet) throw new Error("请先保存新测试集");
      if (emptyTestSetScope(draft.scope)) throw new Error("请选择场景或工程检查；空选择不会执行全范围");
      const body = requestBody(draft, options);
      const checked = await api<RunPreview>("/api/runs/preview", "POST", body);
      setPreview(checked);
      if (!checked.canStart) throw new Error((checked.diagnostics ?? []).map(diagnosis).filter(Boolean).join("；") || "当前范围不能启动");
      const result = await api<{ runId: string }>("/api/runs", "POST", body);
      onRunStarted(result.runId);
    } catch (problem) { setError(errorMessage(problem)); }
    finally { setBusy(false); }
  }

  const query = search.trim().toLocaleLowerCase();
  const matches = (row: WorkbenchScenarioRow) => !query || [row.capability, row.requirement, row.scenario, ...(row.definitionIds ?? []).map(id => definitionsById.get(id)?.title ?? id)]
    .some(value => value.toLocaleLowerCase().includes(query));
  const chosenRows = selectedScenarioIds.map(id => rowsById.get(id)).filter((row): row is WorkbenchScenarioRow => row !== undefined);
  const selectedIssues = branchIssues(chosenRows);
  const unavailable = new Set((preview?.definitions ?? []).filter(item => !item.available).map(item => item.id));
  const previewIssues = (preview?.scope?.missingScenarioIds?.length ?? 0) + (preview?.scope?.staleScenarioIds?.length ?? 0) +
    (preview?.definitions?.filter(item => !item.available).length ?? 0);
  const originalIds = draft ? previewsBySet[draft.id]?.scope.definitionIds : undefined;
  const currentIds = preview?.scope?.definitionIds ?? [];
  const addedDefinitions = dirty && originalIds ? currentIds.filter(id => !originalIds.includes(id)) : [];
  const removedDefinitions = dirty && originalIds ? originalIds.filter(id => !currentIds.includes(id)) : [];

  return <section className="workspace-section" aria-labelledby="testsets-heading"><div className="section-heading"><div>
    <p className="eyebrow">范围与执行</p><h1 id="testsets-heading">测试集</h1></div>
    <div className="section-actions"><button className="small-action" type="button" onClick={onRefresh}>刷新</button><button type="button" onClick={createSet}>新建测试集</button></div></div>
    {!workingCatalog || !runOptions ? <p className="empty-state" role="status">正在读取测试集与运行选项…</p> :
      <div className="testset-layout"><aside className="testset-list" aria-label="测试集列表">{testSets.map(item => {
        const shown = item.id === selectedId ? preview : previewsBySet[item.id];
        const affected = new Set([...(shown?.scope?.missingScenarioIds ?? []), ...(shown?.scope?.staleScenarioIds ?? [])]);
        for (const id of shown?.scope?.scenarioIds ?? []) {
          const row = rowsById.get(id);
          if (row && branchIssues([row]).length) affected.add(id);
        }
        const issueCount = affected.size + (shown?.definitions?.filter(definition => !definition.available).length ?? 0);
        return <button key={item.id} className={selectedId === item.id ? "selected" : ""} type="button" onClick={() => choose(item.id)}>
          <strong>{item.title}</strong><small>{item.id}</small>{issueCount > 0 && <span className="testset-tree-issues">{issueCount} 项需关注</span>}
        </button>;
      })}</aside><div className="testset-workspace">{draft && <>
        <section className="testset-editor"><div className="subheading"><h2>范围</h2>
          <span>{selectedScenarioIds.length} 个场景 · {selectedEngineeringIds.length} 个工程检查{selectedIssues.length ? " · " + selectedIssues.length + " 类异常" : ""}</span></div>
          <div className="set-fields"><label>名称<input value={draft.title} onChange={event => { preserveDraft.current = true; setDraft(current => current ? { ...current, title: event.target.value } : current); }} /></label>
            <label>说明<input value={draft.description} onChange={event => { preserveDraft.current = true; setDraft(current => current ? { ...current, description: event.target.value } : current); }} /></label></div>
          <label className="testset-tree-search">筛选已加载场景<input type="search" value={search} onChange={event => setSearch(event.target.value)} placeholder="Spec、Requirement、Scenario、测试定义" /></label>
          <div className="testset-tree" aria-label="测试集行为范围">{tree.map(spec => {
            const specRows = spec.requirements.flatMap(requirement => requirement.scenarios);
            const visible = spec.requirements.map(requirement => ({ ...requirement, visible: requirement.scenarios.filter(matches) }))
              .filter(requirement => requirement.visible.length);
            if (!visible.length) return null;
            return <details key={spec.name + search} {...defaultOpen(Boolean(query))}><summary>
              <BranchCheckbox ids={specRows.map(row => row.id)} selected={selectedScenarioIds}
                label={"选择 Spec " + spec.name + " 的全部场景"}
                onChange={checked => setTreeSelection(toggleBranch(selectedScenarioIds, specRows.map(row => row.id), checked), selectedEngineeringIds)} />
              <strong>{spec.name}</strong><small>{branchSelection(specRows.map(row => row.id), selectedScenarioIds).count}/{specRows.length}</small>
              <IssueLabel rows={specRows.filter(row => selectedScenarioIds.includes(row.id))} unavailable={unavailable} /></summary>
              <div className="testset-tree-requirements">{visible.map(requirement => <details key={requirement.title + search} {...defaultOpen(Boolean(query))}><summary>
                <BranchCheckbox ids={requirement.scenarios.map(row => row.id)} selected={selectedScenarioIds}
                  label={"选择 Requirement " + requirement.title + " 的全部场景"}
                  onChange={checked => setTreeSelection(toggleBranch(selectedScenarioIds, requirement.scenarios.map(row => row.id), checked), selectedEngineeringIds)} />
                <strong>{requirement.title}</strong><small>{branchSelection(requirement.scenarios.map(row => row.id), selectedScenarioIds).count}/{requirement.scenarios.length}</small>
                <IssueLabel rows={requirement.scenarios.filter(row => selectedScenarioIds.includes(row.id))} unavailable={unavailable} /></summary>
                <div className="testset-tree-scenarios">{requirement.visible.map(row => <div key={row.id} className="testset-tree-scenario">
                  <label><input type="checkbox" checked={selectedScenarioIds.includes(row.id)}
                    onChange={event => setTreeSelection(toggleBranch(selectedScenarioIds, [row.id], event.target.checked), selectedEngineeringIds)} />
                    <span>{row.scenario}</span></label><IssueLabel rows={[row]} unavailable={unavailable} />
                  {row.definitionIds.length > 0 && <details><summary>{row.definitionIds.length} 个关联测试</summary><ul>
                    {row.definitionIds.map(id => <li key={id}>{definitionsById.get(id)?.title ?? id}<small> {id}</small>
                      {unavailable.has(id) && <span className="testset-tree-issues"> · 执行条件缺失</span>}</li>)}</ul></details>}
                </div>)}</div></details>)}</div></details>;
          })}
            {query && !tree.some(spec => spec.requirements.some(requirement => requirement.scenarios.some(matches))) && <p className="muted">没有匹配的已加载场景。</p>}
          </div>
          <details className="testset-tree-engineering" {...defaultOpen(Boolean(query))}><summary>工程检查 · {selectedEngineeringIds.length}/{engineering.length}
            {selectedEngineeringIds.some(id => unavailable.has(id)) && <span className="testset-tree-issues"> · 执行条件缺失</span>}</summary><div>
            {engineering.filter(item => !query || [item.id, item.title, item.description].join(" ").toLocaleLowerCase().includes(query)).map(item =>
              <label key={item.id}><input type="checkbox" checked={selectedEngineeringIds.includes(item.id)}
                onChange={event => setTreeSelection(selectedScenarioIds, toggleBranch(selectedEngineeringIds, [item.id], event.target.checked))} />
                <span>{item.title}<small> {item.id}</small>{unavailable.has(item.id) && <span className="testset-tree-issues">执行条件缺失</span>}</span></label>)}</div></details>
          {emptyTestSetScope(draft.scope) && <p className="inline-error">当前没有选择场景或工程检查。请选择范围后保存或运行。</p>}
          <div className="section-actions"><button type="button" disabled={busy || !dirty || emptyTestSetScope(draft.scope)} onClick={() => save()}>保存测试集</button>
            {!["fast", "full"].includes(draft.id) && savedSet && <button type="button" disabled={busy} onClick={() => save(true)}>删除此测试集</button>}</div>
          {conflict && <div className="inline-error" role="alert"><strong>Catalog 已更新；本地草稿仍未保存。</strong>
            <p>当前编辑：{draft.title}；最新同名测试集：{savedSet?.title ?? "已移除"}。保存将以最新 Catalog 版本为基础，仅替换当前测试集。</p>
            <button type="button" onClick={() => { preserveDraft.current = false; setDraft(savedSet ? clone(savedSet) : null); setConflict(null); setPreview(null); }}>放弃本地草稿，使用最新版本</button></div>}
        </section>
        <section className="run-options"><div className="subheading"><h2>执行选项</h2><span>仅作用于本次 Run</span></div>{options && <>
          <fieldset className="capability-options"><legend>允许的执行能力</legend>{availableCapabilities.map(value =>
            <label key={value}><input type="checkbox" checked={options.capabilities?.includes(value) ?? false}
              onChange={event => setOption("capabilities", event.target.checked ? [...(options.capabilities ?? []), value] :
                (options.capabilities ?? []).filter(item => item !== value))} />{capabilityNames[value] ?? value}</label>)}</fieldset>
          <div className="option-grid"><NumberOption title="重复次数" value={options.repeat} limit={runOptions.limits?.repeat} onChange={value => setOption("repeat", value)} />
            <label className="number-option"><span>失败策略</span><select value={options.failurePolicy} onChange={event => { const value = event.target.value; if (value === "continue" || value === "stop") setOption("failurePolicy", value); }}>
              <option value="continue">继续执行</option><option value="stop">停止后续执行</option></select></label>
            <NumberOption title="同时执行的用例组" value={options.budget?.workers} limit={runOptions.limits?.workers} onChange={value => setBudget("workers", value)} />
            <NumberOption title="CPU 并行额度" value={options.budget?.cpu} limit={runOptions.limits?.cpu} onChange={value => setBudget("cpu", value)} />
            <NumberOption title="内存" value={options.budget?.memoryMb} limit={runOptions.limits?.memoryMb} unit="MiB" onChange={value => setBudget("memoryMb", value)} />
            <NumberOption title="Agent 并发额度" value={options.budget?.providerSlots} limit={runOptions.limits?.providerSlots} onChange={value => setBudget("providerSlots", value)} />
            <NumberOption title="Agent 调用额度" value={options.budget?.providerCalls} limit={runOptions.limits?.providerCalls} onChange={value => setBudget("providerCalls", value)} />
            <NumberOption title="总时限" value={Math.round((options.budget?.timeoutMs ?? 0) / 1000)}
              limit={{ min: Math.ceil((runOptions.limits?.timeoutMs?.min ?? 1000) / 1000), max: Math.floor((runOptions.limits?.timeoutMs?.max ?? 86400000) / 1000) }}
              unit="秒" onChange={value => setBudget("timeoutMs", value * 1000)} /></div></>}
          <div className="section-actions"><button className="primary" type="button"
            disabled={busy || !options || !savedSet || emptyTestSetScope(draft.scope)} onClick={run}>开始 Run</button>
            {previewLoading && <span className="muted" role="status">正在核对实际范围…</span>}</div>
          {error && <p className="inline-error" role="alert">{error}</p>}
          {preview && <div className="run-preview" aria-live="polite"><h3>实际范围</h3>
            <p>{preview.scope?.definitionIds?.length ?? 0} 个测试定义 · {preview.scope?.scenarioIds?.length ?? 0} 个场景</p>
            {dirty && <p className="muted">当前编辑尚未保存；执行将使用此处显示的范围。</p>}
            {(addedDefinitions.length > 0 || removedDefinitions.length > 0) && <details className="testset-tree-delta"><summary>与已保存测试集相比：新增 {addedDefinitions.length} 个、移除 {removedDefinitions.length} 个实际定义</summary>
              {addedDefinitions.length > 0 && <p>新增：{addedDefinitions.map(id => definitionsById.get(id)?.title ?? id).join("、")}</p>}
              {removedDefinitions.length > 0 && <p>移除：{removedDefinitions.map(id => definitionsById.get(id)?.title ?? id).join("、")}</p>}</details>}
            {previewIssues > 0 && <p className="warning-note">{previewIssues} 项范围或执行条件需关注。</p>}
            {preview.diagnostics?.length > 0 && <ul className="diagnostics">{preview.diagnostics.map((item, index) => <li key={index}>{diagnosis(item)}</li>)}</ul>}
            {preview.definitions?.length > 0 && <details><summary>查看 {preview.definitions.length} 个实际测试定义</summary>
              <div className="preview-definitions">{preview.definitions.map(item => <div key={item.id}><strong>{item.title}</strong>
                <span>{item.available ? "条件满足" : item.reason ?? "条件缺失"}</span></div>)}</div></details>}
            {!preview.canStart && <p className="inline-error">当前范围不能启动；请检查诊断。</p>}
          </div>}
        </section>
      </>}</div></div>}
  </section>;
}
