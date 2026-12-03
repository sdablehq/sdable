import { digest, normalizeScenarioText, scenarioAddress, scenarioId } from "../spec-scenarios.ts";

import type { Catalog, TestDefinition, ScenarioBasis, ScenarioBinding, TestScope } from "../catalog/types.ts";
import type { ScenarioRecord } from "../spec-scenarios.ts";
import type { ScenarioRow, ScenarioCounts } from "./types.ts";
import { isRecord } from "../contracts/value.ts";
import { isDeferredDefinition, isDeferredServicePreview } from "../deferred/service-preview.ts";


function snapshotEntries(basis: ScenarioBasis = {}) {
  const entries = [];
  for (const [capability, requirements] of Object.entries(basis)) {
    for (const [requirement, value] of Object.entries(requirements)) {
      for (const [scenario, scenarioText] of Object.entries(value.scenarios)) {
        const address = scenarioAddress(capability, requirement, scenario);
        entries.push({
          id: scenarioId(address), address, capability, requirement, scenario,
          requirementText: normalizeScenarioText(value.text),
          scenarioText: normalizeScenarioText(scenarioText),
        });
      }
    }
  }
  return entries;
}

export function snapshotCurrentScenarios(current: readonly ScenarioRecord[]) {
  const basis: ScenarioBasis = {};
  for (const item of current) {
    const requirements = basis[item.capability] ??= {};
    const requirement = requirements[item.requirement] ??= { text: item.requirementText, scenarios: {} };
    if (requirement.text !== item.requirementText) throw new Error(`Inconsistent Requirement text: ${item.capability}/${item.requirement}`);
    if (Object.hasOwn(requirement.scenarios, item.scenario)) throw new Error(`Duplicate Scenario: ${item.address}`);
    requirement.scenarios[item.scenario] = item.scenarioText;
  }
  return basis;
}

function bindingAddress(binding: ScenarioBinding) {
  return scenarioAddress(binding.capability, binding.requirement, binding.scenario);
}

const definitionIsExecutable = (definition: TestDefinition | undefined) => definition?.implementation === "implemented" && definition.steps.length > 0;

function counts(rows: readonly ScenarioRow[]): ScenarioCounts {
  const active = rows.filter(row => !isDeferredServicePreview(row));
  return {
    total: rows.length,
    withTests: rows.filter(row => row.hasTests).length,
    executable: rows.filter(row => row.executable).length,
    needsMaintenance: rows.filter(row => row.needsMaintenance).length,
    complete: active.filter(row => !row.needsMaintenance).length,
    missingTests: active.filter(row => row.current && !row.executable).length,
    byStatus: { added: rows.filter(row => row.changeStatus === 'added').length, modified: rows.filter(row => row.changeStatus === 'modified').length, removed: rows.filter(row => row.changeStatus === 'removed').length, unchanged: rows.filter(row => row.changeStatus === 'unchanged').length },
  };
}

