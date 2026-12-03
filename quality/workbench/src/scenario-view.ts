import type { ScenarioRow } from "../../scenarios/types.ts";

export interface WorkbenchScenarioRow extends ScenarioRow {
  evidence?: { status: string; runId?: string; granularity?: string; reason?: string } | null;
}

export interface ScenarioRequirementNode { title: string; scenarios: WorkbenchScenarioRow[] }
export interface ScenarioSpecNode { name: string; requirements: ScenarioRequirementNode[] }

const executionProblems = new Set(["failed", "timed-out", "cancelled", "incomplete", "environment-unavailable", "skipped", "unimplemented"]);

export const scenarioIsDeferred = (row: WorkbenchScenarioRow) => row.tags?.includes("deferred") === true;

export function scenarioMatches(row: WorkbenchScenarioRow, query = "") {
  const search = query.trim().toLocaleLowerCase();
  if (!search) return true;
  return [row.capability, row.requirement, row.scenario, row.current?.requirementText,
    row.current?.scenarioText, row.before?.scenarioText, ...(row.definitionIds ?? []),
    ...(row.tags ?? [])].join(" ").toLocaleLowerCase().includes(search);
}

export function visibleScenarios(rows: WorkbenchScenarioRow[], { query = "", pendingOnly = false }: { query?: string; pendingOnly?: boolean } = {}) {
  return rows.filter(row => (!pendingOnly || row.needsMaintenance) && scenarioMatches(row, query));
}

export function scenarioCounts(rows: WorkbenchScenarioRow[]) {
  return {
    total: rows.length,
    needsMaintenance: rows.filter(row => row.needsMaintenance).length,
    executionProblems: rows.filter(row => !scenarioIsDeferred(row) && executionProblems.has(row.evidence?.status ?? "")).length,
  };
}

export function scenarioTree(rows: WorkbenchScenarioRow[]): ScenarioSpecNode[] {
  const specs = new Map<string, Map<string, WorkbenchScenarioRow[]>>();
  for (const row of rows) {
    let requirements = specs.get(row.capability);
    if (!requirements) {
      requirements = new Map();
      specs.set(row.capability, requirements);
    }
    let scenarios = requirements.get(row.requirement);
    if (!scenarios) {
      scenarios = [];
      requirements.set(row.requirement, scenarios);
    }
    scenarios.push(row);
  }
  return [...specs].sort(([a], [b]) => a.localeCompare(b)).map(([name, requirements]) => ({
    name,
    requirements: [...requirements].sort(([a], [b]) => a.localeCompare(b)).map(([title, scenarios]) => ({
      title,
      scenarios: scenarios.sort((a, b) => a.scenario.localeCompare(b.scenario)),
    })),
  }));
}

export function currentNodeIds(rows: WorkbenchScenarioRow[], capability: string, requirement?: string, scenarioId?: string) {
  return rows.filter(row => row.current && !scenarioIsDeferred(row) && row.capability === capability &&
    (requirement === undefined || row.requirement === requirement) &&
    (scenarioId === undefined || row.id === scenarioId)).map(row => row.id);
}
