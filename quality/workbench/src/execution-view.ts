import { projectDefinitionResult } from "./result-projection.ts";
import type { DisplayResult } from "./result-projection.ts";
import type { CaseReceipt, ScenarioSnapshot, RecordedDefinition } from "../../runner/types.ts";
import type { RunDetail } from "./types.ts";

export interface ExecutionNode {
  id: string; title: string; definition: RecordedDefinition | undefined; result: DisplayResult;
  cases: CaseReceipt[]; status: string; shared: boolean;
}
export interface RunScenarioNode extends ScenarioSnapshot {
  executions: ExecutionNode[]; issues: string[]; status: string;
  definitionCount: number; caseCount: number;
}
export interface RunRequirementNode {
  title: string; scenarios: RunScenarioNode[]; status: string;
  definitionCount: number; caseCount: number; issueCount: number;
}
export interface RunSpecNode {
  name: string; requirements: RunRequirementNode[]; status: string;
  definitionCount: number; caseCount: number; issueCount: number;
}
export type RunTree = {
  status: string; definitionCount: number; caseCount: number;
  specs: RunSpecNode[]; engineering: ExecutionNode[]; unassociated: ExecutionNode[];
} & ({ snapshotAvailable: false } | { snapshotAvailable: true; missingScenarioIds: string[]; staleScenarioIds: string[]; unmappedScopeIds: string[] });

const priority = ["failed", "timed-out", "cancelled", "incomplete", "environment-unavailable", "unimplemented", "skipped", "stale", "unverified", "running", "pending", "passed"];
const chooseStatus = (values: string[]) => priority.find(status => values.includes(status)) ?? "incomplete";
export const executionGroupStatus = (executions: ExecutionNode[]) => chooseStatus(executions.map(item => item.status));
const uniqueCases = (executions: ExecutionNode[]) => new Set(executions.flatMap(item => item.cases.map(leaf => leaf.caseId))).size;
const uniqueExecutions = (scenarios: RunScenarioNode[]) => [...new Map(scenarios.flatMap(item => item.executions).map(item => [item.id, item])).values()];

function aggregate(scenarios: RunScenarioNode[]) {
  const executions = uniqueExecutions(scenarios);
  return {
    status: chooseStatus(scenarios.map(item => item.status)),
    definitionCount: executions.length,
    caseCount: uniqueCases(executions),
    issueCount: scenarios.filter(item => item.status !== "passed").length,
  };
}

export function projectRunTree(run: RunDetail | null): RunTree | null {
  const summary = run?.summary;
  if (!summary) return null;
  const definitions = summary.definitions ?? [];
  const byId = new Map(definitions.map(item => [item.id, item]));
  const resultById = new Map((summary.results ?? []).map(item => [item.definitionId, projectDefinitionResult(item, run)]));
  const leaves = summary.caseResults ?? [];
  const scenarios = summary.scope?.scenarios;
  const references = new Map<string, number>();
  if (Array.isArray(scenarios)) for (const scenario of scenarios) for (const id of scenario.definitionIds ?? []) {
    references.set(id, (references.get(id) ?? 0) + 1);
  }
  const execution = (id: string): ExecutionNode => {
    const definition = byId.get(id);
    const result = resultById.get(id) ?? { definitionId: id, status: "incomplete", reason: "冻结 Run 中缺少测试定义结果" };
    const cases = leaves.filter(item => item.definitionId === id || item.definitionIds?.includes(id));
    return {
      id, title: definition?.title ?? id, definition, result, cases,
      status: chooseStatus([result.status, ...cases.map(item => item.status)]),
      shared: (references.get(id) ?? 0) > 1,
    };
  };
  if (!Array.isArray(scenarios)) {
    const historical = definitions.map(item => execution(item.id));
    return { snapshotAvailable: false, specs: [], engineering: [], unassociated: historical,
      status: chooseStatus([summary.outcome, ...historical.map(item => item.status)]),
      definitionCount: historical.length, caseCount: uniqueCases(historical) };
  }

  const missing = new Set(summary.scope?.missingScenarioIds ?? []);
  const stale = new Set(summary.scope?.staleScenarioIds ?? []);
  const specs = new Map<string, Map<string, RunScenarioNode[]>>();
  for (const item of scenarios) {
    const executions = (item.definitionIds ?? []).map(execution);
    const issues = [missing.has(item.id) ? "缺少可执行测试" : null, stale.has(item.id) ? "范围依据已变化" : null].filter((value): value is string => value !== null);
    const scenario = { ...item, executions, issues,
      status: chooseStatus([...(issues.length ? ["incomplete"] : []), ...executions.map(value => value.status)]),
      definitionCount: new Set(executions.map(value => value.id)).size,
      caseCount: uniqueCases(executions) };
    let requirements = specs.get(item.capability);
    if (!requirements) {
      requirements = new Map();
      specs.set(item.capability, requirements);
    }
    let requirementScenarios = requirements.get(item.requirement);
    if (!requirementScenarios) {
      requirementScenarios = [];
      requirements.set(item.requirement, requirementScenarios);
    }
    requirementScenarios.push(scenario);
  }
  const tree = [...specs].sort(([a], [b]) => a.localeCompare(b)).map(([name, requirements]) => {
    const children = [...requirements].sort(([a], [b]) => a.localeCompare(b)).map(([title, items]) => ({
      title, scenarios: items.sort((a, b) => a.scenario.localeCompare(b.scenario)), ...aggregate(items),
    }));
    const all = children.flatMap(item => item.scenarios);
    return { name, requirements: children, ...aggregate(all) };
  });
  const associated = new Set(scenarios.flatMap(item => item.definitionIds ?? []));
  const leftovers = definitions.filter(item => !associated.has(item.id)).map(item => execution(item.id));
  const engineering = leftovers.filter(item => !item.definition?.coverage?.some(binding => binding.type === "openspec-scenario"));
  const unassociated = leftovers.filter(item => !engineering.includes(item));
  const allExecutions = definitions.map(item => execution(item.id));
  const frozenIds = new Set(scenarios.map(item => item.id));
  return { snapshotAvailable: true, specs: tree, engineering, unassociated,
    status: summary.outcome,
    definitionCount: definitions.length, caseCount: uniqueCases(allExecutions),
    missingScenarioIds: [...missing], staleScenarioIds: [...stale],
    unmappedScopeIds: [...new Set([...missing, ...stale])].filter(id => !frozenIds.has(id)) };
}
