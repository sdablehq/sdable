import { createHash } from 'node:crypto';
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, unlinkSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { Ajv } from 'ajv';
import { inspectCurrentScenarios, scenarioSetDigest, digest } from '../spec-scenarios.ts';
import { projectScenarios, reviewScenarioBasis } from '../scenarios/catalog.ts';
import { publishBytes, syncParent } from '@sdable/node-operations/publication';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import { buildWriterLock } from '../../tooling/build/src/writer-lock-helper.ts';

import type { BinaryLike } from "node:crypto";
import type { Catalog, CatalogRepository, TestDefinition, TestStep, ScenarioBinding } from "../catalog/types.ts";
import type { ScenarioRow } from "../scenarios/types.ts";
import type { MaintenanceSelection, MaintenanceOutput, MaintenanceSourceContext, SelectedScenario, MaintenanceUpdate, MaintenanceCandidate, MaintenanceChange, MaintenanceDiagnostic } from "./types.ts";
import { failureMessage, failureProperty } from "../contracts/value.ts";

const schema = JSON.parse(readFileSync(new URL('./output.schema.json', import.meta.url), 'utf8'));
const checkOutput = new Ajv({ allErrors: true, strict: false }).compile<MaintenanceOutput>(schema);
const hash = (bytes: BinaryLike) => createHash('sha256').update(bytes).digest('hex');
const fail = (message: string, statusCode = 422, extra: Record<string, unknown> = {}) => Object.assign(new Error(message), { statusCode, ...extra });
const bindingFor = (row: ScenarioRow): ScenarioBinding => ({ type: 'openspec-scenario', capability: row.capability, requirement: row.requirement, scenario: row.scenario });

function applicabilityIssue(row: ScenarioRow, root: string, definitions: Map<string, TestDefinition>) {
  const old = row.definitionIds.map(id => definitions.get(id)!);
  if (old.some(item => !item)) return 'Scenario 绑定的旧用例不存在';
  if (!old.length) {
    if (row.current && definitions.has(`scenario-${row.id.slice(3, 19)}`)) return '新用例 ID 已被其他定义占用';
    return null;
  }
  const missingSource = row.current && old.find(item => item.steps.some(step => !step.source));
  if (missingSource) return `既有用例缺少源码定位，不能安全替换：${missingSource.id}`;
  const exclusive = old.length === 1 && old[0]!.coverage.length === 1 &&
    old[0]!.coverage[0]!.type === 'openspec-scenario' &&
    old[0]!.capabilities.length === 1 && old[0]!.capabilities[0] === 'mechanical';
  if (!exclusive) return row.current ? 'Scenario 用例共享或承担其他责任，不能安全替换' : '旧用例还承担其他测试责任，不能自动移除';
  if (!row.current) return null;
  const prior = old[0]!;
  const step = prior.steps[0]!;
  const expectedPath = /^quality\/generated\/([a-f0-9]{64})\.vitest\.test\.mjs$/.exec(step?.source ?? '');
  if (prior.collection !== 'scenario-maintenance' || prior.layer !== 'node-contract' || prior.steps.length !== 1 ||
      step.command !== 'vitest' || step.adapter !== 'vitest' ||
      JSON.stringify(step.args) !== JSON.stringify(['--project=quality', step.source]) || !expectedPath) {
    return `既有手写或多步骤用例不能自动替换，请人工维护：${prior.id}`;
  }
  try {
    const file = path.join(root, step.source!);
    if (!lstatSync(file).isFile() || hash(readFileSync(file)) !== expectedPath[1]) {
      return `既有生成测试源不是原始不可变内容：${step.source}`;
    }
  } catch { return `既有生成测试源无法读取：${step.source}`; }
  return null;
}

function removalConflicts(rows: ScenarioRow[], catalog: Catalog) {
  const removedIds = new Set(rows.flatMap(row => row.definitionIds));
  const setForId = new Map<string, string>();
  for (const set of catalog.testSets) {
    const ids = set.scope.definitionIds;
    if (ids?.length && ids.every(id => removedIds.has(id))) {
      for (const id of ids) setForId.set(id, set.id);
    }
  }
  const issues = new Map<string, string>();
  for (const row of rows) {
    for (const id of row.definitionIds) {
      const set = setForId.get(id);
      if (set) issues.set(row.id, `移除用例会扩大测试集 ${set} 的范围；请先修改该测试集`);
    }
  }
  return issues;
}

