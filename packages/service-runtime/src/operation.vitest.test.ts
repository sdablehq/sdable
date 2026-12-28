import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'vitest';
import { runComponent } from './run-path.ts';
import { buildWriterLock } from '../../../tooling/build/src/writer-lock-helper.ts';
import { execute } from './dispatcher.ts';
import { withRunOperation } from './operation.ts';
import type { ServiceAdapter } from './request.ts';

function fixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'preview-operation-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const runtimeRoot = join(root, 'runtime');
  const runId = 'run-b';
  const runDirectory = join(runtimeRoot, 'pages', runComponent(runId));
  const resourceContext = {
    resourceHostPath: join(root, 'host'),
    resourceTicket: { recordPath: join(runDirectory, 'resource-owner.json'), generation: 'b2' },
  };
  mkdirSync(runtimeRoot);
  const helperPath = process.platform === 'win32'
    ? process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(process.cwd()) : join(root, 'writer');
  if (process.platform !== 'win32') writeFileSync(helperPath, '#!/bin/sh\necho READY\ncat >/dev/null\n', { mode: 0o700 });
  const authorization = { runtimeRoot, runDirectory, runId, resourceContext, workspace: root };
  const request = {
    ...structuredClone(authorization), protocolVersion: 1, action: 'start', bundleId: 'demo',
    serviceId: 'page', configuration: { kind: 'page' },
  };
  return { root, runtimeRoot, runDirectory, request, options: { helperPath, authorization } };
}

const adapter: ServiceAdapter<{ kind: string }> = {
  configuration: {
    bundleId: 'demo',
    kinds: ['page'],
    template: kind => ({ kind }),
    schema: () => ({ type: 'object' }),
    validate: value => {
      assert.deepEqual(value, { kind: 'page' });
      return { accepted: true };
    },
  },
  supports: action => action === 'start',
  execute: async request => request.runDirectory,
};

test('the adapter supplies its own kinds, templates, schema and validation', async () => {
  const request = { protocolVersion: 1, bundleId: 'demo', configuration: { kind: 'page' } };
  assert.deepEqual(await execute({ ...request, action: 'templates' }, adapter),
    [{ id: 'page', name: 'page', configuration: request.configuration }]);
  assert.deepEqual(await execute({ ...request, action: 'schema' }, adapter), { type: 'object' });
  assert.deepEqual(await execute({ ...request, action: 'validate' }, adapter), { accepted: true });
  await assert.rejects(execute({ ...request, action: 'template', kind: 'web' }, adapter), /does not belong/);
  const legacy = await execute({ protocolVersion: 1, bundleId: 'web', action: 'templates' });
  assert.ok(Array.isArray(legacy));
  assert.deepEqual(legacy.map(item => item.id), ['backend', 'web']);
});

test('only a separate Host grant admits the exact non-legacy directory and ticket', async t => {
  const { request, options, runDirectory, runtimeRoot } = fixture(t);
  const forged = { ...request, authorization: options.authorization };
  await assert.rejects(execute(forged, adapter, { helperPath: options.helperPath }), /outside/);
  await assert.rejects(execute({ ...request, workspace: '/other' }, adapter, options), /resource ticket/);
  await assert.rejects(execute({ ...request, runDirectory: runtimeRoot }, adapter, options), /Invalid/);
  await assert.rejects(execute({ ...request, progressPath: join(runtimeRoot, 'phase') }, adapter, options), /Invalid/);
  const stale = structuredClone(request);
  stale.resourceContext.resourceTicket.generation = 'b1';
  await assert.rejects(execute(stale, adapter, options), /resource ticket/);
  const foreign = structuredClone(request);
  foreign.resourceContext.resourceHostPath = '/other/host';
  await assert.rejects(execute(foreign, adapter, options), /resource ticket/);
  assert.equal(existsSync(runDirectory), false);
  assert.equal(await execute(request, adapter, options), runDirectory);
  writeFileSync(join(runDirectory, 'operation.json'), '{}');
  await assert.rejects(execute(request, adapter, options), /Retired/);
});

test('an explicit grant never falls back to legacy or escapes through a symlink or traversal', async t => {
  const { root, runtimeRoot, runDirectory, options } = fixture(t);
  const never = () => assert.fail('operation was not authorized');
  const legacy = join(runtimeRoot, 'attempts', runComponent('a::web'));
  await assert.rejects(withRunOperation(legacy, never, options), /outside/);
  assert.equal(await withRunOperation(legacy, () => 'ok', { runtimeRoot, helperPath: options.helperPath }), 'ok');
  for (const path of [join(root, 'runtime-other', 'run-b'), runtimeRoot + '/pages/../other', 'relative']) {
    await assert.rejects(withRunOperation(path, never, {
      ...options, authorization: { runtimeRoot, runDirectory: path },
    }), /outside|absolute/);
  }
  symlinkSync(root, join(runtimeRoot, 'pages'), process.platform === 'win32' ? 'junction' : 'dir');
  await assert.rejects(withRunOperation(runDirectory, never, options), /redirected/);
  assert.equal(existsSync(join(root, runComponent('run-b'))), false);
});
