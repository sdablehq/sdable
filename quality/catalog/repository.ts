import { readFileSync, lstatSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { Ajv, type ErrorObject } from 'ajv';
import type { Catalog, CatalogDiagnostic } from './types.ts';
import { failureMessage } from '../contracts/value.ts';
import { digest } from '../spec-scenarios.ts';
import { validateCatalog } from '../catalog-preflight.ts';
import { validateStepInputs } from './source-inputs.ts';
import { cargoJobsOverride, vitestControlOverride } from './execution-budget.ts';
import { publishStorage, readStorage } from './storage.ts';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import { buildWriterLock } from '../../tooling/build/src/writer-lock-helper.ts';

export const catalogSchema = JSON.parse(readFileSync(new URL('../contracts/catalog.schema.json', import.meta.url), 'utf8'));
const checkSchema = new Ajv({ allErrors: true, strict: false }).compile<Catalog>(catalogSchema);
const catalogRelative = 'quality/catalog/definitions.json';
const error = (message: string, statusCode: number, extra: Record<string, unknown> = {}) => Object.assign(new Error(message), { statusCode, ...extra });

function catalogPath(root: string) {
  const canonicalRoot = realpathSync(root);
  const file = path.join(canonicalRoot, catalogRelative);
  for (const part of ['quality', 'quality/catalog', catalogRelative]) {
    if (lstatSync(path.join(canonicalRoot, part)).isSymbolicLink()) throw error('Catalog path must not be a symbolic link', 422);
  }
  if (!lstatSync(file).isFile()) throw error('Catalog is not a regular file', 422);
  return file;
}

export function loadCatalog(root = process.cwd()) {
  const bytes = readFileSync(catalogPath(root), 'utf8');
  const catalog = readStorage(root, bytes);
  return { catalog, revision: digest(bytes) };
}

function schemaDiagnostics(): CatalogDiagnostic[] {
  return (checkSchema.errors as ErrorObject[]).map(item => ({ path: item.instancePath || '/', message: item.message as string, keyword: item.keyword }));
}

export function validateDefinitions(catalog: unknown, { root = process.cwd() } = {}): CatalogDiagnostic[] {
  if (!checkSchema(catalog)) return schemaDiagnostics();
  const diagnostics: CatalogDiagnostic[] = [];
  const add = (at: string, message: string) => diagnostics.push({ path: at, message, keyword: 'contract' });
  const zones = JSON.parse(readFileSync(path.join(root, 'quality/contracts/supplemental.json'), 'utf8')).zones;
  catalog.definitions.forEach((definition, index) => {
    const at = `/definitions/${index}`;
    if (definition.implementation === 'implemented' && !definition.steps.length) add(`${at}/steps`, 'Implemented definitions must have executable steps');
    if (definition.implementation === 'implemented' && !definition.coverage.length) add(`${at}/coverage`, 'Implemented definitions require explicit coverage or engineering policy');
    if (definition.capabilities.includes('agent') && (definition.resources.providerSlots < 1 || definition.resources.providerCalls < 1)) add(`${at}/resources`, 'Agent capability requires explicit Provider slot and call budget');
    if (definition.capabilities.includes('native') && !definition.resources.locks.includes('desktop-focus')) add(`${at}/resources/locks`, 'Native desktop capability requires desktop-focus exclusivity');
    for (const zone of definition.zones) if (!Object.hasOwn(zones, zone)) add(`${at}/zones`, `Unknown supplemental zone: ${zone}`);
    for (const file of definition.conditions.files) {
      if (path.isAbsolute(file) || file.split(/[\\/]/).includes('..')) add(`${at}/conditions/files`, 'Prerequisite files must remain inside frozen material');
    }
    definition.steps.forEach((step, stepIndex) => {
      const location = `${at}/steps/${stepIndex}`;
      const budgetOverride = cargoJobsOverride(step, definition.parameters);
      if (budgetOverride) add(location, `Cargo build jobs belong to the Runner CPU budget; remove ${budgetOverride}`);
      const vitestOverride = vitestControlOverride(step, definition.parameters);
      if (vitestOverride) add(location, `Vitest execution controls belong to the Runner; remove ${vitestOverride}`);
      if (step.adapter === 'vitest' && step.command !== 'vitest') add(`${location}/adapter`, 'vitest requires the native Vitest executor binding');
      if (step.adapter === 'cargo-test' && (step.command !== 'cargo' || step.args[0] !== 'test')) add(`${location}/adapter`, 'cargo-test requires cargo test binding');
      for (const input of validateStepInputs(step, definition.parameters, root)) add(`${location}/${input.field}`, input.message);
      for (const value of [step.command, ...step.args, ...Object.values(step.env ?? {}), ...Object.values(definition.parameters)]) {
        if (value.includes(path.resolve(root))) add(location, 'Execution binding points into the mutable workspace; use a repository-relative binding');
        for (const match of value.matchAll(/\$\{([^}]+)\}/g)) if (!Object.hasOwn(definition.parameters, match[1]!)) add(location, `Unbound parameter: ${match[1]}`);
      }
      if (step.command === 'cargo' && !definition.resources.locks.includes('shared-build')) add(`${at}/resources/locks`, 'Cargo bindings require shared-build ownership');
      if (step.adapter !== 'process' && step.expected.exitCode !== 0) add(`${location}/expected`, 'Framework adapter success requires exit code 0; expected failures belong in assertions');
    });
  });
  try {
    validateCatalog({ catalog, root });
  } catch (failure) { add('/definitions', failureMessage(failure)); }
  return diagnostics;
}

export async function saveCatalog(root: string, catalog: unknown, expectedRevision: unknown, { helperPath }: { helperPath?: string } = {}) {
  if (typeof expectedRevision !== 'string' || !expectedRevision) throw error('A revision is required for compare-and-swap', 428);
  const diagnostics = validateDefinitions(catalog, { root });
  if (diagnostics.length) throw error('Catalog validation failed', 422, { diagnostics });
  const file = catalogPath(root);
  return withWriterLease(file, () => {
    const current = loadCatalog(root);
    if (current.revision !== expectedRevision) throw error('Catalog changed; review current and local contents before saving', 409, { current });
    const latestDiagnostics = validateDefinitions(catalog, { root });
    if (latestDiagnostics.length) throw error('Catalog validation failed', 422, { diagnostics: latestDiagnostics });
    const beforePublish = loadCatalog(root);
    if (beforePublish.revision !== current.revision) throw error('Catalog changed during validation; review current and local contents before saving', 409, { current: beforePublish });
    publishStorage(root, catalog as Catalog, 'replace');
    return loadCatalog(root);
  }, { helperPath: helperPath ?? process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(root), waitMs: 5000 });
}
