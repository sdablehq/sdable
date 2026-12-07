import assert from "node:assert/strict";
import { resolve } from "node:path";
type StorageVersion = string | number;
export interface StorageMigrationStep {
  id: string;
  checksum?: string;
  from: StorageVersion;
  to: StorageVersion;
}
export interface StorageFormatManifest {
  kind: string;
  scope: string;
  currentDataVersion?: number;
  databaseKind?: string;
  supportedSources: StorageVersion[];
  steps: StorageMigrationStep[];
  historicalSteps?: StorageMigrationStep[];
  sourceFixture?: string;
  sourceFixtures?: string[];
  fixtureProvenance?: string;
}
export interface StorageCompatibilityManifest {
  manifestVersion: number;
  formats: StorageFormatManifest[];
  retirements?: StorageFormatManifest[];
  absorbedFormats?: AbsorbedStorageFormatManifest[];
}
export interface AbsorbedStorageFormatManifest extends Omit<StorageFormatManifest, "currentDataVersion" | "steps"> {
  historicalCurrentDataVersion: number;
  historicalSteps: StorageMigrationStep[];
  databaseKind: string;
  databaseSources: StorageVersion[];
}
export interface ApplicationStorageManifest {
  manifestVersion: number;
  application: StorageFormatManifest[];
  absorbedFormats?: AbsorbedStorageFormatManifest[];
  core: StorageCompatibilityManifest;
}

export function resolveWorkspaceFixture(sourceRoot: string, identity: string): string {
  const physicalIdentity = identity.startsWith("src-tauri/")
    ? "apps/desktop/host/" + identity.slice("src-tauri/".length)
    : identity.startsWith("runtime/service-bundle/")
      ? "packages/service-runtime/src/" + identity.slice("runtime/service-bundle/".length)
      : identity;
  return resolve(sourceRoot, physicalIdentity);
}

const version = (value: StorageVersion): string => String(value);
const stepContract = (step: StorageMigrationStep | undefined): { id: string; from: string; to: string } | undefined =>
  step && ({ id: step.id, from: version(step.from), to: version(step.to) });
