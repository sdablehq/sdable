import { randomBytes } from 'node:crypto';
import { closeSync, constants, fstatSync, openSync, readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { publishBytes, syncParent } from '@sdable/node-operations/publication';

export interface RuntimeIdentity {
  kind: string;
  owner: { type: 'runtime'; instanceKey: string };
  schemaVersion: number;
}

export interface ManagedSnapshot<T> {
  data: T;
  revision: string;
}

export type ManagedValidator<T> = (value: unknown) => asserts value is T;

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

export class ManagedJsonError extends Error {
  readonly code: string;
  constructor(code: string, detail = code) {
    super(detail);
    this.code = code;
  }
}

export function runtimeIdentity(kind: string, instanceKey: string, schemaVersion = 1): RuntimeIdentity {
  return { kind, owner: { type: 'runtime', instanceKey }, schemaVersion };
}

function validIdentity(identity: RuntimeIdentity): void {
  const { kind, owner, schemaVersion } = identity;
  const keys = owner && Object.keys(owner).sort().join(',');
  if (typeof kind !== 'string' || !kind.trim() || !Number.isSafeInteger(schemaVersion) || schemaVersion <= 0 ||
      keys !== 'instanceKey,type' || owner.type !== 'runtime' || typeof owner.instanceKey !== 'string' || !owner.instanceKey.trim()) {
    throw new ManagedJsonError('InvalidIdentity');
  }
}

export function readManagedBytes(path: string): Buffer {
  const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW);
  try {
    if (!fstatSync(fd).isFile()) throw new ManagedJsonError('Corrupt', 'managed target is not a regular file');
    return readFileSync(fd);
  } finally { closeSync(fd); }
}

function exactKeys(value: unknown, names: string[]): value is Record<string, unknown> {
  return isRecord(value) &&
    Object.keys(value).sort().join(',') === names.slice().sort().join(',');
}

function decode<T>(bytes: Buffer, identity: RuntimeIdentity, validate: ManagedValidator<T>): ManagedSnapshot<T> {
  let value: unknown;
  try { value = JSON.parse(bytes.toString('utf8')); }
  catch (error) { throw new ManagedJsonError('Corrupt', error instanceof Error ? error.message : String(error)); }
  if (!isRecord(value) ||
      !['kind', 'owner', 'schemaVersion', 'revision', 'data'].every(key => Object.hasOwn(value, key))) {
    throw new ManagedJsonError('Legacy', 'managed envelope is missing');
  }
  if (!exactKeys(value, ['kind', 'owner', 'schemaVersion', 'revision', 'data'])) {
    throw new ManagedJsonError('Corrupt', 'managed envelope has unknown fields');
  }
  if (typeof value.schemaVersion !== 'number' || !Number.isSafeInteger(value.schemaVersion) || value.schemaVersion <= 0) throw new ManagedJsonError('Corrupt', 'invalid schemaVersion');
  if (value.schemaVersion > identity.schemaVersion) throw new ManagedJsonError('FutureVersion');
  if (value.schemaVersion < identity.schemaVersion) throw new ManagedJsonError('UnsupportedVersion');
  if (value.kind !== identity.kind || !exactKeys(value.owner, ['type', 'instanceKey']) ||
      value.owner.type !== identity.owner.type || value.owner.instanceKey !== identity.owner.instanceKey ||
      typeof value.revision !== 'string' || !/^[0-9a-fA-F]{48}$/.test(value.revision)) {
    throw new ManagedJsonError('Corrupt', 'kind, owner, or revision mismatch');
  }
  validate(value.data);
  return { data: value.data, revision: value.revision };
}

function encode<T>(identity: RuntimeIdentity, data: T, revision: string): Buffer {
  let encodedData: string | undefined;
  try { encodedData = JSON.stringify(data); }
  catch (error) { throw new ManagedJsonError('InvalidData', error instanceof Error ? error.message : String(error)); }
  if (encodedData === undefined || !isDeepStrictEqual(JSON.parse(encodedData), data)) {
    throw new ManagedJsonError('InvalidData', 'managed data would be normalized on write');
  }
  return Buffer.from(`${JSON.stringify({
    kind: identity.kind, owner: identity.owner, schemaVersion: identity.schemaVersion,
    revision, data,
  }, null, 2)}\n`);
}

