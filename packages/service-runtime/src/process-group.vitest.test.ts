import { test, vi } from 'vitest';
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { observeResource, spawnRegistered, stopResource } from './process-group.ts';
import type { ResourceContext } from './resource-types.ts';

// Windows cannot execute the fixture's Node shebang directly. Keep the real
// subprocess, pipes and serialized protocol on both platforms.
vi.mock('node:child_process', async importOriginal => {
  const actual = await importOriginal<typeof import('node:child_process')>();
  return { ...actual, spawnSync: (file: string, args: string[], options: import('node:child_process').SpawnSyncOptions) =>
    process.platform === 'win32' && file.endsWith('\\resource-host')
      ? actual.spawnSync(process.execPath, [file, ...args], options)
      : actual.spawnSync(file, args, options) };
});

function fixture() {
  const directory = mkdtempSync(join(tmpdir(), 'sdable-resource-client-'));
  const host = join(directory, 'resource-host');
  const calls = join(directory, 'calls.jsonl');
  writeFileSync(host, `#!/usr/bin/env node
const fs = require('node:fs');
let input = '';
process.stdin.on('data', chunk => input += chunk);
process.stdin.on('end', () => {
  const request = JSON.parse(input);
  fs.appendFileSync(${JSON.stringify(calls)}, JSON.stringify(request) + '\\n');
  const result = request.action === 'observe'
    ? { phase: 'spawned', generation: request.ticket.generation, members: [] }
    : request.action === 'stop' ? { stopped: request.force }
    : { supervisorPid: 123, supervisorStartedAt: 'birth' };
  process.stdout.write(JSON.stringify({ protocolVersion: 1, result }));
});
`);
  chmodSync(host, 0o700);
  const context: ResourceContext = {
    resourceHostPath: host,
    resourceTicket: { recordPath: join(directory, 'resource-owner.json'), generation: '2:/tilt/current' },
  };
  return {
    context,
    requests: () => readFileSync(calls, 'utf8').trim().split('\n').filter(Boolean).map(line => JSON.parse(line) as Record<string, unknown>),
    close: () => rmSync(directory, { recursive: true, force: true }),
  };
}

test('Bundle observation and normal close preserve the exact Host ticket and pending result', () => {
  const owner = fixture();
  try {
    assert.equal(observeResource(owner.context).phase, 'spawned');
    assert.equal(stopResource(owner.context, false), false);
    assert.deepEqual(owner.requests(), [
      { protocolVersion: 1, ticket: owner.context.resourceTicket, action: 'observe' },
      { protocolVersion: 1, ticket: owner.context.resourceTicket, action: 'stop', force: false },
    ]);
  } finally { owner.close(); }
});

test('failed observation registration asks Host to settle the same ticket', async () => {
  const owner = fixture();
  try {
    await assert.rejects(
      spawnRegistered('exec sleep 30', {
        cwd: '/workspace', env: { PATH: '/usr/bin:/bin' }, logPath: '/run/runtime.log',
        resourceContext: owner.context,
      }, () => { throw new Error('observation publication failed'); }),
      /observation publication failed/,
    );
    assert.deepEqual(owner.requests()[0], {
      protocolVersion: 1,
      ticket: owner.context.resourceTicket,
      action: 'spawnProcess',
      command: 'exec sleep 30',
      cwd: '/workspace',
      env: [['PATH', '/usr/bin:/bin']],
      logPath: '/run/runtime.log',
    });
    assert.deepEqual(owner.requests().map(request => [request.action, request.ticket]), [
      ['spawnProcess', owner.context.resourceTicket],
      ['stop', owner.context.resourceTicket],
    ]);
  } finally { owner.close(); }
});
