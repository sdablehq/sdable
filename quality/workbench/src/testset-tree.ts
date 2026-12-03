import { scenarioIsDeferred, scenarioTree } from "./scenario-view.ts";
import type { WorkbenchScenarioRow } from "./scenario-view.ts";
import type { TestDefinition, TestScope, TestSet } from "../../catalog/types.ts";

export const currentScenarioRows = (rows: WorkbenchScenarioRow[]) => rows.filter(row => row.current && !scenarioIsDeferred(row));
export const testSetTree = (rows: WorkbenchScenarioRow[]) => scenarioTree(currentScenarioRows(rows));

export function compactTestSetScope(scope: TestScope = {}): TestScope {
  return {
    ...(scope.specs?.length ? { specs: scope.specs } : {}),
    ...(scope.requirements?.length ? { requirements: scope.requirements } : {}),
    ...(scope.scenarioIds && (scope.scenarioIds.length > 0 || Object.hasOwn(scope, "scenarioIds")) ? { scenarioIds: scope.scenarioIds } : {}),
    ...(scope.definitionIds?.length ? { definitionIds: scope.definitionIds } : {}),
    ...(scope.engineeringDefinitionIds && (scope.engineeringDefinitionIds.length > 0 || Object.hasOwn(scope, "engineeringDefinitionIds")) ? { engineeringDefinitionIds: scope.engineeringDefinitionIds } : {}),
    ...(scope.capabilities?.length ? { capabilities: scope.capabilities } : {}),
    ...(scope.tags?.length ? { tags: scope.tags } : {}),
    ...(scope.query ? { query: scope.query } : {}),
  };
}

export function emptyTestSetScope(scope: TestScope = {}) {
  const scenarios = scope.scenarioIds ?? [];
  const engineering = scope.engineeringDefinitionIds ?? [];
  if (scenarios.length || engineering.length) return false;
  if (Object.hasOwn(scope, "scenarioIds")) return true;
  return Object.hasOwn(scope, "engineeringDefinitionIds") && !scope.query?.trim() &&
    ![scope.specs, scope.requirements, scope.definitionIds, scope.tags].some(values => values?.length);
}

export function replaceTestSet(testSets: TestSet[], draft: TestSet) {
  return [...testSets.filter(item => item.id !== draft.id), { ...draft, scope: compactTestSetScope(draft.scope) }];
}

export function branchSelection(ids: string[], selectedIds: string[]) {
  const selected = new Set(selectedIds);
  const count = ids.filter(id => selected.has(id)).length;
  return { checked: ids.length > 0 && count === ids.length, mixed: count > 0 && count < ids.length, count };
}

export function toggleBranch(selectedIds: string[], ids: string[], checked: boolean) {
  const next = new Set(selectedIds);
  for (const id of ids) if (checked) next.add(id); else next.delete(id);
  return [...next].sort();
}

export function explicitTreeScope(scenarioIds: string[], engineeringDefinitionIds: string[]) {
  return { scenarioIds: [...new Set(scenarioIds)].sort(), engineeringDefinitionIds: [...new Set(engineeringDefinitionIds)].sort() };
}

export function isEngineeringDefinition(definition: TestDefinition) {
  return !definition.coverage?.some(binding => binding.type === "openspec-scenario");
}

export function scenarioIssues(row: WorkbenchScenarioRow) {
  const issues: string[] = [];
  if (row.needsMaintenance) issues.push("待维护");
  const evidence = row.evidence?.status;
  if (evidence && ["failed", "timed-out", "cancelled", "incomplete", "environment-unavailable", "stale", "skipped", "unimplemented"].includes(evidence)) {
    const labels: Record<string, string> = { failed: "失败", "timed-out": "超时", cancelled: "已取消", incomplete: "证据不完整", "environment-unavailable": "环境不可用", stale: "旧版本结果", skipped: "未执行", unimplemented: "未实现" };
    issues.push(labels[evidence] ?? evidence);
  }
  return issues;
}

export function branchIssues(rows: WorkbenchScenarioRow[]) {
  return [...new Set(rows.flatMap(scenarioIssues))];
}