export function projectScenarios(catalog: Catalog, current: readonly ScenarioRecord[]) {
  const previous = new Map(snapshotEntries(catalog.scenarioBasis).map(item => [item.address, item]));
  const latest = new Map(current.map(item => [item.address, item]));
  const definitions = new Map(catalog.definitions.map(item => [item.id, item]));
  const bindings = new Map<string, Set<string>>();
  for (const definition of catalog.definitions) {
    for (const binding of definition.coverage) {
      if (binding.type !== "openspec-scenario") continue;
      const address = bindingAddress(binding);
      const ids = bindings.get(address) ?? new Set();
      ids.add(definition.id);
      bindings.set(address, ids);
    }
  }
  const addresses = new Set([...previous.keys(), ...latest.keys(), ...bindings.keys()]);
  const rows: ScenarioRow[] = [...addresses].sort().map(address => {
    const now = latest.get(address);
    const before = previous.get(address);
    const [capability = "", requirement = "", scenario = ""] = address.split("\u0000");
    const definitionIds = [...(bindings.get(address) ?? [])].sort();
    const changeStatus = !now ? "removed" : !before ? "added" :
      now.requirementText !== before.requirementText || now.scenarioText !== before.scenarioText ? "modified" : "unchanged";
    const deferred = isDeferredServicePreview({ capability, requirement, scenario });
    const executable = !deferred && definitionIds.length > 0 && definitionIds.every(id => definitionIsExecutable(definitions.get(id)));
    const needsMaintenance = !deferred && (changeStatus !== "unchanged" || !executable);
    const tags = new Set<string>([changeStatus]);
    if (deferred) tags.add("deferred");
    for (const id of definitionIds) for (const zone of definitions.get(id)?.zones ?? []) tags.add(zone);
    return {
      id: scenarioId(address), address, capability, requirement, scenario,
      current: now ? { requirementText: now.requirementText, scenarioText: now.scenarioText } : null,
      before: before ? { requirementText: before.requirementText, scenarioText: before.scenarioText } : null,
      changeStatus, definitionIds,
      hasTests: definitionIds.length > 0,
      executable, needsMaintenance,
      tags: [...tags].sort(),
    };
  });

  const added = rows.filter(row => row.changeStatus === "added");
  const removed = rows.filter(row => row.changeStatus === "removed" && row.before);
  for (const row of added) {
    const signature = digest(row.current);
    const matches = removed.filter(candidate => candidate.capability === row.capability &&
      candidate.requirement === row.requirement && digest(candidate.before) === signature);
    const reverseMatches = matches.length === 1 ? added.filter(candidate =>
      candidate.capability === row.capability && candidate.requirement === row.requirement &&
      digest(candidate.current) === signature) : [];
    if (matches.length === 1 && reverseMatches.length === 1) {
      row.suggestedRenameId = matches[0]!.id;
      matches[0]!.suggestedRenameId = row.id;
    }
  }

  const specs: Record<string, ScenarioCounts> = {};
  const requirements: Record<string, ScenarioCounts> = {};
  for (const capability of new Set(rows.map(row => row.capability))) {
    const group = rows.filter(row => row.capability === capability);
    specs[capability] = counts(group);
    for (const requirement of new Set(group.map(row => row.requirement))) {
      requirements[`${capability}\u0000${requirement}`] = counts(group.filter(row => row.requirement === requirement));
    }
  }
  return { rows, summary: { ...counts(rows), specs, requirements } };
}

function selectedScope(catalog: Catalog, setIdOrScope: unknown) {
  if (typeof setIdOrScope === "string") {
    const set = catalog.testSets.find(item => item.id === setIdOrScope);
    if (!set) throw new Error(`Unknown Test Set: ${setIdOrScope}`);
    return validateScope(set.scope);
  }
  if (!setIdOrScope || typeof setIdOrScope !== "object" || Array.isArray(setIdOrScope)) throw new Error("Test Set scope must be an object");
  return validateScope(setIdOrScope);
}

function validateScope(input: unknown): TestScope {
  const scope = input as Record<string, unknown>;
  const arrays = ["specs", "requirements", "scenarioIds", "definitionIds", "engineeringDefinitionIds", "capabilities", "tags"];
  const allowed = new Set([...arrays, "query"]);
  if (Object.keys(scope).some(key => !allowed.has(key))) throw new Error("Unknown Test Set scope field");
  for (const name of arrays) {
    const items = scope[name];
    if (items === undefined) continue;
    if (!Array.isArray(items) || new Set(items.map(item => JSON.stringify(item))).size !== items.length) throw new Error(`Invalid Test Set ${name}`);
    if (name === "requirements") {
      if (items.some((item: unknown) => !isRecord(item) ||
        Object.keys(item).sort().join(",") !== "capability,requirement" ||
        ![item.capability, item.requirement].every(value => typeof value === "string" && value.length))) {
        throw new Error("Invalid Test Set requirements");
      }
    } else if (items.some(item => typeof item !== "string" || !item.length)) throw new Error(`Invalid Test Set ${name}`);
  }
  if (scope.query !== undefined && typeof scope.query !== "string") throw new Error("Invalid Test Set query");
  const validated = scope as TestScope;
  if (validated.capabilities?.some(value => !["mechanical", "native", "agent", "upgrade"].includes(value))) throw new Error("Unknown Test Set capability");
  if (validated.scenarioIds?.some(value => !/^sc-[a-f0-9]{64}$/.test(value))) throw new Error("Invalid Scenario ID");
  return validated;
}

