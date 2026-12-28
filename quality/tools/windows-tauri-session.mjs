// Run after building the debug Host, the windows-preview-probe example with desktop-automation and
// the service-contract-test-support lib tests. Use only fresh test assets.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  copyFileSync,
  closeSync,
  openSync,
  existsSync,
  mkdtempSync,
  rmSync,
  readFileSync,
  readdirSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, join, resolve, sep } from 'node:path';
import { observeResource, stopResource } from '@sdable/service-runtime/process-group';
import { stageCuaDriver } from '../../tooling/build/src/stage-cua-driver.ts';
import { stagePreviewTauriRuntime } from '../../previews/tauri/scripts/composition.ts';

assert.equal(process.platform + '-' + process.arch, 'win32-x64');
const tests = process.argv[2];
const host = resolve('target/debug/sdable-desktop.exe');
const probe = resolve('target/debug/examples/windows-preview-probe.exe');
for (const exe of [tests, host, probe]) assert.ok(isAbsolute(exe) && existsSync(exe));
const root = mkdtempSync(join(tmpdir(), 'sdable-native-session-'));
const crash = process.argv.includes('--crash-check');
function settle() {
  const file = join(root, 'owner-ticket.json');
  if (!existsSync(file)) return;
  const { recordPath, generation } = JSON.parse(readFileSync(file, 'utf8'));
  assert.ok(resolve(recordPath).startsWith(join(root, 'owned', 'runtime', 'attempts') + sep));
  const helpers = join(dirname(recordPath), 'resource-owners');
  const paths = existsSync(helpers)
    ? readdirSync(helpers)
        .filter((name) => /^\d+-[0-9a-f]{32}\.json$/.test(name))
        .map((name) => join(helpers, name))
    : [];
  const errors = [];
  for (const path of [...paths, recordPath]) {
    try {
      const context = { resourceHostPath: host, resourceTicket: { recordPath: path, generation } };
      assert.ok(stopResource(context));
      assert.equal(observeResource(context).members.length, 0);
    } catch (error) {
      errors.push(error);
    }
  }
  if (errors.length) throw new AggregateError(errors, 'Retained unresolved Tauri test records in ' + root);
}
try {
  await stageCuaDriver({ destination: root });
  await stagePreviewTauriRuntime(root);
  copyFileSync(
    resolve('target/debug/bundle-writer-lock.exe'),
    join(root, 'service-bundle', 'bundle-writer-lock.exe'),
  );
  // A child may outlive the test on forced exit. Do not wait for inherited stdout pipes.
  const log = join(root, 'test.log');
  const fd = openSync(log, 'wx');
  try {
    execFileSync(tests, ['windows_tauri_control_lease', '--ignored', '--show-output'], {
      env: {
        ...process.env,
        SDABLE_TEST_TAURI_EXIT_AFTER_BIND: crash ? '1' : '0',
        SDABLE_TEST_NODE: process.execPath,
        SDABLE_TEST_WORKSPACE_WORKER: host,
        SDABLE_TEST_TAURI_PROBE: probe,
        SDABLE_TEST_TAURI_PROVIDER: process.argv.includes('--direct')
          ? ''
          : resolve('quality/tools/windows-tauri-provider.mjs'),
        SDABLE_TEST_CUA_ROOT: root,
      },
      timeout: 120000,
      windowsHide: true,
      stdio: ['ignore', fd, fd],
    });
  } finally {
    closeSync(fd);
  }
  assert.ok(existsSync(join(root, 'owner-ticket.json')), 'Expected a registered Tauri Job');
  assert.ok(!crash, 'Expected forced exit 37 after binding');
  const result = readFileSync(log, 'utf8');
  assert.match(result, /1 passed; 0 failed/);
  console.log(result);
} catch (error) {
  if (
    !crash ||
    error.status !== 37 ||
    !existsSync(join(root, 'bound')) ||
    !existsSync(join(root, 'owner-ticket.json'))
  ) {
    const log = join(root, 'test.log');
    if (existsSync(log)) console.error(readFileSync(log, 'utf8').slice(-2200));
    throw error;
  }
} finally {
  settle();
  rmSync(root, { recursive: true, force: true, maxRetries: 6 });
}
if (crash)
  console.log('Recovered Tauri, status listener, private CUA and indicator jobs after forced test exit');