function applicabilityDiagnostics(rows: ScenarioRow[], catalog: Catalog, root: string) {
  const definitions = new Map(catalog.definitions.map(item => [item.id, item]));
  const removed = rows.filter(row => !row.current);
  const blocked = removalConflicts(removed, catalog);
  return rows.flatMap(row => {
    const message = applicabilityIssue(row, root, definitions) ?? blocked.get(row.id);
    return message ? [{ scenarioId: row.id, message }] : [];
  });
}

export function selectMaintenance({ root, repository, scenarioIds, expectedRevision }: { root: string; repository: CatalogRepository; scenarioIds: string[]; expectedRevision: string }): MaintenanceSelection {
  if (!Array.isArray(scenarioIds) || !scenarioIds.length ||
      scenarioIds.some(id => typeof id !== 'string' || !/^sc-[a-f0-9]{64}$/.test(id)) ||
      new Set(scenarioIds).size !== scenarioIds.length) throw fail('内部维护批次包含无效或重复的 Scenario');
  if (typeof expectedRevision !== 'string' || !expectedRevision) throw fail('缺少 Catalog revision', 428);
  const loaded = repository.loadCatalog(root);
  if (loaded.revision !== expectedRevision) throw fail('Catalog 已变化，请刷新后重试', 409);
  const current = inspectCurrentScenarios(root);
  let basis;
  try { basis = reviewScenarioBasis(loaded.catalog, current, scenarioIds); }
  catch (error) { if (failureProperty(error, 'statusCode')) throw error; throw fail(failureMessage(error)); }
  const rows = projectScenarios(loaded.catalog, current).rows;
  const byId = new Map(rows.map(row => [row.id, row]));
  const selected: SelectedScenario[] = scenarioIds.map(id => {
    const row = byId.get(id)!;
    return { ...row, expectedDisposition: !row.current ? 'remove' : row.definitionIds.length ? 'replace' : 'create' };
  });
  const diagnostics = applicabilityDiagnostics(selected, loaded.catalog, root);
  if (diagnostics.length) throw fail(`当前维护单元无法自动维护：${diagnostics.map(item => item.message).join('；')}`, 422, { diagnostics });
  const definitions = new Map(loaded.catalog.definitions.map(item => [item.id, item]));
  const sourceDigests: Record<string, string> = {};
  const context = selected.flatMap(row => row.definitionIds.map(id => {
    const definition = definitions.get(id)!;
    const sources = (definition.steps ?? []).flatMap(step => {
      if (!step.source) return [];
      const file = path.join(root, step.source!);
      if (!lstatSync(file).isFile()) throw fail(`现有测试源不是普通文件：${step.source}`);
      const bytes = readFileSync(file);
      if (bytes.length > 128 * 1024) throw fail(`现有测试源过大，无法冻结：${step.source}`);
      sourceDigests[step.source] = hash(bytes);
      return [{ path: step.source, text: bytes.toString('utf8') }];
    });
    return [{ scenarioId: row.id, definition, sources }];
  }));
  if (Buffer.byteLength(JSON.stringify(context)) > 512 * 1024) throw fail('内部维护单元上下文超过 512 KiB，无法安全自动维护');
  return { ...loaded, current, currentDigest: digest(selected.map(row => ({ id: row.id, current: row.current }))), selected, context, sourceDigests, basis };
}