export function resolveTestSet(catalog: Catalog, current: readonly ScenarioRecord[], setIdOrScope: unknown) {
  const scope = selectedScope(catalog, setIdOrScope);
  const { rows } = projectScenarios(catalog, current);
  const selectedIds = new Set(scope.definitionIds ?? []);
  const selectedCapabilities = new Set(scope.capabilities ?? []);
  if ([...selectedIds].some(id => !catalog.definitions.some(definition => definition.id === id))) {
    throw new Error("Test Set references unknown Test Definition");
  }
  const hasDefinitionFilter = selectedIds.size > 0 || selectedCapabilities.size > 0;
  const query = scope.query?.trim().toLocaleLowerCase();
  const byId = new Map(catalog.definitions.map(item => [item.id, item]));
  const engineeringIds = new Set(scope.engineeringDefinitionIds ?? []);
  for (const id of engineeringIds) {
    const definition = byId.get(id);
    if (!definition || definition.coverage.some(binding => binding.type === "openspec-scenario")) {
      throw new Error(`Test Set references invalid engineering Test Definition: ${id}`);
    }
  }
  const explicitScenarios = Object.hasOwn(scope, "scenarioIds");
  const onlyEngineering = Object.hasOwn(scope, "engineeringDefinitionIds") && !explicitScenarios &&
    !query && !(["specs", "requirements", "definitionIds", "tags"] as const).some(key => scope[key]?.length);
  const definitionMatchesQuery = (definition: TestDefinition | undefined) => !!definition && [definition.id, definition.title, definition.description]
    .some(value => value?.toLocaleLowerCase().includes(query ?? ""));
  const hasHierarchyFilter = explicitScenarios || (["specs", "requirements", "tags"] as const).some(key => scope[key]?.length);
  const scenarioFilters = hasHierarchyFilter || !!query || onlyEngineering;
  const matches = (row: ScenarioRow) =>
    !onlyEngineering && !isDeferredServicePreview(row) &&
    (!scope.specs?.length || scope.specs.includes(row.capability)) &&
    (!scope.requirements?.length || scope.requirements.some(item => item.capability === row.capability && item.requirement === row.requirement)) &&
    (!explicitScenarios || scope.scenarioIds?.includes(row.id)) &&
    (!scope.tags?.length || scope.tags.some(tag => row.tags.includes(tag))) &&
    (!query || [row.capability, row.requirement, row.scenario, row.current?.requirementText, row.current?.scenarioText, row.before?.requirementText, row.before?.scenarioText]
      .some(value => value?.toLocaleLowerCase().includes(query)) || row.definitionIds.some(id => definitionMatchesQuery(byId.get(id))));
  const eligible = (definition: TestDefinition | undefined): definition is TestDefinition => !!definition &&
    !isDeferredDefinition(definition.id) &&
    (!selectedIds.size || selectedIds.has(definition.id)) &&
    (!selectedCapabilities.size || definition.capabilities.some(value => selectedCapabilities.has(value)));
  const matched = rows.filter(matches);
  const selected = matched.filter(row => row.current &&
    (scenarioFilters || !hasDefinitionFilter || row.definitionIds.some(id => eligible(byId.get(id)))));
  const used = new Set(selected.flatMap(row => row.definitionIds.filter(id => eligible(byId.get(id)))));
  if (!scenarioFilters) {
    for (const definition of catalog.definitions) if (eligible(definition)) used.add(definition.id);
  } else if (query && !hasHierarchyFilter) {
    for (const definition of catalog.definitions) {
      if (eligible(definition) && definition.coverage.every(binding => binding.type !== "openspec-scenario") && definitionMatchesQuery(definition)) {
        used.add(definition.id);
      }
    }
  }
  for (const id of engineeringIds) {
    const definition = byId.get(id);
    if (eligible(definition) && (!query || definitionMatchesQuery(definition)) &&
        (!scope.tags?.length || scope.tags.some(tag => definition.zones.includes(tag)))) used.add(id);
  }
  const definitionIds = catalog.definitions.map(item => item.id).filter(id => used.has(id));
  const missingScenarioIds = selected.filter(row => {
    const ids = row.definitionIds.filter(id => eligible(byId.get(id)));
    return !ids.length || ids.some(id => !definitionIsExecutable(byId.get(id)));
  }).map(row => row.id);
  const staleScenarioIds = matched.filter(row => row.changeStatus !== "unchanged" && (
    row.current ? selected.some(item => item.id === row.id) :
      ((scope.scenarioIds ?? []).includes(row.id) || (scenarioFilters && !hasDefinitionFilter) ||
        row.definitionIds.some(id => eligible(byId.get(id))))
  )).map(row => row.id);
  const knownIds = new Set(rows.map(row => row.id));
  for (const id of scope.scenarioIds ?? []) if (!knownIds.has(id)) staleScenarioIds.push(id);
  return { definitionIds, scenarioIds: selected.map(row => row.id), missingScenarioIds, staleScenarioIds };
}

