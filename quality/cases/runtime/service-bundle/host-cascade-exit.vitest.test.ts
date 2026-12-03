import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { vi } from 'vitest';
import {
  groupMembers,
  observeResource,
  processIdentity,
  spawnRegistered,
  stopProcessGroup,
} from '@sdable/service-runtime/process-group';
import type { ProcessGroupRecord } from '@sdable/service-runtime/process-group';
import { test } from '../../../fixtures/native/resource-host.ts';

const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;

test('Host waits for a detached child after the runtime handles SIGTERM cascade', { timeout: 60_000 }, async ({ preparedResource }) => {
  const root = mkdtempSync(join(tmpdir(), 'sdable-host-cascade-'));
  const workspace = join(root, 'workspace');
  mkdirSync(workspace, { recursive: true });

  const childScript = join(root, 'detached-child.mjs');
  const parentScript = join(root, 'runtime-parent.mjs');
  const childReady = join(root, 'child-ready');
  const childTerminated = join(root, 'child-terminated');
  const parentReady = join(root, 'parent-ready');
  const parentTerminated = join(root, 'parent-terminated');
  const parentCompleted = join(root, 'parent-completed');

  writeFileSync(childScript, `import { writeFileSync } from 'node:fs';
process.once('SIGTERM', () => {
  writeFileSync(${JSON.stringify(childTerminated)}, 'closed');
  process.exit(0);
});
writeFileSync(${JSON.stringify(childReady)}, String(process.pid));
setInterval(() => {}, 1000);
`);

  writeFileSync(parentScript, `import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { writeFileSync } from 'node:fs';
const child = spawn(process.execPath, [${JSON.stringify(childScript)}], { detached: true, stdio: 'ignore' });
await once(child, 'spawn');
writeFileSync(${JSON.stringify(parentReady)}, JSON.stringify({ parentPid: process.pid, childPid: child.pid }));
let closing = false;
process.once('SIGTERM', () => {
  closing = true;
  writeFileSync(${JSON.stringify(parentTerminated)}, 'closing');
  child.kill('SIGTERM');
});
child.once('exit', () => {
  if (closing) {
    writeFileSync(${JSON.stringify(parentCompleted)}, 'child closed');
    process.exit(0);
  }
});
setInterval(() => {}, 1000);
`);

  const { runDirectory, context } = preparedResource(root, workspace, 'cascade-attempt', 'web');
  let record: ProcessGroupRecord | undefined;
  let childPid: number | undefined;
  let childStarted: string | undefined;
  try {
    ({ record } = await spawnRegistered(`exec ${quote(process.execPath)} ${quote(parentScript)}`, {
      cwd: workspace,
      env: process.env,
      logPath: join(runDirectory, 'runtime.log'),
      resourceContext: context,
    }, () => {}));

    await vi.waitUntil(() => existsSync(parentReady) && existsSync(childReady), { timeout: 5_000, interval: 25 });
    const identity = JSON.parse(readFileSync(parentReady, 'utf8')) as { parentPid: number; childPid: number };
    childPid = identity.childPid;
    childStarted = processIdentity(childPid)?.started;
    assert.ok(childStarted, 'detached fixture child must be alive before shutdown');

    const members = groupMembers(record);
    assert.ok(members.some(member => member.pid === identity.parentPid), 'runtime parent must be in the registered Host process group');
    assert.ok(!members.some(member => member.pid === childPid), 'detached runtime child must be outside the Host process group');

    assert.equal(await stopProcessGroup(record, { force: false }), true);
    assert.ok(existsSync(parentTerminated), 'Host SIGTERM must reach the runtime parent');
    assert.ok(existsSync(childTerminated), 'runtime parent must notify its detached child');
    assert.ok(existsSync(parentCompleted), 'Host stop must wait for the runtime parent to observe child exit');
    assert.equal(observeResource(context).phase, 'stopped');
    assert.deepEqual(groupMembers(record), []);
  } finally {
    if (record) {
      try { await stopProcessGroup(record, { force: true }); } catch {}
    }
    if (childPid && childStarted && processIdentity(childPid)?.started === childStarted) {
      try { process.kill(childPid, 'SIGKILL'); } catch {}
    }
    rmSync(root, { recursive: true, force: true });
  }
});
