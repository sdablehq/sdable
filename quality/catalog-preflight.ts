import { engineeringPolicies } from "./coverage.ts";
import { inspectCurrentScenarios } from "./spec-scenarios.ts";
import { projectScenarios, resolveTestSet } from "./scenarios/catalog.ts";

import type { Catalog } from "./catalog/types.ts";

export function validateCatalog({ catalog, root = process.cwd() }: { catalog: Catalog; root?: string }) {
  const definitions = new Set<string>();
  for (const definition of catalog.definitions) {
    if (definitions.has(definition.id)) throw new Error(`duplicate Test Definition: ${definition.id}`);
    definitions.add(definition.id);
    if (definition.coverage.length === 0 && definition.implementation === "implemented") {
      throw new Error(`${definition.id} has no Coverage Binding or engineering policy`);
    }
    for (const binding of definition.coverage) {
      if (binding.type === "engineering-policy" && !engineeringPolicies[binding.policy]) {
        throw new Error(`${definition.id} references unknown policy ${binding.policy}`);
      }
    }
  }
  const sets = new Set<string>();
  for (const set of catalog.testSets) {
    if (sets.has(set.id)) throw new Error(`duplicate Test Set: ${set.id}`);
    sets.add(set.id);
    for (const id of set.scope.definitionIds ?? []) {
      if (!definitions.has(id)) throw new Error(`${set.id} references unknown Test Definition ${id}`);
    }
  }
  for (const preset of ["fast", "full"]) if (!sets.has(preset)) throw new Error(`Missing Test Set: ${preset}`);

  const current = inspectCurrentScenarios(root);
  const directory = projectScenarios(catalog, current);
  for (const set of catalog.testSets) resolveTestSet(catalog, current, set.id);
  return Object.freeze({
    scenarioCount: current.length,
    definitionCount: catalog.definitions.length,
    testSetCount: catalog.testSets.length,
    needsMaintenance: directory.summary.needsMaintenance,
  });
}