function prefixFixtures<T extends Pick<StorageFormatManifest, "sourceFixture" | "sourceFixtures">>(format: T, prefix: string): T {
  return {...format,
    ...(format.sourceFixture ? {sourceFixture: prefix + format.sourceFixture} : {}),
    ...(format.sourceFixtures ? {sourceFixtures: format.sourceFixtures.map(path => prefix + path)} : {}),
  };
}
export function normalizeManifest(
  app: ApplicationStorageManifest,
  runtime: StorageCompatibilityManifest,
): StorageCompatibilityManifest {
  const manifestVersions = [app.manifestVersion, app.core.manifestVersion, runtime.manifestVersion];
  assert.equal(new Set(manifestVersions).size, 1, "Mismatched compatibility manifest versions");
  assert.equal(manifestVersions[0], 1, "Unsupported compatibility manifest");
  const formats = [
    ...app.application,
    ...app.core.formats.map(format => prefixFixtures(format, "crates/sdable-core/src/")),
    ...runtime.formats.map(format => prefixFixtures(format, "runtime/")),
  ].sort((a, b) => a.kind.localeCompare(b.kind));
  const absorbedFormats = [
    ...(app.absorbedFormats ?? []),
    ...(app.core.absorbedFormats ?? []).map(format => prefixFixtures(format, "crates/sdable-core/src/")),
    ...(runtime.absorbedFormats ?? []).map(format => prefixFixtures(format, "runtime/")),
  ].sort((a, b) => a.kind.localeCompare(b.kind));
  return {manifestVersion: 1, formats,
    retirements: (runtime.retirements ?? []).map(format => prefixFixtures(format, "runtime/")),
    ...(absorbedFormats.length ? {absorbedFormats} : {}),
  };
}
export function validateCompatibilityManifest(
  manifest: StorageCompatibilityManifest,
  prior: StorageCompatibilityManifest | null | undefined,
): StorageCompatibilityManifest {
  assert.equal(manifest.manifestVersion, 1, "Unsupported compatibility manifest");
  if (prior) assert.equal(prior.manifestVersion, 1, "Unsupported prior compatibility manifest");
  assert(Array.isArray(manifest.formats) && manifest.formats.length, "No formats registered");
  const kinds = new Map<string, StorageFormatManifest>();
  const steps = new Map<string, StorageMigrationStep>();
  for (const format of manifest.formats) {
    assert(typeof format.kind === "string" && !kinds.has(format.kind), "Duplicate or missing format kind");
    kinds.set(format.kind, format);
    const currentDataVersion = format.currentDataVersion;
    assert(typeof currentDataVersion === "number" && Number.isSafeInteger(currentDataVersion) && currentDataVersion > 0, "Invalid data version");
    assert(typeof format.scope === "string" && format.scope, "Missing owner scope");
    assert(Array.isArray(format.supportedSources) && Array.isArray(format.steps), "Missing support chain");
    const historicalSteps = format.historicalSteps ?? [];
    assert(Array.isArray(historicalSteps), "Invalid historical migration registry");
    for (const step of [...format.steps, ...historicalSteps]) {
      assert(typeof step.id === "string" && step.id && !steps.has(step.id), "Duplicate or missing migration id");
      assert.notEqual(version(step.from), version(step.to), "Migration must advance its source");
      steps.set(step.id, step);
    }
    if (format.databaseKind) {
      const database = manifest.formats.find(entry => entry.kind === format.databaseKind);
      assert(database && !database.databaseKind && database.scope === format.scope, "Missing database format owner");
      assert.equal(currentDataVersion, database.currentDataVersion, "Owned format version diverged");
      assert.deepEqual(format.supportedSources, database.supportedSources, "Owned format sources diverged");
      assert.deepEqual(format.steps, [], "Owned format must use its database migration chain");
      continue;
    }
    for (const source of format.supportedSources) {
      let cursor = version(source); const seen = new Set<string>();
      while (cursor !== version(currentDataVersion)) {
        assert(!seen.has(cursor), "Cyclic migration chain"); seen.add(cursor);
        const matches = format.steps.filter(step => version(step.from) === cursor);
        assert.equal(matches.length, 1, "Missing or ambiguous migration step for " + format.kind + " from " + cursor);
        const match = matches[0];
        assert(match);
        cursor = version(match.to);
      }
    }
  }
  const retirements = new Map<string, StorageFormatManifest>();
  for (const retirement of manifest.retirements ?? []) {
    assert(typeof retirement.kind === "string" && !kinds.has(retirement.kind) && !retirements.has(retirement.kind), "Duplicate retirement kind");
    assert(typeof retirement.scope === "string" && retirement.scope, "Missing retirement scope");
    assert(Array.isArray(retirement.steps) && retirement.steps.length === 1, "Retirement requires one registered step");
    const step = retirement.steps[0];
    assert(step);
    assert(typeof step.id === "string" && !steps.has(step.id), "Duplicate retirement step");
    assert.equal(step.to, "removed", "Retirement must remove only its registered source");
    assert.deepEqual(retirement.supportedSources, [step.from], "Retirement source is not registered");
    retirements.set(retirement.kind, retirement); steps.set(step.id, step);
  }
  for (const previous of prior?.retirements ?? []) {
    const current = retirements.get(previous.kind);
    assert(current, "Published retirement changed or disappeared: " + previous.kind);
    assert.equal(current.scope, previous.scope, "Published retirement owner changed");
    assert.deepEqual(current.supportedSources.map(version), previous.supportedSources.map(version), "Published retirement source changed");
    assert.deepEqual(current.steps.map(stepContract), previous.steps.map(stepContract), "Published retirement changed or disappeared: " + previous.kind);
  }
  const absorbed = new Map<string, AbsorbedStorageFormatManifest>();
  for (const format of manifest.absorbedFormats ?? []) {
    assert(!Object.hasOwn(format, "currentDataVersion") && !Object.hasOwn(format, "steps"), "Absorbed format must not retain a current object chain");
    assert(typeof format.kind === "string" && format.kind && !kinds.has(format.kind) && !retirements.has(format.kind) && !absorbed.has(format.kind), "Duplicate absorbed format kind");
    const database = kinds.get(format.databaseKind);
    assert(database, "Absorbed format requires a current database target");
    assert.equal(format.scope, database.scope, "Absorbed format owner differs from database owner");
    assert(Number.isSafeInteger(format.historicalCurrentDataVersion) && format.historicalCurrentDataVersion > 0, "Invalid historical data version");
    assert(Array.isArray(format.supportedSources) && format.supportedSources.length && Array.isArray(format.historicalSteps), "Missing absorbed historical chain");
    assert(Array.isArray(format.databaseSources) && format.databaseSources.length, "Missing absorbed database sources");
    for (const source of format.databaseSources) assert(database.supportedSources.some(value => version(value) === version(source)), "Absorbed database source is not supported");
    for (const step of format.historicalSteps) {
      assert(typeof step.id === "string" && step.id && !steps.has(step.id), "Duplicate or missing migration id");
      assert.notEqual(version(step.from), version(step.to), "Migration must advance its source");
      steps.set(step.id, step);
    }
    const reached = new Map<string, boolean>();
    const visit = (cursor: string, active: Set<string>): boolean => {
      assert(!active.has(cursor), "Cyclic absorbed historical chain");
      if (reached.has(cursor)) return reached.get(cursor)!;
      const next = new Set(active).add(cursor);
      const paths = format.historicalSteps.filter(step => version(step.from) === cursor).map(step => visit(version(step.to), next));
      const result = cursor === version(format.historicalCurrentDataVersion) || paths.some(Boolean);
      reached.set(cursor, result);
      return result;
    };
    for (const step of format.historicalSteps) visit(version(step.from), new Set());
    for (const source of [...format.supportedSources, format.historicalCurrentDataVersion]) assert(visit(version(source), new Set()), "Missing absorbed historical source path");
    absorbed.set(format.kind, format);
  }
  const preserveAbsorbed = (previous: AbsorbedStorageFormatManifest, current: AbsorbedStorageFormatManifest | undefined): void => {
    assert(current, "Published absorbed format disappeared: " + previous.kind);
    assert.equal(current.scope, previous.scope, "Published absorbed owner changed");
    assert.equal(current.databaseKind, previous.databaseKind, "Published absorbed database changed");
    assert.equal(current.historicalCurrentDataVersion, previous.historicalCurrentDataVersion, "Published absorbed historical target changed");
    for (const source of previous.supportedSources) assert(current.supportedSources.some(value => version(value) === version(source)), "Published source support disappeared");
    for (const source of previous.databaseSources) assert(current.databaseSources.some(value => version(value) === version(source)), "Published absorbed database source disappeared");
    for (const step of previous.historicalSteps) assert.deepEqual(stepContract(current.historicalSteps.find(value => value.id === step.id)), stepContract(step), "Published migration changed or disappeared: " + step.id);
  };
  for (const previous of prior?.absorbedFormats ?? []) preserveAbsorbed(previous, absorbed.get(previous.kind));
  if (prior) for (const previous of prior.formats) {
    const current = kinds.get(previous.kind);
    const takeover = absorbed.get(previous.kind);
    if (takeover) {
      const publishedVersion = previous.currentDataVersion;
      assert(typeof publishedVersion === "number");
      preserveAbsorbed({...previous, historicalCurrentDataVersion: takeover.historicalCurrentDataVersion,
        historicalSteps: [...previous.steps, ...(previous.historicalSteps ?? [])], databaseKind: takeover.databaseKind, databaseSources: []}, takeover);
      assert(takeover.historicalCurrentDataVersion >= publishedVersion, "Historical target moved backwards");
      assert(takeover.supportedSources.some(value => version(value) === version(publishedVersion)), "Absorbed format lost published current source");
      continue;
    }
    assert(current, "Published format removed: " + previous.kind);
    assert.equal(current.scope, previous.scope, "Published owner changed");
    assert(typeof current.currentDataVersion === "number" && typeof previous.currentDataVersion === "number");
    assert(current.currentDataVersion >= previous.currentDataVersion, "Data version moved backwards");
    const ownedSteps = [...current.steps, ...(current.historicalSteps ?? [])];
    for (const oldStep of [...previous.steps, ...(previous.historicalSteps ?? [])]) {
      assert.deepEqual(stepContract(ownedSteps.find(step => step.id === oldStep.id)), stepContract(oldStep),
        "Published migration changed or disappeared: " + oldStep.id);
    }
    for (const source of previous.supportedSources) {
      assert(current.supportedSources.some(value => version(value) === version(source)), "Published source support disappeared");
    }
    const previousVersion = previous.currentDataVersion;
    assert(typeof previousVersion === "number");
    if (current.currentDataVersion !== previousVersion) {
      assert(current.supportedSources.some(value => version(value) === version(previousVersion)), "New version has no upgrade from the published current version");
    }
  }
  return manifest;
}
