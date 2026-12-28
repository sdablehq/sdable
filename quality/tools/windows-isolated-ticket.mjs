// Explicit acceptance only. Run after linking the test Host. The workspace
// contains no project code and receives no Docker socket or user credentials.
import { recoverIsolatedRuns } from '../../previews/web/src/isolated-run.ts';
import { windowsRootless } from '../../previews/web/src/windows-rootless.ts';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { runComponent } from '@sdable/service-runtime/run-path';
import { observeResource, spawnRegistered, stopResource } from '@sdable/service-runtime/process-group';

assert.equal(process.platform, 'win32');
if (process.env.SDABLE_TEST_WSL_DISTRO)
  assert.match(process.env.SDABLE_TEST_WSL_DISTRO, /^Sdable-P20-[a-f0-9]{7,32}$/);
else assert.match(process.env.SDABLE_TEST_WSL_DOCKER_ROOT, /^\/var\/tmp\/sdable-p20-[a-f0-9]{7,32}$/);
const root = mkdtempSync(join(tmpdir(), 'sdable isolation ticket '));
const workspace = join(root, 'fixture');
const runDirectory = join(root, 'attempts', runComponent('attempt::isolated'));
const resourceHostPath = resolve('target/debug/sdable-desktop.exe');
const worker = resolve('quality/fixtures/native/windows-isolated-web.mjs');
const logPath = join(runDirectory, 'runtime.log');
const ledger = join(root, 'ledger');
const crash = process.argv.includes('--crash-check');
if (crash) assert.ok(process.env.SDABLE_TEST_WSL_DISTRO);
let resourceContext;
try {
  mkdirSync(workspace);
  mkdirSync(ledger);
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
      'SDABLE_TEST_WSL_DOCKER_ROOT',
      'SDABLE_TEST_WSL_DISTRO',
    ].map((key) => [key, process.env[key]]),
  );
  if (env.SDABLE_TEST_WSL_DISTRO) env.SDABLE_TEST_ISOLATION_LEDGER = ledger;
  if (crash) env.SDABLE_TEST_CRASH_AFTER_BIND = '1';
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
  if (crash) assert.ok(existsSync(join(workspace, 'bound')));
  else assert.equal(readFileSync(join(workspace, 'completed'), 'utf8'), response.result.generation);
} catch (error) {
  if (existsSync(logPath)) console.error(readFileSync(logPath, 'utf8').slice(-3600));
  throw error;
} finally {
  if (resourceContext) assert.ok(stopResource(resourceContext));
  if (process.env.SDABLE_TEST_WSL_DISTRO) {
    const { engine, source } = windowsRootless(process.env.SDABLE_TEST_WSL_DISTRO);
    const recovered = await recoverIsolatedRuns(
      engine,
      ledger,
      source,
      resolve('target/debug/bundle-writer-lock.exe'),
    );
    if (crash && existsSync(join(workspace, 'bound')))
      assert.deepEqual(recovered, [readFileSync(join(workspace, 'bound'), 'utf8')]);
  }
  rmSync(root, { recursive: true, force: true, maxRetries: 5 });
}
console.log(
  crash
    ? 'Recovered bound container after abrupt worker exit'
    : process.env.SDABLE_TEST_WSL_DISTRO
      ? 'Host ticket, isolated browser (rootless profile), relay and recovery passed'
      : 'Host ticket, relay and recovery passed',
);
