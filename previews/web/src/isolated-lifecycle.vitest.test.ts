import { template } from '@sdable/service-runtime/configuration';
import { execute as web, webAdapter } from './service-entry.ts';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Browser } from 'playwright-core';
import { test } from 'vitest';
import { isolatedBrowser } from './isolated-browser.ts';
import { buildWriterLock } from '../../../tooling/build/src/writer-lock-helper.ts';
import { isolatedNodeImage } from './isolated-instance.ts';
import { recoverIsolatedRuns } from './isolated-run.ts';

test('recovery refuses a moved journal and retains the evidence without calling the engine', async () => {
  const root = mkdtempSync(join(tmpdir(), 'sdable-lease-'));
  try {
    const generation = '6639da88-2cfc-46d8-a859-fe2c1a412629';
    const run = join(root, 'instance-' + generation);
    mkdirSync(join(run, 'project'), { recursive: true });
    const file = join(run, 'isolation-intent.json');
    const journal = JSON.stringify({ plan: { generation, source: '/mnt/c/another' } });
    writeFileSync(file, journal);
    let calls = 0;
    await assert.rejects(
      recoverIsolatedRuns(
        () => {
          calls++;
          return Buffer.alloc(0);
        },
        root,
        () => '/mnt/c/current',
      ),
      (error: AggregateError) =>
        error.errors.some((e) => e.message === 'Mismatched isolation recovery scope'),
    );
    assert.equal(calls, 0);
    assert.equal(readFileSync(file, 'utf8'), journal);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('a separate browser context rejects foreign origins, oversized bodies and retired requests', async () => {
  let closed = false;
  let request: (value: unknown) => Promise<void>;
  let websocket: (value: unknown) => Promise<void>;
  const browser = {
    newContext: async (options: unknown) => {
      assert.deepEqual(options, { serviceWorkers: 'block', acceptDownloads: false, offline: true });
      return {
        once() {},
        route(_: string, handler: typeof request) {
          request = handler;
        },
        routeWebSocket(_: string, handler: typeof websocket) {
          websocket = handler;
        },
        close() {
          closed = true;
        },
      };
    },
  };
  let exchanges = 0;
  const session = await isolatedBrowser(browser as unknown as Browser, {
    async request() {
      exchanges++;
      return {
        status: 200,
        body: Buffer.from('result'),
        headers: { 'set-cookie': 'hidden', 'content-type': 'text/plain' },
      };
    },
    open() {
      throw new Error('Unexpected stream');
    },
    verify() {},
  });
  const results: unknown[] = [];
  const route = (url: string, size = 0) =>
    request({
      request: () => ({
        method: () => (size ? 'POST' : 'GET'),
        url: () => url,
        postDataBuffer: () => Buffer.alloc(size),
        headers: () => ({}),
      }),
      abort: async (reason: string) => results.push(reason),
      fulfill: async (value: unknown) => results.push(value),
    });
  await route('http://other.invalid/');
  await route(session.origin + '/', 98305);
  await route(session.origin + '/');
  await websocket!({
    url: () => 'ws://other.invalid/',
    close: async (value: unknown) => results.push(value),
  });
  await session.close();
  await route(session.origin + '/');
  assert.ok(closed);
  assert.equal(exchanges, 1);
  assert.deepEqual(results, [
    'blockedbyclient',
    'blockedbyclient',
    {
      status: 200,
      headers: { 'cache-control': 'no-store', 'content-type': 'text/plain' },
      body: Buffer.from('result'),
    },
    { code: 1008 },
    'blockedbyclient',
  ]);
});

test('an unconfirmed create without a CID never grants authority over a named container', async () => {
  const root = mkdtempSync(join(tmpdir(), 'sdable-lease-'));
  try {
    const generation = '6639da88-2cfc-46d8-a859-fe2c1a412629';
    const run = join(root, 'instance-' + generation);
    mkdirSync(join(run, 'project'), { recursive: true });
    const plan = { generation, source: '/mnt/c/project', image: isolatedNodeImage, profile: 'offline-node' };
    const journal = JSON.stringify({ plan, engine: '6639da88-2cfc-46d8-a859-fe2c1a412677' });
    const intent = join(run, 'isolation-intent.json');
    writeFileSync(intent, journal);
    let calls = 0;
    const helper = process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(join(import.meta.dirname, '../../..'));
    const recover = () => recoverIsolatedRuns(() => { calls++; return Buffer.alloc(0); }, root, () => plan.source, helper);
    await assert.rejects(recover(), (e: AggregateError) =>
      e.errors.some((cause) => cause.message === 'Invalid creation receipt'));
    const pending = join(run, 'isolation-pending.json');
    renameSync(intent, pending);
    assert.deepEqual(await recover(), [generation]);
    writeFileSync(intent, journal);
    await assert.rejects(recover(), (e: AggregateError) =>
      e.errors.some((cause) => cause.message === 'Conflicting isolation creation state'));
    rmSync(pending);
    writeFileSync(join(run, 'engine.cid'), '12');
    await assert.rejects(recover(), (e: AggregateError) =>
      e.errors.some((cause) => cause.message === 'Invalid creation receipt'));
    assert.equal(calls, 0);
    assert.equal(readFileSync(intent, 'utf8'), journal);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('the ordinary Web entry rejects unprovisioned isolation before dispatch', async () => {
  const configuration = { ...template('web'), execution: { kind: 'windowsIsolated' } } as unknown as ReturnType<typeof template>;
  const request = { protocolVersion: 1, bundleId: 'web', action: 'probe', configuration };
  await assert.rejects(web(request), /execution.kind/);
  for (const action of ['probe', 'start', 'query', 'refresh']) {
    await assert.rejects(webAdapter.execute({
      ...request, action, runId: 'a::b', serviceId: 'b', runtimeRoot: '', runDirectory: '', workspace: '',
      resourceContext: { resourceHostPath: '', resourceTicket: { recordPath: '', generation: '' } },
    }), /Unsupported Web execution\.kind/);
  }
});
