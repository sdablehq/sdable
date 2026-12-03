import { inspectCurrentScenarios } from "./spec-scenarios.ts";
import { loadCatalog } from "./catalog/repository.ts";
import { projectScenarios, resolveTestSet } from "./scenarios/catalog.ts";

import type { TestDefinition, CoverageBinding } from './catalog/types.ts';

export function coverageForDefinitions(definitions: readonly Pick<TestDefinition, 'id' | 'coverage'>[], definitionIds: readonly string[]) {
  const byId = new Map(definitions.map(definition => [definition.id, definition]));
  const bindings = new Map<string, CoverageBinding>();
  for (const id of definitionIds) {
    const definition = byId.get(id);
    if (!definition) throw new Error(`Unknown frozen Definition: ${id}`);
    for (const binding of definition.coverage ?? []) {
      const key = JSON.stringify(Object.fromEntries(Object.entries(binding).sort(([a], [b]) => a.localeCompare(b))));
      bindings.set(key, binding);
    }
  }
  return [...bindings.values()];
}

export function buildCoverageMatrix(testDefinitions: readonly TestDefinition[], root = process.cwd()) {
  const { catalog } = loadCatalog(root);
  const current = inspectCurrentScenarios(root);
  const selectedCatalog = { ...catalog, definitions: [...testDefinitions] };
  const rows = projectScenarios(selectedCatalog, current).rows.filter(row => row.current);
  const membership = new Map(catalog.testSets.map(set => [set.id,
    new Set(resolveTestSet(selectedCatalog, current, set.id).scenarioIds)]));
  return Object.freeze(rows.map(row => Object.freeze({
    capability: row.capability,
    requirement: row.requirement,
    scenario: row.scenario,
    plans: Object.freeze([...membership].filter(([, ids]) => ids.has(row.id)).map(([id]) => id)),
    definitions: Object.freeze(row.definitionIds),
  })));
}

export function renderCoverageMatrix(matrix: ReturnType<typeof buildCoverageMatrix>) {
  return [
    "Capability | Requirement | Scenario | Plans | Test Definitions",
    "--- | --- | --- | --- | ---",
    ...matrix.map((item) => [
      item.capability,
      item.requirement,
      item.scenario,
      item.plans.join(", "),
      item.definitions.join(", "),
    ].map(escapeCell).join(" | ")),
  ].join("\n");
}

function escapeCell(value: unknown) {
  return String(value).replaceAll("|", "\\|").replaceAll("\n", " ");
}
