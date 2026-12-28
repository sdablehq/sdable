// Explicit acceptance only. Run after linking the test Host. The workspace
// contains no project code and receives no Docker socket or user credentials.
import { isolatedHost } from '../../previews/web/src/isolated-host.ts';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { runComponent } from '@sdable/service-runtime/run-path';
import { observeResource, spawnRegistered, stopResource } from '@sdable/service-runtime/process-group';

assert.equal(process.platform, 'win32');
const distribution = process.env.SDABLE_TEST_WSL_DISTRO;
assert.match(distribution, /^Sdable-P20-[a-f0-9]{7,32}$/);
const [, , mode, suffix, ...extra] = process.argv;
const restarting = mode === '--recover';
const abandoning = mode === '--abandon';
const child = restarting || abandoning;
assert.equal(extra.length, 0);
if (child) assert.match(suffix, /^[A-Za-z0-9]{6}$/);
else assert.ok((!mode || mode === '--crash-check') && suffix === undefined);
const prefix = join(realpathSync(tmpdir()), 'sdable isolation ticket ');
const root = child ? prefix + suffix : mkdtempSync(prefix);
const workspace = join(root, 'source');
const runDirectory = join(root, 'attempts', runComponent('attempt::isolated'));
const resourceHostPath = resolve('target/debug/sdable-desktop.exe');
const worker = resolve('quality/fixtures/native/windows-isolated-web.mjs');
const logPath = join(runDirectory, 'runtime.log');
const host = isolatedHost({ distribution, runtimeRoot: root, resourceHostPath, helperPath: resolve('target/debug/bundle-writer-lock.exe') });
if (restarting) {
  const recovered = await host.recoverAfterExit();
  if (existsSync(join(workspace, 'bound'))) assert.deepEqual(recovered, [readFileSync(join(workspace, 'bound'), 'utf8')]);
  else assert.equal(recovered.length, 1);
  assert.deepEqual(await host.recoverAfterExit(), []);
  process.exit(0);
}
function restart() {
  execFileSync(process.execPath, [import.meta.filename, '--recover', root.slice(prefix.length)], {
    windowsHide: true, timeout: 60000,
  });
}
if (mode === '--crash-check') {
  assert.throws(() => execFileSync(process.execPath, [import.meta.filename, '--abandon', root.slice(prefix.length)], {
    windowsHide: true, timeout: 210000,
  }), error => error.status === 37);
  assert.ok(existsSync(join(workspace, 'bound')));
  assert.ok(existsSync(join(runDirectory, 'isolation-owner.json')));
  restart();
  rmSync(root, { recursive: true, force: true, maxRetries: 5 });
  console.log('Fresh Host settled the exited Job and recovered the container after controller and worker exit');
  process.exit(0);
}
let resourceContext;
try {
  mkdirSync(workspace);
  const scope = {
    projectId: 'fixture',
    serviceId: 'isolated',
    attemptId: 'attempt',
    runtimeRevision: 1,
    runGeneration: randomUUID(),
    workspace,
    runDirectory,
    recordPath: join(runDirectory, 'resource-owner.json'),
  };
  const response = JSON.parse(
    execFileSync(resourceHostPath, ['--sdable-resource-cli'], {
      input: JSON.stringify({ protocolVersion: 1, action: 'prepare', scope }),
      timeout: 15000,
      windowsHide: true,
    }),
  );
  assert.equal(response.protocolVersion, 1);
  assert.equal(response.result.generation, '1:' + scope.runGeneration);
  resourceContext = { resourceHostPath, resourceTicket: response.result };
  const env = Object.fromEntries(
    [
      'SystemRoot',
      'ProgramFiles',
      'ProgramFiles(x86)',
      'TEMP',
      'TMP',
      'USERPROFILE',
      'LOCALAPPDATA',
      'SDABLE_TEST_WSL_DISTRO',
    ].map((key) => [key, process.env[key]]),
  );
  const auth = { runtimeRoot: root, runDirectory, workspace, runId: 'attempt::isolated', resourceContext };
  await host.prepare(auth);
  await assert.rejects(host.prepare(auth), /needs recovery/);
  await assert.rejects(host.recoverAfterExit(), /Unresolved isolation owners/);
  if (abandoning) env.SDABLE_TEST_CRASH_AFTER_BIND = '1';
  env.SDABLE_TEST_RESOURCE_CONTEXT = JSON.stringify(resourceContext);
  await spawnRegistered(
    JSON.stringify([process.execPath, worker, '--ticket-check']),
    { cwd: workspace, logPath, env, resourceContext },
    () => {},
  );
  const deadline = Date.now() + 180000;
  while (observeResource(resourceContext).members.length) {
    assert.ok(Date.now() < deadline, 'Test worker did not settle');
    await pause(200);
  }
  if (abandoning) {
    assert.ok(existsSync(join(workspace, 'bound')));
    assert.equal(observeResource(resourceContext).phase, 'spawned');
    process.exit(37);
  }
  assert.equal(readFileSync(join(workspace, 'completed'), 'utf8'), response.result.generation);
  assert.ok(stopResource(resourceContext));
  const next = { ...scope, runGeneration: randomUUID() };
  const blocked = spawnSync(resourceHostPath, ['--sdable-resource-cli'], {
    input: JSON.stringify({ protocolVersion: 1, action: 'prepare', scope: next }),
    encoding: 'utf8', timeout: 15000, windowsHide: true,
  });
  assert.equal(blocked.status, 1, blocked.stdout);
  assert.ok(JSON.parse(blocked.stdout).error);
  assert.equal(observeResource(resourceContext).generation, response.result.generation);
  restart();
  const prepared = JSON.parse(execFileSync(resourceHostPath, ['--sdable-resource-cli'], {
    input: JSON.stringify({ protocolVersion: 1, action: 'prepare', scope: next }),
    timeout: 15000, windowsHide: true,
  }));
  assert.equal(prepared.result.generation, '1:' + next.runGeneration);
  resourceContext = { resourceHostPath, resourceTicket: prepared.result };
} catch (error) {
  if (existsSync(logPath)) console.error(readFileSync(logPath, 'utf8').slice(-3600));
  throw error;
} finally {
  if (resourceContext) assert.ok(stopResource(resourceContext));
  if (!child) {
    if (existsSync(join(runDirectory, 'isolation-owner.json'))) restart();
    rmSync(root, { recursive: true, force: true, maxRetries: 5 });
  }
}
console.log('Host ticket, isolated browser (rootless profile), relay and recovery passed');