export function inspectMaintenancePlan({ root, repository }: { root: string; repository: CatalogRepository }) {
  const { catalog, revision } = repository.loadCatalog(root);
  const current = inspectCurrentScenarios(root);
  const specDigest = scenarioSetDigest(current);
  const pending = projectScenarios(catalog, current).rows.filter(row => row.needsMaintenance);
  const byParent = new Map<string, ScenarioRow[]>();
  for (const row of pending) {
    const key = `${row.capability}\u0000${row.requirement}`;
    if (!byParent.has(key)) byParent.set(key, []);
    byParent.get(key)!.push(row);
  }
  const units: { ids: string[]; context: MaintenanceSourceContext[][] }[] = [];
  const blocked: MaintenanceDiagnostic[] = [];
  for (const rows of byParent.values()) {
    const first = rows[0]!;
    const previousParent = catalog.scenarioBasis[first.capability]?.[first.requirement];
    const currentParent = current.find(item => item.capability === first.capability && item.requirement === first.requirement);
    const parentTextChanged = previousParent && currentParent && previousParent.text !== currentParent.requirementText;
    for (const group of parentTextChanged ? [rows] : rows.map(row => [row])) {
      const ids = group.map(row => row.id);
      try {
        const selection = selectMaintenance({ root, repository, scenarioIds: ids, expectedRevision: revision });
        units.push({ ids, context: selection.context });
      } catch (error) {
        if (failureProperty(error, 'statusCode') === 409) throw error;
        const reasons = new Map(((failureProperty(error, 'diagnostics') as MaintenanceDiagnostic[] | undefined) ?? []).map(item => [item.scenarioId, item.message]));
        for (const row of group) blocked.push({ scenarioId: row.id, message: reasons.get(row.id) ?? (parentTextChanged ? `父 Requirement 必须完整维护：${failureMessage(error)}` : failureMessage(error)) });
      }
    }
  }
  if (repository.loadCatalog(root).revision !== revision || scenarioSetDigest(inspectCurrentScenarios(root)) !== specDigest) {
    throw fail('预览期间 Catalog 或 OpenSpec 已变化，请刷新后重试', 409);
  }
  const plannedIds = new Set(units.flatMap(unit => unit.ids));
  const conflicts = removalConflicts(pending.filter(row => !row.current && plannedIds.has(row.id)), catalog);
  const eligible = units.filter(unit => {
    const reason = unit.ids.map(id => conflicts.get(id)).find(message => message !== undefined);
    if (!reason) return true;
    for (const id of unit.ids) blocked.push({ scenarioId: id, message: conflicts.get(id) ?? `父 Requirement 必须完整维护：${reason}` });
    return false;
  });
  const batches: string[][] = [];
  let batch: string[] = [];
  let batchContext: MaintenanceSourceContext[][] = [];
  for (const unit of eligible) {
    if (batch.length && (batch.length + unit.ids.length > 20 || Buffer.byteLength(JSON.stringify([...batchContext, ...unit.context])) > 512 * 1024)) {
      batches.push(batch); batch = []; batchContext = [];
    }
    batch.push(...unit.ids);
    batchContext.push(...unit.context);
    if (batch.length >= 20) { batches.push(batch); batch = []; batchContext = []; }
  }
  if (batch.length) batches.push(batch);
  return {
    revision, specDigest, batches,
    pendingScenarioIds: pending.map(row => row.id),
    maintainableScenarioIds: eligible.flatMap(unit => unit.ids),
    blocked,
  };
}