function freshRevision(): string {
  return randomBytes(24).toString('hex');
}

export function readCurrent<T>(path: string, identity: RuntimeIdentity, validate: ManagedValidator<T>): ManagedSnapshot<T> {
  validIdentity(identity);
  return decode(readManagedBytes(path), identity, validate);
}

export function decodeCurrentBytes<T>(bytes: Buffer, identity: RuntimeIdentity, validate: ManagedValidator<T>): ManagedSnapshot<T> {
  validIdentity(identity);
  return decode(bytes, identity, validate);
}

export function prepareCurrent<T>(identity: RuntimeIdentity, data: T, validate: (value: T) => void = () => {}): {
  bytes: Buffer;
  revision: string;
} {
  validIdentity(identity);
  validate(data);
  const revision = freshRevision();
  const bytes = encode(identity, data, revision);
  return { bytes, revision };
}

export class ManagedJson<T> {
  path: string;
  identity: RuntimeIdentity;
  validate: ManagedValidator<T>;
  current: ManagedSnapshot<T>;
  publish: typeof publishBytes;
  fence: { before: ManagedSnapshot<T>; candidate: ManagedSnapshot<T> } | null;

  constructor(path: string, identity: RuntimeIdentity, validate: ManagedValidator<T>, current: ManagedSnapshot<T>, publish = publishBytes) {
    this.path = path;
    this.identity = identity;
    this.validate = validate;
    this.current = current;
    this.publish = publish;
    this.fence = null;
  }

  static open<T>(path: string, identity: RuntimeIdentity, validate: ManagedValidator<T>): ManagedJson<T> {
    return new ManagedJson(path, identity, validate, readCurrent(path, identity, validate));
  }

  static create<T>(path: string, identity: RuntimeIdentity, initial: T, validate: ManagedValidator<T>): ManagedJson<T> {
    const { bytes, revision } = prepareCurrent(identity, initial, validate);
    publishBytes(path, bytes, { mode: 'createNew' });
    return new ManagedJson(path, identity, validate, { data: structuredClone(initial), revision });
  }

  snapshot(): ManagedSnapshot<T> {
    if (this.fence) throw new ManagedJsonError('Fenced');
    return structuredClone(this.current);
  }

  verifiedSnapshot(): ManagedSnapshot<T> {
    if (this.fence) throw new ManagedJsonError('Fenced');
    const disk = readCurrent(this.path, this.identity, this.validate);
    if (disk.revision !== this.current.revision) throw new ManagedJsonError('Conflict');
    return this.snapshot();
  }

  update(expectedRevision: string, mutate: (candidate: T) => T | void): ManagedSnapshot<T> {
    if (this.fence) throw new ManagedJsonError('Fenced');
    if (expectedRevision !== this.current.revision) throw new ManagedJsonError('Conflict');
    this.verifiedSnapshot();
    const candidate = structuredClone(this.current.data);
    const result = mutate(candidate);
    if (result !== null && typeof result === 'object' && 'then' in result && typeof result.then === 'function') {
      throw new ManagedJsonError('InvalidMutation', 'mutation must be synchronous');
    }
    const data = result === undefined ? candidate : result;
    this.validate(data);
    const revision = freshRevision();
    const bytes = encode(this.identity, data, revision);
    const next = { data: structuredClone(data), revision };
    try { this.publish(this.path, bytes); }
    catch (error) {
      if (error instanceof Error && 'commitUncertain' in error && error.commitUncertain) {
        this.fence = { before: this.current, candidate: next };
      }
      throw error;
    }
    this.current = next;
    return this.snapshot();
  }

  reconcile(): 'CandidateCommitted' | 'PreviousRetained' {
    if (!this.fence) throw new ManagedJsonError('NotFenced');
    const disk = readCurrent(this.path, this.identity, this.validate);
    const { before, candidate } = this.fence;
    const isCandidate = disk.revision === candidate.revision;
    const isBefore = disk.revision === before.revision;
    if (!isCandidate && !isBefore) throw new ManagedJsonError('Conflict');
    syncParent(this.path);
    this.current = isCandidate ? candidate : before;
    this.fence = null;
    return isCandidate ? 'CandidateCommitted' : 'PreviousRetained';
  }
}
