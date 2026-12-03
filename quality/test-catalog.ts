import { repositoryRoot } from "./config/test-paths.ts";
import { loadCatalog } from "./catalog/repository.ts";
import { digest, inspectCurrentScenarios, scenarioSetDigest } from "./spec-scenarios.ts";
import { resolveTestSet } from "./scenarios/catalog.ts";

export function loadTestCatalog(root = repositoryRoot) {
  const { catalog } = loadCatalog(root);
  if (catalog.schemaVersion !== 1) throw new Error("Unsupported Test Catalog schema; development-period executable configurations are retired");
  const current = inspectCurrentScenarios(root);
  const testDefinitions = Object.freeze(catalog.definitions.map(definition => Object.freeze(definition)));
  const testSets = Object.freeze(catalog.testSets.map(set => Object.freeze(set)));
  const testPlans = Object.freeze(Object.fromEntries(testSets.map(set =>
    [set.id, Object.freeze(resolveTestSet(catalog, current, set.id).definitionIds)])));
  const basis = {
    specSetDigest: scenarioSetDigest(current),
    coverageDigest: digest(testDefinitions.map(({ id, coverage }) => ({ id, coverage }))),
    catalogDigest: digest(catalog),
  };
  function verificationBasisForPlan(planId: string, definitionIds: readonly string[] | null = null) {
    const set = testSets.find(item => item.id === planId);
    if (!set) throw new Error(`Unknown Test Set: ${planId}`);
    const resolved = resolveTestSet(catalog, current, planId);
    const ids = definitionIds ?? resolved.definitionIds;
    if (!Array.isArray(ids) || new Set(ids).size !== ids.length || ids.some(id => !resolved.definitionIds.includes(id))) {
      throw new Error(`Definition selection is outside Test Set: ${planId}`);
    }
    return Object.freeze({
      ...basis,
      planDigest: digest({ planId, scope: set.scope, scenarioIds: resolved.scenarioIds, definitionIds: ids }),
    });
  }
  return { testDefinitions, testSets, testPlans, verificationBasisForPlan };
}

export const { testDefinitions, testSets, testPlans, verificationBasisForPlan } = loadTestCatalog();
