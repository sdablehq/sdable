import { loadCatalog, validateDefinitions } from "../catalog/repository.ts";
import { inspectCurrentScenarios, scenarioSetDigest, digest } from "../spec-scenarios.ts";
import { projectScenarios, resolveTestSet } from "../scenarios/catalog.ts";
import { normalizeExecutionOptions, definitionAvailability } from "./options.ts";
import { firstReleaseDefinition } from "../deferred/service-preview.ts";

import type { TestScope, CatalogRepository } from "../catalog/types.ts";
import type { ScopeSnapshot, RunPreview } from "./types.ts";

export interface RunSelectionInput {
  root?: string; selection?: string; scope?: unknown; definitionIds?: string[] | undefined;
  options?: unknown; workers?: number; environment?: NodeJS.ProcessEnv;
  repository?: Pick<CatalogRepository, "loadCatalog" | "validateDefinitions">;
}

const fail = (message: string, statusCode = 400) => Object.assign(new Error(message), { statusCode });
export function inspectRunSelection({ root = process.cwd(), selection = "fast", scope, definitionIds, options = {}, workers = 2, environment = process.env, repository = { loadCatalog, validateDefinitions } }: RunSelectionInput = {}) {
  const loaded = repository.loadCatalog(root);
  const { catalog } = loaded;
  const diagnostics = repository.validateDefinitions(catalog, { root });
  if (diagnostics.length) throw Object.assign(fail("Catalog 校验失败", 422), { diagnostics });
  const current = inspectCurrentScenarios(root, environment);
  if (scope !== undefined && definitionIds !== undefined) throw fail("范围查询和显式用例不能同时指定");
  if (definitionIds !== undefined && (!Array.isArray(definitionIds) || !definitionIds.length || new Set(definitionIds).size !== definitionIds.length || definitionIds.some(id => !catalog.definitions.some(d => d.id === id)))) throw fail("选择的用例不存在或重复");
  if (typeof selection !== "string" || !catalog.testSets.some(set => set.id === selection)) throw fail("测试集不存在");
  const selector = scope ?? (definitionIds ? { definitionIds } : selection);
  let resolved;
  try { resolved = resolveTestSet(catalog, current, selector); }
  catch (error) { throw Object.assign(error as Error, { statusCode: 400 }); }
  const normalized = normalizeExecutionOptions(options, workers);
  const definitions = resolved.definitionIds.map(id => firstReleaseDefinition(catalog.definitions.find(d => d.id === id)!));
  const preview = definitions.map(d => ({ id: d.id, title: d.title, capabilities: d.capabilities, ...definitionAvailability(d, normalized, root) }));
  const notices: { scenarioId?: string; definitionId?: string; message: string }[] = [
    ...resolved.missingScenarioIds.map(scenarioId => ({ scenarioId, message: "范围内场景缺少可执行测试" })),
    ...resolved.staleScenarioIds.map(scenarioId => ({ scenarioId, message: "范围内场景有改动，执行旧测试不能证明新要求" })),
    ...preview.filter(d => !d.available).map(d => ({ definitionId: d.id, message: d.reason })),
  ];
  const selectedIds = new Set(resolved.scenarioIds);
  const rows = projectScenarios(catalog, current).rows.filter(row => selectedIds.has(row.id));
  const scenarioBasis = rows.map(row => ({ id: row.id, capability: row.capability, requirement: row.requirement, scenario: row.scenario, digest: digest(row.current), definitionIds: row.definitionIds.filter(id => resolved.definitionIds.includes(id)) }));
  const snapshot: ScopeSnapshot = { ...resolved, selector: typeof selector === "string" ? catalog.testSets.find(set => set.id === selector)!.scope : selector as TestScope, scenarios: scenarioBasis };
  const verificationBasis = {
    specSetDigest: scenarioSetDigest(current),
    coverageDigest: digest(catalog.definitions.map(({ id, coverage }) => ({ id, coverage }))),
    catalogDigest: digest(catalog),
    planDigest: digest({ selection, scope: snapshot, options: normalized }),
  };
  return {
    selection, scope: resolved, definitions: preview, options: normalized, diagnostics: notices,
    canStart: definitions.length > 0,
    catalogRevision: loaded.revision, selectedDefinitions: definitions,
    snapshot, verificationBasis,
  };
}
export function runPreview(value: ReturnType<typeof inspectRunSelection>): RunPreview {
  const { catalogRevision, selectedDefinitions, snapshot, verificationBasis, ...preview } = value;
  return preview;
}