function sourceFrom(update: MaintenanceUpdate, directory: string, index: number, root: string) {
  const source = update.testSource.endsWith('\n') ? update.testSource : `${update.testSource}\n`;
  if (Buffer.byteLength(source) < 100 || Buffer.byteLength(source) > 64 * 1024 || source.includes('\0') || source.includes(root)) throw fail(`生成测试源码大小或内容无效：${update.scenarioId}`);
  if (!/from\s*[\x27\x22]vitest[\x27\x22]/.test(source) || !/from\s*[\x27\x22]node:assert\/strict[\x27\x22]/.test(source) ||
      !/\btest\s*\(/.test(source) || !/\bassert\.[A-Za-z]+\s*\(/.test(source) ||
      /\b(?:test|it|describe)\.(?:skip|todo|only)\s*\(/.test(source) ||
      /\bassert\.(?:strictEqual|equal|deepStrictEqual)\s*\(\s*([^,\n]+)\s*,\s*\1\s*\)/.test(source) ||
      /\bassert\.(?:ok|strictEqual|equal)\s*\(\s*(?:true|1|[\x27\x22][^\x27\x22]*[\x27\x22]\s*,\s*[\x27\x22][^\x27\x22]*[\x27\x22])/.test(source)) {
    throw fail(`生成测试缺少可执行断言或含跳过/占位：${update.scenarioId}`);
  }
  const imports = [...source.matchAll(/^\s*import\s+[^;\n]+?\s+from\s+[\x27\x22]([^\x27\x22]+)[\x27\x22]/gm)].map(match => match[1]!);
  const relativeImports = imports.filter(value => value.startsWith('.'));
  if (!relativeImports.length || /\b(?:import\s*\(|require\s*\(|eval\s*\()/.test(source)) throw fail(`生成测试必须静态引用仓库实现：${update.scenarioId}`);
  const generatedDirectory = path.join(root, 'quality/generated');
  const canonicalRoot = realpathSync(root);
  for (const specifier of relativeImports) {
    const target = path.resolve(generatedDirectory, specifier);
    if (!existsSync(target) || !lstatSync(target).isFile()) throw fail(`生成测试引用不存在的源码：${specifier}`);
    const canonical = realpathSync(target);
    if (!canonical.startsWith(`${canonicalRoot}${path.sep}`)) throw fail(`生成测试引用超出仓库：${specifier}`);
  }
  const staged = path.join(directory, `candidate-${index}.vitest.test.mjs`);
  writeFileSync(staged, source, { flag: 'wx', mode: 0o600 });
  const checked = spawnSync(process.execPath, ['--check', staged], { encoding: 'utf8', timeout: 10000 });
  if (checked.error || checked.status !== 0) throw fail(`生成测试语法检查失败：${update.scenarioId} ${checked.stderr?.trim() ?? checked.error?.message}`);
  return { source, relative: `quality/generated/${hash(source)}.vitest.test.mjs` };
}

export function prepareMaintenanceCandidate(selection: MaintenanceSelection, output: unknown, directory: string, root: string): MaintenanceCandidate {
  if (!checkOutput(output)) throw fail(`Agent 输出不符合 Schema：${checkOutput.errors!.map(item => `${item.instancePath} ${item.message}`).join('; ')}`);
  if (output.updates.length !== selection.selected.length) throw fail('Agent 输出与当前批次 Scenario 数量不一致');
  const byId = new Map(output.updates.map(item => [item.scenarioId, item]));
  if (byId.size !== output.updates.length || selection.selected.some(row => !byId.has(row.id))) throw fail('Agent 输出包含重复或范围外 Scenario');
  const unresolved = output.updates.filter(item => item.disposition === 'unresolved');
  if (unresolved.length) throw fail('部分 Scenario 无法安全维护', 422, { diagnostics: unresolved.map(item => ({ scenarioId: item.scenarioId, message: item.reason || item.summary || '未说明原因' })) });
  const diagnostics = applicabilityDiagnostics(selection.selected, selection.catalog, root);
  if (diagnostics.length) throw fail(`维护适用性已变化：${diagnostics.map(item => item.message).join('；')}`, 422, { diagnostics });
  const next = structuredClone(selection.basis);
  const generated: { source: string; relative: string }[] = [];
  const changes: MaintenanceChange[] = [];
  for (const [index, row] of selection.selected.entries()) {
    const update = byId.get(row.id)!;
    const old = row.definitionIds.map(id => selection.catalog.definitions.find(item => item.id === id)!);
    if (row.current === null) {
      if (update.disposition !== 'remove' || update.testSource) throw fail(`已移除 Scenario 只能提出 remove：${row.id}`);
      if (old.length === 1) {
        next.definitions = next.definitions.filter(item => item.id !== old[0]!.id);
        for (const set of next.testSets) if (set.scope.definitionIds) set.scope.definitionIds = set.scope.definitionIds.filter(id => id !== old[0]!.id);
      }
      changes.push({ scenarioId: row.id, action: 'remove', id: old[0]?.id ?? null, previousSource: old[0]?.steps.map(step => step.source).filter((source): source is string => Boolean(source)) ?? [], summary: update.summary });
      continue;
    }
    const action = old.length === 0 ? 'create' : 'replace';
    if (update.disposition !== action) throw fail(`Scenario 用例操作不匹配：${row.id}`);
    const file = sourceFrom(update, directory, index, root);
    if (action === 'replace' && file.relative === old[0]!.steps[0]!.source) throw fail(`Agent 未产生新的可执行断言：${row.id}`);
    generated.push(file);
    const step: TestStep = { command: 'vitest', args: ['--project=quality', file.relative], adapter: 'vitest', expected: { exitCode: 0 }, source: file.relative };
    const id = old[0]?.id ?? `scenario-${row.id.slice(3, 19)}`;
    const definition: TestDefinition = old[0] ? { ...old[0], steps: [step], coverage: [bindingFor(row)], implementation: 'implemented' } : {
      id, title: `Scenario 检查：${row.scenario}`, description: update.summary,
      collection: 'scenario-maintenance', layer: 'node-contract', coverage: [bindingFor(row)], steps: [step],
      capabilities: ['mechanical'], zones: ['regression'], implementation: 'implemented',
      materialInputs: [], conditions: { platforms: [], env: [], files: [] }, parameters: {},
      resources: { cpu: 1, memoryMb: 256, locks: [], providerSlots: 0, providerCalls: 0 }, timeoutMs: 60000,
    };
    if (action === 'create') next.definitions.push(definition);
    else next.definitions = next.definitions.map(item => item.id === id ? definition : item);
    changes.push({ scenarioId: row.id, action, id, source: file.relative, previousSource: old[0]?.steps.map(step => step.source).filter((source): source is string => Boolean(source)) ?? [], summary: update.summary });
  }
  const bySource = new Map(generated.map(item => [item.relative, item.source]));
  const diff = changes.map(change => [
    `${change.action.toUpperCase()} ${change.id ?? change.scenarioId}`,
    ...change.previousSource.map(source => `- binding ${source}`),
    ...(change.source ? [`+ binding ${change.source}`, ...bySource.get(change.source)!.trimEnd().split('\n').map(line => `+ ${line}`)] : []),
    change.summary,
  ].join('\n')).join('\n\n');
  return { catalog: next, generated, changes, diff };
}

function selectedBasisStillCurrent(root: string, selection: MaintenanceSelection) {
  const latest = projectScenarios(selection.catalog, inspectCurrentScenarios(root)).rows;
  const byId = new Map(latest.map(row => [row.id, row]));
  return digest(selection.selected.map(row => ({ id: row.id, current: byId.get(row.id)?.current ?? null }))) === selection.currentDigest;
}

function existingSourcesStillCurrent(root: string, selection: MaintenanceSelection) {
  return Object.entries(selection.sourceDigests).every(([relative, original]) => {
    try { return hash(readFileSync(path.join(root, relative))) === original; }
    catch { return false; }
  });
}

export async function applyMaintenanceCandidate({ root, repository, selection, candidate, taskRoot, helperPath, signal }: { root: string; repository: CatalogRepository; selection: MaintenanceSelection; candidate: MaintenanceCandidate; taskRoot: string; helperPath?: string | undefined; signal?: AbortSignal }) {
  const helper = helperPath ?? process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(root);
  return withWriterLease(path.join(taskRoot, '.apply'), async () => {
    if (signal?.aborted) throw Object.assign(new Error('维护已取消'), { code: signal.reason === 'timeout' ? 'timed-out' : 'cancelled' });
    if (repository.loadCatalog(root).revision !== selection.revision || !selectedBasisStillCurrent(root, selection) || !existingSourcesStillCurrent(root, selection) ||
        selection.expectedSpecDigest && scenarioSetDigest(inspectCurrentScenarios(root)) !== selection.expectedSpecDigest) throw fail('维护期间 Catalog、Scenario 或原测试源已变化，请重新运行', 409);
    const created: string[] = [];
    try {
      mkdirSync(path.join(root, 'quality/generated'), { recursive: true });
      for (const item of candidate.generated) {
        const file = path.join(root, item.relative);
        if (existsSync(file)) {
          if (!lstatSync(file).isFile() || readFileSync(file, 'utf8') !== item.source) throw fail(`不可变测试材料冲突：${item.relative}`, 409);
        } else {
          publishBytes(file, item.source, { mode: 'createNew' });
          created.push(file);
        }
      }
      const diagnostics = repository.validateDefinitions(candidate.catalog, { root });
      if (diagnostics.length) throw fail('维护候选未通过 Catalog 校验', 422, { diagnostics: diagnostics.map(item => ({ message: `${item.path}: ${item.message}` })) });
      if (!selectedBasisStillCurrent(root, selection) || selection.expectedSpecDigest && scenarioSetDigest(inspectCurrentScenarios(root)) !== selection.expectedSpecDigest) throw fail('Scenario 在应用时发生变化', 409);
      if (signal?.aborted) throw Object.assign(new Error('维护已取消'), { code: signal.reason === 'timeout' ? 'timed-out' : 'cancelled' });
      const saved = await repository.saveCatalog(root, candidate.catalog, selection.revision, { helperPath: helper });
      return { revision: saved.revision, diff: candidate.diff, definitions: candidate.changes };
    } catch (error) {
      let current: Catalog | undefined;
      let catalogReadFailed = false;
      try { current = repository.loadCatalog(root).catalog; }
      catch { catalogReadFailed = true; }
      const mayHavePublished = current && digest(current) === digest(candidate.catalog);
      if (!catalogReadFailed && !failureProperty(error, 'commitUncertain')) {
        for (const file of created) {
          const relative = path.relative(root, file).split(path.sep).join('/');
          const referenced = current!.definitions.some(definition => definition.steps.some(step => step.source === relative));
          if (!referenced && existsSync(file) && lstatSync(file).isFile() &&
              candidate.generated.some(item => item.relative === relative && readFileSync(file, 'utf8') === item.source)) {
            unlinkSync(file);
            syncParent(file);
          }
        }
      }
      if ((catalogReadFailed || mayHavePublished || failureProperty(error, 'commitUncertain')) && error && typeof error === 'object') Object.assign(error, { commitUncertain: true });
      throw error;
    }
  }, { helperPath: helper, waitMs: 5000 });
}
