import assert from 'node:assert/strict';
import { beforeAll, afterAll, vi } from 'vitest';
import { mkdtempSync, realpathSync, rmSync, writeFileSync, cpSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:net';
import { discoverApplication, selectApplicationOwner } from '../../../previews/tauri/src/application-identity.ts';
import { spawnRegistered, stopResource, groupMembers } from '@sdable/service-runtime/process-group';
import type { ProcessGroupRecord, ProcessMember } from '@sdable/service-runtime/process-group';
import { quote } from '@sdable/service-runtime/shell';
import { required } from '../../fixtures/assertions.ts';
import { test } from '../../fixtures/native/resource-host.ts';

let root: string | undefined;
let helperPath: string | undefined;
beforeAll(async () => {
  root = mkdtempSync(join(tmpdir(), 'sdable-identity-contract-'));
  helperPath = join(root, 'process-path');
  const build = spawnSync('/usr/bin/swiftc', [resolve('previews/tauri/native/Sources/ProcessPath/main.swift'), '-o', helperPath], { encoding: 'utf8' });
  assert.equal(build.status, 0, build.stderr);
}, 60_000);
afterAll(() => { if (root) rmSync(root, { recursive: true, force: true }); });

async function availablePort() {
  const server = createServer(); server.listen(0, '127.0.0.1'); await once(server, 'listening');
  const address = required(server.address());
  if (typeof address === 'string') assert.fail('Expected TCP address');
  const port = address.port; await server[Symbol.asyncDispose](); return port;
}
async function ready(endpoint: string) {
  await vi.waitUntil(async () => {
    try { return (await fetch(endpoint)).ok; } catch { return false; }
  }, { timeout: 2_500, interval: 25 });
}


test('kernel identity finds custom executable path with spaces and ignores argv title', { timeout: 60_000 }, async ({ preparedResource }) => {
  const directory = join(required(root), 'custom build output'); mkdirSync(directory);
  const binary = join(directory, 'renamed application'); cpSync(process.execPath, binary);
  const server = join(required(root), 'server.mjs');
  const port = await availablePort(); const endpoint = `http://127.0.0.1:${port}`;
  writeFileSync(server, `import {createServer} from 'node:http'; process.title='misleading argv title'; createServer((q,s)=>s.end('ok')).listen(${port},'127.0.0.1');`);
  const { runDirectory, context } = preparedResource(required(root), required(root), 'custom', 'tauri');
  let record: ProcessGroupRecord | undefined;
  try {
    ({ record } = await spawnRegistered(`exec ${quote(binary)} ${quote(server)}`, {
      cwd: required(root), env: process.env, logPath: join(runDirectory, 'runtime.log'), resourceContext: context,
    }, () => {}));
    await ready(endpoint);
    const found = required(discoverApplication(record, endpoint, { helperPath: required(helperPath) }));
    assert.equal(found.pid, record.supervisorPid);
    assert.equal(found.executablePath, realpathSync(binary));
    assert.throws(() => discoverApplication(required(record), endpoint, { helperPath: join(required(root), 'missing') }), /helper is unavailable/);
  } finally { stopResource(context); }
});

test('foreign listener is rejected without stopping it; missing listener is preparing only on refresh', { timeout: 60_000 }, async ({ preparedResource }) => {
  const port = await availablePort(); const endpoint = `http://127.0.0.1:${port}`;
  const server = spawn(process.execPath, ['-e', `require('http').createServer((q,s)=>s.end('ok')).listen(${port},'127.0.0.1')`]);
  const { runDirectory, context } = preparedResource(required(root), required(root), 'foreign', 'tauri');
  let record: ProcessGroupRecord | undefined;
  try {
    ({ record } = await spawnRegistered(`exec ${quote(process.execPath)} -e 'setInterval(()=>{},1000)'`, {
      cwd: required(root), env: process.env, logPath: join(runDirectory, 'runtime.log'), resourceContext: context,
    }, () => {}));
    await ready(endpoint);
    assert.throws(() => discoverApplication(required(record), endpoint, { helperPath: required(helperPath) }), /outside the managed process group/);
    assert.throws(() => discoverApplication(required(record), endpoint, { helperPath: required(helperPath), required: false }), /outside the managed process group/);
    stopResource(context); assert.equal(groupMembers(record).length, 0);
    assert.equal((await fetch(endpoint)).status, 200);
    server.kill(); await once(server, 'exit');
    assert.equal(discoverApplication(record, endpoint, { helperPath: required(helperPath), required: false }), null);
    assert.throws(() => discoverApplication(required(record), endpoint, { helperPath: required(helperPath) }), /listener is unavailable/);
  } finally { server.kill(); stopResource(context); }
});

test('ambiguous listeners never select the first process, even during refresh', { timeout: 60_000 }, () => {
  const members: ProcessMember[] = [{ pid: 42, group: 42, status: 'S', started: 'first' }, { pid: 43, group: 42, status: 'S', started: 'second' }];
  assert.throws(() => selectApplicationOwner([42, 43], members), /ambiguous/);
  assert.throws(() => selectApplicationOwner([42, 43], members, false), /ambiguous/);
  assert.equal(selectApplicationOwner([43], members), members[1]);
});
