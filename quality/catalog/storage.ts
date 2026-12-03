import { createHash } from 'node:crypto';
import { existsSync, lstatSync, mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { Ajv } from 'ajv';
import { publishBytes } from '@sdable/node-operations/publication';
import type { Catalog } from './types.ts';
import { catalogStoragePolicy } from './storage-policy.ts';

const hash = (bytes: string) => createHash('sha256').update(bytes).digest('hex');
const categories = ['definitions', 'coverage', 'basis', 'sets'] as const;
type Category = typeof categories[number];
const limits = catalogStoragePolicy.shardLines;
const idSchema = { type: 'string', pattern: '^[a-z][a-z0-9-]*$' };
const refSchema = { type: 'string', pattern: '^[a-f0-9]{64}$' };
const ajv = new Ajv({ allErrors: true, strict: false });
const logicalSchema = ajv.compile(JSON.parse(readFileSync(new URL('../contracts/catalog.schema.json', import.meta.url), 'utf8')));
const manifestSchema = ajv.compile({ type: 'object', required: ['format', 'schemaVersion', 'keys', 'definitions', 'coverage', 'basis', 'sets'], additionalProperties: false, properties: {
  format: { const: 1 }, schemaVersion: { const: 1 }, keys: { type: 'array', minItems: 4, maxItems: 4, uniqueItems: true, items: { enum: ['schemaVersion', 'definitions', 'scenarioBasis', 'testSets'] } },
  definitions: refSchema, basis: refSchema, sets: refSchema,
  coverage: { type: 'array', minItems: 1, items: { type: 'object', required: ['id', 'hash'], additionalProperties: false, properties: { id: idSchema, hash: refSchema } } },
} });
const schemas: Record<Category, ReturnType<typeof ajv.compile>> = {
  definitions: ajv.compile({ type: 'array', minItems: 1, items: { type: 'object', required: ['id', 'coverage'], properties: { id: idSchema, coverage: { type: 'null' } } } }),
  coverage: ajv.compile({ type: 'array', items: { type: 'object' } }),
  basis: ajv.compile({ type: 'object', additionalProperties: { type: 'object' } }),
  sets: ajv.compile({ type: 'array', minItems: 2, items: { type: 'object' } }),
};
type Manifest = { format: 1; schemaVersion: 1; keys: (keyof Catalog)[]; definitions: string; coverage: { id: string; hash: string }[]; basis: string; sets: string };
const directory = (root: string) => path.join(root, 'quality/catalog');
const error = (message: string, statusCode = 422) => Object.assign(new Error(message), { statusCode });
function ensureRegular(file: string) {
  if (!lstatSync(file).isFile()) throw error(`Catalog path is not a regular file: ${file}`);
}
function readPart(root: string, category: Category, ref: string, account: (bytes: string) => void): unknown {
  const base = directory(root);
  const folder = path.join(base, category);
  if (!lstatSync(folder).isDirectory()) throw error('Catalog shard directory is not a directory');
  const file = path.join(folder, `${ref}.json`);
  ensureRegular(file);
  const bytes = readFileSync(file, 'utf8');
  account(bytes);
  if (bytes.split(/\r?\n/).length > limits[category]) throw error(`Catalog ${category} shard exceeds limit`);
  if (hash(bytes) !== ref) throw error(`Catalog ${category} shard digest mismatch`);
  const value: unknown = JSON.parse(bytes);
  if (!schemas[category](value)) throw error(`Invalid Catalog ${category} shard`);
  return value;
}
export function readStorage(root: string, bytes: string): Catalog {
  let size = 0;
  const account = (part: string) => {
    size += Buffer.byteLength(part);
    if (size > catalogStoragePolicy.aggregateBytes) throw error('Catalog exceeds 8 MiB', 413);
  };
  account(bytes);
  if (bytes.split(/\r?\n/).length > catalogStoragePolicy.manifestLines) throw error('Catalog manifest exceeds limit');
  const manifest: unknown = JSON.parse(bytes);
  if (!manifestSchema(manifest)) throw error('Unsupported Test Catalog storage; development-period manifests are retired');
  const m = manifest as Manifest;
  const definitions = readPart(root, 'definitions', m.definitions, account) as Catalog['definitions'];
  const basis = readPart(root, 'basis', m.basis, account) as Catalog['scenarioBasis'];
  const sets = readPart(root, 'sets', m.sets, account) as Catalog['testSets'];
  if (m.coverage.length !== definitions.length || new Set(m.coverage.map(x => x.id)).size !== m.coverage.length) throw error('Invalid Catalog coverage references');
  for (let i = 0; i < definitions.length; i++) {
    const definition = definitions[i]!;
    const ref = m.coverage[i]!;
    if (definition.id !== ref.id) throw error('Catalog coverage identity mismatch');
    definition.coverage = readPart(root, 'coverage', ref.hash, account) as Catalog['definitions'][number]['coverage'];
  }
  const values = { schemaVersion: 1 as const, definitions, scenarioBasis: basis, testSets: sets };
  const catalog = Object.fromEntries(m.keys.map(key => [key, values[key]])) as unknown as Catalog;
  if (!logicalSchema(catalog)) throw error('Unsupported Test Catalog structure; development-period configurations are retired');
  return catalog;
}
type Part = { category: Category; bytes: string; ref: string };

function preparePart(category: Category, value: unknown): Part {
  if (!schemas[category](value)) throw error(`Invalid Catalog ${category} shard`);
  const bytes = `${JSON.stringify(value, null, 2)}\n`;
  if (bytes.split(/\r?\n/).length > limits[category]) throw error(`Catalog ${category} shard exceeds limit`);
  return { category, bytes, ref: hash(bytes) };
}

function writePart(root: string, part: Part): void {
  const folder = path.join(directory(root), part.category);
  mkdirSync(folder, { recursive: true });
  if (!lstatSync(folder).isDirectory()) throw error('Catalog shard directory is not a directory');
  const file = path.join(folder, `${part.ref}.json`);
  if (existsSync(file)) {
    ensureRegular(file);
    if (readFileSync(file, 'utf8') !== part.bytes) throw error('Catalog shard collision');
  } else {
    publishBytes(file, part.bytes, { mode: 'createNew' });
  }
}

export function publishStorage(root: string, catalog: Catalog, mode: 'createNew' | 'replace'): void {
  if (!logicalSchema(catalog)) throw error('Invalid logical Catalog');
  const coverage = catalog.definitions.map(definition => preparePart('coverage', definition.coverage));
  const definitions = preparePart('definitions', catalog.definitions.map(definition => ({ ...definition, coverage: null })));
  const basis = preparePart('basis', catalog.scenarioBasis);
  const sets = preparePart('sets', catalog.testSets);
  const manifest: Manifest = {
    format: 1,
    schemaVersion: 1,
    keys: Object.keys(catalog) as (keyof Catalog)[],
    definitions: definitions.ref,
    coverage: catalog.definitions.map((definition, index) => ({ id: definition.id, hash: coverage[index]!.ref })),
    basis: basis.ref,
    sets: sets.ref,
  };
  if (!manifestSchema(manifest)) throw error('Invalid Catalog manifest');
  const bytes = `${JSON.stringify(manifest, null, 2)}\n`;
  if (bytes.split(/\r?\n/).length > catalogStoragePolicy.manifestLines) throw error('Catalog manifest exceeds limit');
  const parts = [...coverage, definitions, basis, sets];
  const size = Buffer.byteLength(bytes) + parts.reduce((sum, part) => sum + Buffer.byteLength(part.bytes), 0);
  if (size > catalogStoragePolicy.aggregateBytes) throw error('Catalog exceeds 8 MiB', 413);
  mkdirSync(directory(root), { recursive: true });
  for (const part of parts) writePart(root, part);
  publishBytes(path.join(directory(root), 'definitions.json'), bytes, { mode });
}