export function reviewScenarioBasis(catalog: Catalog, current: readonly ScenarioRecord[], scenarioIds: readonly string[]) {
  if (!Array.isArray(scenarioIds) || !scenarioIds.length || new Set(scenarioIds).size !== scenarioIds.length) {
    throw new Error("Select unique Scenarios for maintenance");
  }
  const { rows } = projectScenarios(catalog, current);
  const byId = new Map(rows.map(row => [row.id, row]));
  const selected = scenarioIds.map(id => {
    const row = byId.get(id);
    if (!row) throw new Error(`Unknown Scenario: ${id}`);
    if (!row.needsMaintenance) throw new Error(`Scenario needs no maintenance: ${id}`);
    return row;
  });
  const selectedSet = new Set(scenarioIds);
  for (const row of selected) {
    const oldParent = catalog.scenarioBasis[row.capability]?.[row.requirement];
    const newParent = current.find(item => item.capability === row.capability && item.requirement === row.requirement);
    if (oldParent && newParent && oldParent.text !== newParent.requirementText) {
      const siblings = rows.filter(item => item.capability === row.capability && item.requirement === row.requirement);
      const requiredScenarioIds = siblings.map(item => item.id);
      if (requiredScenarioIds.some(id => !selectedSet.has(id))) {
        throw Object.assign(new Error(`Parent Requirement change requires all Scenarios: ${row.capability}/${row.requirement}`), {
          code: "parent-requirement-selection-incomplete", statusCode: 422, requiredScenarioIds,
        });
      }
    }
  }
  const result = structuredClone(catalog);
  result.scenarioBasis ??= {};
  const currentById = new Map(current.map(item => [item.id ?? scenarioId(item.address), item]));
  for (const row of selected) {
    const now = currentById.get(row.id);
    const requirements = result.scenarioBasis[row.capability] ??= {};
    if (now) {
      const parent = requirements[row.requirement] ??= { text: now.requirementText, scenarios: {} };
      parent.text = now.requirementText;
      parent.scenarios[row.scenario] = now.scenarioText;
    } else {
      const parent = requirements[row.requirement];
      if (!parent) continue;
      delete parent.scenarios[row.scenario];
      if (Object.keys(parent.scenarios).length === 0) delete requirements[row.requirement];
      if (Object.keys(requirements).length === 0) delete result.scenarioBasis[row.capability];
    }
  }
  return result;
}
