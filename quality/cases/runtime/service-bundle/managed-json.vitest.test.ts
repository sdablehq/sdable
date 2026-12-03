import assert from 'node:assert/strict';
import { test } from 'vitest';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ManagedJson, readCurrent, runtimeIdentity } from '@sdable/service-runtime/managed-json';
import { publishBytes } from '@sdable/node-operations/publication';
import type { TestContext } from 'vitest';
import type { ManagedValidator } from '@sdable/service-runtime/managed-json';

interface ProcessData { pid: number; ready: boolean }

function fixture(t: TestContext): string {
  const root = mkdtempSync(join(tmpdir(), 'sdable-managed-node-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  return join(root, 'process.json');
}

const identity = runtimeIdentity('runtime.service-process', 'attempt::service', 1);
const validate: ManagedValidator<ProcessData> = (data: unknown): asserts data is ProcessData => {
  if (!data || typeof data !== 'object' || Array.isArray(data) || Object.keys(data).sort().join(',') !== 'pid,ready' ||
      !('pid' in data) || !Number.isSafeInteger(data.pid) || !('ready' in data) || typeof data.ready !== 'boolean') throw new Error('invalid process data');
};

function errorCode(error: unknown): unknown {
  return error && typeof error === 'object' && 'code' in error ? error.code : undefined;
}

test('fresh revisions reject stale edits and restored backup ABA', { timeout: 60_000 }, t => {
  const path = fixture(t);
  const owner = ManagedJson.create(path, identity, { pid: 42, ready: false }, validate);
  const stale = owner.snapshot();
  assert.throws(() => ManagedJson.create(path, identity, { pid: 42, ready: false }, validate), /already exists/);
  const saved = owner.update(stale.revision, data => { data.ready = true; });
  assert.notEqual(saved.revision, stale.revision);
  assert.equal(readCurrent(path, identity, validate).data.ready, true);
  assert.throws(() => owner.update(stale.revision, () => {}), { code: 'Conflict' });
  const restoredBytes = readFileSync(path);
  owner.update(saved.revision, data => { data.pid = 43; });
  writeFileSync(path, restoredBytes);
  assert.throws(() => owner.verifiedSnapshot(), { code: 'Conflict' });
  const restarted = ManagedJson.open(path, identity, validate);
  assert.throws(() => restarted.update(stale.revision, () => {}), { code: 'Conflict' });
});

test('legacy, future, and corrupt current files are never normalized', { timeout: 60_000 }, t => {
  const path = fixture(t);
  writeFileSync(path, '{"pid":42,"ready":false}');
  assert.throws(() => readCurrent(path, identity, validate), { code: 'Legacy' });
  const store = ManagedJson.create(join(path, '..', 'current.json'), identity, { pid: 42, ready: false }, validate);
  const current = JSON.parse(readFileSync(store.path, 'utf8'));
  for (const [data, code] of [
    [{ ...current, schemaVersion: 2 }, 'FutureVersion'],
    [{ ...current, owner: { type: 'runtime', instanceKey: 'another' } }, 'Corrupt'],
    [{ ...current, data: { pid: 42, ready: false, unknown: true } }, 'Error'],
  ]) {
    const bytes = JSON.stringify(data);
    writeFileSync(store.path, bytes);
    assert.throws(() => readCurrent(store.path, identity, validate), error =>
      code === 'Error' ? error instanceof Error && /invalid process data/.test(error.message) : errorCode(error) === code);
    assert.equal(readFileSync(store.path, 'utf8'), bytes);
  }
});

test('post-rename sync uncertainty fences the owner until durable reconciliation', { timeout: 60_000 }, t => {
  const path = fixture(t);
  ManagedJson.create(path, identity, { pid: 42, ready: false }, validate);
  const owner = new ManagedJson(path, identity, validate, readCurrent(path, identity, validate), (target, bytes) => {
    publishBytes(target, bytes);
    throw Object.assign(new Error('simulated post-publication sync failure'), { commitUncertain: true });
  });
  const before = owner.snapshot();
  assert.throws(() => owner.update(before.revision, data => { data.ready = true; }), /post-publication sync failure/);
  assert.throws(() => owner.snapshot(), { code: 'Fenced' });
  assert.equal(owner.reconcile(), 'CandidateCommitted');
  assert.equal(owner.snapshot().data.ready, true);
  assert.notEqual(owner.snapshot().revision, before.revision);
});
